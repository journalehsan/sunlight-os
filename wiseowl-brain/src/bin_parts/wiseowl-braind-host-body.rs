use std::collections::HashMap;
use std::io;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use wiseowl_brain::chat::{
    ChatRetrievalError, ChatSession, CoordinatedReply, GroundedChat, KnowledgeRetriever,
};
use wiseowl_brain::guidance::{Availability, Budget, Outcome, Profile, Request, RequestIdentity};
use wiseowl_brain::inference::{InferenceProvider, OpenAiCompatibleProvider};
use wiseowl_brain::kv_client::SqliteMtmStore;
use wiseowl_brain::native_ipc::{
    BrainIpcHeader, BrainOp, BRAIN_IPC_HEADER_LEN, NATIVE_PROTOCOL_VERSION,
};
use wiseowl_brain::pipeline::CognitivePipeline;
use wiseowl_brain::personal_memory::{
    parse_personal_memory_command, HostPersonalMemory, PersonalMemoryError, PersonalMemoryOutcome,
};
use wiseowl_brain::protocol::{
    BrainRequestWire, ConsoleUiCommandWire, ConsoleUiRequestWire, ConsoleUiResponseWire,
};
use wiseowl_brain::synthesis::REVIEWED_V1;
use wiseowl_index::protocol::{IndexRequest, IndexResponse, SearchHit};
use wiseowl_index::qualified_evidence::{EvidenceLocator, QualifiedChunk};
use wiseowl_platform::{peer_credentials_fd, prepare_socket, WiseOwlPaths};
use wiseowl_runtime::tokio;

type HostChat = GroundedChat<HostIndexRetriever>;
type Chats = HashMap<(u32, u64, u64), Arc<tokio::sync::Mutex<HostChat>>>;

struct HostGuidance {
    provider: Option<OpenAiCompatibleProvider>,
    independent: bool,
    reviewed_synthesis: bool,
    local_only: bool,
    admitted: Arc<tokio::sync::Semaphore>,
    procedures: Arc<wiseowl_brain::muscle::ProcedureRegistry>,
    procedure_dir: Option<PathBuf>,
    candidate_retained: AtomicU8,
    trace: bool,
    synthesis_trace: bool,
}

impl HostGuidance {
    fn profile(&self) -> Profile<'_> {
        Profile {
            synthesis: self.reviewed_synthesis.then_some(REVIEWED_V1),
            independent_only: self.independent,
            local_only: self.local_only,
            provider: self
                .provider
                .as_ref()
                .map(|provider| provider as &dyn InferenceProvider),
        }
    }

    fn active_provider(&self) -> Option<&OpenAiCompatibleProvider> {
        use wiseowl_brain::guidance::Capability;
        self.provider.as_ref().filter(|_| {
            self.profile()
                .availability(Capability::Inference, Availability::Unavailable)
                == Availability::Configured
        })
    }

    fn trace_outcome(&self, id: u64, outcome: Outcome) {
        if self.trace {
            eprintln!(
                "guidance_turn {}",
                serde_json::json!({
                    "request_id": id, "outcome": format!("{outcome:?}"),
                })
            );
        }
    }

    fn trace_reply(&self, result: &CoordinatedReply) {
        use serde_json::json;
        let report = &result.report;
        if self.trace {
            let rejected = matches!(
                report.outcome,
                Outcome::Timeout | Outcome::Cancelled | Outcome::AuthorizationDenied
            ) || report.outcome == Outcome::Unavailable
                && report.strategy == wiseowl_brain::guidance::Strategy::Reject;
            eprintln!(
                "guidance_turn {}",
                json!({
                    "request_id": report.identity.request,
                    "conversation_id": report.identity.conversation,
                    "strategy": format!("{:?}", report.strategy),
                    "outcome": format!("{:?}", report.outcome),
                    "fallback": report.fallback.map(|reason| format!("{reason:?}")),
                    "mode": (!rejected).then(|| format!("{:?}", report.mode)),
                    "lexical_calls": report.usage.lexical_calls,
                    "evidence_calls": report.usage.evidence_calls,
                    "model_calls": report.usage.model_calls,
                    "thinking_calls": report.usage.thinking_calls,
                    "logic_calls": report.usage.logic_calls,
                    "procedure_calls": report.usage.procedure_calls,
                    "verification_calls": report.usage.verification_calls,
                    "normalization_us": report.normalization_us,
                    "selection_us": report.selection_us,
                    "procedure_lookup_bind_us": report.procedure_lookup_bind_us,
                    "verification": report.verification.map(|kind| format!("{kind:?}")),
                    "duration_us": report.duration_us,
                    "budget_ms": report.budget.wall_ms,
                    "retrieval_budget": report.budget.retrieval_calls,
                })
            );
        }
        if self.trace {
            if let wiseowl_brain::guidance::Output::Thinking(execution) = &result.output {
                let m = &execution.metrics;
                if let Some(proof) = &execution.grounded {
                    use wiseowl_brain::thinking::grounded::{Node, Premise};
                    eprintln!("grounded_thinking {}", json!({
                        "request_id": report.identity.request,
                        "goal": proof.rule.label(),
                        "root": proof.root,
                        "verified": true,
                        "goal_established": !proof.conditional && execution.result.as_ref()
                            .is_ok_and(|conclusion| conclusion.value != wiseowl_logic::Value::Boolean(false)),
                        "conditional": proof.conditional,
                        "scope": proof.scope,
                        "retained_items": proof.retained_items,
                        "retained_bytes": proof.retained_bytes,
                        "context_items_after_cleanup": m.context_items_after_cleanup,
                        "context_pins_after_cleanup": m.context_pins_after_cleanup,
                        "search_operations": proof.search_operations,
                        "proof": proof.nodes.iter().map(|node| match node {
                            Node::Input(Premise::Qualified(claim)) => json!({
                                "claim": claim.claim.id,
                                "sources": claim.evidence.iter().map(|a| json!({
                                    "document": a.document, "section": a.heading,
                                    "source_id": a.source_id, "revision": a.revision,
                                    "source_digest": a.source_digest, "chunk_id": a.memory_id,
                                    "chunk_digest": a.chunk_digest, "ordinal": a.ordinal,
                                    "byte_start": a.byte_start, "byte_end": a.byte_end,
                                })).collect::<Vec<_>>(),
                            }),
                            Node::Input(Premise::Remembered { .. }) => json!({"origin": "personal memory"}),
                            Node::Input(Premise::Assumption { .. }) => json!({"origin": "turn assumption"}),
                            Node::Derived { left, right, rule } => json!({"rule": rule.label(), "premises": [left, right]}),
                        }).collect::<Vec<_>>(),
                    }));
                }
                eprintln!("thinking_turn {}", json!({
                    "request_id": report.identity.request,
                    "stages": execution.events.iter().map(|event| format!("{:?}", event.stage)).collect::<Vec<_>>(),
                    "candidates": m.candidates, "relation_visits": m.relation_visits,
                    "completed_steps": execution.steps.len(), "value_peak": m.value_peak,
                    "value_storage_bytes": m.value_storage_bytes,
                    "planning_us": m.planning_us, "execution_us": m.execution_us,
                    "verification_us": m.verification_us, "abstraction_us": m.abstraction_us,
                    "candidate_proposed": execution.candidate.is_some(),
                    "plan_accepted": execution.accepted_candidate,
                    "plan_rejected": execution.rejected_candidate.map(|failure| format!("{failure:?}")),
                }));
            }
        }
        if self.synthesis_trace {
            if let Some(trace) = result.synthesis_trace() {
                let t = &trace.times;
                eprintln!(
                    "synthesis_trace {}",
                    json!({
                        "request_id": report.identity.request,
                        "mode": format!("{:?}", report.mode),
                        "outcome": format!("{:?}", report.outcome),
                        "plan": {
                            "intent": trace.plan.intent.map(|intent| format!("{intent:?}")),
                            "focus": trace.plan.focus,
                            "disposition": format!("{:?}", trace.plan.disposition),
                            "claims": trace.plan.claims().map(|claim| claim.claim.id).collect::<Vec<_>>(),
                            "missing": trace.plan.missing,
                            "stage_us": {
                                "understanding": t.understanding_us, "retrieval": t.retrieval_us,
                                "selection": t.selection_us, "planning": t.planning_us,
                                "realization": t.realization_us, "verification": t.verification_us,
                            },
                        },
                    })
                );
            }
        }
    }
}

struct CancelOnDrop(tokio::sync::watch::Sender<bool>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.send_replace(true);
    }
}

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
    let independent = std::env::var("WISEOWL_INDEPENDENT_SYNTHESIS").as_deref() == Ok("1");
    let reviewed_synthesis =
        independent || std::env::var("WISEOWL_REVIEWED_SYNTHESIS").as_deref() == Ok("1");
    let procedure_dir = std::env::var_os(wiseowl_brain::muscle::hosted::DIRECTORY_ENV).map(PathBuf::from);
    let procedures = match &procedure_dir {
        Some(path) => wiseowl_brain::muscle::hosted::load(path)?,
        None => wiseowl_brain::muscle::reviewed_registry(),
    };
    let guidance = Arc::new(HostGuidance {
        provider: inference_provider,
        independent,
        reviewed_synthesis,
        local_only: std::env::var("WISEOWL_LOCAL_ONLY").as_deref() == Ok("1"),
        admitted: Arc::new(tokio::sync::Semaphore::new(4)),
        procedures: Arc::new(procedures),
        procedure_dir,
        candidate_retained: AtomicU8::new(0),
        trace: std::env::var("WISEOWL_GUIDANCE_TRACE").as_deref() == Ok("1"),
        synthesis_trace: std::env::var("WISEOWL_SYNTHESIS_TRACE").as_deref() == Ok("1"),
    });
    let index_socket = std::env::var("WISEOWL_INDEX_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|_| paths.socket("index"));
    let memorydb_socket = std::env::var("WISEOWL_MEMORYDB_SOCKET")
        .map(PathBuf::from)
        .unwrap_or_else(|_| paths.socket("memorydb"));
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
                let memorydb_socket = memorydb_socket.clone();
                let guidance = Arc::clone(&guidance);
                tasks.spawn_local(async move {
                    if let Err(e) = handle_client(
                        stream,
                        &pipeline,
                        &chats,
                        &index_socket,
                        &memorydb_socket,
                        &guidance,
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
    memorydb_socket: &std::path::Path,
    guidance: &Arc<HostGuidance>,
) -> io::Result<()> {
    let peer = peer_credentials_fd(stream.as_raw_fd())?;
    let uid = unsafe { libc::geteuid() };
    if peer.uid != uid {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "unauthorized peer",
        ));
    }
    let mut prefetched = None;
    loop {
        let mut header_buf = [0u8; BRAIN_IPC_HEADER_LEN];
        let offset = if let Some(byte) = prefetched.take() {
            header_buf[0] = byte;
            1
        } else {
            0
        };
        if tokio::time::timeout(IO_TIMEOUT, stream.read_exact(&mut header_buf[offset..]))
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
                if guidance.reviewed_synthesis {
                    body_str.push_str("conversation_mode=independent-synthesis\n");
                }
                if let Some(provider) = guidance.active_provider() {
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
                let mut commit = None;
                let response = match request.command {
                    ConsoleUiCommandWire::SubmitTurn { text, .. } => {
                        let identity = RequestIdentity {
                            request: request.request_id,
                            session: request.session_id,
                            conversation: request.conversation_id,
                            principal: u64::from(peer.uid),
                        };
                        if let Some(command) = parse_personal_memory_command(text.as_str()) {
                            let socket = memorydb_socket.to_path_buf();
                            let owner = u64::from(peer.uid);
                            let result = tokio::task::spawn_blocking(move || {
                                HostPersonalMemory::new(socket).execute(owner, command)
                            })
                            .await
                            .map_err(|_| io::Error::other("personal memory worker failed"))?;
                            personal_memory_response(identity.request, result)
                        } else {
                            match conversation_slot(
                                chats,
                                index_socket,
                                memorydb_socket,
                                &guidance.procedures,
                                (peer.pid, request.session_id, request.conversation_id),
                            ) {
                                Some(chat) if !text.trim().is_empty() => {
                                    let (response, staged) = coordinate_host_turn(
                                        &mut stream,
                                        &mut prefetched,
                                        guidance,
                                        chat,
                                        identity,
                                        text.as_str().to_owned(),
                                        header.flags,
                                    )
                                    .await?;
                                    commit = staged;
                                    response
                                }
                                Some(_) => ConsoleUiResponseWire::rejected(
                                    identity.request,
                                    400,
                                    "Conversation text must not be empty.",
                                ),
                                None => {
                                    guidance.trace_outcome(identity.request, Outcome::ResourceLimit);
                                    ConsoleUiResponseWire::rejected(
                                        identity.request,
                                        429,
                                        "Conversation slots are busy. Please retry.",
                                    )
                                }
                            }
                        }
                    }
                    ConsoleUiCommandWire::QueryConversationState => {
                        let local_mode = if guidance.reviewed_synthesis {
                            "independent-synthesis+extractive-fallback"
                        } else {
                            "extractive"
                        };
                        let status = if guidance.independent {
                            format!("Wise Owl local conversation is online.\nmode={local_mode}\nactive_provider=none")
                        } else if let Some(provider) = guidance.active_provider() {
                            let descriptor = provider.descriptor();
                            format!(
                                "Wise Owl local conversation is online.\nmode={local_mode}+explicit-model\nprovider={}\nmodel={}\ninference_mode={}\navailability=configured-not-probed",
                                descriptor.provider_id,
                                descriptor.identity.identifier.as_deref().unwrap_or("unknown"),
                                provider.mode()
                            )
                        } else {
                            let availability = if guidance.provider.is_some() {
                                "disabled-by-local-only"
                            } else {
                                "unconfigured"
                            };
                            format!("Wise Owl local conversation is online.\nmode={local_mode}\nprovider=none\navailability={availability}")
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
                if let Some((mut chat, session, candidate)) = commit {
                    *chat.session_mut() = session;
                    drop(chat);
                    if let Some((path, candidate)) = guidance.procedure_dir.clone().zip(candidate) {
                        use wiseowl_brain::muscle::hosted::{candidate_slot, retain};
                        if let Some(bit) = candidate_slot(&candidate.id) {
                            if guidance.candidate_retained.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                                let outcome = tokio::task::spawn_blocking(move || retain(&path, candidate)).await?;
                                match outcome {
                                    Ok(reason) if guidance.trace => eprintln!("thinking_learning request_id={} {reason}", header.request_id),
                                    Ok(_) => {}
                                    Err(error) => {
                                        guidance.candidate_retained.fetch_and(!bit, Ordering::Relaxed);
                                        eprintln!("thinking_learning request_id={} {error}", header.request_id);
                                    }
                                }
                            }
                        }
                    }
                }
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

fn personal_memory_response(
    request_id: u64,
    result: Result<PersonalMemoryOutcome, PersonalMemoryError>,
) -> ConsoleUiResponseWire {
    match result {
        Ok(PersonalMemoryOutcome::Saved { .. }) => ConsoleUiResponseWire::assistant_text(
            request_id,
            "Personal memory saved after MemoryDB reported a successful commit.",
        ),
        Ok(PersonalMemoryOutcome::Recalled(values)) if values.is_empty() => {
            ConsoleUiResponseWire::assistant_text(
                request_id,
                "Personal memory: no matching remembered user data.",
            )
        }
        Ok(PersonalMemoryOutcome::Recalled(values)) => {
            let mut body = String::from("Personal memory (remembered user data):");
            for value in values {
                body.push_str("\n- ");
                body.push_str(&value);
            }
            ConsoleUiResponseWire::assistant_text(request_id, &body)
        }
        Ok(PersonalMemoryOutcome::Corrected) => ConsoleUiResponseWire::assistant_text(
            request_id,
            "Personal memory corrected after MemoryDB reported a successful commit.",
        ),
        Ok(PersonalMemoryOutcome::Forgotten { count }) => ConsoleUiResponseWire::assistant_text(
            request_id,
            &format!(
                "Personal memory forgotten ({count} record{} tombstoned).",
                if count == 1 { "" } else { "s" }
            ),
        ),
        Err(PersonalMemoryError::Unavailable) => ConsoleUiResponseWire::rejected(
            request_id,
            503,
            "Personal memory storage is unavailable; nothing was reported as saved.",
        ),
        Err(PersonalMemoryError::Ambiguous) => ConsoleUiResponseWire::rejected(
            request_id,
            409,
            "Personal memory storage returned an ambiguous mutation outcome; no success was reported.",
        ),
        Err(PersonalMemoryError::NotFound) => ConsoleUiResponseWire::assistant_text(
            request_id,
            "Personal memory: no matching remembered user data.",
        ),
        Err(PersonalMemoryError::AmbiguousMatch) => ConsoleUiResponseWire::rejected(
            request_id,
            409,
            "Multiple personal memories matched; specify the exact remembered fact.",
        ),
        Err(PersonalMemoryError::Invalid | PersonalMemoryError::Failed) => {
            ConsoleUiResponseWire::rejected(
                request_id,
                500,
                "Personal memory operation failed; no success was reported.",
            )
        }
    }
}

fn conversation_slot(
    chats: &Mutex<Chats>,
    index_socket: &std::path::Path,
    memorydb_socket: &std::path::Path,
    procedures: &Arc<wiseowl_brain::muscle::ProcedureRegistry>,
    key: (u32, u64, u64),
) -> Option<Arc<tokio::sync::Mutex<HostChat>>> {
    let mut chats = chats.lock().unwrap();
    if let Some(existing) = chats.get(&key) {
        return Some(existing.clone());
    }
    if chats.len() >= 128 {
        let old = chats
            .iter()
            .find(|(_, chat)| Arc::strong_count(chat) == 1 && chat.try_lock().is_ok())
            .map(|(key, _)| *key)?;
        chats.remove(&old);
    }
    let chat = Arc::new(tokio::sync::Mutex::new(
        GroundedChat::with_procedures(HostIndexRetriever::new(index_socket), procedures.clone())
            .with_memory(Arc::new(HostPersonalMemory::new(memorydb_socket))),
    ));
    chats.insert(key, chat.clone());
    Some(chat)
}

type SessionCommit = (
    tokio::sync::OwnedMutexGuard<HostChat>,
    ChatSession,
    Option<wiseowl_brain::thinking::ProcedureCandidate>,
);

async fn coordinate_host_turn(
    stream: &mut UnixStream,
    prefetched: &mut Option<u8>,
    guidance: &Arc<HostGuidance>,
    chat: Arc<tokio::sync::Mutex<HostChat>>,
    identity: RequestIdentity,
    input: String,
    flags: u32,
) -> io::Result<(ConsoleUiResponseWire, Option<SessionCommit>)> {
    let reject = || {
        guidance.trace_outcome(identity.request, Outcome::ResourceLimit);
        (
            ConsoleUiResponseWire::rejected(
                identity.request,
                429,
                "Conversation processing is busy. Please retry.",
            ),
            None,
        )
    };
    let Ok(slot) = guidance.admitted.clone().try_acquire_owned() else {
        return Ok(reject());
    };
    let Ok(mut chat) = chat.try_lock_owned() else {
        return Ok(reject());
    };

    let start = Instant::now();
    let budget = Budget::CONVERSATION;
    let deadline = tokio::time::Instant::from_std(start + Duration::from_millis(budget.wall_ms));
    let (cancel, worker_cancelled) = tokio::sync::watch::channel(false);
    let _cancellation = CancelOnDrop(cancel);
    let worker_guidance = guidance.clone();
    let mut task = tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let previous = chat.session().clone();
        chat.retriever_mut().cancellation = Some(worker_cancelled.clone());
        let result = chat.coordinate_cancellable(
            Request {
                identity,
                original: &input,
            },
            worker_guidance.profile(),
            budget,
            || start.elapsed().as_micros() as u64,
            || *worker_cancelled.borrow(),
        );
        chat.retriever_mut().cancellation = None;
        let staged = std::mem::replace(chat.session_mut(), previous);
        (result, chat, staged)
    });

    // The usual client sends one frame per connection. Preserve a pipelined
    // client's next byte and finish the current frame before reading the rest.
    let mut next = [0];
    let completed = tokio::select! {
        biased;
        read = stream.read(&mut next) => {
            if read? == 0 {
                let mut descriptor = libc::pollfd { fd: stream.as_raw_fd(), events: 0, revents: 0 };
                // A write-half close still allows the client to read its reply.
                let ready = unsafe { libc::poll(&mut descriptor, 1, 0) };
                if ready > 0 && descriptor.revents & (libc::POLLHUP | libc::POLLERR) != 0 {
                    guidance.trace_outcome(identity.request, Outcome::Cancelled);
                    return Err(io::Error::new(io::ErrorKind::ConnectionAborted, "conversation client disconnected"));
                }
            } else {
                *prefetched = Some(next[0]);
            }
            tokio::time::timeout_at(deadline, &mut task).await
        }
        _ = tokio::time::sleep_until(deadline) => tokio::time::timeout_at(deadline, &mut task).await,
        result = &mut task => Ok(result),
    };
    match completed {
        Ok(result) if tokio::time::Instant::now() < deadline => {
            let (mut result, chat, staged) = result?;
            guidance.trace_reply(&result);
            let mode = result.report.mode;
            let outcome = result.report.outcome;
            let candidate = match &mut result.output {
                wiseowl_brain::guidance::Output::Thinking(execution) if outcome == Outcome::Success => execution.candidate.take(),
                _ => None,
            };
            let response = match outcome {
                Outcome::Timeout => ConsoleUiResponseWire::rejected(
                    identity.request,
                    504,
                    "Conversation capability timed out.",
                ),
                Outcome::Cancelled => ConsoleUiResponseWire::rejected(
                    identity.request,
                    499,
                    "Conversation request was cancelled.",
                ),
                Outcome::AuthorizationDenied => {
                    ConsoleUiResponseWire::rejected(identity.request, 403, &result.reply.text)
                }
                Outcome::Unavailable
                    if result.report.strategy == wiseowl_brain::guidance::Strategy::Reject =>
                {
                    ConsoleUiResponseWire::rejected(identity.request, 503, &result.reply.text)
                }
                _ => {
                    if mode == wiseowl_brain::chat::ResponseMode::Generative {
                        if let wiseowl_brain::guidance::Output::Generation(generated) =
                            &result.output
                        {
                            let model = generated
                                .model_id
                                .as_deref()
                                .unwrap_or(&generated.provider_id);
                            result
                                .reply
                                .text
                                .push_str(&format!("\n\nGenerated by {model}."));
                        }
                    }
                    result.console_response(flags)
                }
            };
            let commit = (!matches!(
                outcome,
                Outcome::Timeout | Outcome::Cancelled | Outcome::AuthorizationDenied
            ))
            .then_some((chat, staged, candidate));
            Ok((response, commit))
        }
        _ => {
            guidance.trace_outcome(identity.request, Outcome::Timeout);
            Ok((
                ConsoleUiResponseWire::rejected(
                    identity.request,
                    504,
                    "Conversation request exceeded its time budget.",
                ),
                None,
            ))
        }
    }
}

struct HostIndexRetriever {
    socket: PathBuf,
    cancellation: Option<tokio::sync::watch::Receiver<bool>>,
}

impl HostIndexRetriever {
    fn new(socket: &std::path::Path) -> Self {
        Self {
            socket: socket.to_path_buf(),
            cancellation: None,
        }
    }
}

impl HostIndexRetriever {
    fn request(
        &self,
        request: IndexRequest,
        deadline: std::time::Duration,
    ) -> Result<IndexResponse, ChatRetrievalError> {
        tokio::runtime::Handle::current().block_on(async {
            let exchange = tokio::time::timeout(deadline, async {
                let mut stream = UnixStream::connect(&self.socket).await?;
                if stream.peer_cred()?.uid() != unsafe { libc::geteuid() } {
                    return Err(io::Error::other("unauthorized index"));
                }
                let request = bincode::serialize(&request).map_err(io::Error::other)?;
                wiseowl_runtime::write_frame(&mut stream, &request).await?;
                let bytes = wiseowl_runtime::read_frame(&mut stream).await?
                    .ok_or_else(|| io::Error::other("index disconnected"))?;
                bincode::deserialize(&bytes).map_err(io::Error::other)
            });
            let result = if let Some(mut cancellation) = self.cancellation.clone() {
                tokio::select! {
                    biased;
                    _ = cancellation.wait_for(|cancelled| *cancelled) => return Err(ChatRetrievalError::Cancelled),
                    result = exchange => result,
                }
            } else {
                exchange.await
            };
            result.map_err(|_| ChatRetrievalError::Timeout)?.map_err(|_| ChatRetrievalError::Failed)
        })
    }
}

impl KnowledgeRetriever for HostIndexRetriever {
    fn availability(&self) -> Availability {
        if self.socket.exists() {
            Availability::Configured
        } else {
            Availability::Unavailable
        }
    }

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
