//! Bounded streaming GET for file-backed consumers. No redirects or credentials.
use crate::{
    http::{HttpRequest, HttpResponse, ParsedUrl},
    ipc::{self, TcpHandle},
};
use std::{
    fs::File,
    os::unix::fs::FileExt,
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
};

pub type Result<T> = std::result::Result<T, &'static str>;
pub const INTERRUPTED: &str = "Connection interrupted";
pub const STOP: &str = "Stopped";
const INVALID: &str = "Invalid range or framing";
const CHANGED: &str = "Resource changed; partial retained";
pub const STORAGE: &str = "Destination write failed";

pub fn source(s: &str) -> Result<ParsedUrl> {
    let u = ParsedUrl::parse(s).map_err(|_| "Invalid URL")?;
    if s.len() > 2048
        || !s.bytes().all(|b| b.is_ascii_graphic())
        || s.contains(['@', '#', '\\', '?'])
        || !u
            .host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b))
        || u.port == 0
    {
        return Err("Use a public HTTP(S) URL without credentials, fragment or query");
    }
    Ok(u)
}
type Reply = (HttpResponse, TcpHandle, Vec<u8>);
fn request(u: &ParsedUrl, range: Option<String>, tag: Option<&str>) -> Result<Reply> {
    let mut headers = vec![("Accept-Encoding".into(), "identity".into())];
    if let Some(r) = range {
        headers.push(("Range".into(), r))
    }
    if let Some(t) = tag {
        headers.push(("If-Range".into(), t.into()))
    }
    let addr = ipc::dns_resolve(&u.host).map_err(|_| INTERRUPTED)?;
    let reply = ipc::request_with_timeout(
        &u.host,
        &addr,
        u.port,
        u.uses_tls(),
        &HttpRequest {
            method: "GET",
            host: u.host_header(),
            path: u.path.clone(),
            headers,
            body: None,
        },
        None,
        Some(std::time::Duration::from_secs(20)),
    )
    .map_err(|_| INTERRUPTED)?;
    let r = &reply.0;
    for k in [
        "etag",
        "content-range",
        "content-length",
        "transfer-encoding",
        "content-encoding",
    ] {
        if r.headers
            .iter()
            .filter(|(key, _)| key.eq_ignore_ascii_case(k))
            .count()
            > 1
        {
            return Err(INVALID);
        }
    }
    if r.header("transfer-encoding").is_some()
        || r.header("content-encoding")
            .is_some_and(|x| x != "identity")
    {
        return Err("Unsupported transfer encoding");
    }
    Ok(reply)
}
fn length(r: &HttpResponse) -> Result<Option<u64>> {
    r.header("content-length")
        .map(|x| x.parse::<u64>().map_err(|_| INVALID))
        .transpose()
}
fn strong(t: &str) -> bool {
    (2..=256).contains(&t.len())
        && t.starts_with('"')
        && t.ends_with('"')
        && t[1..t.len() - 1]
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'"')
}
#[derive(Default)]
pub struct Lane {
    pub bytes: AtomicU64,
    pub active: AtomicBool,
}
#[derive(Default)]
pub struct Control {
    pub stop: AtomicBool,
    pub lanes: [Lane; 8],
}
pub struct Stream {
    url: ParsedUrl,
    initial: Option<Reply>,
    total: Option<u64>,
    validator: Option<String>,
    count: usize,
}
impl Stream {
    pub fn total(&self) -> Option<u64> {
        self.total
    }
    pub fn validator(&self) -> Option<&str> {
        self.validator.as_deref()
    }
    pub fn count(&self) -> usize {
        self.count
    }

    /// Probe with a single byte. A normal 200 can be streamed immediately.
    /// Only a strong entity tag authorizes further independent requests.
    pub fn probe(s: &str, count: usize) -> Result<Self> {
        if !matches!(count, 1 | 4 | 8) {
            return Err("Invalid connection limit");
        }
        let url = source(s)?;
        let reply = request(&url, Some("bytes=0-0".into()), None)?;
        let r = &reply.0;
        if r.status_code == 206 {
            let n = r
                .header("content-range")
                .and_then(|v| v.strip_prefix("bytes 0-0/"))
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|n| *n > 0 && *n <= i64::MAX as u64)
                .ok_or(INVALID)?;
            if length(r)? != Some(1) || reply.2.len() > 1 {
                return Err(INVALID);
            }
            if let Some(t) = r.header("etag").filter(|t| strong(t)) {
                return Ok(Self {
                    url,
                    initial: None,
                    total: Some(n),
                    validator: Some(t.into()),
                    count: if n < count as u64 { 1 } else { count },
                });
            }
        }
        let reply = if matches!(r.status_code, 206 | 416) {
            request(&url, None, None)?
        } else {
            reply
        };
        if reply.0.status_code != 200 || reply.0.header("content-range").is_some() {
            return Err("Expected HTTP 200");
        }
        Ok(Self {
            url,
            total: length(&reply.0)?,
            initial: Some(reply),
            validator: None,
            count: 1,
        })
    }
    /// Each lane owns an exclusive interval. Check every saved prefix before
    /// starting any writes, even when later lanes finished before earlier ones.
    pub fn run(
        mut self,
        file: &File,
        c: &Control,
        saved: Option<(&str, u64, &[u64])>,
    ) -> Result<u64> {
        let mut initial = self.initial.take();
        if let Some((tag, n, counts)) = saved {
            if self.validator.as_deref() != Some(tag)
                || self.total != Some(n)
                || counts.len() != self.count
            {
                return Err(CHANGED);
            }
        }
        let size = self.total.unwrap_or(i64::MAX as u64);
        let step = size / self.count as u64;
        let file_size = file.metadata().map_err(|_| STORAGE)?.len();
        if let Some((_, _, counts)) = saved {
            for (i, &done) in counts.iter().enumerate() {
                let start = i as u64 * step;
                let end = if i + 1 == self.count {
                    size
                } else {
                    start + step
                };
                if done > end - start || (done > 0 && start + done > file_size) {
                    return Err("Invalid checkpoint");
                }
            }
        }
        std::thread::scope(|scope| {
            let mut jobs = vec![];
            for i in 0..self.count {
                let start = i as u64 * step;
                let end = if i + 1 == self.count {
                    size
                } else {
                    start + step
                };
                let lane = &c.lanes[i];
                let done = saved.map_or(0, |(_, _, a)| a[i]);
                lane.bytes.store(done, Relaxed);
                if done == end - start && self.validator.is_some() {
                    continue;
                }
                let first = initial.take();
                let stream = &self;
                jobs.push(scope.spawn(move || {
                    let result = (|| {
                        let (r, mut handle, mut data) = if let Some(reply) = first {
                            reply
                        } else {
                            let offset = start + done;
                            let reply = request(
                                &stream.url,
                                Some(format!("bytes={offset}-{}", end - 1)),
                                stream.validator.as_deref(),
                            )?;
                            let r = &reply.0;
                            if r.status_code != 206
                                || r.header("etag") != stream.validator.as_deref()
                            {
                                return Err(CHANGED);
                            }
                            if r.header("content-range")
                                != Some(format!("bytes {offset}-{}/{}", end - 1, size).as_str())
                                || length(r)? != Some(end - offset)
                            {
                                return Err(INVALID);
                            }
                            reply
                        };
                        lane.active.store(true, Relaxed);
                        let mut pos = start + done;
                        loop {
                            if c.stop.load(Relaxed) {
                                return Err(STOP);
                            }
                            if data.len() as u64 > end - pos {
                                return Err(INVALID);
                            }
                            file.write_all_at(&data, pos).map_err(|_| STORAGE)?;
                            pos += data.len() as u64;
                            lane.bytes.store(pos - start, Relaxed);
                            if pos == end {
                                break;
                            }
                            data.resize(32768, 0);
                            let n = ipc::stream_read(&mut handle, &mut data)
                                .map_err(|_| INTERRUPTED)?;
                            data.truncate(n);
                            if data.is_empty() {
                                if length(&r)?.is_some() {
                                    return Err(INTERRUPTED);
                                }
                                break;
                            }
                        }
                        Ok(())
                    })();
                    lane.active.store(false, Relaxed);
                    result
                }));
            }
            for job in jobs {
                job.join().map_err(|_| "Worker stopped")??
            }
            Ok(())
        })?;
        let n = c
            .lanes
            .iter()
            .take(self.count)
            .map(|l| l.bytes.load(Relaxed))
            .sum();
        if file.metadata().map_err(|_| STORAGE)?.len() != n {
            return Err(INVALID);
        }
        Ok(n)
    }
}
