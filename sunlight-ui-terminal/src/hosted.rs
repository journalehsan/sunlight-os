//! Linux-only PTY owner for hosted applications.
use super::{Error, Size, Status, TerminalSession};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd},
        unix::process::CommandExt,
    },
    process::{Child, Command, Stdio},
};

fn winsize(size: Size) -> libc::winsize {
    libc::winsize {
        ws_row: size.rows,
        ws_col: size.columns,
        ws_xpixel: size.pixel_width,
        ws_ypixel: size.pixel_height,
    }
}

pub struct LinuxPtyBackend {
    osc: crate::osc::OscParser,
    master: Option<File>,
    child: Child,
    status: Status,
}

impl LinuxPtyBackend {
    /// The caller selects the command and environment.
    pub fn spawn(command: &mut Command, size: Size) -> io::Result<Self> {
        if !size.is_valid() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Open with CLOEXEC from the start so other concurrently spawned children
        // cannot keep our PTY alive.
        let master = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/ptmx")?;
        let fd = master.as_raw_fd();
        // SAFETY: master stays open throughout, and TIOCGPTPEER returns a new owned fd.
        let slave = unsafe {
            if libc::grantpt(fd) < 0
                || libc::unlockpt(fd) < 0
                || libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK) < 0
                || libc::ioctl(fd, libc::TIOCSWINSZ, &winsize(size)) < 0
            {
                return Err(io::Error::last_os_error());
            }
            let peer = libc::ioctl(
                fd,
                libc::TIOCGPTPEER,
                libc::O_RDWR | libc::O_NOCTTY | libc::O_CLOEXEC,
            );
            if peer < 0 {
                return Err(io::Error::last_os_error());
            }
            File::from_raw_fd(peer)
        };
        command
            .stdin(slave.try_clone()?)
            .stdout(slave.try_clone()?)
            .stderr(slave);
        // SAFETY: only session/tty syscalls between fork and exec.
        unsafe {
            command.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn();
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Ok(Self {
            osc: crate::osc::OscParser::new(),
            master: Some(master),
            child: child?,
            status: Status::Running,
        })
    }

    pub fn descriptor(&self) -> Option<BorrowedFd<'_>> {
        self.master.as_ref().map(AsFd::as_fd)
    }
}
impl TerminalSession for LinuxPtyBackend {
    fn ingest(&mut self, grid: &mut crate::TerminalCore, bytes: &[u8]) {
        self.osc.decode(grid, bytes, false)
    }
    fn title(&self) -> Option<&str> {
        (!self.osc.title.is_empty()).then_some(self.osc.title.as_str())
    }
    fn title_revision(&self) -> u64 {
        self.osc.revision
    }
    fn signal_interrupt(&mut self) -> Result<(), Error> {
        let fd = self.master.as_ref().ok_or(Error::Closed)?.as_raw_fd();
        // SAFETY: fd is live, and a positive group excludes kill(0) and kill(-1).
        unsafe {
            let group = libc::tcgetpgrp(fd);
            if group <= 1 || libc::kill(-group, libc::SIGINT) != 0 {
                return Err(Error::Transport);
            }
        }
        Ok(())
    }
    fn status(&self) -> Status {
        self.status
    }
    fn read(&mut self, out: &mut [u8]) -> Result<usize, Error> {
        if self.status != Status::Running {
            return Ok(0);
        }
        if let Some(master) = self.master.as_mut() {
            match master.read(out) {
                Ok(0) => {}
                Ok(n) => return Ok(n),
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        || e.kind() == io::ErrorKind::Interrupted =>
                {
                    return Ok(0)
                }
                Err(e) if e.raw_os_error() == Some(libc::EIO) => {}
                Err(_) => return Err(Error::Transport),
            }
            self.master.take();
        }
        if let Some(exit) = self.child.try_wait().map_err(|_| Error::Transport)? {
            self.status = Status::Exited(exit.code().map(|n| n as u8));
        }
        Ok(0)
    }
    fn write(&mut self, input: &[u8]) -> Result<usize, Error> {
        match self.master.as_mut().ok_or(Error::Closed)?.write(input) {
            Err(e)
                if e.kind() == io::ErrorKind::WouldBlock
                    || e.kind() == io::ErrorKind::Interrupted =>
            {
                Ok(0)
            }
            result => result.map_err(|_| Error::Transport),
        }
    }
    fn resize(&mut self, size: Size) -> Result<(), Error> {
        let fd = self.master.as_ref().ok_or(Error::Closed)?.as_raw_fd();
        // SAFETY: the kernel copies the initialized winsize during this call.
        if !size.is_valid() || unsafe { libc::ioctl(fd, libc::TIOCSWINSZ, &winsize(size)) } < 0 {
            Err(Error::Resize)
        } else {
            Ok(())
        }
    }
    fn close(&mut self) -> Result<(), Error> {
        self.master.take();
        if self.status == Status::Running {
            if self
                .child
                .try_wait()
                .map_err(|_| Error::Transport)?
                .is_none()
            {
                self.child.kill().map_err(|_| Error::Transport)?;
                self.child.wait().map_err(|_| Error::Transport)?;
            }
            self.status = Status::Closed;
        }
        Ok(())
    }
}
impl Drop for LinuxPtyBackend {
    fn drop(&mut self) {
        let _ = self.close();
    }
}
