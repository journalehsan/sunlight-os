//! Loopback-only range fixture. Each response is generated in 8 KiB blocks.
use std::{
    io::{self, BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};
pub fn byte(i: usize) -> u8 {
    ((i * 37 + i / 257) % 251) as u8
}
pub fn serve(listener: TcpListener, delay: u64) {
    let requests = Arc::new(AtomicUsize::new(0));
    for socket in listener.incoming().flatten() {
        let r = requests.clone();
        thread::spawn(move || {
            let _ = reply(socket, delay, &r);
        });
    }
}
fn reply(mut s: TcpStream, delay: u64, requests: &AtomicUsize) -> io::Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    let mut lines = BufReader::new(&s).lines();
    let request = lines.next().unwrap_or(Ok(String::new()))?;
    let path = request.split_whitespace().nth(1).unwrap_or("/");
    if path == "/" {
        return s.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nConnection: close\r\n\r\n<html><body><h1>Transfer lab</h1><a href='/Ocean-survey.bin'>Download Ocean survey</a></body></html>");
    }
    let n = if path.contains("small") {
        129
    } else if path.contains("test") {
        524293
    } else {
        16 * 1024 * 1024 + 31
    };
    let mut range = None;
    for l in lines.map_while(Result::ok) {
        if l.is_empty() {
            break;
        }
        if let Some(spec) = l.strip_prefix("Range: bytes=") {
            range = spec
                .split_once('-')
                .and_then(|(a, b)| Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?)))
        }
    }
    let partial = range.is_some() && !path.contains("plain") && !path.contains("unknown");
    let (a, b) = if partial { range.unwrap() } else { (0, n - 1) };
    if a > b || b >= n {
        return Ok(());
    }
    let probe = partial && b == 0;
    let i = if probe {
        0
    } else {
        requests.fetch_add(1, Ordering::Relaxed)
    };
    let tag = if path.contains("changed") && !probe {
        "v2"
    } else {
        "v1"
    };
    let mut h = if partial {
        format!(
            "206 Partial Content\r\nContent-Range: bytes {}-{b}/{n}\r\n",
            a + usize::from(!probe && path.contains("bad"))
        )
    } else {
        "200 OK\r\n".into()
    };
    if !path.contains("unknown") {
        h += &format!("Content-Length: {}\r\n", b - a + 1)
    }
    write!(
        s,
        "HTTP/1.1 {h}ETag: \"{tag}\"\r\nConnection: close\r\n\r\n"
    )?;
    for offset in (a..=b).step_by(8192) {
        let buf: Vec<_> = (offset..(offset + 8192).min(b + 1)).map(byte).collect();
        s.write_all(&buf)?;
        if path.contains("retry") && !probe && i == 0 {
            break;
        }
        if delay > 0 && !probe {
            thread::sleep(Duration::from_millis(delay))
        }
    }
    Ok(())
}
#[allow(dead_code)]
fn main() {
    serve(TcpListener::bind("127.0.0.1:18761").unwrap(), 30)
}
