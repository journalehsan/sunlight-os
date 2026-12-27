#![cfg(feature = "host")]

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Child, Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use sunlight_sm::host::{Client, ErrorCode, Request, Response, WalletState};
use sunlight_state_storage::host::{
    decode_request, response_for_error, service_from_peer, HostConfig, StateStore,
};

struct StorageServer {
    stop: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl StorageServer {
    fn start(root: &std::path::Path, socket: &std::path::Path, uid: u32) -> Self {
        let listener = UnixListener::bind(socket).unwrap();
        listener.set_nonblocking(true).unwrap();
        let store = StateStore::open(HostConfig::for_service(root, "sunlight-sm")).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let socket_path = socket.to_owned();
        let join = thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        stream
                            .set_read_timeout(Some(Duration::from_millis(100)))
                            .unwrap();
                        let caller = service_from_peer(&stream, Some(uid), "sunlight-sm");
                        loop {
                            let mut len = [0u8; 4];
                            match stream.read_exact(&mut len) {
                                Ok(()) => {}
                                Err(error)
                                    if error.kind() == std::io::ErrorKind::WouldBlock
                                        || error.kind() == std::io::ErrorKind::TimedOut =>
                                {
                                    break
                                }
                                Err(_) => break,
                            }
                            let size = u32::from_le_bytes(len) as usize;
                            let mut payload = vec![0u8; size];
                            if size > sunlight_state_storage::MAX_REQUEST_BYTES
                                || stream.read_exact(&mut payload).is_err()
                            {
                                break;
                            }
                            let response = match decode_request(&payload) {
                                Ok(frame) => match store.request(&caller, frame.request) {
                                    Ok(response) => response,
                                    Err(error) => response_for_error(error),
                                },
                                Err(error) => response_for_error(error),
                            };
                            let bytes = bincode::serialize(&response).unwrap();
                            if stream
                                .write_all(&(bytes.len() as u32).to_le_bytes())
                                .is_err()
                                || stream.write_all(&bytes).is_err()
                            {
                                break;
                            }
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10))
                    }
                    Err(_) => break,
                }
            }
            let _ = fs::remove_file(socket_path);
        });
        Self {
            stop,
            join: Some(join),
        }
    }

    fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(join) = self.join.take() {
            join.join().unwrap();
        }
    }
}

fn wait_for_socket(path: &std::path::Path) {
    for _ in 0..100 {
        if UnixStream::connect(path).is_ok() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("socket did not become ready: {}", path.display());
}

fn start_sm(socket: &std::path::Path, storage: &std::path::Path, uid: u32) -> Child {
    let child = Command::new(env!("CARGO_BIN_EXE_sunlight-sm-host"))
        .env("SUNLIGHT_SM_SOCKET", socket)
        .env("SUNLIGHT_SM_STORAGE_SOCKET", storage)
        .env("SUNLIGHT_SM_ALLOWED_UID", uid.to_string())
        .env("SUNLIGHT_SM_IDLE_SECONDS", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for_socket(socket);
    child
}

fn corrupt_record(root: &std::path::Path) {
    let namespace = root.join(".objects");
    let service_dir = fs::read_dir(namespace)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let object = fs::read_dir(service_dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut bytes = fs::read(&object).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 0x5a;
    OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&object)
        .unwrap()
        .write_all(&bytes)
        .unwrap();
}

#[test]
fn host_service_exercises_real_unix_ipc_and_storage() {
    let root = tempfile::tempdir().unwrap().keep();
    let state_socket = root.join("state.sock");
    let sm_socket = root.join("sm.sock");
    let uid = unsafe { libc::geteuid() } as u32;
    let storage = StorageServer::start(&root, &state_socket, uid);
    let mut sm = start_sm(&sm_socket, &state_socket, uid);
    let mut client = Client::connect(&sm_socket).unwrap();

    assert_eq!(
        client
            .request(Request::Initialize {
                wallet: "primary".into(),
                passphrase: b"correct horse battery staple".to_vec()
            })
            .unwrap(),
        Response::Initialized { revision: 1 }
    );
    assert_eq!(
        client
            .request(Request::Status {
                wallet: "primary".into()
            })
            .unwrap(),
        Response::Status {
            state: WalletState::Locked,
            revision: 1
        }
    );
    for _ in 0..3 {
        assert_eq!(
            client
                .request(Request::Unlock {
                    wallet: "primary".into(),
                    passphrase: b"wrong".to_vec()
                })
                .unwrap(),
            Response::Error {
                code: ErrorCode::AuthenticationFailed
            }
        );
    }
    assert_eq!(
        client
            .request(Request::Unlock {
                wallet: "primary".into(),
                passphrase: b"wrong".to_vec()
            })
            .unwrap(),
        Response::Error {
            code: ErrorCode::RateLimited
        }
    );
    thread::sleep(Duration::from_millis(600));
    assert_eq!(
        client
            .request(Request::Unlock {
                wallet: "primary".into(),
                passphrase: b"correct horse battery staple".to_vec()
            })
            .unwrap(),
        Response::Unlocked { revision: 1 }
    );
    assert_eq!(
        client
            .request(Request::Put {
                wallet: "primary".into(),
                entry: "mail".into(),
                username: b"alice".to_vec(),
                secret: b"synthetic-sentinel-secret".to_vec(),
                expected_revision: 1
            })
            .unwrap(),
        Response::EntryWritten { revision: 2 }
    );
    assert!(matches!(
        client
            .request(Request::Get {
                wallet: "primary".into(),
                entry: "mail".into()
            })
            .unwrap(),
        Response::Entry { revision: 2, .. }
    ));
    assert_eq!(
        client
            .request(Request::Put {
                wallet: "primary".into(),
                entry: "mail".into(),
                username: b"alice".to_vec(),
                secret: b"new".to_vec(),
                expected_revision: 1
            })
            .unwrap(),
        Response::Error {
            code: ErrorCode::RevisionConflict
        }
    );
    assert_eq!(
        client
            .request(Request::Put {
                wallet: "primary".into(),
                entry: "mail".into(),
                username: b"alice".to_vec(),
                secret: b"new".to_vec(),
                expected_revision: 2
            })
            .unwrap(),
        Response::EntryWritten { revision: 3 }
    );
    assert_eq!(
        client
            .request(Request::Lock {
                wallet: "primary".into()
            })
            .unwrap(),
        Response::Locked
    );
    assert_eq!(
        client
            .request(Request::Get {
                wallet: "primary".into(),
                entry: "mail".into()
            })
            .unwrap(),
        Response::Error {
            code: ErrorCode::Locked
        }
    );
    assert_eq!(
        client
            .request(Request::Unlock {
                wallet: "primary".into(),
                passphrase: b"correct horse battery staple".to_vec()
            })
            .unwrap(),
        Response::Unlocked { revision: 3 }
    );
    thread::sleep(Duration::from_millis(1_100));
    assert_eq!(
        client
            .request(Request::Get {
                wallet: "primary".into(),
                entry: "mail".into()
            })
            .unwrap(),
        Response::Error {
            code: ErrorCode::Locked
        }
    );
    assert_eq!(
        client
            .request(Request::Unlock {
                wallet: "primary".into(),
                passphrase: b"correct horse battery staple".to_vec()
            })
            .unwrap(),
        Response::Unlocked { revision: 3 }
    );

    drop(client);
    let output = sm.kill().and_then(|_| sm.wait_with_output()).unwrap();
    assert!(!String::from_utf8_lossy(&output.stdout).contains("synthetic-sentinel-secret"));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("synthetic-sentinel-secret"));
    let mut sm = start_sm(&sm_socket, &state_socket, uid);
    let mut client = Client::connect(&sm_socket).unwrap();
    assert_eq!(
        client
            .request(Request::Status {
                wallet: "primary".into()
            })
            .unwrap(),
        Response::Status {
            state: WalletState::Locked,
            revision: 3
        }
    );
    assert_eq!(
        client
            .request(Request::Unlock {
                wallet: "primary".into(),
                passphrase: b"correct horse battery staple".to_vec()
            })
            .unwrap(),
        Response::Unlocked { revision: 3 }
    );
    assert!(matches!(
        client
            .request(Request::Get {
                wallet: "primary".into(),
                entry: "mail".into()
            })
            .unwrap(),
        Response::Entry { revision: 3, .. }
    ));
    assert_eq!(
        client
            .request(Request::Delete {
                wallet: "primary".into(),
                entry: "mail".into(),
                expected_revision: 3
            })
            .unwrap(),
        Response::EntryDeleted { revision: 4 }
    );

    drop(client);
    sm.kill().unwrap();
    let _ = sm.wait();
    let mut denied_sm = start_sm(&sm_socket, &state_socket, uid.saturating_add(1));
    let mut denied_client = Client::connect(&sm_socket).unwrap();
    assert_eq!(
        denied_client
            .request(Request::Status {
                wallet: "primary".into()
            })
            .unwrap(),
        Response::Error {
            code: ErrorCode::PermissionDenied
        }
    );
    denied_sm.kill().unwrap();
    let _ = denied_sm.wait();

    corrupt_record(&root);
    let mut sm = start_sm(&sm_socket, &state_socket, uid);
    let mut client = Client::connect(&sm_socket).unwrap();
    assert_eq!(
        client
            .request(Request::Unlock {
                wallet: "primary".into(),
                passphrase: b"correct horse battery staple".to_vec()
            })
            .unwrap(),
        Response::Error {
            code: ErrorCode::AuthenticationFailed
        }
    );
    drop(client);
    sm.kill().unwrap();
    let _ = sm.wait();
    storage.stop();

    let mut sm = start_sm(&sm_socket, &state_socket, uid);
    let mut client = Client::connect(&sm_socket).unwrap();
    assert_eq!(
        client
            .request(Request::Status {
                wallet: "primary".into()
            })
            .unwrap(),
        Response::Error {
            code: ErrorCode::StorageUnavailable
        }
    );
    sm.kill().unwrap();
    let _ = sm.wait();
}
