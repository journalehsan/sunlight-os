//! Desktop state is separate from the IRQ decoder, TTY seat and protected input.
use crate::Keyboard;
use sunbus::{Client, Event, Topic};
use sunlight_ipc::{
    account_session::SessionRef,
    bus_peer::{self as auth, Peer},
    ipc_call_timeout, nameserver_lookup_timeout, IpcMsg, KbdMsg,
};
const ACTIVATE: u64 = 0x4b01;
const READ: u64 = 0x4b02;
const SELECT: u64 = 0x4b03;
const CONFIGURE: u64 = 0x4b04;
const SNAPSHOT: u64 = 0x4b05;
pub const REFRESH: u64 = 0x4b06;

fn pack(k: &Keyboard, rev: u64, label: u64) -> IpcMsg {
    let mut b = [0; 24];
    b[..18].copy_from_slice(&k.preferences());
    b[18] = k.selected as u8;
    let mut m = IpcMsg::with_label(label).word(3, rev);
    for (i, c) in b.chunks_exact(8).enumerate() {
        m.words[i] = u64::from_le_bytes(c.try_into().unwrap())
    }
    m
}
fn apply(k: &mut Keyboard, m: &IpcMsg) -> bool {
    if m.word_count != 4 || m.cap_count != 0 {
        return false;
    }
    let mut b = [0; 24];
    for (c, w) in b.chunks_exact_mut(8).zip(m.words) {
        c.copy_from_slice(&w.to_le_bytes())
    }
    if b[18] >= b[2]
        || b[19..] != [0; 5]
        || u16::from_le_bytes([b[6], b[7]]) > 1000
        || !k.configure(&b[..18])
    {
        return false;
    }
    k.selected = b[18] as usize;
    true
}

#[derive(Default)]
pub struct Owner {
    session: Option<SessionRef>,
    keyboard: Keyboard,
    revision: u64,
    bus: Client,
}
impl Owner {
    pub fn serve(&mut self, m: IpcMsg) {
        let mut events = [None; 2];
        let reply = auth::observe(m.badge, auth::CALLER)
            .and_then(|p| self.dispatch(p, m, &mut events, auth::active));
        sunlight_ipc::ipc_reply(reply.unwrap_or(IpcMsg::with_label(0)));
        for event in events.into_iter().flatten() {
            self.bus.publish(event);
        }
    }
    fn dispatch(
        &mut self,
        p: Peer,
        m: IpcMsg,
        events: &mut [Option<Event>; 2],
        active: impl Fn(SessionRef) -> bool,
    ) -> Option<IpcMsg> {
        if m.cap_count != 0 {
            return None;
        }
        if p.role == auth::DISPLAY && m.label == ACTIVATE && m.word_count == 2 {
            let s = SessionRef {
                id: m.words[0],
                epoch: m.words[1],
            };
            if !active(s) {
                return None;
            }
            if self.session != Some(s) {
                self.session = Some(s);
                self.keyboard = Keyboard::default();
                self.revision = self.revision.checked_add(1)?;
            }
            return Some(pack(&self.keyboard, self.revision, SNAPSHOT));
        }
        let session = self.session?;
        if !active(session)
            || !(p.role == auth::DISPLAY
                || matches!(p.role, auth::PANEL | auth::SHELL) && p.session == session)
        {
            return None;
        }
        let before = self.keyboard.active();
        let prefs = self.keyboard.preferences();
        match m.label {
            READ if m.word_count == 0 => {}
            SELECT
                if m.word_count == 2
                    && m.words[1] == self.revision
                    && m.words[0] < (self.keyboard.enabled_count as u64) =>
            {
                self.keyboard.selected = m.words[0] as usize;
            }
            CONFIGURE
                if matches!(p.role, auth::PANEL | auth::DISPLAY)
                    && m.words[3] == self.revision
                    && apply(&mut self.keyboard, &m) => {}
            _ => return None,
        }
        let config = self.keyboard.preferences() != prefs;
        let layout = before != self.keyboard.active();
        if config || layout {
            self.revision = self.revision.checked_add(1)?;
            let event = |topic| Event {
                topic,
                session,
                revision: self.revision,
            };
            events[0] = config.then(|| event(Topic::Configuration));
            events[1] = layout.then(|| event(Topic::Layout));
        }
        Some(pack(&self.keyboard, self.revision, SNAPSHOT))
    }
}

#[derive(Default)]
pub struct Desktop {
    pub revision: u64,
    observed_delivery: bool,
    bus: Client,
}
impl Desktop {
    fn request(&self, m: IpcMsg) -> Option<IpcMsg> {
        let cap = nameserver_lookup_timeout(KbdMsg::DRIVER_ENDPOINT, 10)?;
        ipc_call_timeout(cap, m, 35)
            .ok()
            .filter(|r| r.label == SNAPSHOT && r.word_count == 4 && r.words[3] != 0)
    }
    pub fn activate(&mut self, s: SessionRef, k: &mut Keyboard) -> bool {
        let Some(r) = self.request(IpcMsg::with_label(ACTIVATE).word(0, s.id).word(1, s.epoch))
        else {
            return false;
        };
        // A failed seed must not replace the account preferences with the
        // owner's default snapshot before Display retries activation.
        let Some(reply) = self.request(pack(k, r.words[3], CONFIGURE)) else {
            return false;
        };
        self.install(k, &reply);
        self.refresh(k);
        true
    }
    pub fn configure(&mut self, k: &mut Keyboard) -> bool {
        self.mutate(k, pack(k, self.revision, CONFIGURE))
    }
    pub fn select(&mut self, k: &mut Keyboard, index: usize) -> bool {
        self.mutate(
            k,
            IpcMsg::with_label(SELECT)
                .word(0, index as u64)
                .word(1, self.revision),
        )
    }
    fn mutate(&mut self, k: &mut Keyboard, m: IpcMsg) -> bool {
        let Some(reply) = self.request(m) else {
            self.refresh(k);
            return false;
        };
        self.install(k, &reply);
        // Reconcile changes concurrent with this mutation.
        self.refresh(k);
        true
    }
    pub fn refresh(&mut self, k: &mut Keyboard) -> bool {
        // Subscribe before reading. Rejoin, transport failures and missed
        // notifications all require an unconditional snapshot.
        let mut delivered = false;
        let mut reconcile = false;
        for topic in sunbus::TOPICS {
            match self.bus.subscribe(topic) {
                Some(sunbus::Change::Changed(event)) => {
                    delivered = true;
                    reconcile |= event.revision != self.revision;
                }
                Some(sunbus::Change::Quiet) => {}
                _ => reconcile = true,
            }
        }
        if delivered && !self.observed_delivery {
            sunlight_ipc::debug_log("[sunbus] keyboard event received\n");
            self.observed_delivery = true;
        }
        if delivered && !reconcile {
            return false;
        }
        let Some(r) = self.request(IpcMsg::with_label(READ)) else {
            return false;
        };
        self.install(k, &r)
    }
    fn install(&mut self, k: &mut Keyboard, r: &IpcMsg) -> bool {
        if !apply(k, r) {
            return false;
        }
        let changed = self.revision != r.words[3];
        self.revision = r.words[3];
        if changed {
            k.composition = None;
            k.switch_candidate = false;
        }
        changed
    }
    pub fn disconnect(&mut self) {
        if self.revision != 0 {
            for topic in sunbus::TOPICS {
                self.bus.unsubscribe(topic);
            }
        }
        *self = Self::default();
    }
    pub fn notify_display(&self) {
        if let Some(ep) = nameserver_lookup_timeout("display_server", 10) {
            let _ = ipc_call_timeout(ep, IpcMsg::with_label(REFRESH), 60);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_changes_and_snapshot_reconciliation() {
        let session = SessionRef { id: 17, epoch: 3 };
        let panel = Peer {
            pid: 20,
            generation: 5,
            role: auth::PANEL,
            session,
        };
        let shell = Peer {
            role: auth::SHELL,
            ..panel
        };
        let display = Peer {
            role: auth::DISPLAY,
            ..panel
        };
        let other = Peer {
            session: SessionRef {
                epoch: 4,
                ..session
            },
            ..panel
        };
        let mut owner = Owner::default();
        let mut events = [None; 2];
        let activate = IpcMsg::with_label(ACTIVATE).word(0, 17).word(1, 3);
        let active = |s| s == session;
        assert!(owner
            .dispatch(panel, activate, &mut events, active)
            .is_none());
        assert!(owner
            .dispatch(display, activate, &mut events, |_| false)
            .is_none());
        let snapshot = owner
            .dispatch(display, activate, &mut events, active)
            .unwrap();
        let mut edit = Keyboard::default();
        assert!(apply(&mut edit, &snapshot));
        assert!(edit.add_layout("ir"));
        let configure = pack(&edit, snapshot.words[3], CONFIGURE);
        for p in [shell, other] {
            assert!(owner.dispatch(p, configure, &mut events, active).is_none())
        }
        let committed = owner
            .dispatch(panel, configure, &mut events, active)
            .unwrap();
        assert_eq!(events[0].unwrap().topic, Topic::Configuration);
        assert!(events[1].is_none());
        assert!(owner
            .dispatch(panel, configure, &mut events, active)
            .is_none());
        let select = IpcMsg::with_label(SELECT)
            .word(0, 1)
            .word(1, committed.words[3]);
        let changed = owner.dispatch(shell, select, &mut events, active).unwrap();
        assert_eq!(
            events[1],
            Some(Event {
                topic: Topic::Layout,
                session,
                revision: changed.words[3]
            })
        );
        let read = IpcMsg::with_label(READ);
        assert!(owner.dispatch(other, read, &mut events, active).is_none());
        assert!(owner
            .dispatch(panel, read, &mut events, |_| false)
            .is_none());
        let mut recovered = Keyboard::default();
        assert!(apply(
            &mut recovered,
            &owner.dispatch(panel, read, &mut events, active).unwrap()
        ));
        assert_eq!(recovered.active(), "ir");
        assert_eq!(recovered.preferences(), edit.preferences());
    }
    #[test]
    fn reject_invalid_active_index_without_partial_apply() {
        let mut seat = Keyboard::default();
        let mut edit = Keyboard::default();
        edit.add_layout("ir");
        let mut m = pack(&edit, 1, CONFIGURE);
        m.words[2] |= 2 << 16;
        assert!(!apply(&mut seat, &m));
        assert_eq!(seat.layouts().count(), 1);
    }
}
