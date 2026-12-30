//! Application-specific readiness and title hooks live outside the widget.
use crate::conhost::pipe::ConsoleBackend;
#[cfg(target_os = "linux")]
use sunlight_ui_terminal::hosted::LinuxPtyBackend as Pty;
#[cfg(target_os = "none")]
use sunlight_ui_terminal::native::NativePtyBackend as Pty;
use sunlight_ui_terminal::{
    Error, PollState, Size, TerminalBackend, TerminalCore, TerminalSession,
};
pub enum Transport {
    Stream(Pty),
    Console(ConsoleBackend),
}
impl Transport {
    fn inner(&mut self) -> &mut dyn TerminalBackend {
        match self {
            Self::Stream(p) => p,
            Self::Console(c) => c,
        }
    }
    pub fn title(&self) -> Option<&str> {
        match self {
            Self::Stream(p) => p.title(),
            Self::Console(c) => c.cells.as_ref()?.osc.title(),
        }
    }
    pub fn title_revision(&self) -> u64 {
        match self {
            Self::Stream(p) => p.title_revision(),
            Self::Console(c) => c.cells.as_ref().map_or(0, |d| d.osc.title_revision()),
        }
    }
    #[cfg(target_os = "linux")]
    pub fn descriptor(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        match self {
            Self::Stream(p) => p.descriptor(),
            _ => None,
        }
    }
    #[cfg(target_os = "none")]
    pub fn foreground(&self) -> bool {
        matches!(self,Self::Stream(p) if p.foreground())
    }
    #[cfg(target_os = "none")]
    pub fn master_bit(&self) -> u64 {
        match self {
            Self::Stream(p) => p.master_bit(),
            _ => 0,
        }
    }
    #[cfg(target_os = "none")]
    pub fn retry_read(&self) -> bool {
        matches!(self,Self::Stream(p) if p.retry_read())
    }
}
impl TerminalBackend for Transport {
    fn ordered_resize(&self) -> bool {
        matches!(self,Self::Console(c) if c.ordered_resize())
    }
    fn physical_key(&mut self, key: sunlight_ui_terminal::PhysicalKey) -> Result<bool, Error> {
        self.inner().physical_key(key)
    }
    fn raw_control_keys(&self) -> bool {
        matches!(self, Self::Stream(_))
    }
    fn write_input(&mut self, b: &[u8]) -> Result<usize, Error> {
        self.inner().write_input(b)
    }
    fn interrupt(&mut self) -> Result<(), Error> {
        self.inner().interrupt()
    }
    fn resize(&mut self, x: u16, y: u16) -> Result<(), Error> {
        self.inner().resize(x, y)
    }
    fn resize_window(&mut self, s: Size) -> Result<(), Error> {
        self.inner().resize_window(s)
    }
    fn close(&mut self) -> Result<(), Error> {
        self.inner().close()
    }
    fn poll(&mut self, out: &mut dyn FnMut(&[u8])) -> Result<PollState, Error> {
        self.inner().poll(out)
    }
    fn poll_grid(&mut self, g: &mut TerminalCore) -> Result<(PollState, bool), Error> {
        self.inner().poll_grid(g)
    }
}
