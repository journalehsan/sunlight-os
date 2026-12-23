use super::{account, wire, Decision, Identity, Outcome, Queue, Request};
use sunlight_ipc::{
    accounts::{clear_secret, SECRET_LIMIT},
    monotonic_millis, shm_free, shm_map_sized, IpcMsg,
};
use sunlight_uac::{accounts::parse_snapshot, auth::verify_shadow_credentials};
use zeroize::Zeroizing;

impl Queue {
    pub(super) fn graphical(&mut self, msg: &IpcMsg) -> IpcMsg {
        let (words, caps) = match msg.label {
            wire::GUI_NEXT => (4, 0),
            wire::GUI_ACCOUNT | wire::GUI_IDENTITY | wire::GUI_RETIRE => (2, 0),
            wire::GUI_DECIDE => (3, 0),
            wire::GUI_AUTH => (3, 1),
            _ => return Outcome::Denied.reply(),
        };
        if msg.word_count != words || msg.cap_count != caps {
            return Outcome::Denied.reply();
        }
        let Some(display) = wire::peer(wire::Peer::GraphicalReviewer, msg.badge) else {
            return Outcome::Denied.reply();
        };
        self.sweep();
        match msg.label {
            wire::GUI_RETIRE => {
                for slot in &mut self.requests {
                    if slot.is_some_and(|request| {
                        in_session(request, msg.words[0], msg.words[1])
                    }) {
                        *slot = None;
                    }
                }
                return Outcome::Cancelled.reply();
            }
            wire::GUI_NEXT => {
                let request = self
                    .requests
                    .iter_mut()
                    .flatten()
                    .filter(|request| {
                        in_session(**request, msg.words[0], msg.words[1])
                            && request.state == Outcome::Pending
                            && request.reviewer.is_none_or(|reviewer| reviewer == display)
                            && ((msg.words[2] == 0 && msg.words[3] == 0)
                                || (request.owner.observer_incarnation == msg.words[2]
                                    && request.id == msg.words[3]))
                    })
                    .min_by_key(|request| request.id);
                let Some(request) = request else {
                    return Outcome::Stale.reply();
                };
                request.reviewer = Some(display);
                return IpcMsg::with_label(wire::GUI_NEXT)
                    .word(0, request.owner.observer_incarnation)
                    .word(1, request.id)
                    .word(2, request.operation.spec() & 0xfff)
                    .word(3, request.deadline);
            }
            _ => {}
        }

        let Some(request) = self.requests.iter_mut().flatten().find(|request| {
            request.graphical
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
                    value if value == Decision::SaveOrdinary as u64
                        && request.operation.action != wire::Action::Mkdir =>
                    {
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
                    if accepted { Outcome::Approved } else { Outcome::Cancelled },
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
    let Ok(length) = usize::try_from(msg.words[2]) else { return false };
    if !(1..=SECRET_LIMIT).contains(&length) {
        return false;
    }
    let token = msg.caps[0];
    let Ok((ptr, capacity)) = shm_map_sized(token) else { return false };
    let mut secret = Zeroizing::new([0u8; SECRET_LIMIT]);
    if capacity >= SECRET_LIMIT {
        unsafe {
            core::ptr::copy_nonoverlapping(ptr, secret.as_mut_ptr(), length);
            clear_secret(core::slice::from_raw_parts_mut(ptr, SECRET_LIMIT));
        }
    }
    let _ = shm_free(token);
    capacity >= SECRET_LIMIT && verify_admin(&secret[..length])
}

fn verify_admin(secret: &[u8]) -> bool {
    use crate::account_service::read;
    let Ok(passwd) = read(b"/etc/passwd") else { return false };
    let Ok(groups) = read(b"/etc/group") else { return false };
    let Ok(accounts) = parse_snapshot(&passwd, &groups) else { return false };
    let mut administrators = accounts.users().iter().filter(|user| (user.uid, user.gid) == (0, 0));
    let Some(admin) = administrators.next() else { return false };
    if administrators.next().is_some() {
        return false;
    }
    let Ok(shadow) = read(b"/etc/shadow") else { return false };
    verify_shadow_credentials(
        &passwd,
        &Zeroizing::new(shadow),
        admin.login().as_bytes(),
        secret,
    )
    .is_ok_and(|verified| (verified.uid, verified.gid) == (0, 0))
}
