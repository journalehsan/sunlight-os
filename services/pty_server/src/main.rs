#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]

//! Bounded PTY broker.
//!
//! `master -> input -> slave` and `slave -> output -> master` are separate
//! fixed-size FIFOs. Endpoint authority is an opaque role token issued by this
//! service and bound to a kernel-authenticated caller PID; an ID alone never
//! authorizes an operation.

use sunlight_ipc::{
    debug_log, pty_caller_credentials, tty_attach_process, tty_publish_winsize, CapabilityToken,
    IpcMsg, PtyCallerCredentials, PtyMsg, TerminalWinsize,
};

#[cfg(not(test))]
use sunlight_ipc::{
    endpoint_create, entropy_u64, ipc_complete_deferred_reply, ipc_defer_reply,
    ipc_deferred_reply_is_live, ipc_recv_result, ipc_recv_timeout_result, ipc_reply,
    nameserver_register, process_is_alive_generation, pty::relay, secure_entropy_ready, EndpointId,
    IpcError, ProcessExit,
};

#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

/// SSH builds split the existing slots equally between local and remote masters.
pub const MAX_SESSIONS: usize = 16;
pub const BUFFER_CAP: usize = 8192;
/// Register IPC leaves one payload word after a generation-qualified identity
/// and request length, so each transport operation carries at most eight bytes.
const CHUNK_BYTES: usize = 8;
#[cfg(feature = "remote-fixture")]
mod remote;
/// Startup fallback used only until a terminal frontend publishes its real
/// drawable grid. A frontend-supplied size is passed in `CREATE` and therefore
/// becomes authoritative before the shell is attached.
const DEFAULT_WINDOW_SIZE: TerminalWinsize = TerminalWinsize::new(100, 30, 0, 0);

#[derive(Clone, Copy)]
struct ByteRing<const N: usize> {
    buf: [u8; N],
    head: usize,
    len: usize,
}

impl<const N: usize> ByteRing<N> {
    const fn new() -> Self {
        Self {
            buf: [0; N],
            head: 0,
            len: 0,
        }
    }

    fn clear(&mut self) {
        self.buf = [0; N];
        self.head = 0;
        self.len = 0;
    }

    fn push_slice(&mut self, bytes: &[u8]) -> usize {
        let accepted = bytes.len().min(N - self.len);
        for &byte in &bytes[..accepted] {
            let tail = (self.head + self.len) % N;
            self.buf[tail] = byte;
            self.len += 1;
        }
        accepted
    }

    fn pop_slice(&mut self, out: &mut [u8]) -> usize {
        let count = out.len().min(self.len);
        for slot in out.iter_mut().take(count) {
            *slot = self.buf[self.head];
            self.buf[self.head] = 0;
            self.head = (self.head + 1) % N;
            self.len -= 1;
        }
        count
    }

    const fn len(&self) -> usize {
        self.len
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PtyRole {
    Master,
    Slave,
    Control,
}

#[derive(Clone, Copy)]
struct PtyOwner {
    uid: u32,
    gid: u32,
    creator_pid: u64,
    creator_generation: u64,
}

impl PtyOwner {
    const fn empty() -> Self {
        Self {
            uid: 0,
            gid: 0,
            creator_pid: 0,
            creator_generation: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Authority {
    generation: u64,
    token: CapabilityToken,
    pid: u64,
}

impl Authority {
    const fn empty() -> Self {
        Self {
            generation: 0,
            token: CapabilityToken::INVALID,
            pid: 0,
        }
    }

    fn matches(self, token: CapabilityToken, caller: PtyCallerCredentials) -> bool {
        self.token != CapabilityToken::INVALID
            && self.token == token
            && (self.pid == 0 || (self.pid == caller.pid && self.generation == caller.generation))
    }

    fn clear(&mut self) {
        self.token = CapabilityToken::INVALID;
        self.pid = 0;
    }
}

// Only one read is outstanding per master. The caller retains its bulk
// page until completion, so replay needs just the acknowledgement, never
// another 4 KiB copy. Register reads retain their eight bytes inline.
#[derive(Clone, Copy)]
struct MasterRead {
    sequence: u64,
    label: u64,
    page: CapabilityToken,
    length: u64,
    reply: IpcMsg,
}

#[derive(Clone, Copy)]
struct PtySession {
    live: bool,
    remote: bool,
    last_read: Option<MasterRead>,
    id: u64,
    generation: u64,
    owner: PtyOwner,
    mode_flags: u64,
    size: TerminalWinsize,
    foreground_pid: Option<u64>,
    master: Authority,
    slave: Authority,
    control: Authority,
    master_open: bool,
    slave_open: bool,
    control_open: bool,
    closing: bool,
    #[cfg(not(test))]
    relay_owner: u64,
    output: ByteRing<BUFFER_CAP>,
    input: ByteRing<BUFFER_CAP>,
}

impl PtySession {
    const fn empty(id: u64) -> Self {
        Self {
            live: false,
            remote: false,
            last_read: None,
            id,
            generation: 0,
            owner: PtyOwner::empty(),
            mode_flags: 0,
            size: DEFAULT_WINDOW_SIZE,
            foreground_pid: None,
            master: Authority::empty(),
            slave: Authority::empty(),
            control: Authority::empty(),
            master_open: false,
            slave_open: false,
            control_open: false,
            closing: false,
            #[cfg(not(test))]
            relay_owner: 0,
            output: ByteRing::new(),
            input: ByteRing::new(),
        }
    }

    fn destroy(&mut self) {
        self.live = false;
        self.last_read = None;
        self.owner = PtyOwner::empty();
        self.mode_flags = 0;
        self.size = DEFAULT_WINDOW_SIZE;
        self.foreground_pid = None;
        self.master.clear();
        self.slave.clear();
        self.control.clear();
        self.master_open = false;
        self.slave_open = false;
        self.control_open = false;
        self.closing = true;
        #[cfg(not(test))]
        {
            self.relay_owner = 0;
        }
        self.output.clear();
        self.input.clear();
    }

    fn master_levels(&self) -> u8 {
        if !self.live || !self.slave_open || !self.master_open {
            return 4;
        }
        u8::from(self.output.len() != 0) | (u8::from(self.input.len() < BUFFER_CAP) << 1)
    }

    const fn state_bits(&self) -> u64 {
        (self.master_open as u64 * PtyMsg::STATE_MASTER_OPEN)
            | (self.slave_open as u64 * PtyMsg::STATE_SLAVE_OPEN)
            | (self.control_open as u64 * PtyMsg::STATE_CONTROL_OPEN)
            | (self.closing as u64 * PtyMsg::STATE_CLOSING)
    }

    fn authority(&self, role: PtyRole) -> Authority {
        match role {
            PtyRole::Master => self.master,
            PtyRole::Slave => self.slave,
            PtyRole::Control => self.control,
        }
    }

    #[cfg(not(test))]
    fn relay_levels(&self) -> u64 {
        if !self.master_open || !self.slave_open {
            return relay::CLOSED;
        }
        (u64::from(self.input.len() != 0) * relay::INPUT)
            | (u64::from(self.output.len() < BUFFER_CAP) * relay::OUTPUT_SPACE)
    }
}

struct PtyServer {
    sessions: [PtySession; MAX_SESSIONS],
    next_token: u64,
}

impl PtyServer {
    const fn new() -> Self {
        Self {
            sessions: [
                PtySession::empty(1),
                PtySession::empty(2),
                PtySession::empty(3),
                PtySession::empty(4),
                PtySession::empty(5),
                PtySession::empty(6),
                PtySession::empty(7),
                PtySession::empty(8),
                PtySession::empty(9),
                PtySession::empty(10),
                PtySession::empty(11),
                PtySession::empty(12),
                PtySession::empty(13),
                PtySession::empty(14),
                PtySession::empty(15),
                PtySession::empty(16),
            ],
            next_token: 1,
        }
    }

    fn mint_token(
        &mut self,
        id: u64,
        generation: u64,
        pid: u64,
        role: PtyRole,
    ) -> Result<CapabilityToken, u64> {
        self.next_token = self.next_token.wrapping_add(1).max(1);
        let role_tag = match role {
            PtyRole::Master => 0x4d41_5354_4552u64,
            PtyRole::Slave => 0x534c_4156_4500u64,
            PtyRole::Control => 0x4354_524c_0000u64,
        };
        let entropy = {
            #[cfg(test)]
            {
                0x6a09_e667_f3bc_c909
            }
            #[cfg(not(test))]
            {
                if !secure_entropy_ready() {
                    return Err(PtyMsg::ERR_SERVICE_UNAVAILABLE);
                }
                entropy_u64()
            }
        };
        let mut token = entropy
            ^ self
                .next_token
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .rotate_left((id as u32) & 31)
            ^ generation.rotate_left(17)
            ^ pid.rotate_left(29)
            ^ role_tag;
        if token == 0 {
            token = 1;
        }
        Ok(CapabilityToken(token))
    }

    fn locate(&self, id: u64, generation: u64) -> Result<usize, u64> {
        if id == 0 || id as usize > MAX_SESSIONS {
            return Err(PtyMsg::ERR_INVALID_PTY);
        }
        let session = &self.sessions[id as usize - 1];
        if !session.live || session.generation != generation {
            return Err(PtyMsg::ERR_STALE_HANDLE);
        }
        Ok(id as usize - 1)
    }

    fn check(
        &self,
        msg: &IpcMsg,
        caller: PtyCallerCredentials,
        role: PtyRole,
    ) -> Result<usize, u64> {
        let index = self.locate(msg.words[0], msg.words[1])?;
        let session = &self.sessions[index];
        if !session.authority(role).matches(msg.caps[0], caller) {
            return Err(PtyMsg::ERR_PERMISSION_DENIED);
        }
        Ok(index)
    }

    #[cfg(any(test, feature = "ssh-shell-fixture"))]
    fn has_capacity(&self, remote: bool) -> bool {
        self.sessions
            .iter()
            .filter(|s| s.live && s.remote == remote)
            .count()
            < MAX_SESSIONS / 2
    }

    fn create(
        &mut self,
        caller: PtyCallerCredentials,
        mode_flags: u64,
        size: TerminalWinsize,
    ) -> Result<(u64, u64, CapabilityToken, CapabilityToken), u64> {
        let index = self
            .sessions
            .iter()
            .position(|session| !session.live)
            .ok_or(PtyMsg::ERR_NO_SLOTS)?;
        let id = self.sessions[index].id;
        let generation = self.sessions[index]
            .generation
            .checked_add(1)
            .ok_or(PtyMsg::ERR_NO_SLOTS)?;
        let master = self.mint_token(id, generation, caller.pid, PtyRole::Master)?;
        let control = self.mint_token(id, generation, caller.pid, PtyRole::Control)?;
        let session = &mut self.sessions[index];
        session.live = true;
        session.remote = false;
        session.generation = generation;
        session.owner = PtyOwner {
            uid: caller.uid,
            gid: caller.gid,
            creator_pid: caller.pid,
            creator_generation: caller.generation,
        };
        session.mode_flags = mode_flags;
        session.size = size;
        session.foreground_pid = None;
        session.master = Authority {
            generation: caller.generation,
            token: master,
            pid: caller.pid,
        };
        session.slave.clear();
        session.control = Authority {
            generation: caller.generation,
            token: control,
            pid: caller.pid,
        };
        session.master_open = true;
        session.slave_open = true;
        session.control_open = true;
        session.closing = false;
        session.output.clear();
        session.input.clear();
        Ok((id, generation, master, control))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALLER: PtyCallerCredentials = PtyCallerCredentials {
        generation: 1,
        pid: 42,
        uid: 1000,
        gid: 1000,
    };

    #[test]
    fn retry_after_lost_reply_does_not_consume_the_next_chunk() {
        let mut server = PtyServer::new();
        let (id, generation, master, control) =
            server.create(CALLER, 0, DEFAULT_WINDOW_SIZE).unwrap();
        server.sessions[0].output.push_slice(b"abcd");
        let request = IpcMsg::with_label(PtyMsg::READ_MASTER)
            .word(0, id)
            .word(1, generation)
            .word(2, 2)
            .word(3, 1)
            .with_cap(0, master);
        for _ in 0..2 {
            assert_eq!(
                master_transfer(&mut server, &request, CALLER).words[3],
                pack_u64(b"ab")
            );
        }
        assert_eq!(
            master_transfer(&mut server, &request.with_cap(0, control), CALLER).label,
            PtyMsg::ERROR
        );
        assert_eq!(
            master_transfer(&mut server, &request.word(3, 2), CALLER).words[3],
            pack_u64(b"cd")
        );
    }

    #[test]
    fn master_edges_and_reserved_classes() {
        let mut server = PtyServer::new();
        for i in 0..MAX_SESSIONS {
            let remote = i >= 8;
            assert!(server.has_capacity(remote));
            if remote {
                assert!(!server.has_capacity(false));
            }
            server.create(CALLER, 0, DEFAULT_WINDOW_SIZE).unwrap();
            server.sessions[i].remote = remote;
        }
        assert!(!server.has_capacity(true));
        let s = &mut server.sessions[0];
        let initial = s.master_levels();
        s.output.push_slice(b"abc");
        assert_eq!(s.master_levels() & !initial, 1);
        s.output.pop_slice(&mut [0; 2]);
        assert_eq!(s.master_levels() & 1, 1);
        s.input.push_slice(&[0; BUFFER_CAP]);
        let full = s.master_levels();
        s.input.pop_slice(&mut [0; 1]);
        assert_eq!(s.master_levels() & !full, 2);
        s.slave_open = false;
        assert_eq!(s.master_levels(), 4);
        s.destroy();
        assert!(server.has_capacity(false));
        assert!(!server.has_capacity(true));
    }

    #[test]
    fn reused_pid_cannot_use_previous_role_authority() {
        let mut server = PtyServer::new();
        let (id, generation, master, _) = server.create(CALLER, 0, DEFAULT_WINDOW_SIZE).unwrap();
        let request = IpcMsg::with_label(PtyMsg::WRITE_MASTER)
            .word(0, id)
            .word(1, generation)
            .word(2, 1)
            .word(3, 3)
            .with_cap(0, master);
        let reused = PtyCallerCredentials {
            generation: CALLER.generation + 1,
            ..CALLER
        };
        assert_eq!(
            write_master(&mut server, &request, reused).words[0],
            PtyMsg::ERR_PERMISSION_DENIED
        );
        assert_eq!(server.sessions[id as usize - 1].input.len(), 0);
        assert_eq!(
            write_master(&mut server, &request, CALLER).label,
            PtyMsg::REPLY
        );
        assert_eq!(server.sessions[id as usize - 1].input.len(), 0);
    }

    #[test]
    fn session_generation_exhaustion_never_wraps_to_stale_handle() {
        let mut server = PtyServer::new();
        server.sessions[0].generation = u64::MAX;
        assert_eq!(
            server.create(CALLER, 0, DEFAULT_WINDOW_SIZE),
            Err(PtyMsg::ERR_NO_SLOTS)
        );
        assert!(!server.sessions[0].live);
    }

    #[test]
    fn ring_is_bounded_and_preserves_order() {
        let mut ring = ByteRing::<4>::new();
        assert_eq!(ring.push_slice(b"abcde"), 4);
        let mut first = [0u8; 2];
        assert_eq!(ring.pop_slice(&mut first), 2);
        assert_eq!(&first, b"ab");
        assert_eq!(ring.push_slice(b"ef"), 2);
        let mut rest = [0u8; 4];
        assert_eq!(ring.pop_slice(&mut rest), 4);
        assert_eq!(&rest, b"cdef");
    }

    #[test]
    fn geometry_rejects_invalid_values() {
        assert!(TerminalWinsize::from_wire(0).is_none());
        assert!(TerminalWinsize::from_wire((1u64 << 16) | 513).is_none());
        assert!(TerminalWinsize::from_wire(80 | (25 << 16)).is_some());
    }

    #[test]
    fn bulk_pages_preserve_order_across_backpressure_and_wraparound() {
        let mut ring = ByteRing::<BUFFER_CAP>::new();
        let source: Vec<u8> = (0..BUFFER_CAP * 3 + 17)
            .map(|index| (index % 251) as u8)
            .collect();
        let mut page = [0u8; PtyMsg::BULK_BYTES];
        let mut written = 0;
        let mut received = Vec::new();
        let mut hit_backpressure = false;
        while received.len() < source.len() {
            while written < source.len() {
                let length = (source.len() - written).min(page.len());
                page[..length].copy_from_slice(&source[written..written + length]);
                let accepted =
                    unsafe { transfer_page(&mut ring, PtyRole::Slave, page.as_mut_ptr(), length) };
                written += accepted;
                if accepted == 0 {
                    hit_backpressure = true;
                    break;
                }
            }
            let count =
                unsafe { transfer_page(&mut ring, PtyRole::Master, page.as_mut_ptr(), 997) };
            assert!(count > 0);
            received.extend_from_slice(&page[..count]);
        }
        assert!(hit_backpressure);
        assert_eq!(received, source);
    }

    #[test]
    fn bulk_rejects_wrong_authority_generation_and_oversized_pages() {
        let mut server = PtyServer::new();
        let (id, generation, master, control) =
            server.create(CALLER, 0, DEFAULT_WINDOW_SIZE).unwrap();
        let request = IpcMsg::with_label(PtyMsg::READ_MASTER_BULK)
            .word(0, id)
            .word(1, generation)
            .word(2, PtyMsg::BULK_BYTES as u64)
            .with_cap(0, master)
            .with_cap(1, CapabilityToken(123));
        assert_eq!(
            transfer_bulk(&mut server, &request.with_cap(0, control), CALLER).words[0],
            PtyMsg::ERR_PERMISSION_DENIED
        );
        assert_eq!(
            transfer_bulk(&mut server, &request.word(1, generation + 1), CALLER).words[0],
            PtyMsg::ERR_STALE_HANDLE
        );
        assert_eq!(
            transfer_bulk(
                &mut server,
                &request.word(2, PtyMsg::BULK_BYTES as u64 + 1),
                CALLER
            )
            .words[0],
            PtyMsg::ERR_BUFFER_FULL
        );
        let stranger = PtyCallerCredentials {
            generation: 1,
            pid: CALLER.pid + 1,
            ..CALLER
        };
        assert_eq!(
            transfer_bulk(&mut server, &request, stranger).words[0],
            PtyMsg::ERR_PERMISSION_DENIED
        );
        assert_eq!(
            transfer_bulk(&mut server, &request, CALLER).words[0],
            PtyMsg::ERR_WOULD_BLOCK
        );
        server.sessions[id as usize - 1].slave_open = false;
        assert_eq!(
            transfer_bulk(&mut server, &request, CALLER).words[0],
            PtyMsg::ERR_PEER_CLOSED
        );
    }

    #[test]
    fn capacity_is_bounded() {
        let mut server = PtyServer::new();
        for _ in 0..MAX_SESSIONS {
            assert!(server
                .create(CALLER, PtyMsg::FLAG_CANONICAL, DEFAULT_WINDOW_SIZE)
                .is_ok());
        }
        assert_eq!(
            server.create(CALLER, 0, DEFAULT_WINDOW_SIZE),
            Err(PtyMsg::ERR_NO_SLOTS)
        );
    }

    #[test]
    fn reused_slot_receives_a_new_generation() {
        let mut server = PtyServer::new();
        let (id, first_generation, _, _) = server.create(CALLER, 0, DEFAULT_WINDOW_SIZE).unwrap();
        let index = server.locate(id, first_generation).unwrap();
        server.sessions[index].destroy();
        let (next_id, next_generation, _, _) =
            server.create(CALLER, 0, DEFAULT_WINDOW_SIZE).unwrap();
        assert_eq!(id, next_id);
        assert_ne!(first_generation, next_generation);
        assert_eq!(
            server.locate(id, first_generation),
            Err(PtyMsg::ERR_STALE_HANDLE)
        );
    }

    #[test]
    fn sessions_keep_independent_authoritative_sizes() {
        let mut server = PtyServer::new();
        let a = TerminalWinsize::new(120, 40, 960, 640);
        let b = TerminalWinsize::new(80, 25, 640, 400);
        let (a_id, a_generation, _, _) = server.create(CALLER, 0, a).unwrap();
        let (b_id, b_generation, _, _) = server.create(CALLER, 0, b).unwrap();
        let a_index = server.locate(a_id, a_generation).unwrap();
        let b_index = server.locate(b_id, b_generation).unwrap();
        assert_eq!(server.sessions[a_index].size, a);
        assert_eq!(server.sessions[b_index].size, b);

        let resized_a = TerminalWinsize::new(170, 50, 1360, 800);
        server.sessions[a_index].size = resized_a;
        assert_eq!(server.sessions[a_index].size, resized_a);
        assert_eq!(server.sessions[b_index].size, b);
    }

    #[test]
    fn repeated_disconnect_reclaims_backpressure_and_invalidates_the_old_master() {
        let mut server = PtyServer::new();
        let mut previous = None;
        for _ in 0..1000 {
            let (id, generation, master, _) = server.create(CALLER, 0, DEFAULT_WINDOW_SIZE).unwrap();
            if let Some(old) = previous {
                assert_eq!(read_master(&mut server, &old, CALLER).words[0], PtyMsg::ERR_STALE_HANDLE);
            }
            let request = IpcMsg::with_label(PtyMsg::READ_MASTER)
                .word(0, id)
                .word(1, generation)
                .word(2, 8)
                .with_cap(0, master);
            let slot = id as usize - 1;
            let session = &mut server.sessions[slot];
            session.slave_open = true;
            session.foreground_pid = Some(CALLER.pid);
            assert_eq!(session.input.push_slice(&[1; BUFFER_CAP]), BUFFER_CAP);
            assert_eq!(session.input.push_slice(b"x"), 0);
            assert_eq!(session.output.push_slice(b"complete"), 8);
            session.slave_open = false;
            assert_eq!(read_master(&mut server, &request, CALLER).words[3], pack_u64(b"complete"));
            assert_eq!(read_master(&mut server, &request, CALLER).words[0], PtyMsg::ERR_PEER_CLOSED);
            let session = &mut server.sessions[slot];
            session.destroy();
            assert!(!session.live && session.foreground_pid.is_none());
            assert_eq!((session.input.len(), session.output.len()), (0, 0));
            previous = Some(request);
        }
    }

    #[test]
    fn endpoint_closure_retains_buffer_until_drain() {
        let mut output = ByteRing::<BUFFER_CAP>::new();
        assert_eq!(output.push_slice(b"ok"), 2);
        let reply = read_ring(1, 1, &mut output, false, 8);
        assert_eq!(reply.label, PtyMsg::REPLY);
        assert_eq!(reply.words[2], 2);
        assert_eq!(
            read_ring(1, 1, &mut output, false, 8).words[0],
            PtyMsg::ERR_PEER_CLOSED
        );
    }

    #[test]
    fn slave_input_readiness_preserves_fifo_and_checks_bound_role() {
        let mut server = PtyServer::new();
        let (id, generation, master, _) = server.create(CALLER, 0, DEFAULT_WINDOW_SIZE).unwrap();
        let index = id as usize - 1;
        let slave = CapabilityToken(77);
        let request = IpcMsg::with_label(PtyMsg::WAIT_SLAVE_READABLE)
            .word(0, id)
            .word(1, generation)
            .word(2, 8)
            .with_cap(0, slave);
        server.sessions[index].slave = Authority {
            generation: 0,
            token: slave,
            pid: 0,
        };
        server.sessions[index].slave_open = true;
        assert_eq!(
            slave_readable(&server, &request, CALLER).words[0],
            PtyMsg::ERR_PERMISSION_DENIED
        );
        server.sessions[index].slave.pid = CALLER.pid;
        server.sessions[index].slave.generation = CALLER.generation;
        assert_eq!(
            slave_readable(&server, &request.with_cap(0, master), CALLER).words[0],
            PtyMsg::ERR_PERMISSION_DENIED
        );
        assert_eq!(
            slave_readable(&server, &request.word(1, generation + 1), CALLER).words[0],
            PtyMsg::ERR_STALE_HANDLE
        );
        assert_eq!(
            slave_readable(&server, &request, CALLER).words[0],
            PtyMsg::ERR_WOULD_BLOCK
        );
        server.sessions[index].input.push_slice(b"abc");
        server.sessions[index].master_open = false;
        assert_eq!(
            slave_readable(&server, &request, CALLER).label,
            PtyMsg::REPLY
        );
        let data = read_slave(&mut server, &request, CALLER);
        assert_eq!(data.words[2], 3);
        assert_eq!(data.words[3], pack_u64(b"abc"));
        assert_eq!(
            slave_readable(&server, &request, CALLER).words[0],
            PtyMsg::ERR_PEER_CLOSED
        );
    }

    #[test]
    fn slave_readiness_checks_authority_generation_space_and_closure() {
        let mut server = PtyServer::new();
        let (id, generation, master, control) =
            server.create(CALLER, 0, DEFAULT_WINDOW_SIZE).unwrap();
        let index = id as usize - 1;
        let slave = CapabilityToken(77);
        server.sessions[index].slave = Authority {
            generation: CALLER.generation,
            token: slave,
            pid: CALLER.pid,
        };
        let request = IpcMsg::with_label(PtyMsg::WAIT_SLAVE_WRITABLE)
            .word(0, id)
            .word(1, generation)
            .with_cap(0, slave);
        assert_eq!(
            slave_writable(&server, &request.with_cap(0, master), CALLER).words[0],
            PtyMsg::ERR_PERMISSION_DENIED
        );
        assert_eq!(
            slave_writable(&server, &request.with_cap(0, control), CALLER).words[0],
            PtyMsg::ERR_PERMISSION_DENIED
        );
        assert_eq!(
            slave_writable(
                &server,
                &request,
                PtyCallerCredentials {
                    generation: 1,
                    pid: CALLER.pid + 1,
                    ..CALLER
                }
            )
            .words[0],
            PtyMsg::ERR_PERMISSION_DENIED
        );
        assert_eq!(
            slave_writable(&server, &request.word(1, generation + 1), CALLER).words[0],
            PtyMsg::ERR_STALE_HANDLE
        );
        assert_eq!(
            slave_writable(&server, &request, CALLER).label,
            PtyMsg::REPLY
        );
        server.sessions[index]
            .output
            .push_slice(&[b'x'; BUFFER_CAP]);
        assert_eq!(
            slave_writable(&server, &request, CALLER).words[0],
            PtyMsg::ERR_WOULD_BLOCK
        );
        server.sessions[index].output.pop_slice(&mut [0]);
        assert_eq!(
            slave_writable(&server, &request, CALLER).label,
            PtyMsg::REPLY
        );
        server.sessions[index].master_open = false;
        assert_eq!(
            slave_writable(&server, &request, CALLER).words[0],
            PtyMsg::ERR_PEER_CLOSED
        );
        server.sessions[index].master_open = true;
        server.sessions[index].slave_open = false;
        assert_eq!(
            slave_writable(&server, &request, CALLER).words[0],
            PtyMsg::ERR_PEER_CLOSED
        );
        server.sessions[index].destroy();
        assert_eq!(
            slave_writable(&server, &request, CALLER).words[0],
            PtyMsg::ERR_STALE_HANDLE
        );
    }
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
struct WriteWait {
    request: IpcMsg,
    token: u64,
}

/// Only the broker mutates rings and this bounded waiter registry. Checking
/// readiness and deferring a reply cannot race a master drain or close request.
#[cfg(not(test))]
fn complete_write_waiters(server: &PtyServer, waiters: &mut [Option<WriteWait>; MAX_SESSIONS]) {
    for waiter in waiters.iter_mut() {
        let Some(wait) = *waiter else {
            continue;
        };
        let reply = if ipc_deferred_reply_is_live(wait.token) {
            match pty_caller_credentials(wait.request.badge) {
                Some(caller) => slave_writable(server, &wait.request, caller),
                None => error(PtyMsg::ERR_PEER_CLOSED),
            }
        } else {
            // Completing also releases the server's stale deferred-reply slot.
            error(PtyMsg::ERR_PEER_CLOSED)
        };
        if reply.label != PtyMsg::ERROR || reply.words[0] != PtyMsg::ERR_WOULD_BLOCK {
            let _ = ipc_complete_deferred_reply(wait.token, reply);
            *waiter = None;
        }
    }
}

#[cfg(not(test))]
fn reap_dead_owners(
    server: &mut PtyServer,
    waiters: &mut [Option<WriteWait>; MAX_SESSIONS],
    readers: &mut [Option<u64>; MAX_SESSIONS],
) {
    for index in 0..server.sessions.len() {
        let session = &server.sessions[index];
        if !session.live
            || session.owner.creator_pid == 0
            || process_is_alive_generation(
                session.owner.creator_pid,
                session.owner.creator_generation,
            )
        {
            continue;
        }

        let id = session.id;
        let generation = session.generation;
        let _ = sunlight_ipc::foreground_session_cancel(id, generation, 1);
        if let Some(wait) = waiters[index].take() {
            let _ = ipc_complete_deferred_reply(
                wait.token,
                IpcMsg::with_label(PtyMsg::ERROR).word(0, PtyMsg::ERR_PEER_CLOSED),
            );
        }
        complete_reader(&mut readers[index], error(PtyMsg::ERR_PEER_CLOSED));
        let _ = tty_publish_winsize(id, generation, None);
        server.sessions[index].destroy();
        debug_log("[PTY] owner-death cleanup\n");
    }
}

#[cfg(not(test))]
fn complete_reader(slot: &mut Option<u64>, reply: IpcMsg) {
    if let Some(token) = slot.take() {
        let _ = ipc_complete_deferred_reply(token, reply);
    }
}

#[cfg(all(not(test), feature = "ssh-shell-fixture"))]
fn inventory(server: &PtyServer) {
    use core::fmt::Write;
    let mut line = heapless::String::<256>::new();
    let live = server.sessions.iter().filter(|slot| slot.live);
    let used = live.clone().count();
    let retiring = |slot: &PtySession| {
        slot.closing || !slot.master_open || !slot.slave_open || !slot.control_open
    };
    let closing = live.clone().filter(|slot| retiring(slot)).count();
    let _ = writeln!(
        line,
        "[PTY-INV] capacity={MAX_SESSIONS} used={used} free={} pending=0 closing={closing}",
        MAX_SESSIONS - used
    );
    debug_log(&line);
    for slot in live {
        line.clear();
        let _ = writeln!(
            line,
            "[PTY-SLOT] id={} gen={} uid={} creator={}:{} master={}:{} fg={} cols={} rows={} closing={}",
            slot.id, slot.generation, slot.owner.uid, slot.owner.creator_pid,
            slot.owner.creator_generation, slot.master.pid, slot.master.generation,
            slot.foreground_pid.unwrap_or(0), slot.size.columns, slot.size.rows, retiring(slot)
        );
        debug_log(&line);
    }
}

#[cfg(not(test))]
fn recv_request(server: &PtyServer, endpoint: EndpointId) -> Option<IpcMsg> {
    let has_live_sessions = server.sessions.iter().any(|session| session.live);
    let result = if has_live_sessions {
        ipc_recv_timeout_result(endpoint, 50)
    } else {
        ipc_recv_result(endpoint)
    };
    match result {
        Ok(msg) => Some(msg),
        Err(IpcError::DeadlineExpired) if has_live_sessions => None,
        Err(_) => {
            debug_log("[PTY] IPC receive failed\n");
            ProcessExit::exit(1);
        }
    }
}

#[cfg(not(test))]
#[no_mangle]
pub extern "C" fn _start() -> ! {
    debug_log("[PTY] pty_server started\n");
    let endpoint = endpoint_create();
    nameserver_register("pty", endpoint);
    debug_log("[PTY] registered\n");

    let mut server = PtyServer::new();
    #[cfg(feature = "ssh-shell-fixture")]
    inventory(&server);
    #[cfg(not(feature = "remote-fixture"))]
    let mut waiters = [None; MAX_SESSIONS];
    #[cfg(feature = "remote-fixture")]
    let mut sessions = sunlight_sessiond::remote::RemoteSessions::default();
    #[cfg(not(feature = "remote-fixture"))]
    let mut readers = [None; MAX_SESSIONS];
    let mut msg = recv_request(&server, endpoint);
    loop {
        #[cfg(feature = "remote-fixture")]
        {
            remote::reap(&mut server, &mut sessions);
            if let Some(request) = msg.as_ref() {
                let reply = remote::dispatch(&mut server, &mut sessions, request)
                    .unwrap_or_else(|| IpcMsg::with_label(sunlight_ipc::accounts::ERROR));
                ipc_reply(reply);
            }
            msg = if sessions.count() == 0 {
                recv_request(&server, endpoint)
            } else {
                ipc_recv_timeout_result(endpoint, 50).ok()
            };
            continue;
        }
        #[cfg(not(feature = "remote-fixture"))]
        {
            #[cfg(feature = "ssh-shell-fixture")]
            let before = server.sessions.each_ref().map(|slot| slot.live);
            reap_dead_owners(&mut server, &mut waiters, &mut readers);
            #[cfg(feature = "ssh-shell-fixture")]
            if before != server.sessions.each_ref().map(|slot| slot.live) {
                inventory(&server);
            }
            complete_write_waiters(&server, &mut waiters);
            let Some(current_msg) = msg else {
                msg = recv_request(&server, endpoint);
                continue;
            };
            let relay_before = server
                .locate(current_msg.words[0], current_msg.words[1])
                .ok()
                .map(|index| {
                    let session = &server.sessions[index];
                    (
                        index,
                        session.relay_owner,
                        session.relay_levels(),
                        session.master_levels(),
                        session.master.generation,
                        session.remote,
                    )
                });
            let mut reply = handle_message(&mut server, &current_msg);
            // Claim a delegated bearer slave after its first authenticated use.
            // Descendants receive lifecycle membership, not this role authority.
            if reply.label == PtyMsg::REPLY
                && matches!(
                    current_msg.label,
                    PtyMsg::BIND_FOREGROUND_OWNER
                        | PtyMsg::READ_SLAVE
                        | PtyMsg::WRITE_SLAVE
                        | PtyMsg::WRITE_SLAVE_BULK
                        | PtyMsg::WAIT_SLAVE_WRITABLE
                )
            {
                if let Some(caller) = pty_caller_credentials(current_msg.badge) {
                    if let Ok(index) = server.locate(current_msg.words[0], current_msg.words[1]) {
                        let authority = &mut server.sessions[index].slave;
                        if authority.pid == 0 {
                            authority.pid = caller.pid;
                            authority.generation = caller.generation;
                        }
                    }
                }
            }
            if current_msg.label == PtyMsg::WRITE_MASTER
                && reply.label == PtyMsg::REPLY
                && unpack_payload(&current_msg).contains(&3)
            {
                // Only an authenticated master can reach here. An idle shell
                // waits on the slave, whereas a foreground relay waits on the
                // kernel scope. Deliver ETX to the idle editor as ordinary input.
                let index = current_msg.words[0] as usize - 1;
                if readers[index].is_some_and(ipc_deferred_reply_is_live) {
                    server.sessions[index].input.push_slice(&[3]);
                }
                // A cancelled relay must escape a deferred full-buffer wait even
                // before the master drains output. Authority was checked above.
                if let Some(wait) = waiters[current_msg.words[0] as usize - 1].take() {
                    let _ =
                        ipc_complete_deferred_reply(wait.token, IpcMsg::with_label(PtyMsg::REPLY));
                }
            }
            let mut deferred = false;
            if current_msg.label == PtyMsg::WAIT_SLAVE_WRITABLE
                && reply.label == PtyMsg::ERROR
                && reply.words[0] == PtyMsg::ERR_WOULD_BLOCK
            {
                // The validated WOULD_BLOCK reply guarantees a live, in-range ID.
                let slot = &mut waiters[current_msg.words[0] as usize - 1];
                if slot.is_some() {
                    reply = error(PtyMsg::ERR_NO_SLOTS);
                } else if let Ok(token) = ipc_defer_reply() {
                    *slot = Some(WriteWait {
                        request: current_msg,
                        token,
                    });
                    deferred = true;
                } else {
                    reply = error(PtyMsg::ERR_SERVICE_UNAVAILABLE);
                }
            }
            if current_msg.label == PtyMsg::WAIT_SLAVE_READABLE
                && reply.label == PtyMsg::ERROR
                && reply.words[0] == PtyMsg::ERR_WOULD_BLOCK
            {
                let slot = &mut readers[current_msg.words[0] as usize - 1];
                if slot.is_some_and(|token| !ipc_deferred_reply_is_live(token)) {
                    complete_reader(slot, error(PtyMsg::ERR_PEER_CLOSED));
                }
                if slot.is_some() {
                    reply = error(PtyMsg::ERR_NO_SLOTS);
                } else if let Ok(token) = ipc_defer_reply() {
                    *slot = Some(token);
                    deferred = true;
                } else {
                    reply = error(PtyMsg::ERR_SERVICE_UNAVAILABLE);
                }
            }
            if reply.label == PtyMsg::REPLY {
                if let Some((index, old_owner, old_levels, old_master, master, remote)) =
                    relay_before
                {
                    let session = &mut server.sessions[index];
                    match current_msg.label {
                        PtyMsg::BIND_FOREGROUND_OWNER => {
                            session.relay_owner = session.slave.generation
                        }
                        PtyMsg::ATTACH_SLAVE => session.relay_owner = 0,
                        _ => {}
                    }
                    if !remote && session.master_levels() & !old_master != 0 {
                        relay::notify_master(session.id, master);
                    }
                    let levels = session.relay_levels();
                    let control =
                        current_msg.label == PtyMsg::SET_WINDOW_SIZE && reply.words[2] != 0;
                    if old_owner != 0 && old_owner != session.relay_owner {
                        relay::publish(session.id, session.generation, old_owner, relay::CLOSED);
                    }
                    if session.relay_owner != 0
                        && (old_levels != levels
                            || control
                            || current_msg.label == PtyMsg::BIND_FOREGROUND_OWNER)
                    {
                        relay::publish(
                            session.id,
                            session.generation,
                            session.relay_owner,
                            levels | (u64::from(control) * relay::CONTROL),
                        );
                    }
                }
                match current_msg.label {
                    PtyMsg::WRITE_MASTER | PtyMsg::CLOSE_MASTER | PtyMsg::CLOSE_SLAVE => {
                        let index = current_msg.words[0] as usize - 1;
                        if readers[index].is_some() {
                            let readiness = input_readiness(&server.sessions[index]);
                            if readiness.label != PtyMsg::ERROR
                                || readiness.words[0] != PtyMsg::ERR_WOULD_BLOCK
                            {
                                complete_reader(&mut readers[index], readiness);
                            }
                        }
                    }
                    PtyMsg::ATTACH_SLAVE | PtyMsg::CLOSE_SESSION => complete_reader(
                        &mut readers[current_msg.words[0] as usize - 1],
                        error(PtyMsg::ERR_PEER_CLOSED),
                    ),
                    _ => {}
                }
            }
            complete_write_waiters(&server, &mut waiters);
            #[cfg(feature = "ssh-shell-fixture")]
            if matches!(
                current_msg.label,
                sunlight_ipc::accounts::SSH_PTY_CREATE
                    | PtyMsg::CREATE
                    | PtyMsg::SET_FOREGROUND_PROCESS
                    | PtyMsg::CLOSE_MASTER
                    | PtyMsg::CLOSE_SLAVE
                    | PtyMsg::CLOSE_SESSION
                    | PtyMsg::SET_WINDOW_SIZE
            ) {
                inventory(&server);
            }
            if !deferred {
                ipc_reply(reply);
            }
            msg = recv_request(&server, endpoint);
        }
    }
}

fn handle_message(server: &mut PtyServer, msg: &IpcMsg) -> IpcMsg {
    let Some(caller) = pty_caller_credentials(msg.badge) else {
        return error(PtyMsg::ERR_PERMISSION_DENIED);
    };

    match msg.label {
        #[cfg(feature = "ssh-shell-fixture")]
        sunlight_ipc::accounts::SSH_PTY_CREATE => {
            if msg.word_count != 3 || msg.cap_count != 0 {
                return error(PtyMsg::ERR_INVALID_PTY);
            }
            let Some(transport) = pty_caller_credentials(msg.words[0]) else {
                return error(PtyMsg::ERR_PEER_CLOSED);
            };
            let Some(size) = TerminalWinsize::from_wire(msg.words[2]) else {
                return error(PtyMsg::ERR_INVALID_WINDOW_SIZE);
            };
            let owner = PtyCallerCredentials {
                uid: msg.words[1] as u32,
                gid: (msg.words[1] >> 32) as u32,
                ..caller
            };
            if owner.uid == 0 || owner.gid == 0 || !server.has_capacity(true) {
                return error(PtyMsg::ERR_NO_SLOTS);
            }
            let (id, generation, master, control) = match server.create(owner, 0, size) {
                Ok(created) => created,
                Err(code) => return error(code),
            };
            let session = &mut server.sessions[id as usize - 1];
            if !tty_publish_winsize(id, generation, Some(size)) {
                session.destroy();
                return error(PtyMsg::ERR_INTERNAL);
            }
            session.remote = true;
            session.master.pid = transport.pid;
            session.master.generation = transport.generation;
            ok_identity(id, generation)
                .with_cap(0, master)
                .with_cap(1, control)
        }
        PtyMsg::CREATE => {
            #[cfg(feature = "ssh-shell-fixture")]
            if !server.has_capacity(false) {
                debug_log("[PTY] local limit reached, close a local session and retry\n");
                return error(PtyMsg::ERR_NO_SLOTS);
            }
            let size = if msg.words[1] == 0 {
                DEFAULT_WINDOW_SIZE
            } else {
                match TerminalWinsize::from_wire(msg.words[1]) {
                    Some(size) => size,
                    None => return error(PtyMsg::ERR_INVALID_WINDOW_SIZE),
                }
            };
            match server.create(caller, msg.words[0], size) {
                Ok((id, generation, master, control)) => {
                    if !tty_publish_winsize(id, generation, Some(size)) {
                        if let Ok(index) = server.locate(id, generation) {
                            server.sessions[index].destroy();
                        }
                        return error(PtyMsg::ERR_INTERNAL);
                    }
                    debug_log("[PTY] create\n");
                    let mut reply = IpcMsg::with_label(PtyMsg::REPLY)
                        .word(0, id)
                        .word(1, generation);
                    reply.caps[0] = master;
                    reply.caps[1] = control;
                    reply.cap_count = 2;
                    reply
                }
                Err(code) => error(code),
            }
        }
        PtyMsg::ATTACH_SLAVE => attach_slave(server, msg, caller),
        PtyMsg::BIND_FOREGROUND_OWNER => {
            let index = match server.check(msg, caller, PtyRole::Slave) {
                Ok(index) => index,
                Err(code) => return error(code),
            };
            let session = &server.sessions[index];
            #[cfg(not(test))]
            if !sunlight_ipc::foreground_session_bind(
                caller.pid,
                caller.generation,
                session.id,
                session.generation,
            ) {
                return error(PtyMsg::ERR_PERMISSION_DENIED);
            }
            ok_identity(session.id, session.generation)
        }
        PtyMsg::SET_MODE => set_mode(server, msg, caller),
        PtyMsg::SET_WINDOW_SIZE => set_window_size(server, msg, caller),
        PtyMsg::GET_WINDOW_SIZE => get_window_size(server, msg, caller),
        PtyMsg::SET_FOREGROUND_PROCESS => set_foreground_process(server, msg, caller),
        PtyMsg::GET_FOREGROUND_PROCESS => get_foreground_process(server, msg, caller),
        PtyMsg::WRITE_MASTER => write_master(server, msg, caller),
        PtyMsg::WRITE_SLAVE => write_slave(server, msg, caller),
        PtyMsg::READ_MASTER | PtyMsg::READ_MASTER_BULK => master_transfer(server, msg, caller),
        PtyMsg::READ_SLAVE => read_slave(server, msg, caller),
        PtyMsg::WRITE_SLAVE_BULK => transfer_bulk(server, msg, caller),
        PtyMsg::WAIT_SLAVE_WRITABLE => slave_writable(server, msg, caller),
        PtyMsg::WAIT_SLAVE_READABLE => slave_readable(server, msg, caller),
        PtyMsg::CLOSE_MASTER => close_endpoint(server, msg, caller, PtyRole::Master),
        PtyMsg::CLOSE_SLAVE => close_endpoint(server, msg, caller, PtyRole::Slave),
        PtyMsg::CLOSE_SESSION => close_session(server, msg, caller),
        PtyMsg::GET_STATE => get_state(server, msg, caller),
        _ => error(PtyMsg::ERR_INVALID_PTY),
    }
}

fn slave_readable(server: &PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Slave) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &server.sessions[index];
    if session.slave.pid == 0 {
        return error(PtyMsg::ERR_PERMISSION_DENIED);
    }
    input_readiness(session)
}

fn input_readiness(session: &PtySession) -> IpcMsg {
    if !session.live || !session.slave_open {
        error(PtyMsg::ERR_PEER_CLOSED)
    } else if session.input.len() != 0 {
        ok_identity(session.id, session.generation)
    } else if session.master_open {
        error(PtyMsg::ERR_WOULD_BLOCK)
    } else {
        error(PtyMsg::ERR_PEER_CLOSED)
    }
}

fn slave_writable(server: &PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Slave) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &server.sessions[index];
    if !session.master_open || !session.slave_open {
        error(PtyMsg::ERR_PEER_CLOSED)
    } else if session.output.len() == BUFFER_CAP {
        error(PtyMsg::ERR_WOULD_BLOCK)
    } else {
        ok_identity(session.id, session.generation)
    }
}

fn attach_slave(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Control) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let (id, generation, owner_uid, owner_gid, control_open) = {
        let session = &server.sessions[index];
        (
            session.id,
            session.generation,
            session.owner.uid,
            session.owner.gid,
            session.control_open,
        )
    };
    if !control_open {
        return error(PtyMsg::ERR_SESSION_CLOSING);
    }
    let target_pid = if msg.words[2] == 0 {
        0
    } else {
        let Some(target) = pty_caller_credentials(msg.words[2]) else {
            return error(PtyMsg::ERR_INVALID_PTY);
        };
        if target.uid != owner_uid || target.gid != owner_gid {
            return error(PtyMsg::ERR_PERMISSION_DENIED);
        }
        target.pid
    };
    let token = match server.mint_token(id, generation, target_pid, PtyRole::Slave) {
        Ok(token) => token,
        Err(code) => return error(code),
    };
    let session = &mut server.sessions[index];
    session.slave = Authority {
        generation: if target_pid == 0 {
            0
        } else {
            pty_caller_credentials(target_pid).map_or(0, |p| p.generation)
        },
        token,
        pid: target_pid,
    };
    session.slave_open = true;
    let mut reply = ok_identity(session.id, session.generation);
    reply.caps[0] = token;
    reply.cap_count = 1;
    reply
}

fn set_mode(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Control) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &mut server.sessions[index];
    if !session.control_open {
        return error(PtyMsg::ERR_SESSION_CLOSING);
    }
    session.mode_flags = msg.words[2];
    ok_identity(session.id, session.generation)
}

fn set_window_size(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Control) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let Some(size) = TerminalWinsize::from_wire(msg.words[2]) else {
        return error(PtyMsg::ERR_INVALID_WINDOW_SIZE);
    };
    let session = &mut server.sessions[index];
    if !session.control_open {
        return error(PtyMsg::ERR_SESSION_CLOSING);
    }
    let changed = session.size != size;
    if changed {
        if !tty_publish_winsize(session.id, session.generation, Some(size)) {
            return error(PtyMsg::ERR_INTERNAL);
        }
        session.size = size;
        debug_log("[PTY] resize\n");
    }
    ok_identity(session.id, session.generation).word(2, changed as u64)
}

fn get_window_size(server: &PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server
        .check(msg, caller, PtyRole::Master)
        .or_else(|_| server.check(msg, caller, PtyRole::Slave))
        .or_else(|_| server.check(msg, caller, PtyRole::Control))
    {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &server.sessions[index];
    ok_identity(session.id, session.generation).word(2, session.size.to_wire())
}

fn set_foreground_process(
    server: &mut PtyServer,
    msg: &IpcMsg,
    caller: PtyCallerCredentials,
) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Control) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let target_pid = msg.words[2];
    if target_pid == 0 {
        server.sessions[index].foreground_pid = None;
        return ok_identity(server.sessions[index].id, server.sessions[index].generation);
    }
    let Some(target) = pty_caller_credentials(target_pid) else {
        return error(PtyMsg::ERR_INVALID_PTY);
    };
    let session = &mut server.sessions[index];
    if target.uid != session.owner.uid || target.gid != session.owner.gid {
        return error(PtyMsg::ERR_PERMISSION_DENIED);
    }
    if !tty_attach_process(target.pid, session.id, session.generation) {
        return error(PtyMsg::ERR_INTERNAL);
    }
    session.foreground_pid = Some(target.pid);
    ok_identity(session.id, session.generation)
}

fn get_foreground_process(
    server: &PtyServer,
    msg: &IpcMsg,
    caller: PtyCallerCredentials,
) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Control) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &server.sessions[index];
    #[cfg(not(test))]
    let counts = sunlight_ipc::foreground_session_counts(session.id, session.generation);
    #[cfg(test)]
    let counts = 0;
    ok_identity(session.id, session.generation)
        .word(2, session.foreground_pid.unwrap_or(0))
        .word(3, counts)
}

fn write_master(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Master) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let bytes = unpack_payload(msg);
    let session = &mut server.sessions[index];
    if !session.master_open {
        return error(PtyMsg::ERR_PEER_CLOSED);
    }
    if !session.slave_open {
        return error(PtyMsg::ERR_PEER_CLOSED);
    }
    // Fixed native VINTR (ETX). The master role and generation were checked
    // above; the kernel selects only scopes attached to this exact session.
    let accepted = if bytes.contains(&3) {
        #[cfg(not(test))]
        let _ = sunlight_ipc::foreground_session_cancel(session.id, session.generation, 2);
        bytes.len()
    } else {
        session.input.push_slice(bytes)
    };
    if accepted == 0 && !bytes.is_empty() {
        return error(PtyMsg::ERR_WOULD_BLOCK);
    }
    ok_identity(session.id, session.generation).word(2, accepted as u64)
}

fn write_slave(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Slave) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let bytes = unpack_payload(msg);
    let session = &mut server.sessions[index];
    if !session.slave_open {
        return error(PtyMsg::ERR_PEER_CLOSED);
    }
    if !session.master_open {
        return error(PtyMsg::ERR_PEER_CLOSED);
    }
    let accepted = session.output.push_slice(bytes);
    if accepted == 0 && !bytes.is_empty() {
        return error(PtyMsg::ERR_WOULD_BLOCK);
    }
    ok_identity(session.id, session.generation).word(2, accepted as u64)
}

fn master_transfer(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Master) {
        Ok(i) => i,
        Err(code) => return error(code),
    };
    // Word 3 is optional. Original clients, including SSH, use zero.
    let sequence = if msg.word_count >= 4 { msg.words[3] } else { 0 };
    if sequence != 0 {
        if let Some(last) = server.sessions[index].last_read {
            if sequence == last.sequence {
                if last.label == msg.label
                    && last.page == msg.caps[1]
                    && last.length == msg.words[2]
                {
                    return last.reply;
                }
                return error(PtyMsg::ERR_INVALID_PTY);
            }
        }
    }
    let reply = if msg.label == PtyMsg::READ_MASTER {
        read_master(server, msg, caller)
    } else {
        transfer_bulk(server, msg, caller)
    };
    if reply.label == PtyMsg::REPLY {
        server.sessions[index].last_read = (sequence != 0).then_some(MasterRead {
            sequence,
            label: msg.label,
            page: msg.caps[1],
            length: msg.words[2],
            reply,
        });
    }
    reply
}

fn read_master(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Master) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &mut server.sessions[index];
    if !session.master_open {
        return error(PtyMsg::ERR_PEER_CLOSED);
    }
    read_ring(
        session.id,
        session.generation,
        &mut session.output,
        session.slave_open,
        msg.words[2] as usize,
    )
}

fn read_slave(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Slave) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &mut server.sessions[index];
    if !session.slave_open {
        return error(PtyMsg::ERR_PEER_CLOSED);
    }
    read_ring(
        session.id,
        session.generation,
        &mut session.input,
        session.master_open,
        msg.words[2] as usize,
    )
}

fn read_ring(
    id: u64,
    generation: u64,
    ring: &mut ByteRing<BUFFER_CAP>,
    peer_open: bool,
    requested: usize,
) -> IpcMsg {
    if ring.len() == 0 {
        return error(if peer_open {
            PtyMsg::ERR_WOULD_BLOCK
        } else {
            PtyMsg::ERR_PEER_CLOSED
        });
    }
    let mut bytes = [0u8; CHUNK_BYTES];
    let count = ring.pop_slice(&mut bytes[..requested.min(CHUNK_BYTES)]);
    pack_reply(id, generation, &bytes[..count])
}

fn transfer_bulk(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let role = if msg.label == PtyMsg::READ_MASTER_BULK {
        PtyRole::Master
    } else {
        PtyRole::Slave
    };
    let index = match server.check(msg, caller, role) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let length = msg.words[2] as usize;
    if length > PtyMsg::BULK_BYTES || msg.cap_count < 2 {
        return error(PtyMsg::ERR_BUFFER_FULL);
    }
    let session = &mut server.sessions[index];
    if !session.master_open || (role == PtyRole::Slave && !session.slave_open) {
        return error(PtyMsg::ERR_PEER_CLOSED);
    }
    if role == PtyRole::Master && session.output.len() == 0 && length != 0 {
        return error(if session.slave_open {
            PtyMsg::ERR_WOULD_BLOCK
        } else {
            PtyMsg::ERR_PEER_CLOSED
        });
    }
    let Ok(pointer) = sunlight_ipc::shm_map(msg.caps[1]) else {
        return error(PtyMsg::ERR_PERMISSION_DENIED);
    };
    let count = unsafe { transfer_page(&mut session.output, role, pointer, length) };
    let _ = sunlight_ipc::shm_free(msg.caps[1]);
    if count == 0 && length != 0 {
        error(PtyMsg::ERR_WOULD_BLOCK)
    } else {
        ok_identity(session.id, session.generation).word(2, count as u64)
    }
}

unsafe fn transfer_page(
    output: &mut ByteRing<BUFFER_CAP>,
    role: PtyRole,
    pointer: *mut u8,
    length: usize,
) -> usize {
    let mut bytes = [0u8; PtyMsg::BULK_BYTES];
    if role == PtyRole::Master {
        let count = output.pop_slice(&mut bytes[..length]);
        for (offset, byte) in bytes[..count].iter().enumerate() {
            unsafe { pointer.add(offset).write_volatile(*byte) };
        }
        count
    } else {
        for (offset, byte) in bytes[..length].iter_mut().enumerate() {
            *byte = unsafe { pointer.add(offset).read_volatile() };
        }
        output.push_slice(&bytes[..length])
    }
}

fn close_endpoint(
    server: &mut PtyServer,
    msg: &IpcMsg,
    caller: PtyCallerCredentials,
    role: PtyRole,
) -> IpcMsg {
    let index = match server.check(msg, caller, role) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &mut server.sessions[index];
    if role == PtyRole::Master {
        #[cfg(not(test))]
        let _ = sunlight_ipc::foreground_session_cancel(session.id, session.generation, 1);
    }
    match role {
        PtyRole::Master => session.master_open = false,
        PtyRole::Slave => session.slave_open = false,
        PtyRole::Control => session.control_open = false,
    }
    if !session.master_open && !session.slave_open && !session.control_open {
        let id = session.id;
        let generation = session.generation;
        let _ = tty_publish_winsize(id, generation, None);
        session.destroy();
        debug_log("[PTY] destroy\n");
        return ok_identity(id, generation);
    }
    ok_identity(session.id, session.generation)
}

fn close_session(server: &mut PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server.check(msg, caller, PtyRole::Control) {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &mut server.sessions[index];
    let id = session.id;
    let generation = session.generation;
    #[cfg(not(test))]
    let _ = sunlight_ipc::foreground_session_cancel(id, generation, 1);
    let _ = tty_publish_winsize(id, generation, None);
    session.destroy();
    debug_log("[PTY] destroy\n");
    ok_identity(id, generation)
}

fn get_state(server: &PtyServer, msg: &IpcMsg, caller: PtyCallerCredentials) -> IpcMsg {
    let index = match server
        .check(msg, caller, PtyRole::Master)
        .or_else(|_| server.check(msg, caller, PtyRole::Slave))
        .or_else(|_| server.check(msg, caller, PtyRole::Control))
    {
        Ok(index) => index,
        Err(code) => return error(code),
    };
    let session = &server.sessions[index];
    ok_identity(session.id, session.generation)
        .word(2, session.state_bits())
        .word(3, session.owner.creator_pid)
}

fn error(code: u64) -> IpcMsg {
    IpcMsg::with_label(PtyMsg::ERROR).word(0, code)
}

fn ok_identity(id: u64, generation: u64) -> IpcMsg {
    IpcMsg::with_label(PtyMsg::REPLY)
        .word(0, id)
        .word(1, generation)
}

fn pack_reply(id: u64, generation: u64, bytes: &[u8]) -> IpcMsg {
    ok_identity(id, generation)
        .word(2, bytes.len() as u64)
        .word(3, pack_u64(bytes))
}

fn unpack_payload(msg: &IpcMsg) -> &[u8] {
    let length = (msg.words[2] as usize).min(CHUNK_BYTES);
    // words 0..2 identify the session and encode the length; word 3 carries
    // the bytes. The authority remains in caps[0].
    unsafe { core::slice::from_raw_parts(&msg.words[3] as *const u64 as *const u8, length) }
}

fn pack_u64(bytes: &[u8]) -> u64 {
    let mut word = 0u64;
    for (index, byte) in bytes.iter().take(8).enumerate() {
        word |= (*byte as u64) << (index * 8);
    }
    word
}
