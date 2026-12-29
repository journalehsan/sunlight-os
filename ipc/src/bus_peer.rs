//! Narrow ValidateSessionCaller observations for the keyboard and event broker.
use super::{account_session::SessionRef, raw_syscall, SunlightSyscall};
pub const CALLER: u64 = 0x534201;
pub const LIVE: u64 = 0x534202;
pub const ACTIVE: u64 = 0x534203;
pub const KEYBOARD: u64 = 1;
pub const DISPLAY: u64 = 2;
pub const PANEL: u64 = 3;
pub const SHELL: u64 = 4;
pub const MANAGER: u64 = 5;
pub const APPLICATION: u64 = 6;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer {
    pub pid: u64,
    pub generation: u64,
    pub role: u64,
    pub session: SessionRef,
}
pub fn observe(pid: u64, kind: u64) -> Option<Peer> {
    let (role, m) = unsafe {
        raw_syscall(
            SunlightSyscall::ValidateSessionCaller,
            pid,
            kind,
            0,
            0,
            0,
            0,
            0,
        )
    };
    matches!(role, KEYBOARD | DISPLAY | PANEL | SHELL | MANAGER | APPLICATION).then_some(Peer {
        pid,
        generation: m.words[0],
        role,
        session: SessionRef {
            id: m.words[1],
            epoch: m.words[2],
        },
    })
}
pub fn active(s: SessionRef) -> bool {
    let (r, _) = unsafe {
        raw_syscall(
            SunlightSyscall::ValidateSessionCaller,
            s.id,
            ACTIVE,
            s.epoch,
            0,
            0,
            0,
            0,
        )
    };
    r == 1
}
