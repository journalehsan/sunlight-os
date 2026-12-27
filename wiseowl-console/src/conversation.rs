use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

#[cfg(all(not(test), not(target_os = "linux")))]
use sunlight_ipc::monotonic_millis;
use sunlight_ui::{
    widgets::{
        Button, ButtonState, ConversationBubble, ConversationBubbleKind, TextBuffer, TextEditor,
        TextEditorState,
    },
    Canvas, Event, Point, Rect, Theme, VecText,
};
#[cfg(all(not(test), target_os = "linux"))]
use wiseowl_platform::monotonic_ms as monotonic_millis;

use crate::transport::{
    ActionFailureKind, ActionProgressStage, ClarificationChoice, ConfirmationPrompt,
    ConfirmationRequirement, ConversationId, ConversationRequestId, ConversationTransport,
    DefaultConversationTransport, SessionId, WiseOwlConversationUiRequest,
    WiseOwlConversationUiResponse, MAX_TRANSPORT_CHOICES, MAX_TRANSPORT_TEXT_BYTES,
};
use crate::ui::{FONT_UI_MEDIUM, FONT_UI_SMALL};

pub const MAX_INPUT_BYTES: usize = MAX_TRANSPORT_TEXT_BYTES;
pub const MAX_INPUT_SCALARS: usize = 2048;
pub const MAX_VISIBLE_MESSAGES: usize = 128;
const MAX_UI_AUDIT_EVENTS: usize = 96;
const KEY_E: u8 = 0x12;
const KEY_ENTER: u8 = 0x1C;
const KEY_LEFT: u8 = 0x4B;
const KEY_RIGHT: u8 = 0x4D;
const KEY_PAGE_UP: u8 = 0x49;
const KEY_PAGE_DOWN: u8 = 0x51;

#[cfg(test)]
fn now_millis() -> u64 {
    0
}

#[cfg(not(test))]
fn now_millis() -> u64 {
    monotonic_millis()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSubmissionState {
    Idle,
    Validating,
    Sending,
    AwaitingResponse,
    AwaitingClarification,
    AwaitingConfirmation,
    AwaitingExternalDraft,
    AwaitingOutcome,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextDirection {
    Ltr,
    Rtl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAuditKind {
    InputFocused,
    SubmissionAttempted,
    SubmissionAccepted,
    SubmissionRejected,
    ClarificationSelected,
    ExternalDraftCopied,
    ExternalDraftCancelled,
    ConfirmationSubmitted,
    CancellationSubmitted,
    TypedEventReceived,
    MalformedEventRejected,
    SessionInvalidated,
    ConnectionLost,
    ConnectionRestored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedactedUiAuditEvent {
    pub kind: UiAuditKind,
    pub request_id: Option<ConversationRequestId>,
    pub text_len: u16,
}

#[derive(Debug, Clone)]
pub enum Message {
    User {
        request_id: ConversationRequestId,
        text: String,
    },
    Assistant(String),
    AssistantGrounded {
        body: String,
        citation: String,
        explanation: Option<String>,
    },
    SystemStatus(String),
    ActionResult(String),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct ActionProgressData {
    pub request_id: ConversationRequestId,
    pub stage: ActionProgressStage,
    pub label: String,
}

#[derive(Debug, Clone)]
enum PendingInteractionView {
    Clarification {
        request_id: ConversationRequestId,
        prompt: String,
        choices: Vec<ClarificationChoice>,
        expires_at_ms: u64,
        submitting: bool,
    },
    Confirmation {
        request_id: ConversationRequestId,
        prompt: ConfirmationPrompt,
        submitting: bool,
    },
    ExternalDraft {
        request_id: ConversationRequestId,
    },
}

#[derive(Debug, Clone, Copy)]
enum CardAction {
    Clarification(u64),
    Confirm,
    Cancel,
    CopyExternalPrompt,
    CancelExternalDraft,
}

pub struct ConversationPage {
    messages: Vec<Message>,
    input: crate::composer::Composer,
    pub activity: crate::activity::Activity,
    transcript: crate::transcript::Transcript,
    strip: Rect,
    history: Rect,
    inflight: Option<(ConversationRequestId, String)>,
    transport: Box<dyn ConversationTransport>,
    conversation_id: ConversationId,
    session_id: Option<SessionId>,
    app_instance_id: u32,
    submission_sequence: u32,
    submission_state: ChatSubmissionState,
    pending_card: Option<PendingInteractionView>,
    external_prompt: Option<TextBuffer>,
    external_editor: TextEditorState,
    external_editor_rect: Rect,
    current_action: Option<ActionProgressData>,
    send_rect: Rect,
    card_actions: Vec<(Rect, CardAction)>,
    scroll_offset: usize,
    auto_scroll: bool,
    new_messages_pending: bool,
    offline: bool,
    status: Option<String>,
    seen_events: Vec<(ConversationRequestId, u8)>,
    audit: Vec<RedactedUiAuditEvent>,
}

impl ConversationPage {
    pub fn new() -> Self {
        Self::new_with_transport(Box::new(DefaultConversationTransport::new()))
    }

    pub fn new_with_transport(transport: Box<dyn ConversationTransport>) -> Self {
        Self {
            messages: Vec::new(),
            input: crate::composer::Composer::new(),
            activity: Default::default(),
            transcript: Default::default(),
            strip: Rect::new(0, 0, 0, 0),
            history: Rect::new(0, 0, 0, 0),
            inflight: None,
            transport,
            conversation_id: ConversationId(now_millis().max(1)),
            #[cfg(any(test, not(target_os = "linux")))]
            session_id: Some(SessionId(1)),
            #[cfg(all(not(test), target_os = "linux"))]
            session_id: Some(SessionId(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos() as u64,
            )),
            app_instance_id: now_millis() as u32 ^ 0x5749_5345,
            submission_sequence: 0,
            submission_state: ChatSubmissionState::Idle,
            pending_card: None,
            external_prompt: None,
            external_editor: TextEditorState::new(),
            external_editor_rect: Rect::new(0, 0, 0, 0),
            current_action: None,
            send_rect: Rect::new(0, 0, 0, 0),
            card_actions: Vec::new(),
            scroll_offset: 0,
            auto_scroll: true,
            new_messages_pending: false,
            offline: false,
            status: None,
            seen_events: Vec::new(),
            audit: Vec::new(),
        }
    }

    pub fn busy(&self) -> bool {
        matches!(
            self.submission_state,
            ChatSubmissionState::Sending
                | ChatSubmissionState::AwaitingResponse
                | ChatSubmissionState::AwaitingOutcome
        )
    }
    pub fn health(&self) -> &'static str {
        if self.session_id.is_none() {
            "Session ended"
        } else if self.offline {
            "Brain unavailable · Retry by sending again"
        } else if self.busy() {
            "Waiting for Brain"
        } else if self.submission_sequence == 0 {
            "No requests yet"
        } else {
            "Last exchange reached Brain"
        }
    }
    pub fn new_chat(&mut self) {
        if self.busy() || self.pending_card.is_some() {
            self.status = Some("Finish the current request first.".into());
            return;
        }
        self.messages.clear();
        self.transcript = Default::default();
        self.activity = Default::default();
        self.status = None;
        self.auto_scroll = true;
        self.new_messages_pending = false;
        self.conversation_id.0 += 1;
    }
    pub fn draw(&mut self, c: &mut Canvas, t: &Theme, r: Rect) {
        self.strip = Rect::new(r.x, r.y, r.w, self.activity.height().min(r.h / 3));
        self.activity.draw(c, t, self.strip, false);
        use sunlight_icons::{Provider, Symbol};
        if r.w > 530 {
            FONT_UI_SMALL.draw_vcenter(c, "Local Brain", r.right() - 200, r.y, 26, t.text_dim);
        }
        if self.activity.has_explanation && r.w > 370 {
            FONT_UI_SMALL.draw_vcenter(c, "Details", r.right() - 70, r.y, 26, t.text_dim);
        }
        (if self.activity.expanded {
            Symbol::Collapse
        } else {
            Symbol::Expand
        })
        .draw(
            c,
            Provider::Tabler,
            Rect::new(r.right() - 20, r.y + 5, 16, 16),
            t.text_dim,
        );
        c.hline(r.x, self.strip.bottom() + 3, r.w, t.border);
        let h = self.input.height(r.w - 76).min(r.h / 2);
        self.send_rect = Rect::new(r.right() - 68, r.bottom() - h as i32, 68, h);
        self.input.rect = Rect::new(r.x, r.bottom() - h as i32, r.w - 76, h);
        let y = self.strip.bottom() + 12;
        let mut bottom = if self.external_draft_active() {
            r.bottom() - 24
        } else {
            self.input.rect.y - 26
        };
        self.card_actions.clear();
        if let Some(card) = &self.pending_card {
            let height = match card {
                PendingInteractionView::ExternalDraft { .. } => 202,
                PendingInteractionView::Clarification { choices, .. } => {
                    70 + choices.len() as i32 * 30
                }
                _ => 100,
            };
            bottom = (bottom - height).max(y);
            self.draw_pending_card(c, t, r, bottom, r.w);
        }
        self.history = Rect::new(r.x, y, r.w, (bottom - y).max(0) as u32);
        self.transcript.draw(
            c,
            t,
            self.history,
            &self.messages,
            &mut self.scroll_offset,
            self.auto_scroll,
            self.activity.expanded,
        );
        if self.external_draft_active() {
            if let Some(msg) = &self.status {
                FONT_UI_SMALL.draw(c, msg, r.x + 6, r.bottom() - 20, t.text_dim);
            }
            return;
        }
        self.input.draw(c, t);
        let enabled = self.can_submit() || (self.offline && valid_input(self.input.value()));
        c.fill_rounded_rect(
            self.send_rect,
            9,
            if enabled { t.accent } else { t.panel_alt },
        );
        FONT_UI_MEDIUM.draw_vcenter(
            c,
            if self.offline { "Retry" } else { "Send" },
            self.send_rect.x + 14,
            self.send_rect.y,
            h,
            if enabled {
                t.text_on_accent
            } else {
                t.text_dim
            },
        );
        let msg = if self.new_messages_pending {
            "New messages below"
        } else {
            self.status
                .as_deref()
                .unwrap_or("Shift + Enter for a new line")
        };
        FONT_UI_SMALL.draw(
            c,
            msg,
            r.x + 5,
            self.input.rect.y - 22,
            if self.offline { t.warn } else { t.text_dim },
        );
    }
    fn copy(&mut self, s: &str) -> bool {
        self.status = Some(
            if sunlight_ui::clipboard::set_text_from(b"wiseowl", s).is_ok() {
                "Copied"
            } else {
                "Clipboard unavailable"
            }
            .into(),
        );
        true
    }
    pub fn update(&mut self, mut event: Event) -> bool {
        if self.inflight.is_some() && !matches!(event, Event::Tick) && self.poll_transport() {
            // Also collect a completed reply during sustained keyboard or pointer input.
            self.update(event);
            return true;
        }
        if matches!(event, Event::Tick) {
            let expired = self.expire_pending_card();
            return self.poll_transport() || expired;
        }
        match event {
            Event::MouseWheel { x, y, delta } if self.history.contains(Point::new(x, y)) => {
                return self.scroll_by(delta.signum() as isize * 3)
            }
            Event::MouseDown { x, y, button: 0 } if self.history.contains(Point::new(x, y)) => {
                if let Some(s) =
                    self.transcript
                        .press(Point::new(x, y), self.history, self.scroll_offset, false)
                {
                    return self.copy(&s);
                }
                return true;
            }
            Event::MouseMove { x, y } if self.transcript.dragging() => {
                self.transcript
                    .press(Point::new(x, y), self.history, self.scroll_offset, true);
                return true;
            }
            Event::MouseUp { .. } | Event::FocusChanged { .. } => self.transcript.release(),
            Event::Click { x, y } => {
                let p = Point::new(x, y);
                self.transcript.release();
                if self.strip.contains(p) {
                    self.activity.expanded = !self.activity.expanded;
                    return true;
                }
                if self.history.contains(p) {
                    return false;
                }
                if self.handle_card_click(p) {
                    return true;
                }
                if !self.external_draft_active() && self.send_rect.contains(p) {
                    self.submit_input();
                    return true;
                }
                self.transcript.clear();
            }
            Event::KeyPress {
                keycode: 0x2e,
                ctrl: true,
                pressed: true,
                ..
            } => {
                if let Some(s) = self.transcript.selected() {
                    return self.copy(&s);
                }
            }
            Event::KeyPress {
                keycode: KEY_E,
                alt: false,
                ctrl: true,
                shift: true,
                pressed: true,
                ..
            } => {
                self.activity.expanded = !self.activity.expanded;
                return true;
            }
            Event::KeyPress {
                keycode: key @ (KEY_LEFT | KEY_RIGHT),
                alt: true,
                pressed: true,
                ..
            } => {
                return self
                    .transcript
                    .scroll_table(self.scroll_offset, if key == KEY_LEFT { -48 } else { 48 })
            }
            Event::KeyPress {
                keycode: KEY_PAGE_UP,
                pressed: true,
                ..
            } => return self.scroll_by(-8),
            Event::KeyPress {
                keycode: KEY_PAGE_DOWN,
                pressed: true,
                ..
            } => return self.scroll_by(8),
            Event::KeyPress {
                keycode: 0x0e,
                pressed: true,
                ..
            } => event = Event::Key('\u{8}'),
            Event::KeyPress {
                keycode: KEY_ENTER,
                pressed: true,
                shift,
                ..
            } => {
                if !shift && self.input.active && !self.external_draft_active() {
                    self.submit_input();
                    return true;
                }
                event = Event::Key('\n')
            }
            Event::Key('\n' | '\r') if self.input.active && !self.external_draft_active() => {
                self.submit_input();
                return true;
            }
            _ => {}
        }
        if self.external_draft_active() {
            if matches!(
                event,
                Event::KeyPress {
                    keycode: 1,
                    pressed: true,
                    ..
                }
            ) {
                return self.cancel_external_draft();
            }
            if let Some(prompt) = self.external_prompt.as_mut() {
                let r =
                    TextEditor::new(self.external_editor_rect, prompt, &mut self.external_editor)
                        .with_font(&FONT_UI_SMALL)
                        .update(event);
                return r.consumed || r.changed || r.selection_changed;
            }
        }
        if matches!(
            event,
            Event::MouseMove { .. } | Event::MouseUp { .. } | Event::PointerOwnership { .. }
        ) {
            return self.input.update(event);
        }
        let previous = String::from(self.input.value());
        let changed = self.input.update(event);
        if self.input.value().len() > MAX_INPUT_BYTES
            || self.input.value().chars().count() > MAX_INPUT_SCALARS
        {
            self.input.set_text(&previous);
            self.status = Some("Message is too long.".into());
            return true;
        }
        if self.input.value() != previous {
            self.transcript.clear();
            self.status = None
        }
        changed
    }
    pub fn invalidate_session(&mut self) {
        self.session_id = None;
        self.pending_card = None;
        self.external_prompt = None;
        self.external_editor = TextEditorState::new();
        self.current_action = None;
        self.input.set_text("");
        self.messages.clear();
        self.transcript = Default::default();
        self.inflight = None;
        self.submission_state = ChatSubmissionState::Failed;
        self.status = Some(String::from("Your session has ended."));
        self.push_message(Message::SystemStatus(String::from("Session ended.")));
        self.record_audit(UiAuditKind::SessionInvalidated, None, 0);
    }

    pub fn input_text(&self) -> &str {
        self.input.value()
    }

    pub fn input_direction(&self) -> TextDirection {
        direction_for_text(self.input.value())
    }

    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    pub fn submission_state(&self) -> ChatSubmissionState {
        self.submission_state
    }

    pub fn audit_events(&self) -> &[RedactedUiAuditEvent] {
        &self.audit
    }

    pub fn has_pending_interaction(&self) -> bool {
        self.pending_card.is_some()
    }

    fn draw_pending_card(
        &mut self,
        canvas: &mut Canvas,
        theme: &Theme,
        rect: Rect,
        mut y: i32,
        width: u32,
    ) {
        let Some(card) = self.pending_card.clone() else {
            return;
        };
        match &card {
            PendingInteractionView::Clarification {
                prompt,
                choices,
                submitting,
                ..
            } => {
                ConversationBubble::new(
                    Rect::new(rect.x, y, width, 30),
                    prompt,
                    ConversationBubbleKind::Clarification,
                )
                .with_font(&FONT_UI_SMALL)
                .draw(canvas, theme);
                y += 36;
                for choice in choices {
                    let action_rect = Rect::new(rect.x + 8, y, width.saturating_sub(16), 26);
                    Button::secondary(action_rect, &choice.label)
                        .with_font(&FONT_UI_SMALL)
                        .with_state(if *submitting {
                            ButtonState::Disabled
                        } else {
                            ButtonState::Normal
                        })
                        .draw(canvas, theme);
                    self.card_actions
                        .push((action_rect, CardAction::Clarification(choice.candidate_id)));
                    y += 30;
                }
                self.draw_cancel_button(canvas, theme, rect.x + 8, y, *submitting);
            }
            PendingInteractionView::Confirmation {
                prompt, submitting, ..
            } => {
                ConversationBubble::new(
                    Rect::new(rect.x, y, width, ConversationBubble::DETAIL_HEIGHT),
                    &prompt.description,
                    ConversationBubbleKind::Confirmation,
                )
                .with_detail(&prompt.reason)
                .with_font(&FONT_UI_SMALL)
                .draw(canvas, theme);
                y += ConversationBubble::DETAIL_HEIGHT as i32 + 6;
                let can_confirm =
                    matches!(prompt.requirement, ConfirmationRequirement::Soft) && !*submitting;
                let confirm = Rect::new(rect.x + 8, y, 86, 26);
                Button::new(
                    confirm,
                    if can_confirm {
                        "Confirm"
                    } else {
                        "Trusted proof"
                    },
                )
                .with_font(&FONT_UI_SMALL)
                .with_state(if can_confirm {
                    ButtonState::Normal
                } else {
                    ButtonState::Disabled
                })
                .draw(canvas, theme);
                if can_confirm {
                    self.card_actions.push((confirm, CardAction::Confirm));
                }
                self.draw_cancel_button(canvas, theme, confirm.right() + 6, y, *submitting);
            }
            PendingInteractionView::ExternalDraft { .. } => {
                ConversationBubble::new(
                    Rect::new(rect.x, y, width, 30),
                    "Ask an external assistant (draft and copy)",
                    ConversationBubbleKind::Clarification,
                )
                .with_font(&FONT_UI_SMALL)
                .draw(canvas, theme);
                y += 34;
                FONT_UI_SMALL.draw(
                    canvas,
                    "Destination: no text-only provider is configured",
                    rect.x,
                    y,
                    theme.text_dim,
                );
                y += 18;
                let editor_rect = Rect::new(rect.x, y, width, 112);
                self.external_editor_rect = editor_rect;
                if let Some(prompt) = self.external_prompt.as_mut() {
                    TextEditor::new(editor_rect, prompt, &mut self.external_editor)
                        .with_font(&FONT_UI_SMALL)
                        .with_clipboard_source(b"wiseowl-external-draft")
                        .draw(canvas, theme);
                }
                y += editor_rect.h as i32 + 6;
                let copy = Rect::new(rect.x + 8, y, 104, 26);
                Button::new(copy, "Copy prompt")
                    .with_font(&FONT_UI_SMALL)
                    .with_state(ButtonState::Normal)
                    .draw(canvas, theme);
                self.card_actions
                    .push((copy, CardAction::CopyExternalPrompt));
                self.draw_external_cancel_button(canvas, theme, copy.right() + 6, y);
            }
        }
    }

    fn draw_external_cancel_button(&mut self, canvas: &mut Canvas, theme: &Theme, x: i32, y: i32) {
        let cancel = Rect::new(x, y, 76, 26);
        Button::secondary(cancel, "Cancel")
            .with_font(&FONT_UI_SMALL)
            .with_state(ButtonState::Normal)
            .draw(canvas, theme);
        self.card_actions
            .push((cancel, CardAction::CancelExternalDraft));
    }

    fn draw_cancel_button(
        &mut self,
        canvas: &mut Canvas,
        theme: &Theme,
        x: i32,
        y: i32,
        submitting: bool,
    ) {
        let cancel = Rect::new(x, y, 76, 26);
        Button::secondary(cancel, "Cancel")
            .with_font(&FONT_UI_SMALL)
            .with_state(if submitting {
                ButtonState::Disabled
            } else {
                ButtonState::Normal
            })
            .draw(canvas, theme);
        if !submitting {
            self.card_actions.push((cancel, CardAction::Cancel));
        }
    }

    fn handle_card_click(&mut self, point: Point) -> bool {
        let action = self
            .card_actions
            .iter()
            .find_map(|(rect, action)| rect.contains(point).then_some(*action));
        match action {
            Some(CardAction::Clarification(candidate_id)) => {
                self.select_clarification(candidate_id)
            }
            Some(CardAction::Confirm) => self.submit_confirmation(true),
            Some(CardAction::Cancel) => self.cancel_pending(),
            Some(CardAction::CopyExternalPrompt) => self.copy_external_prompt(),
            Some(CardAction::CancelExternalDraft) => self.cancel_external_draft(),
            None => false,
        }
    }

    fn external_draft_active(&self) -> bool {
        matches!(
            self.pending_card,
            Some(PendingInteractionView::ExternalDraft { .. })
        )
    }

    fn copy_external_prompt(&mut self) -> bool {
        let Some(prompt) = self.external_prompt.as_ref() else {
            return false;
        };
        let text = prompt.to_utf8_string();
        match sunlight_ui::clipboard::set_text_from(b"wiseowl-external-draft", &text) {
            Ok(()) => {
                self.status = Some(String::from("Prompt copied. Nothing was sent."));
                self.record_audit(UiAuditKind::ExternalDraftCopied, None, text.len());
            }
            Err(_) => {
                self.status = Some(String::from("Could not copy the prompt."));
            }
        }
        true
    }

    fn cancel_external_draft(&mut self) -> bool {
        if !self.external_draft_active() {
            return false;
        }
        self.pending_card = None;
        self.external_prompt = None;
        self.external_editor = TextEditorState::new();
        self.external_editor_rect = Rect::new(0, 0, 0, 0);
        self.status = Some(String::from("External draft cancelled. Nothing was sent."));
        self.submission_state = ChatSubmissionState::Idle;
        self.record_audit(UiAuditKind::ExternalDraftCancelled, None, 0);
        true
    }

    fn submit_input(&mut self) -> bool {
        if self.offline && self.session_id.is_some() && valid_input(self.input.value()) {
            self.offline = false;
        }
        if !self.can_submit() {
            return false;
        }
        self.submission_state = ChatSubmissionState::Validating;
        let text = String::from(self.input.value());
        let Some(session_id) = self.session_id else {
            return false;
        };
        let request_id = self.next_request_id();
        self.record_audit(
            UiAuditKind::SubmissionAttempted,
            Some(request_id),
            text.len(),
        );
        self.submission_state = ChatSubmissionState::Sending;
        let response = self
            .transport
            .enqueue(WiseOwlConversationUiRequest::SubmitTurn {
                conversation_id: self.conversation_id,
                session_id,
                request_id,
                locale: locale_for_text(&text),
                text: text.clone(),
                runtime_snapshot_generation: 0,
            });
        self.activity.begin(now_millis());
        let Some(response) = response else {
            self.inflight = Some((request_id, text));
            self.input.set_text("");
            self.status = None;
            return true;
        };
        match response {
            WiseOwlConversationUiResponse::Accepted { .. } => {
                self.activity.observe(&response, now_millis());
                self.push_message(Message::User { request_id, text });
                self.input.set_text("");
                self.status = None;
                self.submission_state = ChatSubmissionState::AwaitingResponse;
                self.record_audit(UiAuditKind::SubmissionAccepted, Some(request_id), 0);
                true
            }
            response => {
                self.apply_response(response);
                false
            }
        }
    }

    fn select_clarification(&mut self, candidate_id: u64) -> bool {
        let Some(session_id) = self.session_id else {
            return false;
        };
        let Some(PendingInteractionView::Clarification {
            request_id: card_request_id,
            choices,
            submitting,
            ..
        }) = self.pending_card.as_ref()
        else {
            return false;
        };
        if *submitting {
            return false;
        }
        if !choices
            .iter()
            .any(|choice| choice.candidate_id == candidate_id)
        {
            self.record_audit(
                UiAuditKind::MalformedEventRejected,
                Some(*card_request_id),
                0,
            );
            return false;
        }
        let request_id = self.next_request_id();
        if let Some(PendingInteractionView::Clarification { submitting, .. }) =
            self.pending_card.as_mut()
        {
            *submitting = true;
        }
        self.record_audit(UiAuditKind::ClarificationSelected, Some(request_id), 0);
        let response = self
            .transport
            .submit(WiseOwlConversationUiRequest::SelectClarification {
                conversation_id: self.conversation_id,
                session_id,
                request_id,
                candidate_id,
            });
        self.handle_pending_submit_response(response, ChatSubmissionState::AwaitingOutcome)
    }

    fn submit_confirmation(&mut self, approved: bool) -> bool {
        let Some(session_id) = self.session_id else {
            return false;
        };
        let Some(PendingInteractionView::Confirmation {
            prompt, submitting, ..
        }) = self.pending_card.as_ref()
        else {
            return false;
        };
        if *submitting || !matches!(prompt.requirement, ConfirmationRequirement::Soft) {
            return false;
        }
        let request_id = self.next_request_id();
        if let Some(PendingInteractionView::Confirmation { submitting, .. }) =
            self.pending_card.as_mut()
        {
            *submitting = true;
        }
        self.record_audit(UiAuditKind::ConfirmationSubmitted, Some(request_id), 0);
        let response = self
            .transport
            .submit(WiseOwlConversationUiRequest::SubmitConfirmation {
                conversation_id: self.conversation_id,
                session_id,
                request_id,
                approved,
            });
        self.handle_pending_submit_response(response, ChatSubmissionState::AwaitingOutcome)
    }

    fn cancel_pending(&mut self) -> bool {
        let Some(session_id) = self.session_id else {
            return false;
        };
        if self.pending_card.is_none() && self.current_action.is_none() {
            return false;
        }
        let request_id = self.next_request_id();
        self.record_audit(UiAuditKind::CancellationSubmitted, Some(request_id), 0);
        let response = self
            .transport
            .submit(WiseOwlConversationUiRequest::CancelPendingAction {
                conversation_id: self.conversation_id,
                session_id,
                request_id,
            });
        self.handle_pending_submit_response(response, ChatSubmissionState::AwaitingOutcome)
    }

    fn handle_pending_submit_response(
        &mut self,
        response: WiseOwlConversationUiResponse,
        state: ChatSubmissionState,
    ) -> bool {
        match response {
            WiseOwlConversationUiResponse::Accepted { .. } => {
                self.submission_state = state;
                self.status = None;
                true
            }
            response => {
                self.apply_response(response);
                false
            }
        }
    }

    fn poll_transport(&mut self) -> bool {
        let Some(response) = self.transport.poll() else {
            return false;
        };
        if let Some((request_id, text)) = self.inflight.take() {
            if matches!(
                response,
                WiseOwlConversationUiResponse::Unavailable
                    | WiseOwlConversationUiResponse::Rejected { .. }
            ) {
                if self.input.value().is_empty() {
                    self.input.set_text(&text)
                } else {
                    self.push_message(Message::User { request_id, text });
                }
            } else {
                self.push_message(Message::User { request_id, text });
                self.record_audit(UiAuditKind::SubmissionAccepted, Some(request_id), 0);
            }
        }
        self.apply_response(response);
        true
    }
    fn expire_pending_card(&mut self) -> bool {
        let expired = match self.pending_card.as_ref() {
            Some(PendingInteractionView::Clarification { expires_at_ms, .. }) => {
                now_millis() >= *expires_at_ms
            }
            Some(PendingInteractionView::Confirmation { prompt, .. }) => {
                now_millis() >= prompt.expires_at_ms
            }
            Some(PendingInteractionView::ExternalDraft { .. }) => false,
            None => false,
        };
        if expired {
            self.pending_card = None;
            self.push_message(Message::Error(String::from("The pending action expired.")));
            self.status = None;
            self.submission_state = ChatSubmissionState::Failed;
        }
        expired
    }

    fn apply_response(&mut self, response: WiseOwlConversationUiResponse) {
        let event_key = response_key(&response);
        if let Some(key) = event_key {
            if self.seen_events.contains(&key) {
                return;
            }
            if self.seen_events.len() == MAX_VISIBLE_MESSAGES {
                self.seen_events.remove(0);
            }
            self.seen_events.push(key);
            self.record_audit(UiAuditKind::TypedEventReceived, Some(key.0), 0);
        }
        self.activity.observe(&response, now_millis());
        match response {
            WiseOwlConversationUiResponse::Accepted { .. } => {}
            WiseOwlConversationUiResponse::AssistantText { text, .. } => {
                self.push_message(Message::Assistant(text));
                self.pending_card = None;
                self.current_action = None;
                self.status = None;
                self.submission_state = ChatSubmissionState::Idle;
            }
            WiseOwlConversationUiResponse::NoRelevantSource { request_id, text } => {
                self.push_message(Message::Assistant(text));
                let question = self
                    .messages
                    .iter()
                    .rev()
                    .find_map(|message| match message {
                        Message::User {
                            request_id: user_request_id,
                            text,
                        } if *user_request_id == request_id => Some(text.clone()),
                        _ => None,
                    });
                if let Some(question) = question {
                    if let Some(prompt) = wiseowl_brain::chat::external_help_prompt(&question) {
                        self.external_prompt = Some(TextBuffer::from_utf8(&prompt));
                        self.external_editor = TextEditorState::new();
                        self.pending_card =
                            Some(PendingInteractionView::ExternalDraft { request_id });
                        self.status = Some(String::from(
                            "Review and edit the prompt. Copying is the only available external action.",
                        ));
                        self.submission_state = ChatSubmissionState::AwaitingExternalDraft;
                    } else {
                        self.status = None;
                        self.submission_state = ChatSubmissionState::Idle;
                    }
                } else {
                    self.status = None;
                    self.submission_state = ChatSubmissionState::Idle;
                }
            }
            WiseOwlConversationUiResponse::AssistantWithEvidence {
                body,
                mode,
                citations,
                explanation,
                ..
            } => {
                let mut citation = String::from(mode.label());
                for (index, source) in citations.iter().enumerate() {
                    citation.push_str(&alloc::format!(
                        "\n[{}] {} · {}",
                        index + 1,
                        source.document_id,
                        source.section
                    ));
                }
                self.push_message(Message::AssistantGrounded {
                    body,
                    citation,
                    explanation,
                });
                self.pending_card = None;
                self.current_action = None;
                self.status = None;
                self.submission_state = ChatSubmissionState::Idle;
            }
            WiseOwlConversationUiResponse::AssistantGrounded {
                body,
                document_id,
                section,
                ..
            } => {
                self.push_message(Message::AssistantGrounded {
                    body,
                    explanation: None,
                    citation: format_message(&document_id, &alloc::format!("Section: {section}")),
                });
                self.pending_card = None;
                self.current_action = None;
                self.status = None;
                self.submission_state = ChatSubmissionState::Idle;
            }
            WiseOwlConversationUiResponse::ClarificationRequired {
                request_id,
                prompt,
                choices,
                expires_at_ms,
            } => {
                if choices.is_empty() || choices.len() > MAX_TRANSPORT_CHOICES {
                    self.push_message(Message::Error(String::from(
                        "The clarification response was invalid.",
                    )));
                    self.record_audit(UiAuditKind::MalformedEventRejected, Some(request_id), 0);
                    self.submission_state = ChatSubmissionState::Failed;
                    return;
                }
                self.pending_card = Some(PendingInteractionView::Clarification {
                    request_id,
                    prompt,
                    choices,
                    expires_at_ms,
                    submitting: false,
                });
                self.status = Some(String::from("Choose an option."));
                self.submission_state = ChatSubmissionState::AwaitingClarification;
            }
            WiseOwlConversationUiResponse::ConfirmationRequired { request_id, prompt } => {
                self.pending_card = Some(PendingInteractionView::Confirmation {
                    request_id,
                    prompt,
                    submitting: false,
                });
                self.status = Some(String::from("Confirmation required."));
                self.submission_state = ChatSubmissionState::AwaitingConfirmation;
            }
            WiseOwlConversationUiResponse::ActionProgress {
                request_id,
                stage,
                label,
            } => {
                self.pending_card = None;
                self.current_action = Some(ActionProgressData {
                    request_id,
                    stage,
                    label,
                });
                self.status = Some(String::from(match stage {
                    ActionProgressStage::LaunchAccepted => "Opening application…",
                    ActionProgressStage::WaitingForReadiness => "Waiting for readiness…",
                    _ => "Working…",
                }));
                self.submission_state = ChatSubmissionState::AwaitingOutcome;
            }
            WiseOwlConversationUiResponse::ActionReady { label, .. } => {
                self.current_action = None;
                self.pending_card = None;
                self.push_message(Message::ActionResult(label));
                self.status = None;
                self.submission_state = ChatSubmissionState::Idle;
            }
            WiseOwlConversationUiResponse::ActionFailed { kind, label, .. } => {
                self.current_action = None;
                self.pending_card = None;
                let suffix = match kind {
                    ActionFailureKind::DispatchFailed => "Dispatch failed.",
                    ActionFailureKind::ExitedEarly => "Application exited before readiness.",
                    ActionFailureKind::TimedOut => "Outcome timed out.",
                };
                self.push_message(Message::Error(format_message(&label, suffix)));
                self.status = None;
                self.submission_state = ChatSubmissionState::Failed;
            }
            WiseOwlConversationUiResponse::Cancelled { label, .. } => {
                self.current_action = None;
                self.pending_card = None;
                self.push_message(Message::ActionResult(label));
                self.status = None;
                self.submission_state = ChatSubmissionState::Idle;
            }
            WiseOwlConversationUiResponse::Rejected {
                request_id,
                code,
                message,
            } => {
                self.push_message(Message::Error(format_rejection(code, &message)));
                self.status = Some(String::from("Message was not sent."));
                self.submission_state = ChatSubmissionState::Failed;
                self.record_audit(UiAuditKind::SubmissionRejected, Some(request_id), 0);
            }
            WiseOwlConversationUiResponse::SessionInvalidated => self.invalidate_session(),
            WiseOwlConversationUiResponse::Unavailable => {
                self.offline = true;
                self.status = Some(String::from("Wise Owl is offline."));
                self.submission_state = ChatSubmissionState::Failed;
                self.record_audit(UiAuditKind::ConnectionLost, None, 0);
            }
        }
    }

    fn push_message(&mut self, message: Message) {
        if self.messages.len() == MAX_VISIBLE_MESSAGES {
            self.messages.remove(0);
            self.scroll_offset = self.scroll_offset.saturating_sub(self.transcript.evict());
        }
        self.messages.push(message);
        if self.auto_scroll {
            self.scroll_offset = self.messages.len().saturating_sub(1);
        } else {
            self.new_messages_pending = true;
        }
    }

    fn can_submit(&self) -> bool {
        self.session_id.is_some()
            && !self.offline
            && matches!(
                self.submission_state,
                ChatSubmissionState::Idle | ChatSubmissionState::Failed
            )
            && valid_input(self.input.value())
    }

    fn scroll_by(&mut self, delta: isize) -> bool {
        let max = self.transcript.max;
        let old = self.scroll_offset;
        if delta < 0 {
            self.scroll_offset = self.scroll_offset.saturating_sub(delta.unsigned_abs());
        } else {
            self.scroll_offset = (self.scroll_offset + delta as usize).min(max);
        }
        self.auto_scroll = self.scroll_offset >= max;
        if self.auto_scroll {
            self.new_messages_pending = false;
        }
        old != self.scroll_offset
    }

    fn next_request_id(&mut self) -> ConversationRequestId {
        self.submission_sequence = self.submission_sequence.wrapping_add(1);
        ConversationRequestId(
            ((self.app_instance_id as u64) << 32) | self.submission_sequence as u64,
        )
    }

    fn record_audit(
        &mut self,
        kind: UiAuditKind,
        request_id: Option<ConversationRequestId>,
        text_len: usize,
    ) {
        if self.audit.len() == MAX_UI_AUDIT_EVENTS {
            self.audit.remove(0);
        }
        self.audit.push(RedactedUiAuditEvent {
            kind,
            request_id,
            text_len: text_len.min(u16::MAX as usize) as u16,
        });
    }
}

fn valid_input(text: &str) -> bool {
    !text.trim().is_empty()
        && text.len() <= MAX_INPUT_BYTES
        && text.chars().count() <= MAX_INPUT_SCALARS
}

fn locale_for_text(text: &str) -> String {
    String::from(if direction_for_text(text) == TextDirection::Rtl {
        "fa"
    } else {
        "en"
    })
}

pub fn direction_for_text(text: &str) -> TextDirection {
    text.chars()
        .find(|ch| !ch.is_whitespace())
        .map(|ch| {
            if ('\u{0590}'..='\u{08ff}').contains(&ch) {
                TextDirection::Rtl
            } else {
                TextDirection::Ltr
            }
        })
        .unwrap_or(TextDirection::Ltr)
}

fn response_key(response: &WiseOwlConversationUiResponse) -> Option<(ConversationRequestId, u8)> {
    match response {
        WiseOwlConversationUiResponse::AssistantText { request_id, .. }
        | WiseOwlConversationUiResponse::AssistantWithEvidence { request_id, .. }
        | WiseOwlConversationUiResponse::AssistantGrounded { request_id, .. } => {
            Some((*request_id, 1))
        }
        WiseOwlConversationUiResponse::NoRelevantSource { request_id, .. } => {
            Some((*request_id, 6))
        }
        WiseOwlConversationUiResponse::ClarificationRequired { request_id, .. } => {
            Some((*request_id, 2))
        }
        WiseOwlConversationUiResponse::ConfirmationRequired { request_id, .. } => {
            Some((*request_id, 3))
        }
        WiseOwlConversationUiResponse::ActionProgress {
            request_id, stage, ..
        } => Some((*request_id, 10 + *stage as u8)),
        WiseOwlConversationUiResponse::ActionReady { request_id, .. } => Some((*request_id, 20)),
        WiseOwlConversationUiResponse::ActionFailed {
            request_id, kind, ..
        } => Some((*request_id, 30 + *kind as u8)),
        WiseOwlConversationUiResponse::Cancelled { request_id, .. } => Some((*request_id, 40)),
        WiseOwlConversationUiResponse::Rejected { request_id, .. } => Some((*request_id, 50)),
        _ => None,
    }
}

fn format_message(primary: &str, suffix: &str) -> String {
    let mut result = String::from(primary);
    if !primary.is_empty() {
        result.push(' ');
    }
    result.push_str(suffix);
    result
}

fn format_rejection(code: u16, message: &str) -> String {
    let mut result = String::from("Request rejected (");
    let mut digits = [0u8; 5];
    let mut value = code;
    let mut index = digits.len();
    loop {
        index = index.saturating_sub(1);
        digits[index] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    result.push_str(core::str::from_utf8(&digits[index..]).unwrap_or("0"));
    result.push_str("): ");
    result.push_str(message);
    result
}

trait ButtonExt: Sized {
    fn with_state(self, state: ButtonState) -> Self;
}

impl<'a> ButtonExt for Button<'a> {
    fn with_state(mut self, state: ButtonState) -> Self {
        self.state = state;
        self
    }
}

#[cfg(any(test, feature = "conversation-v1-test"))]
pub fn run_deterministic_gate() -> bool {
    use crate::transport::FakeConversationTransport;

    let mut page = ConversationPage::new_with_transport(Box::new(FakeConversationTransport::new()));
    page.input.rect = Rect::new(0, 0, 300, 30);
    let _ = page.update(Event::Click { x: 4, y: 4 });
    if !page.input.active {
        return false;
    }
    for ch in "hello".chars() {
        let _ = page.update(Event::Key(ch));
    }
    if page.input_text() != "hello" || !page.submit_input() {
        return false;
    }
    let _ = page.update(Event::Tick);
    if page.message_count() != 2 {
        return false;
    }

    for text in ["status", "perfect"] {
        page.input.set_text(text);
        if !page.submit_input() {
            return false;
        }
        let _ = page.update(Event::Tick);
    }
    if page.message_count() != 6 || page.submission_state != ChatSubmissionState::Idle {
        return false;
    }

    page.input.set_text("تنظیمات را باز کن");
    if page.input_direction() != TextDirection::Rtl || !page.submit_input() {
        return false;
    }
    let _ = page.update(Event::Tick);
    if !page.has_pending_interaction() {
        return false;
    }
    if !page.select_clarification(41) {
        return false;
    }
    let _ = page.update(Event::Tick);
    let _ = page.update(Event::Tick);
    let _ = page.update(Event::Tick);

    page.input.set_text("confirm calculator");
    if !page.submit_input() {
        return false;
    }
    let _ = page.update(Event::Tick);
    if !page.cancel_pending() {
        return false;
    }
    let _ = page.update(Event::Tick);

    page.input.set_text("confirm calculator");
    if !page.submit_input() {
        return false;
    }
    let _ = page.update(Event::Tick);
    if !page.submit_confirmation(true) {
        return false;
    }
    let _ = page.update(Event::Tick);
    let _ = page.update(Event::Tick);

    page.input.set_text("timeout");
    if !page.submit_input() {
        return false;
    }
    let _ = page.update(Event::Tick);
    let _ = page.update(Event::Tick);
    let _ = page.update(Event::Tick);
    page.input.set_text("offline");
    if !page.submit_input() {
        return false;
    }
    let _ = page.update(Event::Tick);
    page.input
        .set_text("x".repeat(MAX_INPUT_SCALARS + 1).as_str());
    !page.can_submit()
}

#[cfg(test)]
mod tests {
    use alloc::string::ToString;

    use super::*;
    use crate::transport::FakeConversationTransport;

    fn page() -> ConversationPage {
        let mut page =
            ConversationPage::new_with_transport(Box::new(FakeConversationTransport::new()));
        page.input.rect = Rect::new(0, 0, 300, 30);
        page
    }

    #[test]
    fn editable_input_preserves_english_persian_and_mixed_unicode() {
        let mut page = page();
        assert!(page.update(Event::Click { x: 8, y: 8 }));
        for ch in "hello سلام".chars() {
            page.update(Event::Key(ch));
        }
        assert_eq!(page.input_text(), "hello سلام");
        assert_eq!(page.input_direction(), TextDirection::Ltr);
        page.input.set_text("سلام hello");
        assert_eq!(page.input_direction(), TextDirection::Rtl);
    }

    #[test]
    fn backspace_is_utf8_safe_and_empty_submission_is_rejected() {
        let mut page = page();
        page.update(Event::Click { x: 8, y: 8 });
        page.update(Event::Key('س'));
        page.update(Event::Key('ل'));
        page.update(Event::Key('\u{8}'));
        assert_eq!(page.input_text(), "س");
        page.input.set_text("  ");
        assert!(!page.submit_input());
    }

    #[test]
    fn accepted_user_message_is_rendered_once_and_response_is_typed() {
        let mut page = page();
        page.input.set_text("hello");
        assert!(page.submit_input());
        assert_eq!(page.message_count(), 1);
        page.update(Event::Tick);
        assert_eq!(page.message_count(), 2);
        page.update(Event::Tick);
        assert_eq!(page.message_count(), 2);
    }

    struct DisconnectTransport;

    impl ConversationTransport for DisconnectTransport {
        fn submit(&mut self, _: WiseOwlConversationUiRequest) -> WiseOwlConversationUiResponse {
            WiseOwlConversationUiResponse::Unavailable
        }

        fn poll(&mut self) -> Option<WiseOwlConversationUiResponse> {
            None
        }
    }

    struct RetrievalFailureTransport {
        pending: Option<ConversationRequestId>,
    }

    impl ConversationTransport for RetrievalFailureTransport {
        fn submit(
            &mut self,
            request: WiseOwlConversationUiRequest,
        ) -> WiseOwlConversationUiResponse {
            let WiseOwlConversationUiRequest::SubmitTurn { request_id, .. } = request else {
                return WiseOwlConversationUiResponse::Unavailable;
            };
            self.pending = Some(request_id);
            WiseOwlConversationUiResponse::Accepted { request_id }
        }

        fn poll(&mut self) -> Option<WiseOwlConversationUiResponse> {
            self.pending
                .take()
                .map(|request_id| WiseOwlConversationUiResponse::AssistantText {
                    request_id,
                    text: String::from("I could not retrieve the knowledge source right now."),
                })
        }
    }

    #[test]
    fn deliberate_disconnect_reports_offline_and_preserves_draft() {
        let mut page = ConversationPage::new_with_transport(Box::new(DisconnectTransport));
        page.input.set_text("rust ownership");

        assert!(!page.submit_input());
        assert_eq!(page.input_text(), "rust ownership");
        assert!(page.offline);
        assert_eq!(page.status.as_deref(), Some("Wise Owl is offline."));
        assert!(!page.can_submit());
    }

    #[test]
    fn retrieval_failure_reply_keeps_transport_online() {
        let mut page = ConversationPage::new_with_transport(Box::new(RetrievalFailureTransport {
            pending: None,
        }));
        page.input.set_text("rust ownership");

        assert!(page.submit_input());
        page.update(Event::Tick);

        assert!(!page.offline);
        assert_eq!(page.submission_state(), ChatSubmissionState::Idle);
        assert_eq!(page.message_count(), 2);
    }

    #[test]
    fn no_result_opens_editable_copy_only_draft_and_cancel_sends_nothing() {
        let mut page = page();
        page.input.set_text("unsupported question");
        assert!(page.submit_input());
        page.update(Event::Tick);

        assert_eq!(
            page.submission_state(),
            ChatSubmissionState::AwaitingExternalDraft
        );
        assert!(page.has_pending_interaction());
        assert_eq!(
            page.external_prompt
                .as_ref()
                .map(TextBuffer::to_utf8_string)
                .as_deref(),
            Some(
                "Question: unsupported question\n\nAnswer the question directly and state uncertainty when you are unsure."
            )
        );

        let prompt = page.external_prompt.as_mut().unwrap();
        prompt.set_cursor(prompt.document_end());
        assert!(prompt.insert_text(" Edited."));
        assert!(page.cancel_external_draft());
        assert!(!page.has_pending_interaction());
        assert!(page.external_prompt.is_none());
        assert_eq!(page.submission_state(), ChatSubmissionState::Idle);
    }

    #[test]
    fn consecutive_turns_have_distinct_request_ids_and_all_render() {
        let mut page = page();
        let mut request_ids = Vec::new();

        for text in ["thanks", "hi", "perfect"] {
            page.input.set_text(text);
            assert!(page.submit_input());
            request_ids.push(match page.messages.last() {
                Some(Message::User { request_id, .. }) => *request_id,
                _ => panic!("accepted turn must add a user message"),
            });
            page.update(Event::Tick);
        }

        assert_eq!(request_ids.len(), 3);
        assert_ne!(request_ids[0], request_ids[1]);
        assert_ne!(request_ids[1], request_ids[2]);
        assert_ne!(request_ids[0], request_ids[2]);
        assert_eq!(page.message_count(), 6);
        assert_eq!(page.submission_state(), ChatSubmissionState::Idle);
    }

    #[test]
    fn clarification_uses_canonical_choice_and_prevents_double_submit() {
        let mut page = page();
        page.input.set_text("open settings");
        assert!(page.submit_input());
        page.update(Event::Tick);
        assert!(page.has_pending_interaction());
        assert!(page.select_clarification(41));
        assert!(!page.select_clarification(41));
    }

    #[test]
    fn strong_confirmation_is_not_downgraded() {
        let mut page = page();
        page.pending_card = Some(PendingInteractionView::Confirmation {
            request_id: ConversationRequestId(7),
            prompt: ConfirmationPrompt {
                description: String::from("Sensitive action"),
                target: String::from("Target"),
                reason: String::from("Reason"),
                requirement: ConfirmationRequirement::Strong,
                expires_at_ms: 10,
            },
            submitting: false,
        });
        assert!(!page.submit_confirmation(true));
    }

    #[test]
    fn bounds_and_message_eviction_are_bounded() {
        let mut page = page();
        page.input
            .set_text("x".repeat(MAX_INPUT_SCALARS + 1).as_str());
        assert!(!page.can_submit());
        for index in 0..MAX_VISIBLE_MESSAGES + 4 {
            page.push_message(Message::Assistant(index.to_string()));
        }
        assert_eq!(page.message_count(), MAX_VISIBLE_MESSAGES);
    }

    #[test]
    fn deterministic_gate_covers_progress_timeout_and_offline() {
        assert!(run_deterministic_gate());
    }
}

#[cfg(test)]
mod workspace_tests {
    use super::*;
    struct Deferred {
        result: Option<WiseOwlConversationUiResponse>,
    }
    impl ConversationTransport for Deferred {
        fn enqueue(
            &mut self,
            _: WiseOwlConversationUiRequest,
        ) -> Option<WiseOwlConversationUiResponse> {
            None
        }
        fn submit(&mut self, _: WiseOwlConversationUiRequest) -> WiseOwlConversationUiResponse {
            panic!()
        }
        fn poll(&mut self) -> Option<WiseOwlConversationUiResponse> {
            self.result.take()
        }
    }
    #[test]
    fn failed_worker_preserves_draft_and_retry_is_explicit() {
        let mut p = ConversationPage::new_with_transport(Box::new(Deferred {
            result: Some(WiseOwlConversationUiResponse::Unavailable),
        }));
        p.input.set_text("سلام");
        assert!(p.submit_input());
        assert!(!p.submit_input());
        p.update(Event::Tick);
        assert!(p.offline);
        assert_eq!(p.input_text(), "سلام");
        p.transport = Box::new(crate::transport::FakeConversationTransport::new());
        assert!(p.submit_input());
        p.update(Event::Tick);
        assert!(!p.offline);
        assert_eq!(p.message_count(), 2);
    }
    #[test]
    fn multiline_draft_survives_navigation_and_does_not_send_on_shift_enter() {
        let mut p = ConversationPage::new_with_transport(Box::new(
            crate::transport::FakeConversationTransport::new(),
        ));
        p.input.rect = Rect::new(0, 0, 320, 60);
        p.input.set_text("One");
        p.update(Event::KeyPress {
            keycode: KEY_ENTER,
            pressed: true,
            shift: true,
            ctrl: false,
            alt: false,
            extended: false,
            super_key: false,
        });
        p.update(Event::Key('2'));
        p.new_chat();
        assert_eq!(p.input_text(), "One\n2");
        assert_eq!(p.message_count(), 0);
    }
    #[test]
    fn reviewing_earlier_rows_survives_arrival() {
        let mut p = ConversationPage::new_with_transport(Box::new(
            crate::transport::FakeConversationTransport::new(),
        ));
        p.transcript.max = 100;
        p.scroll_offset = 100;
        p.scroll_by(-10);
        p.push_message(Message::Assistant("Reply".into()));
        assert_eq!(p.scroll_offset, 90);
        assert!(p.new_messages_pending);
        p.scroll_by(10);
        assert!(p.auto_scroll);
        assert!(!p.new_messages_pending);
    }
}
