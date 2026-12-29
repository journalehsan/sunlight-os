use alloc::string::String;
use core::fmt::Write;
use sun_font::{FontRole, TextStyle};
use sunlight_ipc::{
    account_session::SessionRef,
    accounts::{clear_secret, SECRET_LIMIT},
    ipc_call_timeout, monotonic_millis, nameserver_lookup_timeout, shm_alloc, shm_free,
    vfs_consent::{self as wire, Action, Decision, Operation, Outcome},
    CapabilityToken, IpcMsg,
};
use sunlight_ui::{Canvas, Color, Point, Rect, Theme};

const POLL_MS: u64 = 200;
const ATTENTION_KEY: u8 = 0x1e;
const WIDTH: u32 = 540;

#[derive(Clone, Copy, Eq, PartialEq)]
enum Focus {
    Cancel,
    Save,
    Details,
    Theme,
    Password,
    Approve,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Message {
    NoRequest,
    Expired,
    Unavailable,
    Declined,
    Approved,
}

struct Prompt {
    issuer: u64,
    id: u64,
    operation: Operation,
    deadline: u64,
    uid: u64,
    gid: u64,
    session: SessionRef,
    login: String,
    can_copy: bool,
}

struct Cancellation {
    session: SessionRef,
    issuer: u64,
    id: u64,
    deadline: u64,
}

pub(super) struct Surface {
    session: Option<SessionRef>,
    uac: Option<CapabilityToken>,
    prompt: Option<Prompt>,
    message: Option<Message>,
    focus: Focus,
    click: Option<Focus>,
    expanded: bool,
    armed: bool,
    light: bool,
    secret: [u8; SECRET_LIMIT],
    length: usize,
    action: Option<Focus>,
    cancellation: Option<Cancellation>,
    retired: Option<SessionRef>,
    guarded_keys: [bool; 256],
    suppress_text: bool,
    pointer_release: bool,
    next_poll: u64,
    seconds: u64,
}

impl Surface {
    pub(super) const fn new() -> Self {
        Self {
            session: None,
            uac: None,
            prompt: None,
            message: None,
            focus: Focus::Cancel,
            click: None,
            expanded: false,
            armed: false,
            light: false,
            secret: [0; SECRET_LIMIT],
            length: 0,
            action: None,
            cancellation: None,
            retired: None,
            guarded_keys: [false; 256],
            suppress_text: false,
            pointer_release: false,
            next_poll: 0,
            seconds: 0,
        }
    }

    pub(super) fn visible(&self) -> bool {
        self.prompt.is_some() || self.message.is_some()
    }

    pub(super) fn begin_input(&mut self, pressed: [bool; 256], buttons: u8) {
        self.guarded_keys = pressed;
        self.pointer_release = buttons != 0;
        self.suppress_text = true;
    }

    pub(super) fn guard_key(&mut self, slot: usize, pressed: bool) -> bool {
        let owned = self.visible() || self.guarded_keys[slot];
        self.guarded_keys[slot] = owned && pressed;
        self.suppress_text = owned;
        owned
    }

    pub(super) fn blocks_text(&self) -> bool {
        self.visible() || self.suppress_text
    }

    pub(super) fn guarded_key(&self, slot: usize) -> bool {
        self.guarded_keys[slot]
    }

    pub(super) fn guard_pointer(&mut self, buttons: u8) -> bool {
        let held = self.pointer_release;
        self.pointer_release = buttons != 0 && (held || self.visible());
        held && !self.visible()
    }

    pub(super) fn blocks_wheel(&self) -> bool {
        self.visible() || self.pointer_release
    }

    pub(super) fn retirement_pending(&self) -> bool {
        self.retired.is_some()
    }

    pub(super) fn disarm(&mut self) {
        self.finish(Message::Unavailable);
    }

    pub(super) fn set_session(&mut self, session: Option<SessionRef>) {
        if self.session != session {
            self.retire();
            self.session = session;
            self.next_poll = 0;
        }
    }

    pub(super) fn retire(&mut self) {
        self.reset();
        if let Some(session) = self.session.take() {
            self.retired.get_or_insert(session);
        }
        self.flush_retirement();
    }

    fn flush_retirement(&mut self) -> bool {
        let Some(session) = self.retired else {
            return true;
        };
        let endpoint = self.uac.or_else(|| nameserver_lookup_timeout("uac", 30));
        let reply = endpoint
            .and_then(|endpoint| call(endpoint, session_message(wire::GUI_RETIRE, session)));
        if reply.is_some_and(|reply| {
            is_outcome(&reply, Outcome::Cancelled) || is_outcome(&reply, Outcome::Stale)
        }) {
            self.retired = None;
            true
        } else {
            self.uac = None;
            false
        }
    }

    fn reset(&mut self) {
        self.clear_input();
        self.prompt = None;
        self.message = None;
        self.focus = Focus::Cancel;
        self.click = None;
        self.expanded = false;
        self.armed = false;
        self.action = None;
    }

    fn clear_input(&mut self) {
        clear_secret(&mut self.secret);
        self.length = 0;
    }

    fn finish(&mut self, message: Message) {
        self.clear_input();
        self.message = Some(message);
        self.focus = Focus::Cancel;
        self.click = None;
        self.armed = false;
        self.action = None;
    }

    pub(super) fn update(&mut self, fits: bool) -> bool {
        if self.retired.is_some() {
            let now = monotonic_millis();
            if now < self.next_poll {
                return false;
            }
            self.next_poll = now.saturating_add(POLL_MS);
            if !self.flush_retirement() {
                return false;
            }
        }
        if !fits {
            if self.action == Some(Focus::Cancel) {
                self.decide(Focus::Cancel);
                return true;
            }
            if self.prompt.is_some() && self.message.is_none() {
                self.finish(Message::Unavailable);
                return true;
            }
            return false;
        }
        if let Some(action) = self.action.take() {
            self.decide(action);
            self.next_poll = monotonic_millis().saturating_add(1000);
            return true;
        }
        let Some(session) = self.session else {
            return false;
        };
        if self.message.is_some() {
            return false;
        }
        let now = monotonic_millis();
        let mut repaint = false;
        if let Some(prompt) = &self.prompt {
            if now >= prompt.deadline {
                self.finish(Message::Expired);
                return true;
            }
            let seconds = prompt.deadline.saturating_sub(now).div_ceil(1000);
            repaint = self.seconds != seconds;
            self.seconds = seconds;
        }
        if now < self.next_poll {
            return repaint;
        }
        self.next_poll = now.saturating_add(POLL_MS);
        let endpoint = self.uac.or_else(|| nameserver_lookup_timeout("uac", 30));
        let Some(endpoint) = endpoint else {
            return repaint;
        };
        if let Some(cancel) = &self.cancellation {
            if cancel.session == session && now < cancel.deadline {
                let reply = call(
                    endpoint,
                    request(wire::GUI_DECIDE, cancel.issuer, cancel.id)
                        .word(2, Decision::Cancel as u64),
                );
                if !reply.is_some_and(|reply| {
                    is_outcome(&reply, Outcome::Cancelled) || is_outcome(&reply, Outcome::Stale)
                }) {
                    self.uac = None;
                    return repaint;
                }
            }
            self.cancellation = None;
        }
        let mut message = session_message(wire::GUI_NEXT, session)
            .word(2, 0)
            .word(3, 0);
        if let Some(prompt) = &self.prompt {
            message = message.word(2, prompt.issuer).word(3, prompt.id);
        }
        let Some(reply) = call(endpoint, message) else {
            self.uac = None;
            if self.prompt.is_some() {
                self.finish(Message::Unavailable);
                return true;
            }
            return repaint;
        };
        self.uac = Some(endpoint);
        if !shaped(&reply, wire::GUI_NEXT, 4) {
            if self.prompt.is_some() {
                self.finish(Message::Unavailable);
                return true;
            }
            return repaint;
        }
        if self.prompt.is_some() {
            return repaint;
        }
        let Some(prompt) = load_prompt(endpoint, reply, session) else {
            return repaint;
        };
        self.reset();
        self.seconds = prompt.deadline.saturating_sub(now).div_ceil(1000);
        self.prompt = Some(prompt);
        true
    }

    pub(super) fn note_presented(&self) {
        if let Some(prompt) = &self.prompt {
            sunlight_ipc::debug_log(&alloc::format!(
                "[UAC-GUI-01] visible id={}:{} ms={}\n",
                prompt.issuer,
                prompt.id,
                monotonic_millis()
            ));
        }
    }

    pub(super) fn note_heap(&self) {
        let heap = sunlight_libc::alloc::heap_stats();
        sunlight_ipc::debug_log(&alloc::format!(
            "[UAC-GUI-01] display visible={} requested={} backed={} arena={}\n",
            self.visible(),
            heap.requested_user_bytes,
            heap.allocated_backing_bytes,
            heap.heap_capacity
        ));
    }

    pub(super) fn attention(
        &mut self,
        key: u8,
        pressed: bool,
        repeat: bool,
        ctrl: bool,
        alt: bool,
        shift: bool,
        super_key: bool,
        fits: bool,
    ) -> Option<bool> {
        if !ctrl || !alt || shift || super_key || key != ATTENTION_KEY {
            return None;
        }
        if !pressed || repeat {
            return Some(false);
        }
        self.clear_input();
        self.click = None;
        if !fits {
            self.finish(Message::Unavailable);
            sunlight_ipc::debug_log(
                "[UAC-GUI-01] secure attention unavailable: display too small\n",
            );
        } else if self.prompt.is_some() && self.message.is_none() {
            self.armed = true;
            #[cfg(feature = "uac-gui-lifecycle-test")]
            sunlight_ipc::debug_log("[GUI-01B] attention armed\n");
            self.focus = Focus::Password;
        } else if self.message.is_none() {
            self.finish(Message::NoRequest);
        }
        Some(true)
    }

    pub(super) fn text(&mut self, character: char) {
        if self.armed
            && self.focus == Focus::Password
            && !character.is_control()
            && self.length + character.len_utf8() <= self.secret.len()
        {
            character.encode_utf8(&mut self.secret[self.length..]);
            self.length += character.len_utf8();
        }
    }

    pub(super) fn key(
        &mut self,
        code: u8,
        pressed: bool,
        repeated: bool,
        shift: bool,
        alt: bool,
    ) -> bool {
        if !pressed {
            return false;
        }
        match code {
            _ if repeated && code != 0x0e => return false,
            0x01 | 0x3e if code == 0x01 || alt => self.action = Some(Focus::Cancel),
            0x0f => {
                let order = [
                    Focus::Cancel,
                    Focus::Save,
                    Focus::Details,
                    Focus::Theme,
                    Focus::Password,
                    Focus::Approve,
                ];
                let current = order
                    .iter()
                    .position(|&focus| focus == self.focus)
                    .unwrap_or(0);
                for offset in 1..=order.len() {
                    let index = if shift {
                        (current + order.len() - offset) % order.len()
                    } else {
                        (current + offset) % order.len()
                    };
                    if self.enabled(order[index]) {
                        self.focus = order[index];
                        break;
                    }
                }
            }
            0x0e if self.armed && self.focus == Focus::Password && self.length != 0 => {
                let old = self.length;
                self.length -= 1;
                while self.length > 0 && self.secret[self.length] & 0xc0 == 0x80 {
                    self.length -= 1;
                }
                clear_secret(&mut self.secret[self.length..old]);
                return false;
            }
            0x1c if self.focus == Focus::Password => self.focus = Focus::Approve,
            0x1c => self.activate(self.focus),
            _ => return false,
        }
        true
    }

    pub(super) fn pointer(
        &mut self,
        width: u32,
        height: u32,
        point: Point,
        left: bool,
        prev_left: bool,
    ) -> bool {
        if left == prev_left {
            return false;
        }
        let Some(layout) = Layout::new(width, height, self.expanded) else {
            return false;
        };
        let target = if layout.close.contains(point) {
            Some(Focus::Cancel)
        } else {
            layout.controls.into_iter().find_map(|(focus, rect)| {
                (self.enabled(focus) && rect.contains(point)).then_some(focus)
            })
        };
        if left {
            self.click = target;
            if let Some(focus) = target {
                self.focus = focus;
            }
        } else if let Some(focus) = self.click.take() {
            if target == Some(focus) {
                self.activate(focus);
            }
        }
        true
    }

    fn enabled(&self, focus: Focus) -> bool {
        if focus == Focus::Cancel {
            return true;
        }
        if self.message.is_some() {
            return false;
        }
        match focus {
            Focus::Save => self.prompt.as_ref().is_some_and(|prompt| prompt.can_copy),
            Focus::Approve | Focus::Password => self.armed,
            _ => true,
        }
    }

    fn activate(&mut self, focus: Focus) {
        if !self.enabled(focus) {
            return;
        }
        match focus {
            Focus::Details => self.expanded = !self.expanded,
            Focus::Theme => self.light = !self.light,
            Focus::Password => (),
            Focus::Approve if self.length == 0 => self.focus = Focus::Password,
            focus => self.action = Some(focus),
        }
    }

    fn decide(&mut self, action: Focus) {
        let Some(prompt) = &self.prompt else {
            self.reset();
            return;
        };
        let (issuer, id, deadline) = (prompt.issuer, prompt.id, prompt.deadline);
        if action == Focus::Cancel {
            if matches!(self.message, None | Some(Message::Unavailable))
                && monotonic_millis() < deadline
            {
                let cancelled = self
                    .uac
                    .and_then(|endpoint| {
                        call(
                            endpoint,
                            request(wire::GUI_DECIDE, issuer, id).word(2, Decision::Cancel as u64),
                        )
                    })
                    .is_some_and(|reply| {
                        is_outcome(&reply, Outcome::Cancelled) || is_outcome(&reply, Outcome::Stale)
                    });
                if !cancelled {
                    self.cancellation = Some(Cancellation {
                        session: prompt.session,
                        issuer,
                        id,
                        deadline,
                    });
                }
            }
            self.reset();
            return;
        }
        if self.message.is_some() {
            self.reset();
            return;
        }
        if monotonic_millis() >= deadline {
            self.finish(Message::Expired);
            return;
        }
        let Some(endpoint) = self.uac else {
            self.finish(Message::Unavailable);
            return;
        };
        match action {
            Focus::Save => {
                let reply = call(
                    endpoint,
                    request(wire::GUI_DECIDE, issuer, id).word(2, Decision::SaveOrdinary as u64),
                );
                if reply.is_some_and(|reply| is_outcome(&reply, Outcome::SaveOrdinary)) {
                    self.reset();
                } else {
                    self.finish(Message::Unavailable);
                }
            }
            Focus::Approve if self.armed && self.length != 0 => {
                let reply = self.authorize(endpoint, issuer, id);
                if reply.is_some_and(|reply| is_outcome(&reply, Outcome::Approved)) {
                    self.finish(Message::Approved);
                } else {
                    self.finish(Message::Declined);
                }
            }
            _ => self.reset(),
        }
    }

    fn authorize(&mut self, endpoint: CapabilityToken, issuer: u64, id: u64) -> Option<IpcMsg> {
        let Ok((buffer, token)) = shm_alloc() else {
            self.clear_input();
            return None;
        };
        let page = unsafe { core::slice::from_raw_parts_mut(buffer, SECRET_LIMIT + 1) };
        page[..SECRET_LIMIT].copy_from_slice(&self.secret);
        page[SECRET_LIMIT] = 0;
        self.clear_input();
        let reply = ipc_call_timeout(
            endpoint,
            request(wire::GUI_AUTH, issuer, id).with_cap(0, token),
            1_500,
        )
        .ok();
        clear_secret(page);
        let released = shm_free(token).is_ok();
        sunlight_ipc::debug_log(if released {
            "[UAC-GUI-01] display secret mapping released\n"
        } else {
            "[UAC-GUI-01] display secret mapping release failed\n"
        });
        reply
    }

    pub(super) fn paint(&self, canvas: &mut Canvas, width: u32, height: u32, clip: Rect) {
        let Some(layout) = (fits(width, height))
            .then(|| Layout::new(width, height, self.expanded))
            .flatten()
        else {
            let mut fallback = canvas.sub_canvas(clip);
            fallback.fill_rect(Rect::new(0, 0, clip.w, clip.h), Color(0x202024));
            let title = TextStyle::new(FontRole::UiTitle, Color(0xffc35e));
            let body = TextStyle::new(FontRole::UiRegular, Color(0xfff0df));
            sun_font::draw_text(
                &mut fallback,
                "Sunlight authorization unavailable",
                20 - clip.x,
                20 - clip.y,
                &title,
            );
            sun_font::draw_text(
                &mut fallback,
                "Display is too small. Press Esc to dismiss.",
                20 - clip.x,
                56 - clip.y,
                &body,
            );
            return;
        };
        let theme = if self.light {
            Theme::sunlight_light()
        } else {
            Theme::sunlight_dark()
        };
        let gold = Color(if self.light { 0x805005 } else { 0xffc35e });
        let card = layout.card;
        let mut canvas = canvas.sub_canvas(clip);
        let local = |rect: Rect| Rect::new(rect.x - clip.x, rect.y - clip.y, rect.w, rect.h);
        let card_local = local(card);
        canvas.fill_rounded_rect(
            Rect::new(card_local.x, card_local.y + 5, card_local.w, card_local.h),
            15,
            Color(0x202027),
        );
        canvas.fill_rounded_rect(card_local, 14, theme.panel);
        canvas.stroke_rounded_rect(card_local, 14, 1, theme.border);
        let left = card.x - clip.x + 24;
        let top = card.y - clip.y;
        let text = |canvas: &mut Canvas, value: &str, xpos, ypos, role, color| {
            sun_font::draw_text(canvas, value, xpos, ypos, &TextStyle::new(role, color));
        };
        let regular = FontRole::UiRegular;
        let medium = FontRole::UiMedium;
        let label = theme.text_muted;
        let foreground = theme.text;
        let badge = Rect::new(left, top + 20, 38, 38);
        canvas.fill_rounded_rect(badge, 10, theme.panel_alt);
        for (row, wide) in [8, 14, 18, 18, 18, 18, 18, 16, 14, 12, 8, 4]
            .into_iter()
            .enumerate()
        {
            canvas.fill_rect(
                Rect::new(left + 19 - wide as i32 / 2, top + 28 + row as i32, wide, 1),
                gold,
            );
        }
        text(
            &mut canvas,
            "SUNLIGHT AUTHORIZATION",
            left + 52,
            top + 19,
            medium,
            gold,
        );
        text(
            &mut canvas,
            "Authorize a protected change",
            left + 52,
            top + 37,
            FontRole::UiTitle,
            foreground,
        );
        sun_font::draw_text_centered(
            &mut canvas,
            local(layout.close),
            "×",
            &TextStyle::new(FontRole::UiTitle, label),
        );

        if let Some(prompt) = &self.prompt {
            let description = match prompt.operation.action {
                Action::Create => "Create a protected file",
                Action::Replace => "Replace the contents of a protected file",
                Action::Mkdir => "Create a protected directory",
            };
            text(&mut canvas, description, left, top + 78, medium, foreground);
            let mut destination = String::new();
            let _ = write!(
                destination,
                "{}/{}",
                wire::DIRECTORY,
                char::from(prompt.operation.leaf)
            );
            canvas.fill_rounded_rect(
                Rect::new(left - 8, top + 107, card.w - 32, 48),
                6,
                theme.panel_alt,
            );
            text(&mut canvas, "DESTINATION", left, top + 112, regular, label);
            text(
                &mut canvas,
                &destination,
                left,
                top + 132,
                medium,
                foreground,
            );
            text(
                &mut canvas,
                wire::APP_NAME,
                left,
                top + 171,
                medium,
                foreground,
            );
            text(
                &mut canvas,
                "/bin/runas · Built-in image · Publisher not verified",
                left,
                top + 193,
                regular,
                label,
            );
            let mut detail = String::new();
            let _ = write!(
                detail,
                "{} · Local session {}",
                prompt.login, prompt.session.id
            );
            text(
                &mut canvas,
                "Requesting account",
                left,
                top + 223,
                regular,
                label,
            );
            text(
                &mut canvas,
                &detail,
                left + 160,
                top + 223,
                regular,
                foreground,
            );
            text(&mut canvas, "Permission", left, top + 248, regular, label);
            text(
                &mut canvas,
                "One operation · Up to 15 seconds",
                left + 160,
                top + 248,
                regular,
                foreground,
            );
            detail.clear();
            let _ = write!(detail, "Request expires in {} s", self.seconds);
            text(&mut canvas, &detail, left, top + 275, regular, label);
        }
        let auth_y = top + 312;
        let status = match self.message {
            Some(Message::NoRequest) => "No authorization request for this desktop.",
            Some(Message::Expired) => "Request expired. No authorization was given.",
            Some(Message::Unavailable) => "Request is no longer available.",
            Some(Message::Declined) => "Authorization declined or unavailable.",
            Some(Message::Approved) => "Authorization issued for one operation.",
            None if self.armed => "Administrator password (US)",
            None => "Administrator authentication required",
        };
        text(&mut canvas, status, left, auth_y, medium, foreground);
        if self.armed {
            let password = local(layout.rect(Focus::Password));
            canvas.fill_rounded_rect(password, 6, theme.panel_alt);
            canvas.stroke_rounded_rect(
                password,
                6,
                if self.focus == Focus::Password { 2 } else { 1 },
                if self.focus == Focus::Password {
                    gold
                } else {
                    theme.border
                },
            );
            text(
                &mut canvas,
                "Type password (characters hidden)",
                left + 10,
                auth_y + 31,
                regular,
                label,
            );
        } else if self.message.is_none() {
            text(
                &mut canvas,
                "Press Ctrl+Alt+A before typing a password.",
                left,
                auth_y + 28,
                regular,
                label,
            );
        }
        if self.expanded {
            if let Some(prompt) = &self.prompt {
                let mut detail = String::new();
                let _ = write!(
                    detail,
                    "{}  ·  UID {} / GID {}",
                    wire::APP_EXECUTABLE,
                    prompt.uid,
                    prompt.gid
                );
                text(&mut canvas, &detail, left, top + 434, regular, foreground);
                detail.clear();
                let _ = write!(
                    detail,
                    "Session {}:{}  ·  Request {}:{}",
                    prompt.session.id, prompt.session.epoch, prompt.issuer, prompt.id
                );
                text(&mut canvas, &detail, left, top + 456, regular, label);
                text(
                    &mut canvas,
                    prompt.operation.action.description(),
                    left,
                    top + 478,
                    regular,
                    label,
                );
            }
        }
        for (focus, rect) in layout.controls {
            if focus == Focus::Password
                || (self.message.is_some() && focus != Focus::Cancel)
                || (focus == Focus::Save && !self.enabled(focus))
            {
                continue;
            }
            let enabled = self.enabled(focus);
            let focused = self.focus == focus;
            let button = local(rect);
            let title = match focus {
                Focus::Cancel if self.message.is_some() => "Dismiss",
                Focus::Cancel => "Cancel",
                Focus::Save => "Save a Copy",
                Focus::Details if self.expanded => "Hide details",
                Focus::Details => "Technical details",
                Focus::Theme if self.light => "Dark mode",
                Focus::Theme => "Light mode",
                Focus::Approve => "Authorize Once",
                Focus::Password => continue,
            };
            canvas.fill_rounded_rect(button, 6, theme.panel_alt);
            canvas.stroke_rounded_rect(
                button,
                6,
                if focused { 2 } else { 1 },
                if focused || (focus == Focus::Approve && enabled) {
                    gold
                } else {
                    theme.border
                },
            );
            sun_font::draw_text_centered(
                &mut canvas,
                button,
                title,
                &TextStyle::new(medium, if enabled { foreground } else { label }),
            );
        }
    }
}

fn shaped(reply: &IpcMsg, label: u64, words: u32) -> bool {
    reply.label == label && reply.word_count == words && reply.cap_count == 0
}

fn is_outcome(reply: &IpcMsg, outcome: Outcome) -> bool {
    shaped(reply, wire::RESULT, 1) && reply.words[0] == outcome as u64
}

fn call(endpoint: CapabilityToken, msg: IpcMsg) -> Option<IpcMsg> {
    ipc_call_timeout(endpoint, msg, 70).ok()
}

fn request(label: u64, issuer: u64, id: u64) -> IpcMsg {
    IpcMsg::with_label(label).word(0, issuer).word(1, id)
}

fn session_message(label: u64, session: SessionRef) -> IpcMsg {
    request(label, session.id, session.epoch)
}

fn load_prompt(endpoint: CapabilityToken, reply: IpcMsg, session: SessionRef) -> Option<Prompt> {
    let issuer = reply.words[0];
    let id = reply.words[1];
    let identity = call(endpoint, request(wire::GUI_IDENTITY, issuer, id))?;
    let account = call(endpoint, request(wire::GUI_ACCOUNT, issuer, id))?;
    if !shaped(&identity, wire::GUI_IDENTITY, 4)
        || !shaped(&account, wire::DETAILS, 4)
        || (identity.words[2], identity.words[3]) != (session.id, session.epoch)
    {
        return None;
    }
    let mut login = [0u8; 32];
    for (chunk, word) in login.chunks_exact_mut(8).zip(account.words) {
        chunk.copy_from_slice(&word.to_le_bytes());
    }
    let end = login.iter().position(|&byte| byte == 0)?;
    let name = core::str::from_utf8(&login[..end]).ok()?;
    Some(Prompt {
        issuer,
        id,
        session,
        operation: Operation::decode(reply.words[2] & !wire::GUI_CAN_COPY, 0)?,
        deadline: reply.words[3],
        uid: identity.words[0],
        gid: identity.words[1],
        login: String::from(name),
        can_copy: reply.words[2] & wire::GUI_CAN_COPY != 0,
    })
}

struct Layout {
    card: Rect,
    close: Rect,
    controls: [(Focus, Rect); 6],
}

impl Layout {
    fn new(width: u32, height: u32, expanded: bool) -> Option<Self> {
        let card_height = if expanded { 566 } else { 474 };
        if width < WIDTH + 32 || height < card_height + 32 {
            return None;
        }
        let left = ((width - WIDTH) / 2) as i32;
        let top = ((height - card_height) / 2) as i32;
        let bottom = top + card_height as i32 - 56;
        Some(Self {
            card: Rect::new(left, top, WIDTH, card_height),
            close: Rect::new(left + 491, top + 16, 30, 30),
            controls: [
                (Focus::Cancel, Rect::new(left + 24, bottom, 90, 36)),
                (Focus::Save, Rect::new(left + 122, bottom, 126, 36)),
                (Focus::Details, Rect::new(left + 24, top + 382, 151, 32)),
                (Focus::Theme, Rect::new(left + 184, top + 382, 112, 32)),
                (
                    Focus::Password,
                    Rect::new(left + 24, top + 334, WIDTH - 48, 34),
                ),
                (Focus::Approve, Rect::new(left + 354, bottom, 162, 36)),
            ],
        })
    }

    fn rect(&self, focus: Focus) -> Rect {
        self.controls
            .iter()
            .find(|(control, _)| *control == focus)
            .unwrap()
            .1
    }
}

pub(super) fn fits(width: u32, height: u32) -> bool {
    Layout::new(width, height, true).is_some()
}
