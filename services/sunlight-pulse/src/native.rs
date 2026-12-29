#![no_std]
#![no_main]

extern crate alloc;
use alloc::{vec, vec::Vec};
use sunlight_audiod::{lease::Lease, AudioClient, AudioClientError};
use sunlight_ipc::{debug_log, monotonic_millis as now, ProcessExit, SunlightSyscall};
use sunlight_libc::{self as os, env, sys, Fd, PollFd};
use sunlight_pulse::{BackendError, Client, Gateway, Header, Playback, Sink, HEADER_BYTES};

core::arch::global_asm!(
    ".global _start",
    "_start:",
    "mov rax, [rsp]",
    "lea rdi, [rsp + rax * 8 + 16]",
    "and rsp, -16",
    "call pulse_start",
    "ud2"
);

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    ProcessExit::exit(101)
}

struct Output {
    audio: AudioClient,
    lease: Option<Lease>,
    started: u64,
    frames: u64,
    first_consumption_ms: Option<u64>,
    last_submission: u64,
    peak_buffered: u32,
}

impl Playback for Output {
    fn sink(&mut self) -> Option<Sink> {
        let s = self.audio.snapshot().ok()?;
        if !s.available() || (s.sample_rate_hz, s.channels, s.bits) != (48000, 2, 16) {
            return None;
        }
        Some(Sink {
            name: "sunlight",
            description: s.device_name(),
            driver: "sunlight-audiod",
            volume: u32::from(s.volume) * 65536 / 100,
            muted: s.muted,
            running: self.lease.is_some(),
            latency_usec: 0,
        })
    }

    fn acquire(&mut self, _: u32) -> Result<(), BackendError> {
        let key = self.audio.acquire_pcm().map_err(|e| match e {
            AudioClientError::Overflow => BackendError::Busy,
            _ => BackendError::Unavailable,
        })?;
        debug_log("[PULSE] acquired\n");
        self.lease = Some(key);
        self.started = now();
        self.frames = 0;
        self.first_consumption_ms = None;
        self.last_submission = self.started;
        self.peak_buffered = 0;
        Ok(())
    }

    fn write(&mut self, pcm: &[u8]) -> Result<(), BackendError> {
        let key = self.lease.ok_or(BackendError::Io)?;
        for chunk in pcm.chunks(4096) {
            let status = self
                .audio
                .submit_chunk(chunk, Some(key))
                .map_err(|_| BackendError::Io)?;
            self.frames += chunk.len() as u64 / 4;
            self.last_submission = now();
            self.peak_buffered = self.peak_buffered.max(status.buffered_frames);
            if status.submitted_frames != self.frames {
                return Err(BackendError::Io);
            }
        }
        Ok(())
    }

    fn consumed(&mut self) -> Result<u64, BackendError> {
        // A concurrent executable mapping can outlast one IPC deadline.
        // Only progress queries are idempotent. Never replay a PCM write.
        let s = match self.audio.stream_status() {
            Err(AudioClientError::Timeout) => self.audio.stream_status(),
            result => result,
        }
        .map_err(|_| BackendError::Io)?;
        if s.submitted_frames != self.frames {
            return Err(BackendError::Io);
        }
        if s.consumed_frames > 0 && self.first_consumption_ms.is_none() {
            self.first_consumption_ms = Some(now().saturating_sub(self.started));
        }
        Ok(s.consumed_frames * 4)
    }

    fn release(&mut self) -> Result<(), BackendError> {
        let key = self.lease.ok_or(BackendError::Io)?;
        let s = self.audio.stream_status().map_err(|_| BackendError::Io)?;
        self.audio.release_pcm(key).map_err(|_| BackendError::Io)?;
        self.lease = None;
        debug_log(&alloc::format!(
            "[PULSE] released={} frames={} accepted={} consumed={} outstanding={} elapsed_ms={} first_consumption_ms={:?} tail_ms={} peak_frames={}\n",
            key.sequence,
            self.frames,
            s.submitted_frames,
            s.consumed_frames,
            s.buffered_frames,
            now() - self.started,
            self.first_consumption_ms,
            now().saturating_sub(self.last_submission),
            self.peak_buffered
        ));
        Ok(())
    }
}

struct Peer {
    fd: Fd,
    client: Client,
    input: Vec<u8>,
    filled: usize,
    output: Vec<u8>,
    sent: usize,
    last: u64,
}

impl Peer {
    fn step(&mut self, events: i16, gateway: &mut Gateway<Output>) -> Option<()> {
        if events & (8 | 16 | 32) != 0 {
            return None;
        }
        if events & 4 != 0 && !self.output.is_empty() {
            let n = match os::write(self.fd, &self.output[self.sent..]) {
                Err(os::Errno::Again) => return self.check_deadline(gateway),
                result => result.ok()?,
            };
            if n == 0 {
                return None;
            }
            self.sent += n;
            self.last = now();
            if self.sent == self.output.len() {
                if self.client.close_after_reply {
                    return None;
                }
                self.output.clear();
                self.sent = 0;
            }
        }
        if events & 1 != 0 && self.output.is_empty() {
            let n = match os::read(self.fd, &mut self.input[self.filled..]) {
                Err(os::Errno::Again) => return self.check_deadline(gateway),
                result => result.ok()?,
            };
            if n == 0 {
                return None;
            }
            self.filled += n;
            self.last = now();
            if self.filled == self.input.len() {
                if option_env!("SUNLIGHT_DEV_SESSION_AUDIO") == Some("1")
                    && self.filled == HEADER_BYTES
                {
                    debug_log("[PULSE] frame header received\n");
                }
                let header = Header::parse(self.input[..HEADER_BYTES].try_into().ok()?).ok()?;
                if self.filled == HEADER_BYTES {
                    self.input.resize(HEADER_BYTES + header.bytes, 0);
                } else {
                    self.output = gateway
                        .receive(
                            &mut self.client,
                            header.channel,
                            &self.input[HEADER_BYTES..],
                        )
                        .ok()?
                        .unwrap_or_default();
                    self.input.truncate(HEADER_BYTES);
                    self.filled = 0;
                }
            }
        }
        if self.output.is_empty() {
            self.output = gateway.progress(&self.client).ok()?.unwrap_or_default();
        }
        self.check_deadline(gateway)
    }

    fn check_deadline(&self, gateway: &Gateway<Output>) -> Option<()> {
        if (self.filled != 0 || !self.output.is_empty() || gateway.owns_playback(&self.client))
            && now().saturating_sub(self.last) > 10000
        {
            return None;
        }
        Some(())
    }
}

fn run() -> Option<()> {
    let path = env::getenv(b"PULSE_SERVER")?
        .strip_prefix("unix:")?
        .as_bytes();
    let cookie_path = env::getenv_bytes(b"PULSE_COOKIE")?;
    let uid = os::getuid();
    let dir = os::stat(env::getenv_bytes(b"XDG_RUNTIME_DIR")?).ok()?;
    if dir.uid as u64 != uid || dir.mode & 0o7777 != 0o700 {
        return None;
    }
    let listener = unsafe {
        sys::syscall3(
            SunlightSyscall::NativeUnixListen as u64,
            path.as_ptr() as u64,
            path.len() as u64,
            uid,
        )
    } as i64;
    if listener < 0 {
        debug_log("[PULSE] listen failed\n");
        return None;
    }
    let mut cookie = [0; 256];
    let file = os::open(cookie_path)
        .map_err(|_| debug_log("[PULSE] cookie open failed\n"))
        .ok()?;
    let meta = os::fstat(file)
        .map_err(|_| debug_log("[PULSE] cookie stat failed\n"))
        .ok()?;
    if meta.uid as u64 != uid || meta.mode & 0o7777 != 0o600 || meta.size != 256 {
        debug_log("[PULSE] cookie identity rejected\n");
        return None;
    }
    let mut filled = 0;
    while filled < cookie.len() {
        let n = os::read(file, &mut cookie[filled..]).ok()?;
        if n == 0 {
            return None;
        }
        filled += n;
    }
    os::close(file).ok()?;
    let backend = Output {
        audio: AudioClient::new(),
        lease: None,
        started: 0,
        frames: 0,
        first_consumption_ms: None,
        last_submission: 0,
        peak_buffered: 0,
    };
    let user = alloc::format!("{uid}");
    let mut gateway = Gateway::new(
        backend,
        cookie,
        sunlight_ipc::current_process_generation() as u32,
        &user,
        "SunlightOS",
    );
    let mut peers = Vec::<Peer>::new();
    let mut id = 0u32;
    debug_log("[PULSE] ready\n");
    loop {
        let mut fds = [PollFd::default(); 17];
        fds[0].fd = listener as i32;
        fds[0].events = 1;
        let mut timeout = -1;
        for (i, p) in peers.iter().enumerate() {
            fds[i + 1].fd = p.fd.0 as i32;
            fds[i + 1].events = if p.output.is_empty() { 1 } else { 4 };
            if gateway.owns_playback(&p.client) {
                timeout = 5;
            } else if timeout < 0 && (p.filled != 0 || !p.output.is_empty()) {
                timeout = 1000;
            }
        }
        os::poll(&mut fds[..=peers.len()], timeout).ok()?;
        for i in (0..peers.len()).rev() {
            if peers[i].step(fds[i + 1].revents, &mut gateway).is_none() {
                let p = peers.swap_remove(i);
                let _ = os::close(p.fd);
                gateway.disconnect(&p.client).ok()?;
            }
        }
        if fds[0].revents & 1 != 0 {
            let accepted =
                unsafe { sys::syscall1(SunlightSyscall::NativeUnixAccept as u64, listener as u64) }
                    as i64;
            if accepted < 0 {
                if accepted == -11 {
                    continue;
                }
                return None;
            }
            let fd = Fd(accepted as u32);
            if peers.len() == 16 {
                let _ = os::close(fd);
                continue;
            }
            id = id.checked_add(1)?;
            if option_env!("SUNLIGHT_DEV_SESSION_AUDIO") == Some("1") {
                debug_log("[PULSE] session peer accepted\n");
            }
            peers.push(Peer {
                fd,
                client: Client::admitted(id),
                input: vec![0; HEADER_BYTES],
                filled: 0,
                output: Vec::new(),
                sent: 0,
                last: now(),
            });
        }
    }
}

#[no_mangle]
pub extern "C" fn pulse_start(envp: *const *const u8) -> ! {
    env::init(envp);
    run();
    debug_log("[PULSE] service stopped\n");
    ProcessExit::exit(1)
}
