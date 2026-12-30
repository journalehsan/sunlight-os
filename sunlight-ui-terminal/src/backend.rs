use crate::{Error, Size, Status, TerminalCore};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum PollState {
    Pending,
    Eof { exit_status: u8 },
}

/// TerminalSession owns one backend independently of view attachment. Switching
/// tabs, hiding or dropping a view never closes or recreates it. The owner
/// drives poll on readiness or a scheduled tick, even without a view. Drain
/// available chunks with bounded work, never wait for data. EOF is sticky
/// after the last chunk. Short writes are normal. Close must be idempotent.
/// Interrupt signals the foreground process group out of band.
pub trait TerminalBackend {
    fn write_input(&mut self, data: &[u8]) -> Result<usize, Error>;
    fn resize(&mut self, cols: u16, rows: u16) -> Result<(), Error>;
    fn interrupt(&mut self) -> Result<(), Error>;
    fn close(&mut self) -> Result<(), Error>;
    fn poll(&mut self, out: &mut dyn FnMut(&[u8])) -> Result<PollState, Error>;

    /// Raw stream editors own their control keys. Console sessions use
    /// the out-of-band interrupt action for the physical Ctrl+C chord.
    fn raw_control_keys(&self) -> bool {
        false
    }
    fn resize_window(&mut self, size: Size) -> Result<(), Error> {
        self.resize(size.columns, size.rows)
    }
    fn poll_grid(&mut self, grid: &mut TerminalCore) -> Result<(PollState, bool), Error> {
        let mut changed = false;
        let state = self.poll(&mut |bytes| {
            changed |= !bytes.is_empty();
            grid.feed(bytes)
        })?;
        Ok((state, changed))
    }
}

/// Compatibility for stream transports with pixel sizes and OSC framing.
impl<T: crate::TerminalSession> TerminalBackend for T {
    fn raw_control_keys(&self) -> bool {
        true
    }
    fn write_input(&mut self, data: &[u8]) -> Result<usize, Error> {
        self.write(data)
    }
    fn resize(&mut self, columns: u16, rows: u16) -> Result<(), Error> {
        self.resize_window(Size {
            columns,
            rows,
            pixel_width: 0,
            pixel_height: 0,
        })
    }
    fn resize_window(&mut self, size: Size) -> Result<(), Error> {
        crate::TerminalSession::resize(self, size)
    }
    fn interrupt(&mut self) -> Result<(), Error> {
        self.signal_interrupt()
    }
    fn close(&mut self) -> Result<(), Error> {
        crate::TerminalSession::close(self)
    }
    fn poll(&mut self, out: &mut dyn FnMut(&[u8])) -> Result<PollState, Error> {
        if self.status() == Status::Running {
            let mut buf = [0; 4096];
            let n = self.read(&mut buf)?;
            if n > 0 {
                out(buf.get(..n).ok_or(Error::Transport)?);
            }
        }
        match self.status() {
            Status::Exited(code) => Ok(PollState::Eof {
                exit_status: code.unwrap_or(1),
            }),
            Status::Running => Ok(PollState::Pending),
            Status::Closed => Err(Error::Closed),
        }
    }
    fn poll_grid(&mut self, grid: &mut TerminalCore) -> Result<(PollState, bool), Error> {
        let mut data = alloc::vec::Vec::new();
        let state = self.poll(&mut |chunk| data.extend_from_slice(chunk))?;
        if !data.is_empty() {
            self.ingest(grid, &data)
        }
        Ok((state, !data.is_empty()))
    }
}

pub type TerminalSession<B> = crate::Terminal<B>;
