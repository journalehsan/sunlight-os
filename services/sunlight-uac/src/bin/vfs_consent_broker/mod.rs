use sunlight_ipc::vfs_consent::{self as wire, Decision, Identity, Operation, Outcome, Peer};
use sunlight_ipc::{
    ipc_call_timeout, monotonic_millis, nameserver_lookup_timeout, CapabilityToken, IpcMsg,
};

#[cfg(feature = "uac-gui")]
mod graphical;

const CAPACITY: usize = 8;

#[derive(Clone, Copy)]
struct Request {
    id: u64,
    owner: Identity,
    operation: Operation,
    vfs: CapabilityToken,
    target_stamp: u64,
    deadline: u64,
    state: Outcome,
    reviewer: Option<Identity>,
    graphical: bool,
    #[cfg(feature = "uac-gui")]
    can_copy: bool,
}

pub(super) struct Queue {
    requests: [Option<Request>; CAPACITY],
    next: u64,
    #[cfg(feature = "uac-gui")]
    desktop: Option<graphical::Desktop>,
}

impl Queue {
    pub(super) const fn new() -> Self {
        Self {
            requests: [None; CAPACITY],
            next: 1,
            #[cfg(feature = "uac-gui")]
            desktop: None,
        }
    }

    pub(super) fn has_pending(&self) -> bool {
        self.requests.iter().any(Option::is_some)
    }

    pub(super) fn sweep(&mut self) {
        #[cfg(feature = "uac-gui")]
        if self.desktop.is_some_and(|desktop| !desktop.is_live()) {
            self.desktop = None;
        }
        let now = monotonic_millis();
        for slot in &mut self.requests {
            if let Some(request) = *slot {
                let cause = if now >= request.deadline {
                    Some("expired")
                } else if wire::peer(Peer::Inspect, request.owner.pid) != Some(request.owner)
                    || (request.graphical
                        && request.reviewer.is_some_and(|display| {
                            wire::peer(Peer::InspectDisplay, display.pid) != Some(display)
                        }))
                {
                    Some("retired")
                } else {
                    None
                };
                if let Some(cause) = cause {
                    *slot = None;
                    serial_println!(
                        "[UAC-VFS-03] {} id={}:{}",
                        cause,
                        request.owner.observer_incarnation,
                        request.id
                    );
                }
            }
        }
    }

    pub(super) fn handle(&mut self, msg: &IpcMsg) -> Option<IpcMsg> {
        #[cfg(feature = "uac-gui")]
        if wire::graphical_review(msg.label) {
            return Some(self.graphical(msg));
        }
        let (kind, words) = match msg.label {
            wire::REQUEST | wire::STATUS | wire::CANCEL | wire::COMMIT => (Peer::Requester, 2),
            #[cfg(feature = "uac-gui")]
            wire::GUI_REQUEST => (Peer::Requester, 3),
            wire::REVIEW | wire::DETAILS => (Peer::Reviewer, 2),
            wire::DECIDE => (Peer::Reviewer, 3),
            _ => return None,
        };
        if msg.word_count != words || msg.cap_count != 0 {
            return Some(Outcome::Denied.reply());
        }
        let Some(caller) = wire::peer(kind, msg.badge) else {
            return Some(Outcome::Denied.reply());
        };
        self.sweep();
        if matches!(msg.label, wire::REQUEST | wire::GUI_REQUEST) {
            return Some(self.submit(caller, msg));
        }
        let Some(slot) = self.requests.iter_mut().find(|slot| {
            slot.is_some_and(|request| {
                request.owner.observer_incarnation == msg.words[0]
                    && request.id == msg.words[1]
                    && (if kind == Peer::Reviewer {
                        !request.graphical
                    } else {
                        request.owner == caller
                    })
            })
        }) else {
            return Some(Outcome::Stale.reply());
        };
        let request = slot.as_mut().unwrap();
        let result = match msg.label {
            wire::STATUS => {
                let state = request.state;
                if matches!(state, Outcome::Cancelled | Outcome::SaveOrdinary) {
                    *slot = None;
                }
                state.reply()
            }
            wire::CANCEL => {
                *slot = None;
                Outcome::Cancelled.reply()
            }
            wire::REVIEW if request.state == Outcome::Pending => {
                request.reviewer = Some(caller);
                IpcMsg::with_label(wire::REVIEW)
                    .word(0, request.operation.spec())
                    .word(1, request.operation.value())
                    .word(2, request.owner.uid)
                    .word(3, request.deadline.saturating_sub(monotonic_millis()))
            }
            wire::DETAILS
                if request.state == Outcome::Pending && request.reviewer == Some(caller) =>
            {
                account(request.owner)
            }
            wire::DECIDE
                if request.state == Outcome::Pending && request.reviewer == Some(caller) =>
            {
                let now = monotonic_millis();
                if now >= request.deadline
                    || wire::peer(Peer::Inspect, request.owner.pid) != Some(request.owner)
                {
                    *slot = None;
                    return Some(Outcome::Stale.reply());
                }
                request.state = match msg.words[2] {
                    value if value == Decision::Cancel as u64 => Outcome::Cancelled,
                    value if value == Decision::SaveOrdinary as u64 => Outcome::SaveOrdinary,
                    value if value == Decision::AuthorizeOnce as u64 => Outcome::Approved,
                    _ => return Some(Outcome::Denied.reply()),
                };
                request.deadline = request
                    .deadline
                    .min(now.saturating_add(wire::AUTHORIZED_MS));
                serial_println!(
                    "[UAC-VFS-03] {:?} id={}:{}",
                    request.state,
                    msg.words[0],
                    msg.words[1]
                );
                request.state.reply()
            }
            wire::COMMIT if request.state == Outcome::Approved => {
                let request = slot.take().unwrap();
                let result = apply(request);
                serial_println!(
                    "[UAC-VFS-03] consumed id={}:{} result={}",
                    msg.words[0],
                    msg.words[1],
                    result.words[0]
                );
                result
            }
            _ => Outcome::Denied.reply(),
        };
        Some(result)
    }

    fn submit(&mut self, owner: Identity, msg: &IpcMsg) -> IpcMsg {
        let Some(operation) = Operation::decode(msg.words[0], msg.words[1]) else {
            return Outcome::Denied.reply();
        };
        #[cfg(feature = "uac-gui")]
        let can_copy = match (msg.label, msg.words[2]) {
            (wire::GUI_REQUEST, 0) => false,
            (wire::GUI_REQUEST, 1) if operation.action != wire::Action::Mkdir => true,
            (wire::GUI_REQUEST, _) => return Outcome::Denied.reply(),
            _ => false,
        };
        #[cfg(feature = "uac-gui")]
        let reviewer = if msg.label == wire::GUI_REQUEST {
            let Some(desktop) = self.desktop.filter(|desktop| desktop.matches(owner)) else {
                return Outcome::Unavailable.reply();
            };
            Some(desktop.display)
        } else {
            None
        };
        #[cfg(not(feature = "uac-gui"))]
        let reviewer = None;
        if owner.revision >> 48 != 0
            || self
                .requests
                .iter()
                .flatten()
                .any(|request| request.owner == owner)
        {
            return Outcome::Busy.reply();
        }
        let Some(slot) = self.requests.iter_mut().find(|slot| slot.is_none()) else {
            if msg.label == wire::GUI_REQUEST {
                serial_println!("[UAC-GUI-01A] queue full pid={}", owner.pid);
            }
            return Outcome::Busy.reply();
        };
        let Some(vfs) = nameserver_lookup_timeout("vfs", 200) else {
            return Outcome::Unavailable.reply();
        };
        let Ok(reply) = ipc_call_timeout(
            vfs,
            IpcMsg::with_label(wire::SNAPSHOT)
                .word(0, operation.spec())
                .word(1, operation.value()),
            500,
        ) else {
            return Outcome::Unavailable.reply();
        };
        if reply.label != wire::VFS_REPLY
            || reply.word_count != 1
            || reply.cap_count != 0
            || reply.words[0] == 0
        {
            return Outcome::Denied.reply();
        }
        if wire::peer(Peer::Requester, msg.badge) != Some(owner) {
            return Outcome::Stale.reply();
        }
        let id = self.next;
        let Some(next) = id.checked_add(1) else {
            return Outcome::Unavailable.reply();
        };
        self.next = next;
        *slot = Some(Request {
            id,
            owner,
            operation,
            vfs,
            target_stamp: reply.words[0],
            deadline: monotonic_millis().saturating_add(wire::LIFETIME_MS),
            state: Outcome::Pending,
            reviewer,
            graphical: msg.label == wire::GUI_REQUEST,
            #[cfg(feature = "uac-gui")]
            can_copy,
        });
        if msg.label == wire::GUI_REQUEST {
            serial_println!(
                "[UAC-GUI-01A] requester id={}:{} pid={} action={:?} leaf={}",
                owner.observer_incarnation,
                id,
                owner.pid,
                operation.action,
                char::from(operation.leaf)
            );
        }
        serial_println!(
            "[UAC-VFS-03] pending id={}:{} uid={} gid={} session={}:{} ms={}",
            owner.observer_incarnation,
            id,
            owner.uid,
            owner.gid,
            owner.session,
            owner.epoch,
            monotonic_millis()
        );
        Outcome::Pending
            .reply()
            .word(1, owner.observer_incarnation)
            .word(2, id)
    }
}

fn account(owner: Identity) -> IpcMsg {
    let Ok(passwd) = super::account_service::read(b"/etc/passwd") else {
        return Outcome::Unavailable.reply();
    };
    let Ok(groups) = super::account_service::read(b"/etc/group") else {
        return Outcome::Unavailable.reply();
    };
    let Ok(snapshot) = sunlight_uac::accounts::parse_snapshot(&passwd, &groups) else {
        return Outcome::Unavailable.reply();
    };
    let mut matches = snapshot
        .users()
        .iter()
        .filter(|user| u64::from(user.uid) == owner.uid && u64::from(user.gid) == owner.gid);
    let Some(user) = matches.next() else {
        return Outcome::Denied.reply();
    };
    let name = user.login().as_bytes();
    if matches.next().is_some()
        || name.is_empty()
        || name.len() >= 32
        || !name
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(*byte, b'_' | b'-' | b'.'))
    {
        return Outcome::Denied.reply();
    }
    let mut packed = [0; 32];
    packed[..name.len()].copy_from_slice(name);
    let mut reply = IpcMsg::with_label(wire::DETAILS);
    for (index, word) in packed.chunks_exact(8).enumerate() {
        reply = reply.word(index, u64::from_le_bytes(word.try_into().unwrap()));
    }
    reply
}

fn apply(request: Request) -> IpcMsg {
    if monotonic_millis() >= request.deadline {
        return Outcome::Stale.reply();
    }
    let message = IpcMsg::with_label(wire::APPLY)
        .word(0, request.operation.spec() | (request.owner.revision << 16))
        .word(1, request.operation.value())
        .word(2, request.target_stamp)
        .word(3, request.deadline);
    match ipc_call_timeout(request.vfs, message, 1000) {
        Ok(reply)
            if reply.label == wire::RESULT && reply.word_count == 1 && reply.cap_count == 0 =>
        {
            reply
        }
        _ => Outcome::Unavailable.reply(),
    }
}
