use alloc::{format, string::String, vec::Vec};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use sunlight_cert::ConnectionSecurity;
use sunlight_fetch::{
    http::{HttpRequest, HttpResponse, ParsedUrl},
    ipc::{self, NativeDeadline, TcpHandle},
};

use super::{index::Release, Result};

pub(super) fn origin(value: &str) -> Result<ParsedUrl> {
    let url = ParsedUrl::parse(value).map_err(|_| "invalid repository HTTPS origin")?;
    if !url.uses_tls()
        || url.path != "/"
        || url.port == 0
        || url.host.len() > 253
        || !url.host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err("repository origin must be HTTPS with a DNS name or IPv4 address and no path or credentials".into());
    }
    Ok(url)
}

struct Response {
    response: HttpResponse,
    connection: TcpHandle,
    initial: Vec<u8>,
    _deadline: NativeDeadline,
}

fn request(origin: &ParsedUrl, path: &str, media: &str, deadline_ms: u64) -> Result<Response> {
    let deadline = NativeDeadline::new(deadline_ms).map_err(|e| format!("{e}"))?;
    let address = ipc::dns_resolve(&origin.host).map_err(|e| format!("{e}"))?;
    let request = HttpRequest {
        method: "GET",
        path: String::from(path),
        host: origin.host_header(),
        headers: Vec::from([
            (String::from("Accept"), String::from(media)),
            (String::from("Accept-Encoding"), String::from("identity")),
        ]),
        body: None,
    };
    let (response, connection, initial) =
        ipc::http_request(&origin.host, &address, origin.port, true, &request)
            .map_err(|e| format!("{e}"))?;
    if connection.connection_security() != ConnectionSecurity::Secure {
        return Err("registry connection did not establish verified TLS".into());
    }
    if (300..400).contains(&response.status_code) {
        return Err("registry redirected the request. Configure its canonical HTTPS origin".into());
    }
    if response
        .header("content-encoding")
        .is_some_and(|value| !value.eq_ignore_ascii_case("identity"))
    {
        return Err("registry used an unexpected content encoding".into());
    }
    Ok(Response {
        response,
        connection,
        initial,
        _deadline: deadline,
    })
}

impl Response {
    fn check(&mut self, media: &str) -> Result<()> {
        let is_json = has_media(&self.response, "application/json");
        if self.response.status_code != 200 {
            if is_json {
                if let Ok(bytes) = self.collect(8192) {
                    if let Ok(body) = serde_json::from_slice::<ErrorBody>(&bytes) {
                        return Err(format!(
                            "registry HTTP {} ({:?}): {:?}",
                            self.response.status_code, body.error.code, body.error.message
                        ));
                    }
                }
            }
            return Err(format!(
                "registry returned HTTP {}",
                self.response.status_code
            ));
        }
        if !has_media(&self.response, media) {
            return Err(format!("registry response must use {media}"));
        }
        Ok(())
    }

    fn collect(&mut self, bound: usize) -> Result<Vec<u8>> {
        ipc::read_body_limited(
            &mut self.connection,
            "GET",
            &self.response,
            &self.initial,
            bound,
        )
        .map_err(|e| format!("{e}"))
    }
}

pub(super) fn has_media(response: &HttpResponse, media: &str) -> bool {
    response.header("content-type").is_some_and(|value| {
        value
            .split(';')
            .next()
            .is_some_and(|value| value.trim().eq_ignore_ascii_case(media))
    })
}

#[derive(Deserialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(Deserialize)]
struct ErrorDetail {
    code: String,
    message: String,
}

pub(super) fn json(origin: &ParsedUrl, path: &str, bound: usize) -> Result<Vec<u8>> {
    let mut response = request(origin, path, "application/json", 30_000)?;
    response.check("application/json")?;
    response.collect(bound)
}

pub(super) fn artifact(
    origin: &ParsedUrl,
    release: &Release<'_>,
    write: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    let mut response = request(origin, release.artifact_url, "application/x-tar", 300_000)?;
    response.check("application/x-tar")?;
    let mut lengths = response
        .response
        .headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"));
    let length = lengths
        .next()
        .and_then(|(_, value)| value.parse::<u64>().ok());
    if length != Some(release.byte_size)
        || lengths.next().is_some()
        || response.response.header("transfer-encoding").is_some()
    {
        return Err("artifact HTTP framing does not match the signed byte size".into());
    }
    copy_verified(
        release.byte_size,
        release.sha256,
        &response.initial,
        |size| response.connection.recv(size).map_err(|e| format!("{e}")),
        write,
    )
}

pub(super) fn copy_verified(
    mut remaining: u64,
    expected: &str,
    initial: &[u8],
    mut receive: impl FnMut(usize) -> Result<Vec<u8>>,
    mut write: impl FnMut(&[u8]) -> Result<()>,
) -> Result<()> {
    if initial.len() as u64 > remaining {
        return Err("artifact exceeds the signed byte size".into());
    }
    let mut digest = Sha256::new();
    write(initial)?;
    digest.update(initial);
    remaining -= initial.len() as u64;
    while remaining > 0 {
        let chunk = receive(remaining.min(4096) as usize)?;
        if chunk.is_empty() || chunk.len() as u64 > remaining {
            return Err("artifact body does not match the signed byte size".into());
        }
        write(&chunk)?;
        digest.update(&chunk);
        remaining -= chunk.len() as u64;
    }
    let mut expected_digest = [0; 32];
    if hex::decode_to_slice(expected, &mut expected_digest).is_err()
        || <[u8; 32]>::from(digest.finalize()) != expected_digest
    {
        return Err("artifact SHA-256 does not match the signed digest".into());
    }
    Ok(())
}
