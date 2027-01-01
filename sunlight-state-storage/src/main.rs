#![cfg_attr(all(feature = "sunlightos", not(feature = "host")), no_std)]
#![cfg_attr(all(feature = "sunlightos", not(feature = "host")), no_main)]

#[cfg(all(feature = "sunlightos", not(feature = "host")))]
extern crate alloc;

#[cfg(feature = "host")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::Read;
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;
    use sunlight_state_storage::host::{
        decode_request, response_for_error, service_from_peer, HostConfig, StateStore,
    };
    use sunlight_state_storage::protocol::Response;

    env_logger::init();
    let root = std::env::var_os("SUNLIGHT_STATE_ROOT")
        .map(PathBuf::from)
        .ok_or("SUNLIGHT_STATE_ROOT is required; refusing implicit /state")?;
    let socket = std::env::var_os("SUNLIGHT_STATE_SOCKET")
        .map(PathBuf::from)
        .ok_or("SUNLIGHT_STATE_SOCKET is required")?;
    let allowed_uid = std::env::var("SUNLIGHT_STATE_ALLOWED_UID")
        .ok()
        .and_then(|value| value.parse::<u32>().ok());
    let service = std::env::var("SUNLIGHT_STATE_SERVICE")
        .unwrap_or_else(|_| sunlight_state_storage::ALLOWED_SERVICE.to_owned());
    let store = StateStore::open(HostConfig::for_service(root, &service))?;
    if let Some(parent) = socket.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let _ = std::fs::remove_file(&socket);
    let listener = UnixListener::bind(socket)?;
    for stream in listener.incoming() {
        let mut stream = stream?;
        let caller = service_from_peer(&stream, allowed_uid, &service);
        loop {
            let mut len = [0u8; 4];
            if stream.read_exact(&mut len).is_err() {
                break;
            }
            let size = u32::from_le_bytes(len) as usize;
            let mut payload = vec![0; size.min(sunlight_state_storage::MAX_REQUEST_BYTES + 1)];
            if size > sunlight_state_storage::MAX_REQUEST_BYTES
                || stream.read_exact(&mut payload).is_err()
            {
                send(
                    &mut stream,
                    &Response::Error {
                        code: sunlight_state_storage::protocol::ErrorCode::LimitExceeded,
                        message: "request too large".into(),
                    },
                )?;
                break;
            }
            let response = match decode_request(&payload) {
                Ok(frame) => match store.request(&caller, frame.request) {
                    Ok(response) => response,
                    Err(error) => response_for_error(error),
                },
                Err(error) => response_for_error(error),
            };
            send(&mut stream, &response)?;
        }
    }
    Ok(())
}

#[cfg(all(feature = "sunlightos", not(feature = "host")))]
#[no_mangle]
pub extern "C" fn _start(_argc: u64, _argv: *const *const u8, _envp: *const *const u8) -> ! {
    sunlight_ipc::debug_log("[SUNLIGHT-STATE] native access disabled: authenticated service identity adapter is not available\n");
    sunlight_libc::exit(1)
}

#[cfg(all(feature = "sunlightos", not(feature = "host")))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

#[cfg(feature = "host")]
fn send(
    stream: &mut std::os::unix::net::UnixStream,
    response: &sunlight_state_storage::protocol::Response,
) -> std::io::Result<()> {
    use std::io::Write;
    let bytes = bincode::serialize(response)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    stream.write_all(&(bytes.len() as u32).to_le_bytes())?;
    stream.write_all(&bytes)
}

#[cfg(all(not(feature = "host"), not(feature = "sunlightos")))]
fn main() {}
