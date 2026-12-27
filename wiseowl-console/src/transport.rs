//! Narrow, presentation-safe Wise Owl conversation transport.
//!
//! The console never creates intents, confirmation grants, or execution
//! requests. It submits bounded user turns and renders only typed public
//! responses.

use alloc::string::String;
#[cfg(target_os = "linux")]
use alloc::vec;
use alloc::vec::Vec;

#[cfg(all(not(test), not(target_os = "linux")))]
use sunlight_ipc::monotonic_millis;
#[cfg(any(test, not(target_os = "linux")))]
use sunlight_ipc::IpcMsg;
#[cfg(all(not(test), not(target_os = "linux")))]
use sunlight_ipc::{ipc_call_timeout, nameserver_lookup_timeout, shm_alloc, shm_create, shm_free};
use wiseowl_brain::native_ipc::{
    BrainIpcHeader, BrainOp, BRAIN_ENDPOINT, BRAIN_IPC_HEADER_LEN, SHM_PAGE_SIZE,
};
use wiseowl_brain::protocol::{
    ConsoleUiCommandWire, ConsoleUiRequestWire, ConsoleUiResponseWire,
    CONSOLE_UI_MAX_ENCODED_RESPONSE, CONSOLE_UI_MAX_LOCALE_BYTES, CONSOLE_UI_MAX_TEXT_BYTES,
};

pub const MAX_TRANSPORT_TEXT_BYTES: usize = CONSOLE_UI_MAX_TEXT_BYTES;
pub const MAX_TRANSPORT_LOCALE_BYTES: usize = CONSOLE_UI_MAX_LOCALE_BYTES;
pub const MAX_TRANSPORT_CHOICES: usize = 8;
const CONSOLE_UI_TIMEOUT_MS: u64 = 500;
#[cfg(not(target_os = "linux"))]
const CONSOLE_TURN_TIMEOUT_MS: u64 = 8_000;
const MAX_PENDING_RESPONSES: usize = 16;

#[cfg(test)]
fn now_millis() -> u64 {
    0
}

#[cfg(all(not(test), not(target_os = "linux")))]
fn now_millis() -> u64 {
    monotonic_millis()
}

#[cfg(all(not(test), target_os = "linux"))]
fn now_millis() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConversationId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SessionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConversationRequestId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmationRequirement {
    Soft,
    Strong,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClarificationChoice {
    pub candidate_id: u64,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmationPrompt {
    pub description: String,
    pub target: String,
    pub reason: String,
    pub requirement: ConfirmationRequirement,
    pub expires_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WiseOwlConversationUiRequest {
    SubmitTurn {
        conversation_id: ConversationId,
        session_id: SessionId,
        request_id: ConversationRequestId,
        locale: String,
        text: String,
        runtime_snapshot_generation: u64,
    },
    SelectClarification {
        conversation_id: ConversationId,
        session_id: SessionId,
        request_id: ConversationRequestId,
        candidate_id: u64,
    },
    SubmitConfirmation {
        conversation_id: ConversationId,
        session_id: SessionId,
        request_id: ConversationRequestId,
        approved: bool,
    },
    CancelPendingAction {
        conversation_id: ConversationId,
        session_id: SessionId,
        request_id: ConversationRequestId,
    },
    QueryConversationState {
        conversation_id: ConversationId,
        session_id: SessionId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionProgressStage {
    RequestUnderstood,
    TargetResolved,
    PolicyAllowed,
    ConfirmationApproved,
    LaunchAccepted,
    WaitingForReadiness,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionFailureKind {
    DispatchFailed,
    ExitedEarly,
    TimedOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WiseOwlConversationUiResponse {
    Accepted {
        request_id: ConversationRequestId,
    },
    AssistantText {
        request_id: ConversationRequestId,
        text: String,
    },
    AssistantWithEvidence {
        request_id: ConversationRequestId,
        body: String,
        mode: wiseowl_brain::protocol::ConsoleEvidenceMode,
        citations: Vec<wiseowl_brain::protocol::ConsoleCitation>,
        activity: Vec<wiseowl_brain::thinking::Event>,
        explanation: Option<String>,
    },
    AssistantGrounded {
        request_id: ConversationRequestId,
        body: String,
        document_id: String,
        section: String,
    },
    NoRelevantSource {
        request_id: ConversationRequestId,
        text: String,
    },
    ClarificationRequired {
        request_id: ConversationRequestId,
        prompt: String,
        choices: Vec<ClarificationChoice>,
        expires_at_ms: u64,
    },
    ConfirmationRequired {
        request_id: ConversationRequestId,
        prompt: ConfirmationPrompt,
    },
    ActionProgress {
        request_id: ConversationRequestId,
        stage: ActionProgressStage,
        label: String,
    },
    ActionReady {
        request_id: ConversationRequestId,
        label: String,
    },
    ActionFailed {
        request_id: ConversationRequestId,
        kind: ActionFailureKind,
        label: String,
    },
    Cancelled {
        request_id: ConversationRequestId,
        label: String,
    },
    Rejected {
        request_id: ConversationRequestId,
        code: u16,
        message: String,
    },
    SessionInvalidated,
    Unavailable,
}

pub trait ConversationTransport {
    fn enqueue(
        &mut self,
        request: WiseOwlConversationUiRequest,
    ) -> Option<WiseOwlConversationUiResponse> {
        Some(self.submit(request))
    }
    fn submit(&mut self, request: WiseOwlConversationUiRequest) -> WiseOwlConversationUiResponse;

    fn poll(&mut self) -> Option<WiseOwlConversationUiResponse>;
}

/// Production transport boundary. The service endpoint is intentionally the
/// only route the console probes; no planner, executor, launcher, or MemoryDB
/// object is linked into this crate.
#[cfg(not(target_os = "linux"))]
pub struct NativeConversationTransport {
    pending: Vec<WiseOwlConversationUiResponse>,
}

#[cfg(not(target_os = "linux"))]
impl NativeConversationTransport {
    pub fn new() -> Self {
        Self {
            pending: Vec::new(),
        }
    }

    fn queue(&mut self, response: WiseOwlConversationUiResponse) {
        if self.pending.len() < MAX_PENDING_RESPONSES {
            self.pending.push(response);
        }
    }

    fn wire_request(
        request: WiseOwlConversationUiRequest,
    ) -> Result<(ConversationRequestId, ConsoleUiRequestWire), WiseOwlConversationUiResponse> {
        match request {
            WiseOwlConversationUiRequest::SubmitTurn {
                conversation_id,
                session_id,
                request_id,
                locale,
                text,
                runtime_snapshot_generation,
            } => {
                let command = ConsoleUiCommandWire::SubmitTurn {
                    locale: heapless_string(&locale, MAX_TRANSPORT_LOCALE_BYTES)
                        .ok_or_else(|| rejection(request_id, 400, "Invalid locale."))?,
                    text: heapless_string(&text, MAX_TRANSPORT_TEXT_BYTES)
                        .ok_or_else(|| rejection(request_id, 400, "Message is too large."))?,
                };
                Ok((
                    request_id,
                    ConsoleUiRequestWire {
                        conversation_id: conversation_id.0,
                        session_id: session_id.0,
                        request_id: request_id.0,
                        runtime_snapshot_generation,
                        command,
                    },
                ))
            }
            WiseOwlConversationUiRequest::SelectClarification {
                conversation_id,
                session_id,
                request_id,
                candidate_id,
            } => Ok((
                request_id,
                ConsoleUiRequestWire {
                    conversation_id: conversation_id.0,
                    session_id: session_id.0,
                    request_id: request_id.0,
                    runtime_snapshot_generation: 0,
                    command: ConsoleUiCommandWire::SelectClarification { candidate_id },
                },
            )),
            WiseOwlConversationUiRequest::SubmitConfirmation {
                conversation_id,
                session_id,
                request_id,
                approved,
            } => Ok((
                request_id,
                ConsoleUiRequestWire {
                    conversation_id: conversation_id.0,
                    session_id: session_id.0,
                    request_id: request_id.0,
                    runtime_snapshot_generation: 0,
                    command: ConsoleUiCommandWire::SubmitConfirmation { approved },
                },
            )),
            WiseOwlConversationUiRequest::CancelPendingAction {
                conversation_id,
                session_id,
                request_id,
            } => Ok((
                request_id,
                ConsoleUiRequestWire {
                    conversation_id: conversation_id.0,
                    session_id: session_id.0,
                    request_id: request_id.0,
                    runtime_snapshot_generation: 0,
                    command: ConsoleUiCommandWire::CancelPendingAction,
                },
            )),
            WiseOwlConversationUiRequest::QueryConversationState {
                conversation_id,
                session_id,
            } => Ok((
                ConversationRequestId(0),
                ConsoleUiRequestWire {
                    conversation_id: conversation_id.0,
                    session_id: session_id.0,
                    request_id: 0,
                    runtime_snapshot_generation: 0,
                    command: ConsoleUiCommandWire::QueryConversationState,
                },
            )),
        }
    }

    fn send(
        &mut self,
        request_id: ConversationRequestId,
        request: ConsoleUiRequestWire,
    ) -> WiseOwlConversationUiResponse {
        let Some(endpoint) = nameserver_lookup_timeout(BRAIN_ENDPOINT, CONSOLE_UI_TIMEOUT_MS)
        else {
            return WiseOwlConversationUiResponse::Unavailable;
        };
        let body = request.encode();
        if body.len() + BRAIN_IPC_HEADER_LEN > SHM_PAGE_SIZE as usize {
            return rejection(request_id, 413, "Message is too large.");
        }
        let (request_ptr, request_cap) = match shm_alloc() {
            Ok(allocation) => allocation,
            Err(_) => return WiseOwlConversationUiResponse::Unavailable,
        };
        let (response_ptr, response_cap) = match shm_alloc() {
            Ok(allocation) => allocation,
            Err(_) => {
                let _ = shm_free(request_cap);
                return WiseOwlConversationUiResponse::Unavailable;
            }
        };
        let header = BrainIpcHeader {
            protocol_version: wiseowl_brain::native_ipc::NATIVE_PROTOCOL_VERSION,
            operation: BrainOp::ConsoleUi.as_u16(),
            flags: wiseowl_brain::protocol::CONSOLE_UI_CITATION_SET_V1
                | wiseowl_brain::protocol::CONSOLE_UI_RESPONSE_MODES
                | wiseowl_brain::protocol::CONSOLE_UI_THINKING_ACTIVITY
                | wiseowl_brain::protocol::CONSOLE_UI_THINKING_EVIDENCE,
            request_id: request_id.0,
            body_len: body.len() as u32,
            reserved: 0,
        };
        let header_bytes = header.encode();
        unsafe {
            core::ptr::copy_nonoverlapping(
                header_bytes.as_ptr(),
                request_ptr,
                BRAIN_IPC_HEADER_LEN,
            );
            core::ptr::copy_nonoverlapping(
                body.as_ptr(),
                request_ptr.add(BRAIN_IPC_HEADER_LEN),
                body.len(),
            );
        }
        let message = IpcMsg::with_label(BrainOp::ConsoleUi.label())
            .word(0, body.len() as u64)
            .with_cap(0, request_cap)
            .with_cap(1, response_cap);
        let reply = ipc_call_timeout(endpoint, message, CONSOLE_TURN_TIMEOUT_MS);
        let _ = shm_free(request_cap);
        let reply = match reply {
            Ok(reply) => reply,
            Err(_) => {
                let _ = shm_free(response_cap);
                return WiseOwlConversationUiResponse::Unavailable;
            }
        };
        let response = if reply.label == BrainOp::ConsoleUiPayloadReady.label() {
            let _ = shm_free(response_cap);
            fetch_reply(endpoint, &reply, request_id)
        } else {
            let page = unsafe { core::slice::from_raw_parts(response_ptr, SHM_PAGE_SIZE as usize) };
            let response = take_reply_body(&reply, page, request_id, None);
            let _ = shm_free(response_cap);
            response
        };
        let Some(response) = response else {
            return WiseOwlConversationUiResponse::Unavailable;
        };
        if response.request_id() != request_id.0 {
            return rejection(
                request_id,
                409,
                "Conversation response did not match the request.",
            );
        }

        match response {
            ConsoleUiResponseWire::AssistantText { request_id, text } => {
                self.queue(WiseOwlConversationUiResponse::AssistantText {
                    request_id: ConversationRequestId(request_id),
                    text: String::from(text.as_str()),
                });
                WiseOwlConversationUiResponse::Accepted {
                    request_id: ConversationRequestId(request_id),
                }
            }
            ConsoleUiResponseWire::AssistantWithEvidence {
                request_id,
                body,
                mode,
                citations,
                activity,
                explanation,
            } => {
                self.queue(WiseOwlConversationUiResponse::AssistantWithEvidence {
                    request_id: ConversationRequestId(request_id),
                    body,
                    mode,
                    citations,
                    activity,
                    explanation,
                });
                WiseOwlConversationUiResponse::Accepted {
                    request_id: ConversationRequestId(request_id),
                }
            }
            ConsoleUiResponseWire::AssistantGrounded {
                request_id,
                body,
                document_id,
                section,
            } => {
                self.queue(WiseOwlConversationUiResponse::AssistantGrounded {
                    request_id: ConversationRequestId(request_id),
                    body: String::from(body.as_str()),
                    document_id: String::from(document_id.as_str()),
                    section: String::from(section.as_str()),
                });
                WiseOwlConversationUiResponse::Accepted {
                    request_id: ConversationRequestId(request_id),
                }
            }
            ConsoleUiResponseWire::NoRelevantSource { request_id, text } => {
                self.queue(WiseOwlConversationUiResponse::NoRelevantSource {
                    request_id: ConversationRequestId(request_id),
                    text: String::from(text.as_str()),
                });
                WiseOwlConversationUiResponse::Accepted {
                    request_id: ConversationRequestId(request_id),
                }
            }
            ConsoleUiResponseWire::Rejected {
                request_id,
                code,
                message,
            } => WiseOwlConversationUiResponse::Rejected {
                request_id: ConversationRequestId(request_id),
                code,
                message: String::from(message.as_str()),
            },
            ConsoleUiResponseWire::Cancelled { request_id, label } => {
                self.queue(WiseOwlConversationUiResponse::Cancelled {
                    request_id: ConversationRequestId(request_id),
                    label: String::from(label.as_str()),
                });
                WiseOwlConversationUiResponse::Accepted {
                    request_id: ConversationRequestId(request_id),
                }
            }
            ConsoleUiResponseWire::Unavailable { .. } => WiseOwlConversationUiResponse::Unavailable,
        }
    }
}

#[cfg(not(target_os = "linux"))]
impl ConversationTransport for NativeConversationTransport {
    fn submit(&mut self, request: WiseOwlConversationUiRequest) -> WiseOwlConversationUiResponse {
        let (request_id, request) = match Self::wire_request(request) {
            Ok(request) => request,
            Err(response) => return response,
        };
        self.send(request_id, request)
    }

    fn poll(&mut self) -> Option<WiseOwlConversationUiResponse> {
        (!self.pending.is_empty()).then(|| self.pending.remove(0))
    }
}

#[cfg(target_os = "linux")]
use wiseowl_runtime::tokio;

#[cfg(target_os = "linux")]
pub struct HostConversationTransport {
    runtime: tokio::runtime::Runtime,
    pending: Option<tokio::sync::oneshot::Receiver<WiseOwlConversationUiResponse>>,
}

#[cfg(target_os = "linux")]
impl HostConversationTransport {
    pub fn new() -> Self {
        Self {
            runtime: wiseowl_runtime::build().expect("conversation runtime"),
            pending: None,
        }
    }

    async fn send(
        socket: std::path::PathBuf,
        request_id: ConversationRequestId,
        request: ConsoleUiRequestWire,
        flags: u32,
    ) -> WiseOwlConversationUiResponse {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let Ok(mut stream) = tokio::net::UnixStream::connect(socket).await else {
            return WiseOwlConversationUiResponse::Unavailable;
        };
        if !stream
            .peer_cred()
            .is_ok_and(|peer| peer.uid() == wiseowl_platform::effective_uid())
        {
            return WiseOwlConversationUiResponse::Unavailable;
        }
        let body = request.encode();
        let header = BrainIpcHeader {
            protocol_version: wiseowl_brain::native_ipc::NATIVE_PROTOCOL_VERSION,
            operation: BrainOp::ConsoleUi.as_u16(),
            flags,
            request_id: request_id.0,
            body_len: body.len() as u32,
            reserved: 0,
        };
        if stream.write_all(&header.encode()).await.is_err()
            || stream.write_all(&body).await.is_err()
        {
            return WiseOwlConversationUiResponse::Unavailable;
        }
        let mut header_bytes = [0u8; BRAIN_IPC_HEADER_LEN];
        if stream.read_exact(&mut header_bytes).await.is_err() {
            return WiseOwlConversationUiResponse::Unavailable;
        }
        let Ok(reply_header) = BrainIpcHeader::decode(&header_bytes) else {
            return WiseOwlConversationUiResponse::Unavailable;
        };
        if reply_header.operation != BrainOp::Reply.as_u16()
            || reply_header.request_id != request_id.0
            || reply_header.body_len as usize > CONSOLE_UI_MAX_ENCODED_RESPONSE
        {
            return WiseOwlConversationUiResponse::Unavailable;
        }
        let mut response_body = vec![0u8; reply_header.body_len as usize];
        if stream.read_exact(&mut response_body).await.is_err() {
            return WiseOwlConversationUiResponse::Unavailable;
        }
        let Ok((response, used)) = ConsoleUiResponseWire::decode(&response_body) else {
            return WiseOwlConversationUiResponse::Unavailable;
        };
        if used != response_body.len() || response.request_id() != request_id.0 {
            return WiseOwlConversationUiResponse::Unavailable;
        }
        match response {
            ConsoleUiResponseWire::AssistantText { request_id, text } => {
                WiseOwlConversationUiResponse::AssistantText {
                    request_id: ConversationRequestId(request_id),
                    text: String::from(text.as_str()),
                }
            }
            ConsoleUiResponseWire::AssistantWithEvidence {
                request_id,
                body,
                mode,
                citations,
                activity,
                explanation,
            } => WiseOwlConversationUiResponse::AssistantWithEvidence {
                request_id: ConversationRequestId(request_id),
                body,
                mode,
                citations,
                activity,
                explanation,
            },
            ConsoleUiResponseWire::AssistantGrounded {
                request_id,
                body,
                document_id,
                section,
            } => WiseOwlConversationUiResponse::AssistantGrounded {
                request_id: ConversationRequestId(request_id),
                body: String::from(body.as_str()),
                document_id: String::from(document_id.as_str()),
                section: String::from(section.as_str()),
            },
            ConsoleUiResponseWire::NoRelevantSource { request_id, text } => {
                WiseOwlConversationUiResponse::NoRelevantSource {
                    request_id: ConversationRequestId(request_id),
                    text: String::from(text.as_str()),
                }
            }
            ConsoleUiResponseWire::Rejected {
                request_id,
                code,
                message,
            } => WiseOwlConversationUiResponse::Rejected {
                request_id: ConversationRequestId(request_id),
                code,
                message: String::from(message.as_str()),
            },
            ConsoleUiResponseWire::Cancelled { request_id, label } => {
                WiseOwlConversationUiResponse::Cancelled {
                    request_id: ConversationRequestId(request_id),
                    label: String::from(label.as_str()),
                }
            }
            ConsoleUiResponseWire::Unavailable { .. } => WiseOwlConversationUiResponse::Unavailable,
        }
    }
}

#[cfg(target_os = "linux")]
impl ConversationTransport for HostConversationTransport {
    fn submit(&mut self, _: WiseOwlConversationUiRequest) -> WiseOwlConversationUiResponse {
        // Interactive action challenges are unavailable on this endpoint.
        WiseOwlConversationUiResponse::Unavailable
    }

    fn enqueue(
        &mut self,
        request: WiseOwlConversationUiRequest,
    ) -> Option<WiseOwlConversationUiResponse> {
        if self.pending.is_some() {
            return Some(WiseOwlConversationUiResponse::Unavailable);
        }
        let (request_id, request) = match request {
            WiseOwlConversationUiRequest::SubmitTurn {
                conversation_id,
                session_id,
                request_id,
                locale,
                text,
                runtime_snapshot_generation,
            } => {
                let Some(locale) = heapless_string(&locale, MAX_TRANSPORT_LOCALE_BYTES) else {
                    return Some(rejection(request_id, 400, "Invalid locale."));
                };
                let Some(text) = heapless_string(&text, MAX_TRANSPORT_TEXT_BYTES) else {
                    return Some(rejection(request_id, 400, "Message is too large."));
                };
                (
                    request_id,
                    ConsoleUiRequestWire {
                        conversation_id: conversation_id.0,
                        session_id: session_id.0,
                        request_id: request_id.0,
                        runtime_snapshot_generation,
                        command: ConsoleUiCommandWire::SubmitTurn { locale, text },
                    },
                )
            }
            WiseOwlConversationUiRequest::QueryConversationState {
                conversation_id,
                session_id,
            } => (
                ConversationRequestId(0),
                ConsoleUiRequestWire {
                    conversation_id: conversation_id.0,
                    session_id: session_id.0,
                    request_id: 0,
                    runtime_snapshot_generation: 0,
                    command: ConsoleUiCommandWire::QueryConversationState,
                },
            ),
            _ => {
                return Some(WiseOwlConversationUiResponse::Rejected {
                    request_id: ConversationRequestId(0),
                    code: 501,
                    message: String::from("Conversational actions are not available yet."),
                })
            }
        };
        let socket = std::env::var_os("WISEOWL_BRAIN_SOCKET")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| wiseowl_platform::WiseOwlPaths::from_env().socket("brain"));
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending = Some(rx);
        self.runtime.spawn(async move {
            let response = tokio::time::timeout(
                std::time::Duration::from_secs(8),
                Self::send(
                    socket,
                    request_id,
                    request,
                    wiseowl_brain::protocol::CONSOLE_UI_CITATION_SET_V1
                        | wiseowl_brain::protocol::CONSOLE_UI_RESPONSE_MODES
                        | wiseowl_brain::protocol::CONSOLE_UI_THINKING_ACTIVITY
                        | wiseowl_brain::protocol::CONSOLE_UI_THINKING_EVIDENCE,
                ),
            )
            .await
            .unwrap_or(WiseOwlConversationUiResponse::Unavailable);
            let _ = tx.send(response);
        });
        None
    }

    fn poll(&mut self) -> Option<WiseOwlConversationUiResponse> {
        let response = match self.pending.as_mut()?.try_recv() {
            Ok(reply) => reply,
            Err(tokio::sync::oneshot::error::TryRecvError::Empty) => return None,
            Err(_) => WiseOwlConversationUiResponse::Unavailable,
        };
        self.pending = None;
        Some(response)
    }
}

#[cfg(target_os = "linux")]
pub type DefaultConversationTransport = HostConversationTransport;
#[cfg(not(target_os = "linux"))]
pub type DefaultConversationTransport = crate::worker::Worker;

fn heapless_string<const N: usize>(text: &str, max_len: usize) -> Option<heapless::String<N>> {
    if text.len() > max_len {
        return None;
    }
    heapless::String::try_from(text).ok()
}

fn rejection(
    request_id: ConversationRequestId,
    code: u16,
    message: &str,
) -> WiseOwlConversationUiResponse {
    WiseOwlConversationUiResponse::Rejected {
        request_id,
        code,
        message: String::from(message),
    }
}

#[cfg(all(not(test), not(target_os = "linux")))]
fn fetch_reply(
    endpoint: sunlight_ipc::CapabilityToken,
    offer: &IpcMsg,
    request_id: ConversationRequestId,
) -> Option<ConsoleUiResponseWire> {
    let len = usize::try_from(offer.words[0]).ok()?;
    let response_id = offer.words[2];
    let capacity = BRAIN_IPC_HEADER_LEN.checked_add(len)?;
    if offer.word_count != 3
        || offer.cap_count != 0
        || offer.words[1] != request_id.0
        || response_id == 0
        || len > CONSOLE_UI_MAX_ENCODED_RESPONSE
        || capacity <= SHM_PAGE_SIZE as usize
    {
        return None;
    }
    let (ptr, cap) = shm_create(capacity, 0).ok()?;
    let call = IpcMsg::with_label(BrainOp::ConsoleUiFetch.label())
        .word(0, request_id.0)
        .word(1, response_id)
        .with_cap(0, cap);
    let response = ipc_call_timeout(endpoint, call, CONSOLE_UI_TIMEOUT_MS)
        .ok()
        .and_then(|reply| {
            if reply.words[0] != offer.words[0] {
                return None;
            }
            let page = unsafe { core::slice::from_raw_parts(ptr, capacity) };
            take_reply_body(&reply, page, request_id, Some(response_id))
        });
    let _ = shm_free(cap);
    response
}

#[cfg(any(test, not(target_os = "linux")))]
fn take_reply_body(
    reply: &IpcMsg,
    page: &[u8],
    request_id: ConversationRequestId,
    response_id: Option<u64>,
) -> Option<ConsoleUiResponseWire> {
    if reply.label != BrainOp::Reply.label()
        || reply.cap_count != 0
        || reply.word_count != if response_id.is_some() { 2 } else { 1 }
        || response_id.is_some_and(|id| id != reply.words[1])
    {
        return None;
    }
    let header = BrainIpcHeader::decode(page).ok()?;
    if header.operation != BrainOp::Reply.as_u16()
        || header.request_id != request_id.0
        || header.body_len as u64 != reply.words[0]
    {
        return None;
    }
    let body_end = BRAIN_IPC_HEADER_LEN.checked_add(header.body_len as usize)?;
    let (response, _) =
        ConsoleUiResponseWire::decode(page.get(BRAIN_IPC_HEADER_LEN..body_end)?).ok()?;
    (response.request_id() == request_id.0).then_some(response)
}

#[cfg(test)]
mod native_reply_tests {
    use super::*;
    use wiseowl_brain::protocol::{
        CONSOLE_UI_MAX_ENCODED_RESPONSE, CONSOLE_UI_MAX_RESPONSE_TEXT_BYTES,
    };

    fn frame(response: &ConsoleUiResponseWire) -> (Vec<u8>, IpcMsg) {
        let body = response.encode();
        let header = BrainIpcHeader {
            protocol_version: wiseowl_brain::native_ipc::NATIVE_PROTOCOL_VERSION,
            operation: BrainOp::Reply.as_u16(),
            flags: 0,
            request_id: response.request_id(),
            body_len: body.len() as u32,
            reserved: 0,
        };
        let mut frame = header.encode().to_vec();
        frame.extend_from_slice(&body);
        (
            frame,
            IpcMsg::with_label(BrainOp::Reply.label()).word(0, body.len() as u64),
        )
    }

    #[test]
    fn complete_response_preserves_fixture_bytes_and_references() {
        for size in [128, 511, 512, 513, 1024, 4096, 16384, 65536] {
            let code = "\n```rust\nlet text = \"سلام Wise Owl 🦉\";\n```\n";
            let mut original = "A".repeat(size - code.len());
            original.push_str(code);
            let response =
                ConsoleUiResponseWire::assistant_grounded(17, &original, "FIXTURE", "Unicode");
            let (page, reply) = frame(&response);
            let (reply, response_id) = if page.len() > SHM_PAGE_SIZE as usize {
                (reply.word(1, 21), Some(21))
            } else {
                (reply, None)
            };
            let decoded = take_reply_body(&reply, &page, ConversationRequestId(17), response_id);
            assert_eq!(decoded, Some(response));
            let Some(ConsoleUiResponseWire::AssistantGrounded { body, .. }) = decoded else {
                panic!("expected grounded fixture");
            };
            assert_eq!(body.as_bytes(), original.as_bytes());
        }
    }

    #[test]
    fn maximum_frame_and_oversize_rejection() {
        let text = "a".repeat(CONSOLE_UI_MAX_RESPONSE_TEXT_BYTES);
        let document = "d".repeat(96);
        let heading = "h".repeat(160);
        let response = ConsoleUiResponseWire::assistant_grounded(17, &text, &document, &heading);
        let (page, reply) = frame(&response);
        assert_eq!(
            page.len(),
            BRAIN_IPC_HEADER_LEN + CONSOLE_UI_MAX_ENCODED_RESPONSE
        );
        assert_eq!(
            take_reply_body(
                &reply.word(1, 29),
                &page,
                ConversationRequestId(17),
                Some(29)
            ),
            Some(response),
        );
        let oversize = ConsoleUiResponseWire::assistant_text(17, &(text + "!"));
        assert!(matches!(
            oversize,
            ConsoleUiResponseWire::Rejected { code: 413, .. }
        ));
    }

    #[test]
    fn rejects_interrupted_invalid_and_stale_frames() {
        let response = ConsoleUiResponseWire::assistant_text(17, "English فارسی 🦉");
        let (mut page, reply) = frame(&response);
        assert!(take_reply_body(&reply, &page, ConversationRequestId(18), None).is_none());
        let reply = reply.word(1, 37);
        assert!(take_reply_body(&reply, &page, ConversationRequestId(17), Some(38)).is_none());
        assert!(take_reply_body(
            &reply,
            &page[..page.len() - 1],
            ConversationRequestId(17),
            Some(37)
        )
        .is_none());
        *page.last_mut().unwrap() = 0xff;
        assert!(take_reply_body(&reply, &page, ConversationRequestId(17), Some(37)).is_none());
    }
}

#[cfg(any(test, feature = "conversation-v1-test"))]
pub struct FakeConversationTransport {
    pending: Vec<WiseOwlConversationUiResponse>,
    available: bool,
}

#[cfg(any(test, feature = "conversation-v1-test"))]
impl FakeConversationTransport {
    pub const fn new() -> Self {
        Self {
            pending: Vec::new(),
            available: true,
        }
    }

    pub fn offline(mut self) -> Self {
        self.available = false;
        self
    }

    fn queue(&mut self, response: WiseOwlConversationUiResponse) {
        if self.pending.len() < 16 {
            self.pending.push(response);
        }
    }

    fn response_text(text: &str) -> String {
        String::from(text)
    }
}

#[cfg(any(test, feature = "conversation-v1-test"))]
impl Default for FakeConversationTransport {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(any(test, feature = "conversation-v1-test"))]
impl ConversationTransport for FakeConversationTransport {
    fn submit(&mut self, request: WiseOwlConversationUiRequest) -> WiseOwlConversationUiResponse {
        if !self.available {
            return WiseOwlConversationUiResponse::Unavailable;
        }

        match request {
            WiseOwlConversationUiRequest::SubmitTurn {
                request_id, text, ..
            } => {
                let normalized = text.to_ascii_lowercase();
                if normalized.contains("offline") {
                    self.available = false;
                    self.queue(WiseOwlConversationUiResponse::Unavailable);
                } else if normalized.contains("unsupported") {
                    self.queue(WiseOwlConversationUiResponse::NoRelevantSource {
                        request_id,
                        text: Self::response_text(
                            "I found no relevant qualified source for that question.",
                        ),
                    });
                } else if normalized.contains("settings") || text.contains("تنظیمات") {
                    self.queue(WiseOwlConversationUiResponse::ClarificationRequired {
                        request_id,
                        prompt: Self::response_text("Which settings page should I open?"),
                        choices: Vec::from([
                            ClarificationChoice {
                                candidate_id: 41,
                                label: Self::response_text("Display Settings"),
                            },
                            ClarificationChoice {
                                candidate_id: 42,
                                label: Self::response_text("Network Settings"),
                            },
                        ]),
                        expires_at_ms: now_millis().saturating_add(30_000),
                    });
                } else if normalized.contains("confirm") {
                    self.queue(WiseOwlConversationUiResponse::ConfirmationRequired {
                        request_id,
                        prompt: ConfirmationPrompt {
                            description: Self::response_text("Open Calculator"),
                            target: Self::response_text("Calculator"),
                            reason: Self::response_text("This action opens an application."),
                            requirement: ConfirmationRequirement::Soft,
                            expires_at_ms: now_millis().saturating_add(30_000),
                        },
                    });
                } else if normalized.contains("timeout") {
                    self.queue(WiseOwlConversationUiResponse::ActionProgress {
                        request_id,
                        stage: ActionProgressStage::LaunchAccepted,
                        label: Self::response_text("Opening Display Settings…"),
                    });
                    self.queue(WiseOwlConversationUiResponse::ActionProgress {
                        request_id,
                        stage: ActionProgressStage::WaitingForReadiness,
                        label: Self::response_text("Waiting for application readiness…"),
                    });
                    self.queue(WiseOwlConversationUiResponse::ActionFailed {
                        request_id,
                        kind: ActionFailureKind::TimedOut,
                        label: Self::response_text(
                            "Display Settings did not become ready in time.",
                        ),
                    });
                } else {
                    self.queue(WiseOwlConversationUiResponse::AssistantText {
                        request_id,
                        text: Self::response_text("I understood your request."),
                    });
                }
                WiseOwlConversationUiResponse::Accepted { request_id }
            }
            WiseOwlConversationUiRequest::SelectClarification {
                request_id,
                candidate_id,
                ..
            } => {
                if candidate_id != 41 && candidate_id != 42 {
                    return WiseOwlConversationUiResponse::Rejected {
                        request_id,
                        code: 1002,
                        message: Self::response_text(
                            "That clarification choice is no longer available.",
                        ),
                    };
                }
                self.queue(WiseOwlConversationUiResponse::ActionProgress {
                    request_id,
                    stage: ActionProgressStage::LaunchAccepted,
                    label: Self::response_text("Opening Display Settings…"),
                });
                self.queue(WiseOwlConversationUiResponse::ActionProgress {
                    request_id,
                    stage: ActionProgressStage::WaitingForReadiness,
                    label: Self::response_text("Waiting for application readiness…"),
                });
                self.queue(WiseOwlConversationUiResponse::ActionReady {
                    request_id,
                    label: Self::response_text("Display Settings is ready."),
                });
                WiseOwlConversationUiResponse::Accepted { request_id }
            }
            WiseOwlConversationUiRequest::SubmitConfirmation {
                request_id,
                approved,
                ..
            } => {
                if !approved {
                    self.queue(WiseOwlConversationUiResponse::Cancelled {
                        request_id,
                        label: Self::response_text("Action cancelled."),
                    });
                } else {
                    self.queue(WiseOwlConversationUiResponse::ActionProgress {
                        request_id,
                        stage: ActionProgressStage::ConfirmationApproved,
                        label: Self::response_text("Confirmation approved."),
                    });
                    self.queue(WiseOwlConversationUiResponse::ActionReady {
                        request_id,
                        label: Self::response_text("Calculator is ready."),
                    });
                }
                WiseOwlConversationUiResponse::Accepted { request_id }
            }
            WiseOwlConversationUiRequest::CancelPendingAction { request_id, .. } => {
                self.queue(WiseOwlConversationUiResponse::Cancelled {
                    request_id,
                    label: Self::response_text("Action cancelled."),
                });
                WiseOwlConversationUiResponse::Accepted { request_id }
            }
            WiseOwlConversationUiRequest::QueryConversationState { .. } => {
                WiseOwlConversationUiResponse::Accepted {
                    request_id: ConversationRequestId(0),
                }
            }
        }
    }

    fn poll(&mut self) -> Option<WiseOwlConversationUiResponse> {
        (!self.pending.is_empty()).then(|| self.pending.remove(0))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod host_tests;
