use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, Command};
use std::thread;
use std::time::Duration;

use sunlight_state_storage::protocol::{ErrorCode, FileValue, Frame, Request, Response};

fn send(stream: &mut UnixStream, request: Request) -> Response {
    let bytes = bincode::serialize(&Frame::new(request)).unwrap();
    stream
        .write_all(&(bytes.len() as u32).to_le_bytes())
        .unwrap();
    stream.write_all(&bytes).unwrap();
    let mut len = [0u8; 4];
    stream.read_exact(&mut len).unwrap();
    let mut response = vec![0; u32::from_le_bytes(len) as usize];
    stream.read_exact(&mut response).unwrap();
    bincode::deserialize(&response).unwrap()
}

fn start_daemon(root: &std::path::Path, socket: &std::path::Path) -> Child {
    let uid = unsafe { libc::geteuid() }.to_string();
    let child = Command::new(env!("CARGO_BIN_EXE_sunlight-state-storage"))
        .env("SUNLIGHT_STATE_ROOT", root)
        .env("SUNLIGHT_STATE_SOCKET", socket)
        .env("SUNLIGHT_STATE_ALLOWED_UID", uid)
        .spawn()
        .unwrap();
    for _ in 0..50 {
        if let Ok(stream) = UnixStream::connect(socket) {
            drop(stream);
            return child;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("state service did not create its socket")
}

#[test]
fn unix_transport_authenticates_and_survives_restart() {
    let root = tempfile::tempdir().unwrap().keep();
    let socket = root.join("state.sock");
    let mut child = start_daemon(&root, &socket);
    let mut stream = UnixStream::connect(&socket).unwrap();
    assert_eq!(
        send(
            &mut stream,
            Request::Create {
                name: "transport.bin".into(),
                bytes: b"ok".to_vec()
            }
        ),
        Response::Ok { revision: 1 }
    );
    assert_eq!(
        send(
            &mut stream,
            Request::Read {
                name: "transport.bin".into()
            }
        ),
        Response::Value(FileValue {
            bytes: b"ok".to_vec(),
            revision: 1
        })
    );
    child.kill().unwrap();
    child.wait().unwrap();
    let mut child = start_daemon(&root, &socket);
    let mut stream = UnixStream::connect(&socket).unwrap();
    assert_eq!(
        send(
            &mut stream,
            Request::Read {
                name: "transport.bin".into()
            }
        ),
        Response::Value(FileValue {
            bytes: b"ok".to_vec(),
            revision: 1
        })
    );
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn unix_transport_defaults_to_denial_without_uid_mapping() {
    let root = tempfile::tempdir().unwrap().keep();
    let socket = root.join("state.sock");
    let mut child = Command::new(env!("CARGO_BIN_EXE_sunlight-state-storage"))
        .env("SUNLIGHT_STATE_ROOT", &root)
        .env("SUNLIGHT_STATE_SOCKET", &socket)
        .spawn()
        .unwrap();
    for _ in 0..50 {
        if UnixStream::connect(&socket).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let mut stream = UnixStream::connect(&socket).unwrap();
    assert!(matches!(
        send(&mut stream, Request::Read { name: "x".into() }),
        Response::Error {
            code: ErrorCode::PermissionDenied,
            ..
        }
    ));
    child.kill().unwrap();
    child.wait().unwrap();
}
