use std::collections::HashMap;
use std::io;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream as StdUnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use wiseowl_brain::chat::{ChatOutcome, ChatRetrievalError, GroundedChat, KnowledgeRetriever};
use wiseowl_brain::kv_client::SqliteMtmStore;
use wiseowl_brain::native_ipc::{
    BrainIpcHeader, BrainOp, BRAIN_IPC_HEADER_LEN, NATIVE_PROTOCOL_VERSION,
};
use wiseowl_brain::pipeline::CognitivePipeline;
use wiseowl_brain::protocol::{
    BrainRequestWire, ConsoleUiCommandWire, ConsoleUiRequestWire, ConsoleUiResponseWire,
};
use wiseowl_index::protocol::{IndexRequest, IndexResponse, SearchHit};
use wiseowl_platform::{peer_credentials_fd, prepare_socket, WiseOwlPaths};
use wiseowl_runtime::tokio;

fn main() {
    wiseowl_runtime::block_on(async_main()).expect("wiseowl-braind runtime");
}

async fn async_main() -> io::Result<()> {
    let paths = WiseOwlPaths::from_env();
    paths.ensure_private().expect("create Wise Owl XDG paths");
    let _mtm = SqliteMtmStore::open(&paths.state.join("wiseowl.sqlite3"))
        .expect("open Brain MTM database");
    let socket = std::env::var("WISEOWL_BRAIN_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|_| paths.socket("brain"));

    if let Some(parent) = PathBuf::from(&socket).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    prepare_socket(&socket).expect("prepare socket");

    let pipeline = Arc::new(Mutex::new(CognitivePipeline::new()));
    let chats = Arc::new(Mutex::new(HashMap::<
        (u64, u64),
        GroundedChat<HostIndexRetriever>,
    >::new()));
    let index_socket = std::env::var("WISEOWL_INDEX_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|_| paths.socket("index"));
    let listener = UnixListener::bind(&socket)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
        .expect("socket permissions");
    eprintln!("wiseowl-braind listening on {}", socket.display());

    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut tasks = Vec::new();
    loop {
        tokio::select! {
            result = listener.accept() => {
                let (stream, _) = result?;
                let pipeline = Arc::clone(&pipeline);
                let chats = Arc::clone(&chats);
                let index_socket = index_socket.clone();
                tasks.push(tokio::task::spawn_local(async move {
                    if let Err(e) = handle_client(stream, &pipeline, &chats, &index_socket).await {
                        eprintln!("client error: {e}");
                    }
                }));
            }
            _ = tokio::signal::ctrl_c() => {
                eprintln!("wiseowl-braind shutting down");
                break;
            }
            _ = terminate.recv() => {
                eprintln!("wiseowl-braind shutting down");
                break;
            }
        }
    }
    for task in tasks {
        task.abort();
    }
    Ok(())
}

async fn handle_client(
    mut stream: UnixStream,
    pipeline: &Mutex<CognitivePipeline>,
    chats: &Mutex<HashMap<(u64, u64), GroundedChat<HostIndexRetriever>>>,
    index_socket: &std::path::Path,
) -> io::Result<()> {
    let peer = peer_credentials_fd(stream.as_raw_fd())?;
    let uid = unsafe { libc::geteuid() };
    if peer.uid != uid {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unauthorized peer",
        ));
    }
    loop {
        let mut header_buf = [0u8; BRAIN_IPC_HEADER_LEN];
        if stream.read_exact(&mut header_buf).await.is_err() {
            return Ok(());
        }

        let header = BrainIpcHeader::decode(&header_buf).map_err(|e| {
            io::Error::new(io::ErrorKind::InvalidData, format!("bad header: {:?}", e))
        })?;

        let mut body = vec![0u8; header.body_len as usize];
        if header.body_len > 0 {
            stream.read_exact(&mut body).await?;
        }

        let op = BrainOp::from_u16(header.operation)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "unknown op"))?;

        let response = match op {
            BrainOp::Greeting => match BrainRequestWire::decode(&body) {
                Ok((req, _)) => {
                    let mut p = pipeline.lock().unwrap();
                    p.handle_request(&req)
                }
                Err(_) => wiseowl_brain::protocol::BrainResponseWire::error(100, header.request_id),
            },
            BrainOp::Health => {
                let pipeline = pipeline.lock().unwrap();
                let snap = pipeline.diagnostics.snapshot();
                let mut body_str = format!(
                    "ready=1\nrequests_total={}\nrequests_active={}\nrequests_failed={}\nlocal_provider={}\nfuture_provider={}\n",
                    snap.requests_total,
                    snap.requests_active,
                    snap.requests_failed,
                    snap.provider_local_available as u8,
                    snap.provider_future_available as u8,
                );
                if let Some(code) = snap.last_error_code {
                    body_str.push_str(&format!("last_error={}\n", code));
                }
                wiseowl_brain::protocol::BrainResponseWire::greeting(
                    wiseowl_brain::protocol::GreetingResponseWire::simple("Health", &body_str),
                    header.request_id,
                )
            }
            BrainOp::Stats => {
                let pipeline = pipeline.lock().unwrap();
                let snap = pipeline.diagnostics.snapshot();
                let body_str = format!(
                    "requests_total={}\nrequests_failed={}\nlocal_provider={}\n",
                    snap.requests_total, snap.requests_failed, snap.provider_local_available as u8,
                );
                let greeting =
                    wiseowl_brain::protocol::GreetingResponseWire::simple("Stats", &body_str);
                wiseowl_brain::protocol::BrainResponseWire::greeting(greeting, header.request_id)
            }
            BrainOp::ConsoleUi => {
                let (request, _) = ConsoleUiRequestWire::decode(&body).map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidData, "bad console request")
                })?;
                let response = match request.command {
                    ConsoleUiCommandWire::SubmitTurn { text, .. } => {
                        if text.trim().is_empty() {
                            ConsoleUiResponseWire::rejected(
                                request.request_id,
                                400,
                                "Conversation text must not be empty.",
                            )
                        } else {
                            let mut chats = chats.lock().unwrap();
                            let chat = chats
                                .entry((request.conversation_id, request.session_id))
                                .or_insert_with(|| {
                                    GroundedChat::new(HostIndexRetriever::new(index_socket))
                                });
                            let reply = chat.respond(text.as_str());
                            if reply.outcome == ChatOutcome::NoResult {
                                ConsoleUiResponseWire::no_relevant_source(
                                    request.request_id,
                                    &reply.text,
                                )
                            } else if let Some(reference) = reply.reference.as_ref() {
                                ConsoleUiResponseWire::assistant_grounded(
                                    request.request_id,
                                    &reply.text,
                                    &reference.document_id,
                                    &reference.section,
                                )
                            } else {
                                ConsoleUiResponseWire::assistant_text(
                                    request.request_id,
                                    &reply.text,
                                )
                            }
                        }
                    }
                    ConsoleUiCommandWire::QueryConversationState => {
                        ConsoleUiResponseWire::assistant_text(
                            request.request_id,
                            "Wise Owl local conversation is online.",
                        )
                    }
                    _ => ConsoleUiResponseWire::rejected(
                        request.request_id,
                        501,
                        "Conversational actions are not available yet.",
                    ),
                };
                let bytes = response.encode();
                let resp_header = BrainIpcHeader {
                    protocol_version: NATIVE_PROTOCOL_VERSION,
                    operation: BrainOp::Reply.as_u16(),
                    flags: 0,
                    request_id: header.request_id,
                    body_len: bytes.len() as u32,
                    reserved: 0,
                };
                stream.write_all(&resp_header.encode()).await?;
                stream.write_all(&bytes).await?;
                stream.flush().await?;
                continue;
            }
            _ => wiseowl_brain::protocol::BrainResponseWire::error(3, header.request_id),
        };

        let resp_bytes = response.encode();
        let resp_header = BrainIpcHeader {
            protocol_version: NATIVE_PROTOCOL_VERSION,
            operation: BrainOp::Reply.as_u16(),
            flags: 0,
            request_id: header.request_id,
            body_len: resp_bytes.len() as u32,
            reserved: 0,
        };

        stream.write_all(&resp_header.encode()).await?;
        stream.write_all(&resp_bytes).await?;
        stream.flush().await?;
    }
}

struct HostIndexRetriever {
    socket: PathBuf,
}

impl HostIndexRetriever {
    fn new(socket: &std::path::Path) -> Self {
        Self {
            socket: socket.to_path_buf(),
        }
    }
}

impl KnowledgeRetriever for HostIndexRetriever {
    fn retrieve(&mut self, query: &str, limit: u32) -> Result<Vec<SearchHit>, ChatRetrievalError> {
        let mut stream =
            StdUnixStream::connect(&self.socket).map_err(|_| ChatRetrievalError::Failed)?;
        let request = bincode::serialize(&IndexRequest::SearchText {
            text: query.to_owned(),
            limit: limit.min(8),
        })
        .map_err(|_| ChatRetrievalError::Failed)?;
        stream
            .write_all(&(request.len() as u32).to_le_bytes())
            .map_err(|_| ChatRetrievalError::Failed)?;
        stream
            .write_all(&request)
            .map_err(|_| ChatRetrievalError::Failed)?;
        let mut len = [0u8; 4];
        stream
            .read_exact(&mut len)
            .map_err(|_| ChatRetrievalError::Failed)?;
        let mut body = vec![0u8; u32::from_le_bytes(len) as usize];
        stream
            .read_exact(&mut body)
            .map_err(|_| ChatRetrievalError::Failed)?;
        match bincode::deserialize::<IndexResponse>(&body)
            .map_err(|_| ChatRetrievalError::Failed)?
        {
            IndexResponse::Search { hits, .. } => Ok(hits),
            _ => Err(ChatRetrievalError::Failed),
        }
    }
}
