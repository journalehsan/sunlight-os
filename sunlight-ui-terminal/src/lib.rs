//! Embeddable Sunlight UI terminal. The application owns the session and drives
//! it on readiness or Tick, even when its view is hidden.
#![no_std]
extern crate alloc;
#[cfg(any(test, feature = "hosted"))]
extern crate std;
use alloc::collections::VecDeque;
pub use sunlight_ipc::TerminalWinsize as Size;
pub use sunlight_tty::TerminalGrid as TerminalCore;
use sunlight_ui::{Canvas, Color, Rect};
#[cfg(all(
    feature = "demo",
    any(
        all(target_os = "linux", feature = "hosted"),
        all(not(target_os = "linux"), feature = "native")
    )
))]
pub mod demo;
#[cfg(feature = "fira")]
pub mod font_pilot;
#[cfg(all(target_os = "linux", feature = "hosted"))]
pub mod hosted;
#[cfg(feature = "native")]
pub mod native;
#[cfg(feature = "fira")]
pub use font_pilot::PilotFont;
#[cfg(not(feature = "fira"))]
pub enum PilotFont {}
pub mod backend;
pub use backend::{PollState, TerminalBackend};
pub mod osc;
mod paint;
pub use paint::paint_cell;
mod view;
pub use view::*;

mod contract;
pub use contract::{Error, PhysicalKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    Exited(Option<u8>),
    Closed,
}

/// Short transfers are normal. Zero means no progress. On EOF drain pending
/// bytes before publishing Exited. Only the owner calls close.
pub trait TerminalSession {
    fn signal_interrupt(&mut self) -> Result<(), Error> {
        Err(Error::Rejected)
    }
    /// Empty titles restore the host's session label.
    fn title(&self) -> Option<&str> {
        None
    }
    fn title_revision(&self) -> u64 {
        0
    }
    /// Decode any session-specific framing before feeding the shared grid.
    fn ingest(&mut self, grid: &mut TerminalCore, bytes: &[u8]) {
        grid.feed(bytes)
    }
    fn status(&self) -> Status;
    fn read(&mut self, out: &mut [u8]) -> Result<usize, Error>;
    fn write(&mut self, input: &[u8]) -> Result<usize, Error>;
    fn resize(&mut self, size: Size) -> Result<(), Error>;
    fn close(&mut self) -> Result<(), Error>;
}

pub const INPUT_LIMIT: usize = 8192;
/// One independent session, parser and bounded pending input queue.
pub struct Terminal<S> {
    session: S,
    status: Status,
    grid: TerminalCore,
    size: Size,
    pending: VecDeque<u8>,
}
impl<S: TerminalBackend> Terminal<S> {
    /// The backend must already have been opened at this size.
    pub fn new(session: S, size: Size) -> Result<Self, Error> {
        if !size.is_valid() {
            return Err(Error::Resize);
        }
        Ok(Self {
            session,
            status: Status::Running,
            grid: TerminalCore::with_unicode_cells(size.columns.into(), size.rows.into()),
            size,
            pending: VecDeque::new(),
        })
    }
    pub fn core(&self) -> &TerminalCore {
        &self.grid
    }
    pub fn backend(&self) -> &S {
        &self.session
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn pending(&self) -> usize {
        self.pending.len()
    }
    pub fn close(&mut self) -> Result<(), Error> {
        self.pending.clear();
        if self.status == Status::Closed {
            return Ok(());
        }
        if self.status == Status::Running {
            self.status = Status::Closed
        }
        self.session.close()
    }
    pub fn interrupt(&mut self) -> Result<(), Error> {
        if self.status != Status::Running {
            return Err(Error::Closed);
        }
        self.flush_before_control()?;
        self.session.interrupt()
    }
    fn flush_before_control(&mut self) -> Result<(), Error> {
        if !self.session.raw_control_keys() && !self.pending.is_empty() {
            let n = self.session.write_input(self.pending.make_contiguous())?;
            self.pending.drain(..n);
            if !self.pending.is_empty() {
                return Err(Error::Backpressure);
            }
        }
        Ok(())
    }
    pub fn resize(&mut self, size: Size) -> Result<(), Error> {
        if !size.is_valid() {
            return Err(Error::Resize);
        }
        if self.size != size {
            self.session.resize_window(size)?;
            if !self.session.ordered_resize()
                && !self.grid.resize(size.columns.into(), size.rows.into())
            {
                self.session.resize_window(self.size)?;
                return Err(Error::Resize);
            }
            self.size = size;
        }
        Ok(())
    }
    /// Enqueue atomically. A caller can retry Backpressure after pump.
    pub fn submit(&mut self, bytes: &[u8]) -> Result<(), Error> {
        if self.status() != Status::Running {
            return Err(Error::Closed);
        }
        if bytes.len() > INPUT_LIMIT - self.pending.len() {
            return Err(Error::Backpressure);
        }
        self.pending.extend(bytes);
        Ok(())
    }
    pub fn paste(&mut self, text: &str) -> Result<(), Error> {
        if text.len() > INPUT_LIMIT {
            return Err(Error::Backpressure);
        }
        // Embedded ESC could prematurely terminate a bracketed paste.
        let text = text.replace(['\x1b', '\0'], "");
        if self.grid.bracketed_paste() {
            self.submit(alloc::format!("\x1b[200~{text}\x1b[201~").as_bytes())
        } else {
            self.submit(text.as_bytes())
        }
    }
    /// One bounded transfer in each direction per dispatch, including hidden sessions.
    pub fn pump(&mut self) -> Result<bool, Error> {
        let before = self.status();
        if before != Status::Running {
            return Ok(false);
        }
        let (state, changed) = self.session.poll_grid(&mut self.grid)?;
        if let PollState::Eof { exit_status } = state {
            self.status = Status::Exited(Some(exit_status));
            self.pending.clear();
            return Ok(true);
        }
        if !self.pending.is_empty() {
            let input = self.pending.as_slices().0;
            let written = self.session.write_input(input)?;
            if written > input.len() {
                return Err(Error::Transport);
            }
            self.pending.drain(..written);
        }
        Ok(changed)
    }
}
