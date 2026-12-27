use std::io;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use wiseowl_runtime::tokio;
use tokio::net::{UnixListener, UnixStream};

use wiseowl_memory::protocol::ProtocolRequest;
use wiseowl_memory::{CallerIdentity, CapabilitySet, MemoryService, ServiceConfig};
use wiseowl_platform::{admin_uid, monotonic_ms, peer_credentials_fd, prepare_socket, WiseOwlPaths};

fn main() {
    wiseowl_runtime::block_on(async_main()).expect("wiseowl-memoryd runtime");
}

async fn async_main() -> io::Result<()> {
    let paths = WiseOwlPaths::from_env();
    paths.ensure_private().expect("create Wise Owl XDG paths");
    let socket = std::env::var("WISEOWL_MEMORY_SOCKET")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| paths.socket("memory"));
    let spill = std::env::var("WISEOWL_MEMORY_SPILL")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| paths.service_state("memory"));

    if let Some(parent) = PathBuf::from(&socket).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::create_dir_all(&spill);
    prepare_socket(&socket).expect("prepare socket");

    let mut cfg = ServiceConfig::default();
    cfg.spill_dir = Some(PathBuf::from(spill));

    let service = MemoryService::new(cfg).expect("init wiseowl-memoryd");
    let service = Arc::new(Mutex::new(service));

    let listener = UnixListener::bind(&socket)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
        .expect("socket permissions");
    eprintln!("wiseowl-memoryd listening on {}", socket.display());

    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut tasks = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            _ = tasks.join_next(), if !tasks.is_empty() => {}
            result = listener.accept(), if tasks.len() < 32 => {
                let (stream, _) = result?;
                let svc = Arc::clone(&service);
                tasks.spawn_local(async move {
                    if let Err(error) = handle_client(stream, svc).await {
                        eprintln!("client error: {error}");
                    }
                });
            }
            _ = tokio::signal::ctrl_c() => {
                eprintln!("wiseowl-memoryd shutting down");
                break;
            }
            _ = terminate.recv() => {
                eprintln!("wiseowl-memoryd shutting down");
                break;
            }
        }
    }
    tasks.shutdown().await;
    drop(listener);
    std::fs::remove_file(&socket)?;
    Ok(())
}

async fn handle_client(mut stream: UnixStream, service: Arc<Mutex<MemoryService>>) -> io::Result<()> {
    let peer = peer_credentials_fd(stream.as_raw_fd())?;
    if peer.uid != unsafe { libc::geteuid() } {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "unauthorized peer"));
    }
    let elevated = admin_uid() == Some(peer.uid);
    let client_id = wiseowl_memory::ClientId::from_raw_unchecked(peer.uid.max(1) as u64);
    let caller = CallerIdentity::client(
        client_id,
        if elevated {
            CapabilitySet::admin()
        } else {
            CapabilitySet::default_client()
        },
    );

    loop {
        let frame = match wiseowl_runtime::read_frame(&mut stream).await? {
            Some(r) => r,
            None => return Ok(()),
        };
        let req: ProtocolRequest = bincode::deserialize(&frame)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let svc = Arc::clone(&service);
        let caller = caller.clone();
        let response = tokio::task::spawn_blocking(move || {
            let mut guard = svc.lock().expect("service mutex");
            guard.set_now_ns(monotonic_ms().saturating_mul(1_000_000).max(1));
            guard.handle(&caller, req)
        }).await.map_err(|e| io::Error::new(io::ErrorKind::Interrupted, e))?;
        let bytes = bincode::serialize(&response)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        wiseowl_runtime::write_frame(&mut stream, &bytes).await?;
    }
}
