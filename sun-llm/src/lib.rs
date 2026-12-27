use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::time::Duration;

const MAX_BODY: usize = 1_048_576;
const MAX_RESPONSE: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Config {
    pub bind: String,
    pub backend_url: String,
    pub model: String,
    pub ollama_bin: String,
    pub autostart: bool,
    pub max_output_tokens: u32,
    pub context_tokens: u32,
    pub timeout: Duration,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            bind: env_or("SUNLLM_BIND", "127.0.0.1:8080"),
            backend_url: env_or("SUNLLM_BACKEND_URL", "http://127.0.0.1:11434"),
            model: env_or("SUNLLM_MODEL", "qwen3-4b-q4km-local"),
            ollama_bin: env_or("SUNLLM_OLLAMA_BIN", "ollama"),
            autostart: env_bool("SUNLLM_AUTOSTART_OLLAMA", true),
            max_output_tokens: env_u32("SUNLLM_MAX_OUTPUT_TOKENS", 512).clamp(1, 8192),
            context_tokens: env_u32("SUNLLM_CONTEXT_TOKENS", 4096).clamp(256, 32768),
            timeout: Duration::from_millis(
                env_u64("SUNLLM_TIMEOUT_MS", 120_000).clamp(250, 600_000),
            ),
        }
    }
}

pub struct Service {
    config: Config,
    backend: BackendClient,
    child: Mutex<Option<Child>>,
    active: AtomicUsize,
    ready: AtomicBool,
}

struct BackendClient {
    base: String,
    timeout: Duration,
}

impl BackendClient {
    fn new(base: String, timeout: Duration) -> Self {
        Self {
            base: base.trim_end_matches('/').to_string(),
            timeout,
        }
    }

    fn request(&self, method: &str, path: &str, payload: Option<&Value>) -> Result<Value, String> {
        let (host, port, base_path) = parse_http_url(&self.base)?;
        let address = format!("{host}:{port}");
        let socket = address
            .parse::<std::net::SocketAddr>()
            .map_err(|e| e.to_string())?;
        let mut stream =
            TcpStream::connect_timeout(&socket, self.timeout).map_err(|e| e.to_string())?;
        stream
            .set_read_timeout(Some(self.timeout))
            .map_err(|e| e.to_string())?;
        stream
            .set_write_timeout(Some(self.timeout))
            .map_err(|e| e.to_string())?;
        let body = payload
            .map(serde_json::to_vec)
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        let request_path = format!("{}{}", base_path.trim_end_matches('/'), path);
        let mut request =
            format!("{method} {request_path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
        if payload.is_some() {
            request.push_str(&format!(
                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                body.len()
            ));
        }
        request.push_str("\r\n");
        stream
            .write_all(request.as_bytes())
            .and_then(|_| stream.write_all(&body))
            .map_err(|e| e.to_string())?;
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).map_err(|e| e.to_string())?;
        if raw.len() > MAX_RESPONSE {
            return Err("backend response exceeds 4 MiB".into());
        }
        let text =
            String::from_utf8(raw).map_err(|_| "backend response is not UTF-8".to_string())?;
        let (head, body) = text
            .split_once("\r\n\r\n")
            .ok_or("backend response has no body")?;
        let status = head
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|n| n.parse::<u16>().ok())
            .ok_or("backend response has no status")?;
        let value: Value = if body.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(body).map_err(|e| e.to_string())?
        };
        if !(200..300).contains(&status) {
            return Err(value
                .pointer("/error")
                .and_then(Value::as_str)
                .unwrap_or("backend request failed")
                .to_string());
        }
        Ok(value)
    }
}

impl Service {
    pub fn new(config: Config) -> Arc<Self> {
        Arc::new(Self {
            backend: BackendClient::new(config.backend_url.clone(), config.timeout),
            config,
            child: Mutex::new(None),
            active: AtomicUsize::new(0),
            ready: AtomicBool::new(false),
        })
    }

    pub fn run(self: Arc<Self>) -> Result<(), String> {
        if self.config.autostart {
            self.start_backend()?;
        }
        let listener = TcpListener::bind(&self.config.bind)
            .map_err(|e| format!("bind {}: {e}", self.config.bind))?;
        eprintln!(
            "sun-llmd listening on http://{} model={} backend={}",
            self.config.bind, self.config.model, self.config.backend_url
        );
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let service = Arc::clone(&self);
                    std::thread::spawn(move || {
                        let _ = service.handle(stream);
                    });
                }
                Err(e) => eprintln!("sun-llmd accept error: {e}"),
            }
        }
        Ok(())
    }

    fn start_backend(&self) -> Result<(), String> {
        if self.backend.request("GET", "/api/tags", None).is_ok() {
            self.ready.store(true, Ordering::Release);
            return Ok(());
        }
        let mut guard = self.child.lock().map_err(|_| "backend lock poisoned")?;
        if guard.is_none() {
            let child = Command::new(&self.config.ollama_bin)
                .arg("serve")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::inherit())
                .spawn()
                .map_err(|e| format!("start {}: {e}", self.config.ollama_bin))?;
            *guard = Some(child);
        }
        for _ in 0..50 {
            if self.backend.request("GET", "/api/tags", None).is_ok() {
                self.ready.store(true, Ordering::Release);
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err("backend did not become ready".into())
    }

    fn handle(&self, mut stream: TcpStream) -> Result<(), String> {
        let request = read_request(&mut stream)?;
        let (method, path, body) = request;
        let (status, value) = match (method.as_str(), path.as_str()) {
            ("GET", "/healthz") => (
                200,
                json!({"status":"ok","service":"sun-llm","backend":"ollama"}),
            ),
            ("GET", "/readyz") => {
                let ready = self.backend.request("GET", "/api/tags", None).is_ok();
                self.ready.store(ready, Ordering::Release);
                (
                    if ready { 200 } else { 503 },
                    json!({"ready":ready,"model":self.config.model,"active_requests":self.active.load(Ordering::Acquire)}),
                )
            }
            ("GET", "/v1/models") => self.models(),
            ("POST", "/v1/chat/completions") => self.chat(&body),
            ("POST", "/admin/load") => {
                let result = self.start_backend().and_then(|_| self.backend.request("POST", "/api/generate", Some(&json!({"model":self.config.model,"prompt":"","stream":false,"keep_alive":"5m","options":{"num_ctx":self.config.context_tokens,"num_predict":1}}))).map(|_| ())).map(|_| (200, json!({"loaded":true,"model":self.config.model})));
                result.unwrap_or_else(|e| (503, json!({"error":{"message":e}})))
            }
            ("POST", "/admin/unload") => match self.backend.request(
                "POST",
                "/api/generate",
                Some(&json!({"model":self.config.model,"prompt":"","stream":false,"keep_alive":0})),
            ) {
                Ok(_) => (200, json!({"unloaded":true,"model":self.config.model})),
                Err(e) => (502, json!({"error":{"message":e}})),
            },
            _ => (404, json!({"error":{"message":"unknown endpoint"}})),
        };
        write_json(&mut stream, status, &value)
    }

    fn models(&self) -> (u16, Value) {
        match self.backend.request("GET", "/api/tags", None) {
            Ok(tags) => {
                let models = tags.get("models").cloned().unwrap_or_else(|| json!([]));
                (
                    200,
                    json!({"object":"list","data":models.as_array().unwrap_or(&Vec::new()).iter().map(|m| json!({"id":m.get("name").and_then(Value::as_str).unwrap_or(&self.config.model),"object":"model","owned_by":"sun-llm"})).collect::<Vec<_>>() }),
                )
            }
            Err(e) => (503, json!({"error":{"message":e}})),
        }
    }

    fn chat(&self, body: &[u8]) -> (u16, Value) {
        if self.active.fetch_add(1, Ordering::AcqRel) != 0 {
            self.active.fetch_sub(1, Ordering::AcqRel);
            return (
                429,
                json!({"error":{"message":"one inference slot is available"}}),
            );
        }
        let result = (|| {
            let input: Value = serde_json::from_slice(body).map_err(|e| e.to_string())?;
            let requested = input
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&self.config.model);
            if requested != self.config.model {
                return Err(format!("unknown model: {requested}"));
            }
            let messages = input
                .get("messages")
                .and_then(Value::as_array)
                .ok_or("messages must be an array")?;
            if messages.is_empty() {
                return Err("messages must not be empty".into());
            }
            let mut messages = messages.clone();
            if let Some(last_user) = messages
                .iter_mut()
                .rev()
                .find(|message| message.get("role").and_then(Value::as_str) == Some("user"))
            {
                if let Some(content) = last_user
                    .get("content")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                {
                    if !content.contains("/no_think") {
                        last_user["content"] = Value::String(format!("{content}\n/no_think"));
                    }
                }
            }
            let max_tokens = input
                .get("max_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(self.config.max_output_tokens as u64)
                .min(self.config.max_output_tokens as u64);
            let payload = json!({"model":self.config.model,"messages":messages,"stream":false,"keep_alive":"5m","options":{"num_ctx":self.config.context_tokens,"num_predict":max_tokens,"temperature":input.get("temperature").and_then(Value::as_f64).unwrap_or(0.2)}});
            let response = self.backend.request("POST", "/api/chat", Some(&payload))?;
            let text = response
                .pointer("/message/content")
                .and_then(Value::as_str)
                .ok_or("backend returned no message content")?;
            Ok(
                json!({"id":format!("sunllm-{}", now_ms()),"object":"chat.completion","created":now_ms()/1000,"model":self.config.model,"choices":[{"index":0,"message":{"role":"assistant","content":text},"finish_reason":"stop"}],"usage":{"prompt_tokens":response.get("prompt_eval_count").and_then(Value::as_u64),"completion_tokens":response.get("eval_count").and_then(Value::as_u64),"total_tokens":response.get("eval_count").and_then(Value::as_u64)}}),
            )
        })();
        self.active.fetch_sub(1, Ordering::AcqRel);
        result.map(|v| (200, v)).unwrap_or_else(|e| {
            let client_error = e.starts_with("unknown model")
                || e.starts_with("messages")
                || e.starts_with("key must")
                || e.starts_with("request");
            (
                if client_error { 400 } else { 502 },
                json!({"error":{"message":e}}),
            )
        })
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        if let Ok(mut child) = self.child.lock() {
            if let Some(mut child) = child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

fn read_request(stream: &mut TcpStream) -> Result<(String, String, Vec<u8>), String> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&buf[..n]);
        if raw.len() > MAX_BODY + 16_384 {
            return Err("request too large".into());
        }
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&raw[..pos]);
            let content_length = head
                .lines()
                .find_map(|line| {
                    line.strip_prefix("Content-Length:")
                        .and_then(|v| v.trim().parse().ok())
                })
                .unwrap_or(0);
            let total = pos + 4 + content_length;
            if content_length > MAX_BODY {
                return Err("request body too large".into());
            }
            if raw.len() >= total {
                let mut parts = head.lines().next().unwrap_or("").split_whitespace();
                return Ok((
                    parts.next().unwrap_or("").to_string(),
                    parts.next().unwrap_or("").to_string(),
                    raw[pos + 4..total].to_vec(),
                ));
            }
        }
    }
    Err("incomplete HTTP request".into())
}

fn write_json(stream: &mut TcpStream, status: u16, value: &Value) -> Result<(), String> {
    let body = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    let reason = if status == 200 {
        "OK"
    } else if status == 404 {
        "Not Found"
    } else if status == 429 {
        "Too Many Requests"
    } else {
        "Error"
    };
    write!(stream, "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).and_then(|_| stream.write_all(&body)).map_err(|e| e.to_string())
}
fn parse_http_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or("only http:// backends are supported")?;
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = authority
        .rsplit_once(':')
        .and_then(|(h, p)| p.parse().ok().map(|p| (h, p)))
        .unwrap_or((authority, 11434));
    if host.is_empty() {
        return Err("backend host is empty".into());
    };
    Ok((
        host.into(),
        port,
        if path.is_empty() {
            "/".into()
        } else {
            format!("/{path}")
        },
    ))
}
fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| default.into())
}
fn env_bool(key: &str, default: bool) -> bool {
    std::env::var(key)
        .ok()
        .map(|v| matches!(v.as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(default)
}
fn env_u32(key: &str, default: u32) -> u32 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}
fn env_u64(key: &str, default: u64) -> u64 {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}
fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
