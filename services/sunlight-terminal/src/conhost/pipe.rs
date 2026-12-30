//! Duplex session transport. Input records are a tag and four payload bytes.
//! Output is a stream or Prism cell records. Only the service end may sleep on I/O.
use super::{validate, Error, Event};
use alloc::collections::VecDeque;
#[cfg(target_os = "linux")]
use std::{
    io::{PipeReader, PipeWriter, Read, Write},
    os::fd::AsRawFd,
};
#[cfg(target_os = "none")]
use sunlight_libc as libc;
use sunlight_ui_terminal::{PhysicalKey, PollState, TerminalBackend};

#[cfg(target_os = "none")]
pub struct Owned(pub libc::Fd);
#[cfg(target_os = "none")]
impl Drop for Owned {
    fn drop(&mut self) {
        let _ = libc::close(self.0);
    }
}
#[cfg(target_os = "none")]
pub fn pair() -> Result<(Owned, Owned), Error> {
    libc::pipe()
        .map(|(r, w)| (Owned(r), Owned(w)))
        .map_err(|_| Error::Transport)
}
#[cfg(target_os = "none")]
pub fn ready(fd: libc::Fd, events: i16, ms: i32) -> Result<bool, Error> {
    let mut fds = [libc::PollFd {
        fd: fd.0 as i32,
        events,
        revents: 0,
    }];
    libc::poll(&mut fds, ms)
        .map(|n| n != 0)
        .map_err(|_| Error::Transport)
}

#[cfg(target_os = "linux")]
pub fn ready(fd: &impl AsRawFd, events: i16, ms: i32) -> Result<bool, Error> {
    let mut entry = libc::pollfd {
        fd: fd.as_raw_fd(),
        events,
        revents: 0,
    };
    // SAFETY: exactly one live descriptor and one writable pollfd.
    match unsafe { libc::poll(&mut entry, 1, ms) } {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(Error::Transport),
    }
}
pub struct ConsoleBackend {
    pending: VecDeque<u8>,
    pub cells: Option<alloc::boxed::Box<super::cells::Decoder>>,
    eof: Option<u8>,
    closed: bool,
    #[cfg(target_os = "linux")]
    io: Option<(PipeReader, PipeWriter)>,
    #[cfg(target_os = "linux")]
    worker: Option<std::thread::JoinHandle<u8>>,
    #[cfg(target_os = "none")]
    io: Option<(Owned, Owned)>,
    #[cfg(target_os = "none")]
    pid: u64,
}
pub struct Service {
    #[cfg(target_os = "linux")]
    input: PipeReader,
    #[cfg(target_os = "linux")]
    output: PipeWriter,
    record: [u8; 5],
    used: usize,
    utf8: alloc::vec::Vec<u8>,
}
impl Service {
    #[cfg(target_os = "none")]
    pub fn native() -> Self {
        Self {
            record: [0; 5],
            used: 0,
            utf8: Default::default(),
        }
    }
    pub fn send(&mut self, bytes: &[u8]) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.output.write_all(bytes).is_ok()
        }
        #[cfg(target_os = "none")]
        {
            libc::write_all(libc::STDOUT, bytes).is_ok()
        }
    }
    pub fn next_event(&mut self, wait: bool) -> Result<Option<Event>, Error> {
        loop {
            let buf = &mut self.record[self.used..];
            #[cfg(target_os = "linux")]
            let n = {
                if !wait && !ready(&self.input, 1, 10)? {
                    return Ok(None);
                }
                self.input.read(buf).map_err(|_| Error::Transport)?
            };
            #[cfg(target_os = "none")]
            let n = {
                if !wait && !ready(libc::STDIN, 1, 10)? {
                    return Ok(None);
                }
                libc::read(libc::STDIN, buf).map_err(|_| Error::Transport)?
            };
            if n == 0 {
                return Err(Error::Closed);
            }
            self.used += n;
            if self.used < 5 {
                continue;
            }
            self.used = 0;
            let [tag, a, b, c, d] = self.record;
            match tag {
                0 => {
                    self.utf8.push(a);
                    match core::str::from_utf8(&self.utf8) {
                        Ok(s) => {
                            let key = s.chars().next().ok_or(Error::Transport)?;
                            self.utf8.clear();
                            return Ok(Some(Event::Key(key)));
                        }
                        Err(e) if e.error_len().is_none() => continue,
                        _ => {
                            self.utf8.clear();
                            return Ok(Some(Event::Key(char::REPLACEMENT_CHARACTER)));
                        }
                    }
                }
                1 => {
                    return Ok(Some(Event::Resize(
                        u16::from_le_bytes([a, b]),
                        u16::from_le_bytes([c, d]),
                    )))
                }
                2 => {
                    self.utf8.clear();
                    return Ok(Some(Event::CtrlCEvent));
                }
                3 => {
                    return Ok(Some(Event::Physical(PhysicalKey {
                        keycode: a,
                        extended: b & 1 != 0,
                        pressed: b & 2 != 0,
                        shift: b & 4 != 0,
                        ctrl: b & 8 != 0,
                        alt: b & 16 != 0,
                        super_key: b & 32 != 0,
                    })))
                }
                _ => return Err(Error::Transport),
            }
        }
    }
}
impl ConsoleBackend {
    #[cfg(target_os = "linux")]
    pub fn spawn(run: impl FnOnce(Service) -> u8 + Send + 'static) -> Result<Self, Error> {
        let (input, writer) = std::io::pipe().map_err(|_| Error::Transport)?;
        let (reader, output) = std::io::pipe().map_err(|_| Error::Transport)?;
        let worker = std::thread::Builder::new()
            .name("conhost".into())
            .spawn(move || {
                run(Service {
                    input,
                    output,
                    record: [0; 5],
                    used: 0,
                    utf8: Default::default(),
                })
            })
            .map_err(|_| Error::Launch)?;
        Ok(Self {
            io: Some((reader, writer)),
            worker: Some(worker),
            pending: Default::default(),
            cells: None,
            eof: None,
            closed: false,
        })
    }
    #[cfg(target_os = "none")]
    pub fn spawn() -> Result<Self, Error> {
        let (input, writer) = pair()?;
        let (reader, output) = pair()?;
        let pid = libc::spawn_with_stdio(
            b"/usr/bin/sunlight-terminal",
            &[b"prism", b"--prism-conhost"],
            Some(input.0),
            Some(output.0),
            None,
        )
        .map_err(|_| Error::Launch)?;
        Ok(Self {
            io: Some((reader, writer)),
            pid,
            pending: Default::default(),
            cells: None,
            eof: None,
            closed: false,
        })
    }
    #[cfg(all(test, target_os = "linux"))]
    pub fn worker_id(&self) -> std::thread::ThreadId {
        self.worker.as_ref().unwrap().thread().id()
    }
    #[cfg(test)]
    pub fn interrupts(&self) -> u64 {
        self.cells.as_ref().unwrap().interrupts
    }
    #[cfg(test)]
    pub fn prompt_width(&self) -> u16 {
        self.cells.as_ref().unwrap().prompt_width
    }
    fn flush(&mut self) -> Result<(), Error> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let buf = self.pending.as_slices().0;
        #[cfg(target_os = "linux")]
        let n = {
            let writer = &mut self.io.as_mut().ok_or(Error::Closed)?.1;
            if !ready(writer, 4, 0)? {
                return Ok(());
            }
            writer
                .write(&buf[..buf.len().min(4096)])
                .map_err(|_| Error::Transport)?
        };
        #[cfg(target_os = "none")]
        let n = {
            let fd = self.io.as_ref().ok_or(Error::Closed)?.1 .0;
            if !ready(fd, 4, 0)? {
                return Ok(());
            }
            libc::write(fd, &buf[..buf.len().min(4096)]).map_err(|_| Error::Transport)?
        };
        self.pending.drain(..n);
        Ok(())
    }
    fn control(&mut self, record: [u8; 5]) -> Result<(), Error> {
        if self.closed || self.eof.is_some() {
            return Err(Error::Closed);
        }
        if self.pending.len() > 42000 {
            return Err(Error::Backpressure);
        }
        self.pending.extend(record);
        self.flush()
    }
}
impl TerminalBackend for ConsoleBackend {
    fn ordered_resize(&self) -> bool {
        self.cells.is_some()
    }
    fn physical_key(&mut self, key: PhysicalKey) -> Result<bool, Error> {
        if self.cells.is_none() {
            return Ok(false);
        }
        let flags = key.extended as u8
            | (key.pressed as u8) << 1
            | (key.shift as u8) << 2
            | (key.ctrl as u8) << 3
            | (key.alt as u8) << 4
            | (key.super_key as u8) << 5;
        self.control([3, key.keycode, flags, 0, 0])?;
        Ok(true)
    }
    fn write_input(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        if self.closed || self.eof.is_some() {
            return Err(Error::Closed);
        }
        let n = bytes
            .len()
            .min(40960usize.saturating_sub(self.pending.len()) / 5);
        for &byte in &bytes[..n] {
            self.pending.extend([0, byte, 0, 0, 0])
        }
        self.flush()?;
        Ok(n)
    }
    fn resize(&mut self, x: u16, y: u16) -> Result<(), Error> {
        validate(x, y)?;
        let [a, b] = x.to_le_bytes();
        let [c, d] = y.to_le_bytes();
        self.control([1, a, b, c, d])
    }
    fn interrupt(&mut self) -> Result<(), Error> {
        self.control([2, 0, 0, 0, 0])
    }
    fn close(&mut self) -> Result<(), Error> {
        if !self.closed {
            self.closed = true;
            #[cfg(target_os = "linux")]
            self.io.take();
            #[cfg(target_os = "none")]
            {
                self.io.take();
                if self.eof.is_none() {
                    let _ = libc::try_waitpid(self.pid);
                }
            }
        }
        Ok(())
    }
    fn poll_grid(
        &mut self,
        grid: &mut sunlight_ui_terminal::TerminalCore,
    ) -> Result<(PollState, bool), Error> {
        let mut decoder = self.cells.take();
        let mut dirty = false;
        let mut result = Ok(());
        let state = self.poll(&mut |bytes| {
            if let Some(d) = decoder.as_mut() {
                if result.is_ok() {
                    result = d.apply(grid, bytes).map(|changed| dirty |= changed);
                }
            } else {
                grid.feed(bytes);
                dirty |= !bytes.is_empty();
            }
        });
        self.cells = decoder;
        result?;
        Ok((state?, dirty))
    }
    fn poll(&mut self, out: &mut dyn FnMut(&[u8])) -> Result<PollState, Error> {
        if let Some(exit_status) = self.eof {
            return Ok(PollState::Eof { exit_status });
        }
        if self.closed {
            return Err(Error::Closed);
        }
        let mut buf = [0; 4096];
        for _ in 0..4 {
            #[cfg(target_os = "linux")]
            let n = {
                let reader = &mut self.io.as_mut().ok_or(Error::Closed)?.0;
                if !ready(reader, 1, 0)? {
                    break;
                }
                reader.read(&mut buf).map_err(|_| Error::Transport)?
            };
            #[cfg(target_os = "none")]
            let n = {
                let fd = self.io.as_ref().ok_or(Error::Closed)?.0 .0;
                if !ready(fd, 1, 0)? {
                    break;
                }
                libc::read(fd, &mut buf).map_err(|_| Error::Transport)?
            };
            if n == 0 {
                #[cfg(target_os = "linux")]
                let status = if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
                    Some(
                        self.worker
                            .take()
                            .ok_or(Error::Wait)?
                            .join()
                            .map_err(|_| Error::Wait)?,
                    )
                } else {
                    None
                };
                #[cfg(target_os = "none")]
                let status = libc::try_waitpid(self.pid)
                    .map_err(|_| Error::Wait)?
                    .map(|v| v as u8);
                self.eof = status;
                return Ok(
                    status.map_or(PollState::Pending, |exit_status| PollState::Eof {
                        exit_status,
                    }),
                );
            }
            out(&buf[..n]);
        }
        self.flush()?;
        Ok(PollState::Pending)
    }
}
impl Drop for ConsoleBackend {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

#[cfg(target_os = "linux")]
impl Service {
    pub fn run_process(self, command: &mut std::process::Command) -> std::io::Result<u8> {
        let status = command.stdin(self.input).stdout(self.output).status()?;
        status
            .code()
            .map(|code| code as u8)
            .ok_or_else(|| std::io::Error::other("console process terminated by signal"))
    }

    pub fn from_stdio() -> std::io::Result<Self> {
        use std::os::fd::AsFd;
        Ok(Self {
            input: std::io::stdin().as_fd().try_clone_to_owned()?.into(),
            output: std::io::stdout().as_fd().try_clone_to_owned()?.into(),
            record: [0; 5],
            used: 0,
            utf8: Default::default(),
        })
    }
}

/// Mask for either left or right Ctrl in a console key record.
pub const CTRL_PRESSED: u32 = 0x000c;
impl ConsoleBackend {
    pub fn key_event(&mut self, unicode_char: char, control_state: u32) -> Result<(), Error> {
        if unicode_char == '\x03' && control_state & CTRL_PRESSED != 0 {
            return self.interrupt();
        }
        let mut buf = [0; 4];
        let bytes = unicode_char.encode_utf8(&mut buf).as_bytes();
        if self.pending.len() + bytes.len() * 5 > 40960 {
            return Err(Error::Backpressure);
        }
        self.write_input(bytes).map(|_| ())
    }
}
