use crate::{Size, TerminalCore};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Transport,
    Timeout,
    Rejected,
    Wait,
    Closed,
    Resize,
    Backpressure,
    Clipboard,
    Launch,
    Capacity,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum PollState {
    Pending,
    Eof { exit_status: u8 },
}

/// A physical key edge from Display, before any stream encoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalKey {
    pub keycode: u8,
    pub extended: bool,
    pub pressed: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub super_key: bool,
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

    /// Record transports apply geometry changes in output order.
    fn ordered_resize(&self) -> bool {
        false
    }
    /// Return true when the backend consumed the edge directly.
    fn physical_key(&mut self, _key: PhysicalKey) -> Result<bool, Error> {
        Ok(false)
    }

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
