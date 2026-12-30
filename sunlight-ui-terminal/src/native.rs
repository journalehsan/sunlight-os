//! Generation-qualified PTY broker client and native shell launch.
use sunlight_ipc::{
    debug_log, ipc_call_timeout, monotonic_millis, CapabilityToken, IpcCallError, IpcMsg, PtyMsg,
    TerminalWinsize,
};
use sunlight_libc as libc;
const PTY_DRAIN_BUDGET_MS: u64 = 4;
/// Budget for the best-effort `PtyMsg::CLOSE` sent when a tab/session goes
/// away. Bounded for the same reason as `SPAWN_STEP_TIMEOUT_MS`.
const CLOSE_TIMEOUT_MS: u64 = 200;
/// Budget for PTY reads and writes performed by the window event loop.
/// These calls must never use the unbounded IPC helper: a delayed PTY reply
/// would otherwise freeze keyboard polling and framebuffer commits while the
/// display server continues queueing keys for the window.
///
/// 100 ms is still imperceptible as a frame stall, but is large enough that a
/// busy `pty_server` (shell hammering READ_SLAVE in a tight loop) does not
/// cause `write()` to give up mid-line — which previously cleared the footer
/// via `take_line` and then dropped the bytes, so Enter looked dead.
pub const PTY_IO_TIMEOUT_MS: u64 = 100;

/// Outcome of a single bounded `pty` IPC attempt. `Timeout` is retryable
/// (the caller tries again next tick); `Rejected` is a hard failure (bad
/// capability, malformed reply, or an explicit `PtyMsg::ERROR`) that should
/// not be retried.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PtyIoError {
    Timeout,
    Rejected,
    Capacity,
}

impl From<IpcCallError> for PtyIoError {
    fn from(err: IpcCallError) -> Self {
        match err {
            IpcCallError::Timeout => PtyIoError::Timeout,
            IpcCallError::QueueFull | IpcCallError::Cancelled => PtyIoError::Timeout,
            IpcCallError::PeerClosed => PtyIoError::Rejected,
            _ => PtyIoError::Rejected,
        }
    }
}

pub struct PtySession {
    pub id: u64,
    generation: u64,
    service_cap: CapabilityToken,
    master: CapabilityToken,
    control: CapabilityToken,
    read_sequence: core::cell::Cell<u64>,
    output_buffer: Option<sunlight_ipc::pty::PtyBuffer>,
}

impl PtySession {
    #[cfg(target_os = "linux")]
    pub fn test_pty(id: u64) -> PtySession {
        PtySession {
            id,
            generation: 1,
            service_cap: CapabilityToken::INVALID,
            master: CapabilityToken::INVALID,
            control: CapabilityToken::INVALID,
            read_sequence: core::cell::Cell::new(1),
            output_buffer: None,
        }
    }

    /// Request a new session against an already-resolved `pty` service
    /// service capability, bounded by `timeout_ms`. The returned master and
    /// control tokens are role-specific opaque authorities; the numeric ID is
    /// only a generation-qualified locator.
    ///
    /// Uses [`ipc_call_timeout`] rather than the unbounded `ipc_call` — see
    /// the module-level doc comment for why an unbounded call here is what
    /// causes the whole-terminal hang this file fixes.
    pub fn create_timeout(
        cap: CapabilityToken,
        size: TerminalWinsize,
        timeout_ms: u64,
    ) -> Result<Self, PtyIoError> {
        let reply = ipc_call_timeout(
            cap,
            IpcMsg::with_label(PtyMsg::CREATE)
                .word(0, PtyMsg::FLAG_CANONICAL | PtyMsg::FLAG_ECHO)
                .word(1, size.to_wire()),
            timeout_ms,
        )?;
        if reply.label == PtyMsg::ERROR && reply.words[0] == PtyMsg::ERR_NO_SLOTS {
            return Err(PtyIoError::Capacity);
        }
        if reply.label != PtyMsg::REPLY || reply.cap_count < 2 {
            return Err(PtyIoError::Rejected);
        }
        Ok(Self {
            id: reply.words[0],
            generation: reply.words[1],
            service_cap: cap,
            master: reply.caps[0],
            control: reply.caps[1],
            read_sequence: core::cell::Cell::new(1),
            output_buffer: sunlight_ipc::pty::PtyBuffer::new().ok(),
        })
    }

    pub fn set_mode_timeout(&self, mode_flags: u64, timeout_ms: u64) -> Result<(), PtyIoError> {
        let reply = ipc_call_timeout(
            self.service_cap,
            IpcMsg::with_label(PtyMsg::SET_MODE)
                .word(0, self.id)
                .word(1, self.generation)
                .word(2, mode_flags)
                .with_cap(0, self.control),
            timeout_ms,
        )?;
        if reply.label != PtyMsg::REPLY {
            return Err(PtyIoError::Rejected);
        }
        Ok(())
    }

    pub fn set_window_size_timeout(
        &self,
        size: TerminalWinsize,
        timeout_ms: u64,
    ) -> Result<bool, PtyIoError> {
        let reply = ipc_call_timeout(
            self.service_cap,
            IpcMsg::with_label(PtyMsg::SET_WINDOW_SIZE)
                .word(0, self.id)
                .word(1, self.generation)
                .word(2, size.to_wire())
                .with_cap(0, self.control),
            timeout_ms,
        )?;
        if reply.label != PtyMsg::REPLY {
            return Err(PtyIoError::Rejected);
        }
        Ok(reply.words[2] != 0)
    }

    pub fn set_foreground_process_timeout(
        &self,
        pid: u64,
        timeout_ms: u64,
    ) -> Result<(), PtyIoError> {
        let reply = ipc_call_timeout(
            self.service_cap,
            IpcMsg::with_label(PtyMsg::SET_FOREGROUND_PROCESS)
                .word(0, self.id)
                .word(1, self.generation)
                .word(2, pid)
                .with_cap(0, self.control),
            timeout_ms,
        )?;
        if reply.label != PtyMsg::REPLY {
            return Err(PtyIoError::Rejected);
        }
        Ok(())
    }

    fn transfer(&self, request: IpcMsg) -> Result<IpcMsg, Error> {
        let reply = ipc_call_timeout(self.service_cap, request, PTY_IO_TIMEOUT_MS).map_err(
            |e| match e {
                IpcCallError::QueueFull => Error::Timeout,
                IpcCallError::Timeout | IpcCallError::Cancelled => Error::Timeout,
                _ => Error::Transport,
            },
        )?;
        if reply.label == PtyMsg::ERROR {
            return Err(match reply.words[0] {
                PtyMsg::ERR_WOULD_BLOCK => Error::Backpressure,
                PtyMsg::ERR_PEER_CLOSED => Error::Closed,
                _ => Error::Rejected,
            });
        }
        if reply.label != PtyMsg::REPLY
            || reply.words[0] != self.id
            || reply.words[1] != self.generation
        {
            return Err(Error::Transport);
        }
        Ok(reply)
    }
    fn write_once(&self, bytes: &[u8]) -> Result<usize, Error> {
        let n = write_chunk(bytes);
        let mut word = [0; 8];
        word[..n].copy_from_slice(&bytes[..n]);
        let request = IpcMsg::with_label(PtyMsg::WRITE_MASTER)
            .word(0, self.id)
            .word(1, self.generation)
            .word(2, n as u64)
            .word(3, u64::from_le_bytes(word))
            .with_cap(0, self.master);
        Ok((self.transfer(request)?.words[2] as usize).min(n))
    }
    pub fn write(&self, mut bytes: &[u8]) -> bool {
        if self.service_cap == CapabilityToken::INVALID {
            return cfg!(target_os = "linux");
        }
        // An expired master write may already have reached the slave.
        // Advance only by acknowledged bytes. Never replay an ambiguous write.
        while !bytes.is_empty() {
            match self.write_once(bytes) {
                Ok(0) | Err(_) => return false,
                Ok(n) => bytes = &bytes[n..],
            }
        }
        true
    }
    fn read_request(&self, request: IpcMsg) -> Result<IpcMsg, Error> {
        let sequence = self.read_sequence.get();
        let reply = self.transfer(request.word(3, sequence))?;
        self.read_sequence.set(sequence.wrapping_add(1).max(1));
        Ok(reply)
    }
    fn read_once(&self, out: &mut [u8]) -> Result<usize, Error> {
        if let Some(buffer) = &self.output_buffer {
            let request = buffer.request(
                PtyMsg::READ_MASTER_BULK,
                self.id,
                self.generation,
                self.master,
                out.len().min(PtyMsg::BULK_BYTES),
            );
            let reply = self.read_request(request)?;
            return Ok(buffer.copy_to(out, reply.words[2] as usize));
        }
        let chunk = out.len().min(8);
        let request = IpcMsg::with_label(PtyMsg::READ_MASTER)
            .word(0, self.id)
            .word(1, self.generation)
            .word(2, chunk as u64)
            .with_cap(0, self.master);
        let reply = self.read_request(request)?;
        let n = (reply.words[2] as usize).min(chunk);
        out[..n].copy_from_slice(&reply.words[3].to_le_bytes()[..n]);
        Ok(n)
    }
    pub fn read(&self, out: &mut [u8]) -> usize {
        if self.service_cap == CapabilityToken::INVALID {
            return 0;
        }
        let start = monotonic_millis();
        let mut total = 0;
        while total < out.len() {
            let Ok(n) = self.read_once(&mut out[total..]) else {
                break;
            };
            total += n;
            if self.output_buffer.is_some()
                || n < 8
                || monotonic_millis().saturating_sub(start) >= PTY_DRAIN_BUDGET_MS
            {
                break;
            }
        }
        total
    }

    pub fn attach_slave_timeout(&self, timeout_ms: u64) -> Result<CapabilityToken, PtyIoError> {
        let reply = ipc_call_timeout(
            self.service_cap,
            IpcMsg::with_label(PtyMsg::ATTACH_SLAVE)
                .word(0, self.id)
                .word(1, self.generation)
                .word(2, 0)
                .with_cap(0, self.control),
            timeout_ms,
        )?;
        if reply.label != PtyMsg::REPLY || reply.cap_count < 1 {
            return Err(PtyIoError::Rejected);
        }
        Ok(reply.caps[0])
    }

    /// Release this session through its control authority. Best-effort and idempotent; bounded by
    /// [`CLOSE_TIMEOUT_MS`] so a stuck server can't wedge tab close/teardown
    /// either.
    pub fn close(&self) -> bool {
        if self.service_cap == CapabilityToken::INVALID {
            return cfg!(target_os = "linux");
        }
        {
            let mut attempts = 0;
            loop {
                attempts += 1;
                break match ipc_call_timeout(
                    self.service_cap,
                    IpcMsg::with_label(PtyMsg::CLOSE_SESSION)
                        .word(0, self.id)
                        .word(1, self.generation)
                        .with_cap(0, self.control),
                    CLOSE_TIMEOUT_MS,
                ) {
                    Ok(reply) if reply.label == PtyMsg::REPLY => true,
                    _ if attempts < 3 => continue,
                    _ => {
                        debug_log("[TERM] PTY session close failed\n");
                        false
                    }
                };
            }
        }
    }
}

pub const TERMINAL_TITLE: &str = "Sunlight Terminal";

pub fn spawn_shell(
    pty: &PtySession,
    slave: CapabilityToken,
    shell_id: u64,
    startup_app: Option<&[u8]>,
    symbols: bool,
    pixels: Option<u8>,
) -> Result<u64, ()> {
    let mut path_buf = [0u8; 32];
    let mut arg0 = [0u8; 16];
    let mut arg_session = [0u8; 48];
    let mut arg_generation = [0u8; 48];
    let mut arg_service = [0u8; 48];
    let mut arg_slave = [0u8; 48];

    let mut path_len = copy_ascii(b"/bin/sshl", &mut path_buf);
    path_len += fmt_u64(&mut path_buf[path_len..], shell_id);

    let mut a0_len = copy_ascii(b"sshl", &mut arg0);
    a0_len += fmt_u64(&mut arg0[a0_len..], shell_id);

    let mut aps_len = copy_ascii(b"--pty-session=", &mut arg_session);
    aps_len += fmt_u64(&mut arg_session[aps_len..], pty.id);

    let mut apg_len = copy_ascii(b"--pty-generation=", &mut arg_generation);
    apg_len += fmt_u64(&mut arg_generation[apg_len..], pty.generation);

    let mut apc_len = copy_ascii(b"--pty-service-cap=", &mut arg_service);
    apc_len += fmt_u64(&mut arg_service[apc_len..], pty.service_cap.0);

    let mut apsl_len = copy_ascii(b"--pty-slave-cap=", &mut arg_slave);
    apsl_len += fmt_u64(&mut arg_slave[apsl_len..], slave.0);

    let argv = [
        &arg0[..a0_len],
        &arg_session[..aps_len],
        &arg_generation[..apg_len],
        &arg_service[..apc_len],
        &arg_slave[..apsl_len],
        b"--local-stream",
        startup_app.unwrap_or_default(),
    ];
    let argc = if startup_app.is_some() { 7 } else { 6 };
    {
        let mut env = alloc::vec::Vec::new();
        for index in 0..sunlight_ipc::spawn_env::MAX_ENTRIES {
            let ptr = unsafe { libc::env::entry(index) };
            if ptr.is_null() {
                break;
            }
            let len =
                unsafe { libc::crt0::cstr_len(ptr, sunlight_ipc::spawn_env::MAX_ENTRY_BYTES) };
            let entry = unsafe { core::slice::from_raw_parts(ptr, len) };
            if !entry.starts_with(b"SUNLIGHT_SYMBOLS=")
                && !entry.starts_with(b"TERM_PROGRAM=")
                && !entry.starts_with(b"SUNLIGHT_TERM_FONT=")
            {
                env.extend_from_slice(entry);
                env.push(0);
            }
        }
        if symbols {
            let original = env.len();
            env.extend_from_slice(b"SUNLIGHT_SYMBOLS=material-v1\0");
            if sunlight_ipc::spawn_env::validate(&env).is_err() {
                env.truncate(original);
            }
        }
        let original = env.len();
        let font = match pixels {
            Some(size) => alloc::format!("Fira Code {size} px"),
            None => alloc::string::String::from("MiniType"),
        };
        let program = TERMINAL_TITLE;
        env.extend_from_slice(
            alloc::format!("TERM_PROGRAM={program}\0SUNLIGHT_TERM_FONT={font}\0").as_bytes(),
        );
        if sunlight_ipc::spawn_env::validate(&env).is_err() {
            env.truncate(original);
        }
        return libc::spawn_with_stdio_env(
            &path_buf[..path_len],
            &argv[..argc],
            None,
            None,
            None,
            &env,
        )
        .map_err(|_| ());
    }
}

fn copy_ascii(src: &[u8], dst: &mut [u8]) -> usize {
    let len = src.len().min(dst.len());
    dst[..len].copy_from_slice(&src[..len]);
    len
}

fn fmt_u64(buf: &mut [u8], mut value: u64) -> usize {
    if value == 0 {
        if !buf.is_empty() {
            buf[0] = b'0';
        }
        return 1;
    }
    let mut tmp = [0u8; 20];
    let mut digits = 0;
    while value > 0 {
        tmp[digits] = b'0' + (value % 10) as u8;
        value /= 10;
        digits += 1;
    }
    for idx in 0..digits.min(buf.len()) {
        buf[idx] = tmp[digits - idx - 1];
    }
    digits.min(buf.len())
}

use super::{Error, Status, TerminalSession};

// The broker treats the entire message as VINTR when it contains ETX.
fn write_chunk(input: &[u8]) -> usize {
    let chunk = &input[..input.len().min(8)];
    chunk
        .iter()
        .position(|&b| b == 3)
        .map_or(chunk.len(), |i| i.max(1))
}

pub struct NativePtyBackend {
    pty: Option<PtySession>,
    pid: u64,
    last_read_ms: u64,
    reads: u64,
    bytes: u64,
    read_timeouts: u8,
    osc: crate::osc::OscParser,
    status: Status,
}
impl NativePtyBackend {
    pub fn retry_read(&self) -> bool {
        self.read_timeouts != 0
    }
    pub fn master_bit(&self) -> u64 {
        self.pty.as_ref().map_or(0, |p| 1 << (p.id - 1))
    }

    pub fn foreground(&self) -> bool {
        self.osc.foreground
    }
    pub fn open(
        service: CapabilityToken,
        size: TerminalWinsize,
        pixels: Option<u8>,
    ) -> Result<Self, Error> {
        Self::open_with(service, size, pixels, false, None)
    }
    pub fn open_with(
        service: CapabilityToken,
        size: TerminalWinsize,
        pixels: Option<u8>,
        symbols: bool,
        startup: Option<&[u8]>,
    ) -> Result<Self, Error> {
        if !size.is_valid() {
            return Err(Error::Resize);
        }
        let pty = PtySession::create_timeout(service, size, 500).map_err(|e| {
            if e == PtyIoError::Capacity {
                Error::Capacity
            } else {
                Error::Launch
            }
        })?;
        let launch = || {
            pty.set_mode_timeout(0, 100).map_err(|_| Error::Launch)?;
            let slave = pty.attach_slave_timeout(100).map_err(|_| Error::Launch)?;
            let id = u64::from(sunlight_ipc::PTY_TTY_TAB_BASE) + pty.id;
            let pid = spawn_shell(&pty, slave, id, startup, symbols, pixels)
                .map_err(|_| Error::Launch)?;
            if pty.set_foreground_process_timeout(pid, 100).is_err() {
                let _ = libc::kill(pid, 15);
                return Err(Error::Launch);
            }
            Ok(pid)
        };
        match launch() {
            Ok(pid) => Ok(Self {
                pty: Some(pty),
                pid,
                last_read_ms: 0,
                reads: 0,
                bytes: 0,
                read_timeouts: 0,
                osc: crate::osc::OscParser::new(),
                status: Status::Running,
            }),
            Err(e) => {
                pty.close();
                Err(e)
            }
        }
    }
}
impl TerminalSession for NativePtyBackend {
    fn title(&self) -> Option<&str> {
        (!self.osc.title.is_empty()).then_some(self.osc.title.as_str())
    }
    fn title_revision(&self) -> u64 {
        self.osc.revision
    }
    fn ingest(&mut self, grid: &mut crate::TerminalCore, bytes: &[u8]) {
        self.osc.feed_stream(grid, bytes)
    }
    fn signal_interrupt(&mut self) -> Result<(), Error> {
        let p = self.pty.as_ref().ok_or(Error::Closed)?;
        let reply = p.transfer(
            IpcMsg::with_label(PtyMsg::GET_FOREGROUND_PROCESS)
                .word(0, p.id)
                .word(1, p.generation)
                .with_cap(0, p.control),
        )?;
        let pid = reply.words[2];
        if pid == 0 {
            return Err(Error::Rejected);
        }
        libc::kill(pid, 2).map_err(|_| Error::Transport)
    }
    fn status(&self) -> Status {
        self.status
    }
    fn read(&mut self, out: &mut [u8]) -> Result<usize, Error> {
        self.last_read_ms = monotonic_millis();
        self.reads += 1;
        let result = self.pty.as_ref().ok_or(Error::Closed)?.read_once(out);
        if let Ok(n) = result {
            self.bytes += n as u64;
        }
        // Retry a timed-out read with its original sequence. Never
        // replay a write with unknown delivery. Surface sustained failure.
        if result == Err(Error::Timeout) && self.read_timeouts < 3 {
            self.read_timeouts += 1;
            return Ok(0);
        }
        self.read_timeouts = 0;
        match result {
            Err(Error::Backpressure | Error::Closed) => {
                if let Some(code) = libc::try_waitpid(self.pid).map_err(|_| Error::Wait)? {
                    self.status = Status::Exited(Some(code as u8));
                }
                Ok(0)
            }
            result => result,
        }
    }
    fn write(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        match self.pty.as_ref().ok_or(Error::Closed)?.write_once(bytes) {
            Err(Error::Backpressure) => Ok(0),
            result => result,
        }
    }
    fn resize(&mut self, size: TerminalWinsize) -> Result<(), Error> {
        self.pty
            .as_ref()
            .ok_or(Error::Closed)?
            .set_window_size_timeout(size, 100)
            .map(|_| ())
            .map_err(|_| Error::Resize)
    }
    fn close(&mut self) -> Result<(), Error> {
        if let Some(pty) = self.pty.take() {
            debug_log(&alloc::format!(
                "[PTY-MASTER] id={} reads={} bytes={} last_read_ms={} ms={}\n",
                pty.id,
                self.reads,
                self.bytes,
                self.last_read_ms,
                monotonic_millis()
            ));
            let ok = pty.close();
            if self.status == Status::Running {
                if !ok {
                    let _ = libc::kill(self.pid, 15);
                }
                self.status = Status::Closed;
            }
            if !ok {
                return Err(Error::Transport);
            }
        }
        Ok(())
    }
}
impl Drop for NativePtyBackend {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
