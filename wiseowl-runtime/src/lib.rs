//! Shared Tokio runtime policy for Wise Owl services.
//!
//! SunlightOS keeps I/O on the qualified owner-task current-thread runtime.
//! Linux uses Tokio's native multi-thread scheduler for service daemons.

use std::io;
use std::time::Duration;

pub use tokio;

pub const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

pub async fn read_frame<S>(stream: &mut S) -> io::Result<Option<Vec<u8>>>
where
    S: tokio::io::AsyncRead + Unpin,
{
    use tokio::io::AsyncReadExt;
    let mut len_buf = [0u8; 4];
    match stream.read_exact(&mut len_buf).await {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let len = u32::from_le_bytes(len_buf) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).await?;
    Ok(Some(body))
}

pub async fn write_frame<S>(stream: &mut S, body: &[u8]) -> io::Result<()>
where
    S: tokio::io::AsyncWrite + Unpin,
{
    use tokio::io::AsyncWriteExt;
    if body.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "frame too large",
        ));
    }
    stream.write_all(&(body.len() as u32).to_le_bytes()).await?;
    stream.write_all(body).await?;
    stream.flush().await
}

pub const TOKIO_VERSION: &str = "1.55.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeKind {
    CurrentThreadIo,
    MultiThreadIo,
}

pub fn kind() -> RuntimeKind {
    #[cfg(target_os = "sunlightos")]
    {
        RuntimeKind::CurrentThreadIo
    }
    #[cfg(not(target_os = "sunlightos"))]
    {
        RuntimeKind::MultiThreadIo
    }
}

pub fn worker_threads() -> Option<usize> {
    match kind() {
        RuntimeKind::CurrentThreadIo => None,
        RuntimeKind::MultiThreadIo => std::env::var("WISEOWL_TOKIO_WORKERS")
            .ok()
            .and_then(|value| value.parse().ok())
            .filter(|value: &usize| *value > 0)
            .or_else(|| std::thread::available_parallelism().ok().map(usize::from)),
    }
}

pub fn build() -> io::Result<tokio::runtime::Runtime> {
    let mut builder = match kind() {
        RuntimeKind::CurrentThreadIo => tokio::runtime::Builder::new_current_thread(),
        RuntimeKind::MultiThreadIo => {
            let mut builder = tokio::runtime::Builder::new_multi_thread();
            if let Some(workers) = worker_threads() {
                builder.worker_threads(workers);
            }
            return builder.enable_all().build();
        }
    };
    builder.enable_all().build()
}

pub fn block_on<F>(future: F) -> F::Output
where
    F: std::future::Future,
{
    let runtime = build().expect("build Wise Owl Tokio runtime");
    let local = tokio::task::LocalSet::new();
    let output = local.block_on(&runtime, future);
    runtime.shutdown_timeout(Duration::from_secs(1));
    output
}

#[cfg(target_os = "sunlightos")]
mod target_cfg {
    // Keep the custom target value declared for rustc check-cfg consumers.
}

#[cfg(target_os = "sunlightos")]
pub const SUNLIGHTOS_RUNTIME: bool = true;

#[cfg(not(target_os = "sunlightos"))]
pub const SUNLIGHTOS_RUNTIME: bool = false;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_policy_is_explicit() {
        assert_eq!(TOKIO_VERSION, "1.55.0");
        assert!(matches!(
            kind(),
            RuntimeKind::CurrentThreadIo | RuntimeKind::MultiThreadIo
        ));
    }

    #[test]
    fn timers_and_tasks_run() {
        let value = block_on(async {
            let task = tokio::spawn(async {
                tokio::time::sleep(Duration::from_millis(1)).await;
                42u32
            });
            task.await.expect("task joins")
        });
        assert_eq!(value, 42);
    }
}
