use crate::backend::{write_wire, Io, Receipt, Wire, ENTER, LEAVE};
use core::sync::atomic::{AtomicBool, Ordering};
use ratatui_core::{backend::WindowSize, layout::Size};
use sunlight_libc::Fd;
static ALT: AtomicBool = AtomicBool::new(false);
#[derive(Clone, Copy)]
pub struct Native(pub Option<Size>);
impl Wire for Native {
    fn write(&mut self, bytes: &[u8]) -> Result<usize, Io> {
        sunlight_libc::write(Fd(1), bytes).map_err(|_| Io)
    }
    fn window_size(&self) -> Result<WindowSize, Io> {
        let size = sunlight_libc::terminal_winsize().ok_or(Io)?;
        let mut cells = Size::new(size.columns, size.rows);
        if let Some(cap) = self.0 {
            cells.width = cells.width.min(cap.width);
            cells.height = cells.height.min(cap.height);
        }
        Ok(WindowSize {
            columns_rows: cells,
            pixels: Size::new(size.pixel_width, size.pixel_height),
        })
    }
}

pub struct Session(());
impl Session {
    pub fn enter() -> Result<Self, Io> {
        if !crate::is_terminal(1) || ALT.swap(true, Ordering::Relaxed) {
            return Err(Io);
        }
        let guard = Self(());
        write_wire(&mut Native(None), ENTER, &mut Receipt::default())?;
        Ok(guard)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        leave()
    }
}
pub fn leave() {
    if ALT.swap(false, Ordering::Relaxed) {
        let _ = write_wire(&mut Native(None), LEAVE, &mut Receipt::default());
    }
}
