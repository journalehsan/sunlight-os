use super::{account, wire, Decision, Identity, Outcome, Queue, Request};
use sunlight_ipc::{
    accounts::{clear_secret, SECRET_LIMIT},
    monotonic_millis, shm_free, shm_map_sized, IpcMsg,
};
use sunlight_uac::{accounts::parse_snapshot, auth::verify_shadow_credentials};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct Desktop {
    pub(super) display: Identity,
    session: u64,
    epoch: u64,
}

impl Desktop {
    pub(super) fn is_live(self) -> bool {
        wire::peer(wire::Peer::InspectDisplay, self.display.pid) == Some(self.display)
    }

    pub(super) fn matches(self, owner: Identity) -> bool {
        (self.session, self.epoch) == (owner.session, owner.epoch) && self.is_live()
    }
}

impl Queue {
    pub(crate) fn graphical_pending(&self) -> (usize, usize) {
        self.requests
            .iter()
            .flatten()
            .filter(|request| request.graphical)
            .fold((0, 0), |(outstanding, approved), request| {
                (
                    outstanding + 1,
                    approved + usize::from(request.state == Outcome::Approved),
                )
            })
    }

    pub(crate) fn log_graphical_change(&self, before: (usize, usize)) {
        let after = self.graphical_pending();
        if before != after {
            let used = crate::ALLOCATOR.lock().used();
            serial_println!(
                "[UAC-GUI-01] queue outstanding={} approved={} heap={}",
                after.0,
                after.1,
                used
            );
        }
    }

    pub(super) fn graphical(&mut self, msg: &IpcMsg) -> IpcMsg {
        let (words, caps) = match msg.label {
            wire::GUI_NEXT => (4, 0),
            wire::GUI_ACCOUNT | wire::GUI_IDENTITY | wire::GUI_RETIRE => (2, 0),
            wire::GUI_DECIDE => (3, 0),
            wire::GUI_AUTH => (2, 1),
            _ => return Outcome::Denied.reply(),
        };
        if msg.word_count != words || msg.cap_count != caps {
            return Outcome::Denied.reply();
        }
        let Some(display) = wire::peer(wire::Peer::GraphicalReviewer, msg.badge) else {
            return Outcome::Denied.reply();
        };
        self.sweep();
        let desktop = Desktop {
            display,
            session: msg.words[0],
            epoch: msg.words[1],
        };
        match msg.label {
            wire::GUI_RETIRE => {
                if self.desktop != Some(desktop) {
                    return Outcome::Stale.reply();
                }
                self.desktop = None;
                for slot in &mut self.requests {
                    if slot.is_some_and(|request| in_session(request, msg.words[0], msg.words[1])) {
                        *slot = None;
                    }
                }
                return Outcome::Cancelled.reply();
            }
            wire::GUI_NEXT => {
                if desktop.session == 0 || desktop.epoch == 0 {
                    return Outcome::Denied.reply();
                }
                if self.desktop != Some(desktop) {
                    for slot in &mut self.requests {
                        if slot.is_some_and(|request| request.graphical) {
                            *slot = None;
                        }
                    }
                    self.desktop = Some(desktop);
                }
                let request = self
                    .requests
                    .iter()
                    .flatten()
                    .filter(|request| {
                        in_session(**request, msg.words[0], msg.words[1])
                            && request.state == Outcome::Pending
                            && request.reviewer == Some(display)
                            && ((msg.words[2] == 0 && msg.words[3] == 0)
                                || (request.owner.observer_incarnation == msg.words[2]
                                    && request.id == msg.words[3]))
                    })
                    .min_by_key(|request| request.id);
                let Some(request) = request else {
                    return Outcome::Stale.reply();
                };
                return IpcMsg::with_label(wire::GUI_NEXT)
                    .word(0, request.owner.observer_incarnation)
                    .word(1, request.id)
                    .word(
                        2,
                        (request.operation.spec() & 0xfff)
                            | if request.can_copy {
                                wire::GUI_CAN_COPY
                            } else {
                                0
                            },
                    )
                    .word(3, request.deadline);
            }
            _ => {}
        }

        let Some(desktop) = self.desktop.filter(|desktop| desktop.display == display) else {
            return Outcome::Stale.reply();
        };
        let Some(request) = self.requests.iter_mut().flatten().find(|request| {
            in_session(**request, desktop.session, desktop.epoch)
                && request.state == Outcome::Pending
                && request.reviewer == Some(display)
                && request.owner.observer_incarnation == msg.words[0]
                && request.id == msg.words[1]
        }) else {
            return Outcome::Stale.reply();
        };
        match msg.label {
            wire::GUI_ACCOUNT => account(request.owner),
            wire::GUI_IDENTITY => IpcMsg::with_label(wire::GUI_IDENTITY)
                .word(0, request.owner.uid)
                .word(1, request.owner.gid)
                .word(2, request.owner.session)
                .word(3, request.owner.epoch),
            wire::GUI_DECIDE => {
                let state = match msg.words[2] {
                    value if value == Decision::Cancel as u64 => Outcome::Cancelled,
                    value if value == Decision::SaveOrdinary as u64 && request.can_copy => {
                        Outcome::SaveOrdinary
                    }
                    _ => return Outcome::Denied.reply(),
                };
                settle(request, state)
            }
            wire::GUI_AUTH => {
                let accepted = authenticate(msg) && still_live(*request, display, msg.badge);
                settle(
                    request,
                    if accepted {
                        Outcome::Approved
                    } else {
                        Outcome::Cancelled
                    },
                )
            }
            _ => Outcome::Denied.reply(),
        }
    }
}

fn in_session(request: Request, session: u64, epoch: u64) -> bool {
    request.graphical && request.owner.session == session && request.owner.epoch == epoch
}

fn still_live(request: Request, display: Identity, badge: u64) -> bool {
    monotonic_millis() < request.deadline
        && wire::peer(wire::Peer::Inspect, request.owner.pid) == Some(request.owner)
        && wire::peer(wire::Peer::GraphicalReviewer, badge) == Some(display)
}

fn settle(request: &mut Request, state: Outcome) -> IpcMsg {
    request.state = state;
    request.deadline = request
        .deadline
        .min(monotonic_millis().saturating_add(wire::AUTHORIZED_MS));
    serial_println!(
        "[UAC-GUI-01] {:?} id={}:{}",
        state,
        request.owner.observer_incarnation,
        request.id
    );
    state.reply()
}

fn authenticate(msg: &IpcMsg) -> bool {
    let token = msg.caps[0];
    let Ok((ptr, capacity)) = shm_map_sized(token) else {
        return false;
    };
    let mut secret = Zeroizing::new([0u8; SECRET_LIMIT]);
    if capacity > SECRET_LIMIT {
        unsafe {
            core::ptr::copy_nonoverlapping(ptr, secret.as_mut_ptr(), SECRET_LIMIT);
            clear_secret(core::slice::from_raw_parts_mut(ptr, SECRET_LIMIT + 1));
        }
    }
    if shm_free(token).is_err() {
        serial_println!("[UAC-GUI-01] broker secret mapping release failed");
        return false;
    }
    serial_println!("[UAC-GUI-01] broker secret mapping released");
    let length = secret
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(SECRET_LIMIT);
    capacity > SECRET_LIMIT && length != 0 && verify_admin(&secret[..length])
}

fn verify_admin(secret: &[u8]) -> bool {
    use crate::account_service::read;
    let Ok(passwd) = read(b"/etc/passwd") else {
        return false;
    };
    let Ok(groups) = read(b"/etc/group") else {
        return false;
    };
    let Ok(accounts) = parse_snapshot(&passwd, &groups) else {
        return false;
    };
    let mut administrators = accounts
        .users()
        .iter()
        .filter(|user| (user.uid, user.gid) == (0, 0));
    let Some(admin) = administrators.next() else {
        return false;
    };
    if administrators.next().is_some() {
        return false;
    }
    let Ok(shadow) = read(b"/etc/shadow") else {
        return false;
    };
    verify_shadow_credentials(
        &passwd,
        &Zeroizing::new(shadow),
        admin.login().as_bytes(),
        secret,
    )
    .is_ok_and(|verified| (verified.uid, verified.gid) == (0, 0))
}
