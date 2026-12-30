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
pub const TERMINAL: u64 = 8;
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
    matches!(
        role,
        KEYBOARD | DISPLAY | PANEL | SHELL | MANAGER | APPLICATION | CONTROLLER | TERMINAL
    )
    .then_some(Peer {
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

pub const CONTROLLER: u64 = 7;
pub const SEQUENCE: u64 = 0x534204;
pub const WAIT: u64 = 0x534205;
pub const SIGNAL: u64 = 0x534206;
pub const READY: u64 = 0x534207;
pub const IMAGE: u64 = 0x534208;
pub const PROVIDER: u64 = 0x534209;

fn hint(pid: u64, op: u64, arg: u64) -> (u64, super::IpcMsg) {
    unsafe {
        raw_syscall(
            SunlightSyscall::ValidateSessionCaller,
            pid,
            op,
            arg,
            0,
            0,
            0,
            0,
        )
    }
}
pub fn sequence() -> u64 {
    hint(0, SEQUENCE, 0).0
}
pub fn wait(sequence: u64) {
    hint(0, WAIT, sequence);
}
pub fn signal(peer: Peer) {
    hint(peer.pid, SIGNAL, peer.generation);
}
pub fn provider(peer: Peer) {
    hint(peer.pid, PROVIDER, peer.generation);
}
pub fn ready() {
    hint(0, READY, 0);
}
pub fn image(pid: u64, generation: u64) -> [u8; 24] {
    let (ok, m) = hint(pid, IMAGE, generation);
    let mut name = [0; 24];
    if ok == 1 {
        for (out, w) in name.chunks_exact_mut(8).zip(m.words) {
            out.copy_from_slice(&w.to_le_bytes());
        }
    }
    name
}
