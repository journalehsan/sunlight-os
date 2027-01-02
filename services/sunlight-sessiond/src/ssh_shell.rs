use super::*;
use sunlight_ipc::{accounts, CapabilityToken, PtyMsg, TerminalWinsize};

#[path = "shell_lease.rs"]
mod lease;
use lease::{close_reason, LEASE_MS};

struct Pty {
    endpoint: CapabilityToken,
    id: u64,
    generation: u64,
    control: CapabilityToken,
    closed: bool,
}

impl Pty {
    fn call(&self, label: u64, value: u64) -> Option<IpcMsg> {
        let reply = ipc_call_timeout(
            self.endpoint,
            IpcMsg::with_label(label)
                .word(0, self.id)
                .word(1, self.generation)
                .word(2, value)
                .with_cap(0, self.control),
            accounts::TIMEOUT_MS,
        )
        .ok()?;
        (reply.label == PtyMsg::REPLY).then_some(reply)
    }

    fn close(&mut self) {
        if !self.closed {
            self.closed = self.call(PtyMsg::CLOSE_SESSION, 0).is_some();
        }
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        self.close();
    }
}

// Explicit development profile only. Each authenticated shell has its own
// Account reference. Never connect SSH clients to the desktop listener.
struct DevAudio {
    reference: sunlight_ipc::account_session::SessionRef,
    uid: u32,
    gid: u32,
    process: Option<(u64, u64)>,
}

impl Drop for DevAudio {
    fn drop(&mut self) {
        if let Some((pid, generation)) = self.process {
            if session_query_process(pid).is_some_and(|p| p.generation == generation) {
                let _ = kill(pid, 9);
            }
        }
        runtime_for_owner(
            self.reference,
            self.uid,
            self.gid,
            sunlight_ipc::VfsMsg::SESSION_RUNTIME_RETIRE,
        );
    }
}

struct Shell {
    owner: SessionProcessCredentials,
    pid: u64,
    generation: u64,
    deadline: u64,
    status: Option<u64>,
    closed: bool,
    stopping: Option<u64>,
    pty: Pty,
    audio: Option<DevAudio>,
    _account: PendingAccountSession,
}

pub(super) struct Shells(Vec<Shell, 8>, CapabilityToken);

impl Shells {
    pub(super) const fn new(bootstrap_spawn: u64) -> Self {
        Self(Vec::new(), CapabilityToken(bootstrap_spawn))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn supervise(&mut self) {
        let now = monotonic_millis();
        let mut index = 0;
        while index < self.0.len() {
            let shell = &mut self.0[index];
            if shell.status.is_none() {
                shell.status = sunlight_libc::try_waitpid(shell.pid).ok().flatten();
            }
            let live_owner = session_query_process(shell.owner.pid) == Some(shell.owner);
            if let Some(reason) = close_reason(shell.closed, live_owner, now, shell.deadline) {
                if shell.stopping.is_none() {
                    let mut line = heapless::String::<160>::new();
                    use core::fmt::Write;
                    let _ = writeln!(
                        line,
                        "[SSH2D] stopping pid={} reason={} now={} deadline={} reaped={}",
                        shell.pid,
                        reason,
                        now,
                        shell.deadline,
                        shell.status.is_some()
                    );
                    write_log(&line);
                }
                shell.pty.close();
                let cutoff = *shell.stopping.get_or_insert(now.saturating_add(1000));
                if shell.status.is_none()
                    && session_query_process(shell.pid)
                        .is_some_and(|process| process.generation == shell.generation)
                {
                    if now >= cutoff {
                        let _ = kill(shell.pid, 9);
                    }
                    index += 1;
                    continue;
                }
                if shell.status.is_none() {
                    shell.status = sunlight_libc::try_waitpid(shell.pid).ok().flatten();
                }
                let shell = self.0.swap_remove(index);
                let status = shell.status.unwrap_or(255);
                let pid = shell.pid;
                drop(shell);
                let mut line = heapless::String::<128>::new();
                use core::fmt::Write;
                let _ = writeln!(
                    line,
                    "[SSH2D] retired pid={pid} status={status} sessions={}",
                    self.0.len()
                );
                write_log(&line);
            } else {
                index += 1;
            }
        }
    }

    fn open(&mut self, msg: IpcMsg, owner: SessionProcessCredentials) -> Option<IpcMsg> {
        if msg.cap_count != 1 || msg.word_count != 1 || self.0.is_full() {
            return None;
        }
        let size = TerminalWinsize::from_wire(msg.words[0])?;
        // The isolated fixture passes the spawn endpoint as the bootstrap
        // argument; the ordinary desktop launches Session Manager with a zero
        // bootstrap, so resolve the registered spawn endpoint by name.
        let spawn = if self.1 .0 != 0 {
            self.1
        } else {
            nameserver_lookup("spawn")?
        };
        let endpoint = nameserver_lookup("pty")?;
        let (reference, uid, gid) =
            sunlight_ipc::account_session::register(msg.caps[0], msg.badge)?;
        let account = PendingAccountSession(Some(reference));
        if uid == 0 || gid == 0 {
            return None;
        }
        let created = ipc_call_timeout(
            endpoint,
            IpcMsg::with_label(accounts::SSH_PTY_CREATE)
                .word(0, owner.pid)
                .word(1, u64::from(uid) | (u64::from(gid) << 32))
                .word(2, size.to_wire()),
            accounts::TIMEOUT_MS,
        )
        .ok()?;
        if created.label != PtyMsg::REPLY || created.cap_count != 2 {
            return None;
        }
        let pty = Pty {
            endpoint,
            id: created.words[0],
            generation: created.words[1],
            control: created.caps[1],
            closed: false,
        };
        let slave = pty.call(PtyMsg::ATTACH_SLAVE, 0)?;
        if slave.cap_count != 1 {
            return None;
        }
        let child = ipc_call_timeout(
            spawn,
            IpcMsg::with_label(accounts::SSH_SHELL_SPAWN)
                .word(0, pty.id)
                .word(1, pty.generation)
                .word(2, pty.endpoint.0)
                .word(3, slave.caps[0].0)
                .with_cap(0, CapabilityToken(reference.id))
                .with_cap(1, CapabilityToken(reference.epoch)),
            SPAWN_SHELL_TIMEOUT_MS,
        )
        .ok()?;
        if child.label != SpawnMsg::REPLY || child.word_count != 2 {
            return None;
        }
        let result = IpcMsg::with_label(accounts::REPLY)
            .word(0, pty.id)
            .word(1, pty.generation)
            .with_cap(0, created.caps[0]);
        let (pid, generation) = (child.words[0], child.words[1]);
        let pushed = self.0.push(Shell {
            owner,
            pid,
            generation,
            deadline: monotonic_millis().saturating_add(LEASE_MS),
            status: None,
            closed: false,
            stopping: None,
            pty,
            audio: None,
            _account: account,
        });
        debug_assert!(pushed.is_ok());
        let mut line = heapless::String::<200>::new();
        use core::fmt::Write;
        let shell = self.0.last_mut()?;
        let Some(process) = session_query_process(pid).filter(|process| {
            process.uid == uid && process.gid == gid && process.generation == generation
        }) else {
            shell.closed = true;
            return None;
        };
        if !sunlight_ipc::account_session::transition(
            reference,
            sunlight_ipc::account_session::ACTIVATE,
        ) {
            shell.closed = true;
            return None;
        }
        if shell
            .pty
            .call(PtyMsg::SET_FOREGROUND_PROCESS, pid)
            .is_none()
        {
            shell.closed = true;
            return None;
        }
        if option_env!("SUNLIGHT_DEV_SESSION_AUDIO") == Some("1")
            && runtime_for_owner(
                reference,
                uid,
                gid,
                sunlight_ipc::VfsMsg::SESSION_RUNTIME_CREATE,
            )
        {
            shell.audio = Some(DevAudio {
                reference,
                uid,
                gid,
                process: config_ops::spawn_optional(
                    "/sbin/sunlight-pulse",
                    "Pulse",
                    uid,
                    gid,
                    reference,
                )
                .ok(),
            });
        }
        let _ = writeln!(
            line,
            "[SSH2D] launched pid={pid} generation={generation} uid={} gid={} session={} epoch={}",
            process.uid, process.gid, reference.id, reference.epoch
        );
        write_log(&line);
        Some(result)
    }

    pub(super) fn handle(&mut self, msg: IpcMsg) -> IpcMsg {
        self.dispatch(msg)
            .unwrap_or_else(|| IpcMsg::with_label(accounts::ERROR))
    }

    fn dispatch(&mut self, msg: IpcMsg) -> Option<IpcMsg> {
        let owner = session_query_process(msg.badge)?;
        if msg.label == accounts::SSH_SHELL_OPEN {
            return self.open(msg, owner);
        }
        let resize = msg.label == accounts::SSH_SHELL_RESIZE;
        if msg.cap_count != 0 || msg.word_count != if resize { 3 } else { 2 } {
            return None;
        }
        let shell = self.0.iter_mut().find(|shell| {
            shell.owner == owner
                && shell.pty.id == msg.words[0]
                && shell.pty.generation == msg.words[1]
                && !shell.closed
        })?;
        let reply = IpcMsg::with_label(accounts::REPLY);
        match msg.label {
            accounts::SSH_SHELL_CLOSE => shell.closed = true,
            accounts::SSH_SHELL_STATUS => {
                return Some(reply.word(0, shell.status.unwrap_or(u64::MAX)))
            }
            accounts::SSH_SHELL_RESIZE => {
                shell.pty.call(PtyMsg::SET_WINDOW_SIZE, msg.words[2])?;
            }
            _ => return None,
        }
        Some(reply)
    }
}
