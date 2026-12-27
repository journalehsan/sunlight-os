use std::collections::HashMap;
use std::io;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use wiseowl_brain::chat::{
    ChatOutcome, ChatReply, ChatRetrievalError, GroundedChat, KnowledgeRetriever, ResponseMode,
};
use wiseowl_brain::inference::{InferenceProvider, OpenAiCompatibleProvider};
use wiseowl_brain::kv_client::SqliteMtmStore;
use wiseowl_brain::native_ipc::{
    BrainIpcHeader, BrainOp, BRAIN_IPC_HEADER_LEN, NATIVE_PROTOCOL_VERSION,
};
use wiseowl_brain::pipeline::CognitivePipeline;
use wiseowl_brain::protocol::{
    BrainRequestWire, ConsoleCitation, ConsoleEvidenceMode, ConsoleUiCommandWire,
    ConsoleUiRequestWire, ConsoleUiResponseWire, CONSOLE_UI_CITATION_SET_V1,
};
use wiseowl_brain::synthesis::{Trace, REVIEWED_V1};
use wiseowl_index::protocol::{IndexRequest, IndexResponse, SearchHit};
use wiseowl_index::qualified_evidence::{EvidenceLocator, QualifiedChunk};
use wiseowl_platform::{peer_credentials_fd, prepare_socket, WiseOwlPaths};
use wiseowl_runtime::tokio;

struct HostChat {
    chat: GroundedChat<HostIndexRetriever>,
    provider: Option<OpenAiCompatibleProvider>,
}

impl HostChat {
    fn respond(&mut self, text: &str) -> wiseowl_brain::chat::ChatReply {
        match self.provider.as_ref() {
            Some(provider) => self.chat.respond_with_inference(text, provider),
            None => self.chat.respond(text),
        }
    }
}

struct IndependentMode {
    admitted: tokio::sync::Semaphore,
    worker: tokio::sync::Semaphore,
    trace: bool,
}

impl IndependentMode {
    async fn respond(
        &self,
        chat: Arc<Mutex<HostChat>>,
        text: &str,
        request_id: u64,
    ) -> io::Result<Option<(ChatReply, Option<Trace>)>> {
        let Ok(_slot) = self.admitted.try_acquire() else {
            return Ok(None);
        };
        let Ok(Ok(_worker)) =
            tokio::time::timeout(std::time::Duration::from_secs(3), self.worker.acquire()).await
        else {
            return Ok(None);
        };
        let text = text.to_owned();
        let result = tokio::task::spawn_blocking(move || {
            let start = std::time::Instant::now();
            let clock = || start.elapsed().as_micros() as u64;
            chat.lock()
                .unwrap()
                .chat
                .respond_independently(&text, REVIEWED_V1, clock)
        })
        .await?;
        if self.trace {
            log_synthesis_turn(request_id, &result.0, result.1.as_ref());
        }
        Ok(Some(result))
    }
}

fn log_synthesis_turn(request_id: u64, reply: &ChatReply, trace: Option<&Trace>) {
    use serde_json::json;
    let trace = trace.map(|trace| {
        let claims: Vec<_> = trace.plan.claims().map(|claim| {
            let evidence: Vec<_> = claim.evidence.iter().map(|e| json!({
                "assertion": e.assertion, "document": e.document, "path": e.source_path,
                "digest": e.source_digest, "heading": e.heading, "source_id": e.source_id,
                "revision": e.revision, "chunk_id": e.memory_id, "ordinal": e.ordinal,
                "chunk_digest": e.chunk_digest, "span": [e.byte_start, e.byte_end], "quote": e.quote,
            })).collect();
            json!({"id": claim.claim.id, "proposition": format!("{:?}", claim.claim.proposition), "evidence": evidence})
        }).collect();
        let units: Vec<_> = trace.plan.units.iter().map(|unit| match unit {
            wiseowl_brain::synthesis::Unit::Clause(claim) => json!({"clause": claim.claim.id}),
            wiseowl_brain::synthesis::Unit::AlignedContrast { first, second } =>
                json!({"aligned_contrast": [first.claim.id, second.claim.id]}),
        }).collect();
        let t = &trace.times;
        json!({
            "intent": trace.plan.intent.map(|intent| format!("{intent:?}")),
            "focus": trace.plan.focus,
            "disposition": format!("{:?}", trace.plan.disposition),
            "units": units, "claims": claims, "missing": trace.plan.missing,
            "stage_us": {
                "understanding": t.understanding_us, "retrieval": t.retrieval_us,
                "selection": t.selection_us, "planning": t.planning_us,
                "realization": t.realization_us, "verification": t.verification_us,
            }
        })
    });
    eprintln!(
        "synthesis_trace {}",
        json!({
            "request_id": request_id, "mode": format!("{:?}", reply.mode),
            "outcome": format!("{:?}", reply.outcome), "text": reply.text, "plan": trace,
        })
    );
}

fn conversation_reply(
    request_id: u64,
    reply: ChatReply,
    trace: Option<&Trace>,
    rich: bool,
) -> ConsoleUiResponseWire {
    let mode = match reply.mode {
        ResponseMode::IndependentSynthesis => Some(ConsoleEvidenceMode::IndependentSynthesis),
        ResponseMode::IndependentAbstention => Some(ConsoleEvidenceMode::IndependentAbstention),
        ResponseMode::IndependentConflict => Some(ConsoleEvidenceMode::IndependentConflict),
        ResponseMode::FallbackExtractive if trace.is_some() => {
            Some(ConsoleEvidenceMode::FallbackExtractive)
        }
        _ => None,
    };
    if let Some(mode) = mode {
        let mut citations = Vec::new();
        if let Some(trace) = trace {
            for claim in trace.plan.claims() {
                for evidence in &claim.evidence {
                    let citation = ConsoleCitation {
                        document_id: evidence.document.into(),
                        section: evidence.heading.into(),
                    };
                    if !citations.contains(&citation) {
                        citations.push(citation);
                    }
                }
            }
        }
        if citations.is_empty() {
            if let Some(reference) = reply.reference.as_ref() {
                citations.push(ConsoleCitation {
                    document_id: reference.document_id.clone(),
                    section: reference.section.clone(),
                });
            }
        }
        if rich {
            return ConsoleUiResponseWire::AssistantWithEvidence {
                request_id,
                body: reply.text,
                mode,
                citations,
            };
        }

        // Older clients can still display the primary reference and the numbered sources.
        let mut body = format!("{}\n\n{}", mode.label(), reply.text);
        for (index, source) in citations.iter().enumerate() {
            body.push_str(&format!(
                "\n[{}] {} · {}",
                index + 1,
                source.document_id,
                source.section
            ));
        }
        return if let Some(primary) = citations.first() {
            ConsoleUiResponseWire::assistant_grounded(
                request_id,
                &body,
                &primary.document_id,
                &primary.section,
            )
        } else {
            ConsoleUiResponseWire::assistant_text(request_id, &body)
        };
    }

    if reply.outcome == ChatOutcome::NoResult {
        ConsoleUiResponseWire::no_relevant_source(request_id, &reply.text)
    } else if let Some(reference) = reply.reference {
        ConsoleUiResponseWire::assistant_grounded(
            request_id,
            &reply.text,
            &reference.document_id,
            &reference.section,
        )
    } else {
        ConsoleUiResponseWire::assistant_text(request_id, &reply.text)
    }
}

type Chats = HashMap<(u32, u64, u64), Arc<Mutex<HostChat>>>;
const IO_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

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
    let chats = Arc::new(Mutex::new(Chats::new()));
    let inference_provider = match OpenAiCompatibleProvider::from_env() {
        Ok(provider) => provider,
        Err(error) => {
            eprintln!("wiseowl-braind inference configuration rejected: {error}");
            None
        }
    };
    if let Some(provider) = &inference_provider {
        let descriptor = provider.descriptor();
        eprintln!(
            "wiseowl-braind generative provider configured: provider={} model={}",
            descriptor.provider_id,
            descriptor
                .identity
                .identifier
                .as_deref()
                .unwrap_or("unknown")
        );
    } else {
        eprintln!(
            "wiseowl-braind generative provider: unconfigured; extractive mode remains active"
        );
    }
    let independent =
        (std::env::var("WISEOWL_INDEPENDENT_SYNTHESIS").as_deref() == Ok("1")).then(|| {
            Arc::new(IndependentMode {
                admitted: tokio::sync::Semaphore::new(2),
                worker: tokio::sync::Semaphore::new(1),
                trace: std::env::var("WISEOWL_SYNTHESIS_TRACE").as_deref() == Ok("1"),
            })
        });
    let index_socket = std::env::var("WISEOWL_INDEX_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|_| paths.socket("index"));
    let listener = UnixListener::bind(&socket)?;
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))
        .expect("socket permissions");
    eprintln!("wiseowl-braind listening on {}", socket.display());

    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut tasks = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            _ = tasks.join_next(), if !tasks.is_empty() => {}
            result = listener.accept(), if tasks.len() < 32 => {
                let (stream, _) = result?;
                let pipeline = Arc::clone(&pipeline);
                let chats = Arc::clone(&chats);
                let index_socket = index_socket.clone();
                let inference_provider = inference_provider.clone();
                let independent = independent.clone();
                tasks.spawn_local(async move {
                    if let Err(e) = handle_client(
                        stream,
                        &pipeline,
                        &chats,
                        &index_socket,
                        inference_provider.as_ref(),
                        independent.as_deref(),
                    )
                    .await
                    {
                        eprintln!("client error: {e}");
                    }
                });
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
    tasks.shutdown().await;
    drop(listener);
    std::fs::remove_file(&socket)?;
    Ok(())
}

async fn handle_client(
    mut stream: UnixStream,
    pipeline: &Mutex<CognitivePipeline>,
    chats: &Mutex<Chats>,
    index_socket: &std::path::Path,
    inference_provider: Option<&OpenAiCompatibleProvider>,
    independent: Option<&IndependentMode>,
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
        if tokio::time::timeout(IO_TIMEOUT, stream.read_exact(&mut header_buf))
            .await?
            .is_err()
        {
            return Ok(());
        }

        let header = BrainIpcHeader::decode(&header_buf).map_err(|e| {
            io::Error::new(io::ErrorKind::InvalidData, format!("bad header: {:?}", e))
        })?;

        let mut body = vec![0u8; header.body_len as usize];
        if header.body_len > 0 {
            tokio::time::timeout(IO_TIMEOUT, stream.read_exact(&mut body)).await??;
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
                if independent.is_some() {
                    body_str.push_str("conversation_mode=independent-synthesis\n");
                }
                if let Some(provider) = inference_provider {
                    let descriptor = provider.descriptor();
                    body_str.push_str("inference_configured=1\n");
                    body_str.push_str(&format!("inference_provider={}\n", descriptor.provider_id));
                    body_str.push_str(&format!(
                        "inference_model={}\n",
                        descriptor
                            .identity
                            .identifier
                            .as_deref()
                            .unwrap_or("unknown")
                    ));
                    body_str.push_str(&format!("inference_mode={}\n", provider.mode()));
                    body_str.push_str("inference_ready=unknown\n");
                    body_str.push_str("inference_streaming=0\n");
                } else {
                    body_str.push_str("inference_configured=0\n");
                    body_str.push_str("inference_ready=0\n");
                }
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
                let (request, used) = ConsoleUiRequestWire::decode(&body).map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidData, "bad console request")
                })?;
                if used != body.len() || request.request_id != header.request_id {
                    return Err(io::Error::other("invalid console frame"));
                }
                let response = match request.command {
                    ConsoleUiCommandWire::SubmitTurn { text, .. } => {
                        if text.trim().is_empty() {
                            ConsoleUiResponseWire::rejected(
                                request.request_id,
                                400,
                                "Conversation text must not be empty.",
                            )
                        } else {
                            let key = (peer.pid, request.session_id, request.conversation_id);
                            let chat = {
                                let mut chats = chats.lock().unwrap();
                                if chats.len() >= 128 && !chats.contains_key(&key) {
                                    if let Some(old) = chats
                                        .iter()
                                        .find(|(_, v)| Arc::strong_count(v) == 1)
                                        .map(|(k, _)| *k)
                                    {
                                        chats.remove(&old);
                                    } else {
                                        return Err(io::Error::other(
                                            "all conversation slots busy",
                                        ));
                                    }
                                }
                                chats
                                    .entry(key)
                                    .or_insert_with(|| {
                                        Arc::new(Mutex::new(HostChat {
                                            chat: GroundedChat::new(HostIndexRetriever::new(
                                                index_socket,
                                            )),
                                            provider: inference_provider.cloned(),
                                        }))
                                    })
                                    .clone()
                            };
                            let result = if let Some(mode) = independent {
                                mode.respond(chat, text.as_str(), request.request_id)
                                    .await?
                            } else {
                                let reply = tokio::task::spawn_blocking(move || {
                                    chat.lock().unwrap().respond(text.as_str())
                                })
                                .await?;
                                Some((reply, None))
                            };
                            if let Some((reply, trace)) = result {
                                conversation_reply(
                                    request.request_id,
                                    reply,
                                    trace.as_ref(),
                                    header.flags & CONSOLE_UI_CITATION_SET_V1 != 0,
                                )
                            } else {
                                ConsoleUiResponseWire::rejected(
                                    request.request_id,
                                    429,
                                    "Independent synthesis is busy. Please retry.",
                                )
                            }
                        }
                    }
                    ConsoleUiCommandWire::QueryConversationState => {
                        let status = if independent.is_some() {
                            String::from("Wise Owl local conversation is online.\nmode=independent-synthesis+extractive-fallback\nactive_provider=none")
                        } else {
                            match inference_provider {
                            Some(provider) => {
                                let descriptor = provider.descriptor();
                                format!(
                                    "Wise Owl local conversation is online.\nmode=generative+extractive-fallback\nprovider={}\nmodel={}\ninference_mode={}\navailability=configured-not-probed",
                                    descriptor.provider_id,
                                    descriptor
                                        .identity
                                        .identifier
                                        .as_deref()
                                        .unwrap_or("unknown"),
                                    provider.mode()
                                )
                            }
                            None => String::from(
                                "Wise Owl local conversation is online.\nmode=extractive\nprovider=none\navailability=unconfigured",
                            ),
                        }
                        };
                        ConsoleUiResponseWire::assistant_text(request.request_id, &status)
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
                tokio::time::timeout(IO_TIMEOUT, async {
                    stream.write_all(&resp_header.encode()).await?;
                    stream.write_all(&bytes).await
                })
                .await??;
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

        tokio::time::timeout(IO_TIMEOUT, async {
            stream.write_all(&resp_header.encode()).await?;
            stream.write_all(&resp_bytes).await
        })
        .await??;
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

impl HostIndexRetriever {
    fn request(
        &self,
        request: IndexRequest,
        deadline: std::time::Duration,
    ) -> Result<IndexResponse, ChatRetrievalError> {
        tokio::runtime::Handle::current()
            .block_on(async {
                tokio::time::timeout(deadline, async {
                    let mut stream = UnixStream::connect(&self.socket).await?;
                    if stream.peer_cred()?.uid() != unsafe { libc::geteuid() } {
                        return Err(io::Error::other("unauthorized index"));
                    }
                    let request = bincode::serialize(&request).map_err(io::Error::other)?;
                    wiseowl_runtime::write_frame(&mut stream, &request).await?;
                    let bytes = wiseowl_runtime::read_frame(&mut stream)
                        .await?
                        .ok_or_else(|| io::Error::other("index disconnected"))?;
                    bincode::deserialize(&bytes).map_err(io::Error::other)
                })
                .await
            })
            .map_err(|_| ChatRetrievalError::Failed)?
            .map_err(|_| ChatRetrievalError::Failed)
    }
}

impl KnowledgeRetriever for HostIndexRetriever {
    fn retrieve(&mut self, query: &str, limit: u32) -> Result<Vec<SearchHit>, ChatRetrievalError> {
        match self.request(
            IndexRequest::SearchEvidence {
                text: query.into(),
                limit: limit.min(32),
            },
            std::time::Duration::from_secs(5),
        )? {
            IndexResponse::Search { hits, .. } => Ok(hits),
            _ => Err(ChatRetrievalError::Failed),
        }
    }

    fn qualified_evidence(
        &mut self,
        locators: &[EvidenceLocator],
    ) -> Result<Vec<QualifiedChunk>, ChatRetrievalError> {
        match self.request(
            IndexRequest::QualifiedEvidence(locators.to_vec()),
            std::time::Duration::from_millis(500),
        )? {
            IndexResponse::QualifiedEvidence(chunks) => Ok(chunks),
            _ => Err(ChatRetrievalError::Failed),
        }
    }
}
