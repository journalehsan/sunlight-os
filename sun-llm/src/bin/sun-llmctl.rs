use std::env;
use std::io::{Read, Write};
use std::net::TcpStream;

fn main() {
    let operation = env::args().nth(1).unwrap_or_else(|| "status".into());
    let base = env::var("SUNLLM_URL").unwrap_or_else(|_| "http://127.0.0.1:8080".into());
    let (host, port, base_path) = parse(&base).unwrap_or_else(|e| die(&e));
    let (method, path, body) = match operation.as_str() {
        "status" | "health" => ("GET", "/healthz", None),
        "ready" => ("GET", "/readyz", None),
        "models" | "list" => ("GET", "/v1/models", None),
        "load" => ("POST", "/admin/load", Some("{}")),
        "unload" => ("POST", "/admin/unload", Some("{}")),
        _ => die("usage: sun-llmctl [status|ready|models|load|unload]"),
    };
    let mut stream =
        TcpStream::connect((host.as_str(), port)).unwrap_or_else(|e| die(&e.to_string()));
    let path = format!("{}{}", base_path.trim_end_matches('/'), path);
    let body = body.unwrap_or("");
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    println!(
        "{}",
        response
            .split_once("\r\n\r\n")
            .map(|(_, b)| b)
            .unwrap_or(&response)
    );
}
fn parse(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or("SUNLLM_URL must use http://")?;
    let (a, p) = rest.split_once('/').unwrap_or((rest, ""));
    let (h, port) = a
        .rsplit_once(':')
        .and_then(|(h, p)| p.parse().ok().map(|p| (h, p)))
        .unwrap_or((a, 80));
    Ok((
        h.into(),
        port,
        if p.is_empty() {
            "/".into()
        } else {
            format!("/{p}")
        },
    ))
}
fn die(message: &str) -> ! {
    eprintln!("sun-llmctl: {message}");
    std::process::exit(2)
}
