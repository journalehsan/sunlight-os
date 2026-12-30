//! Embeddable DOS surface. Hosts schedule [Session::pump] independently of
//! painting. Move a session into a view with [ChronosView::attach] and take
//! it back with [ChronosView::detach] before discarding the view to keep it.
//! See the chronos-view-demo binary for an App implementation.
#![no_std]
extern crate alloc;
use alloc::boxed::Box;
use chronos_core::{BiosKey, HostKeyEvent, MouseViewport};
pub use chronos_core::{GuestState, GuestVideoMode, Runtime};
use sunlight_ui::{Event, Rect};
mod paint;
#[cfg(feature="bundles")]
pub mod bundles;

/// A single runtime with its own drive table and cooperative timer.
pub struct Session {
    runtime: Box<Runtime>,
    timer: u64,
    pending: bool,
    presented: u64,
}
impl Session {
    pub fn new(runtime: Runtime) -> Self {
        Self {
            runtime: Box::new(runtime),
            timer: 0,
            pending: true,
            presented: 0,
        }
    }
    /// Read-only live frame, including B800 cells, DAC and mouse state.
    pub fn display(&self) -> &Runtime {
        &self.runtime
    }
    /// Restore a host-authorized C overlay before running the first slice.
    pub fn restore_c(&mut self, data: &[u8]) -> Option<()> {
        self.runtime.drives_mut().restore_c(data)
    }
    pub fn mount_directory(
        &mut self,
        drive: chronos_core::DosDrive,
        access: chronos_core::DriveAccess,
        backend: alloc::rc::Rc<dyn chronos_core::DirectoryBackend>,
    ) -> Result<(), chronos_core::DosError> {
        self.runtime.mount_directory(drive, access, backend)
    }
    pub fn status(&self) -> &GuestState {
        self.runtime.state()
    }
    pub fn into_runtime(self) -> Runtime {
        *self.runtime
    }
    /// Delay in milliseconds until guest work is due, excluding host blink.
    pub fn timeout(&self, now: u64) -> u64 {
        match self.status() {
            GuestState::Ready | GuestState::Running => 0,
            GuestState::YieldedUntilTimer => self.timer.saturating_sub(now),
            _ => u64::MAX,
        }
    }
    /// Run one bounded slice. Pass monotonic milliseconds. No paint required.
    pub fn pump(&mut self, now: u64) {
        if self.timeout(now) != 0 {
            return;
        }
        let r = &mut self.runtime;
        if matches!(r.state(), GuestState::YieldedUntilTimer) {
            r.wake_from_timer();
        }
        let before = (r.cursor_column(), r.cursor_row(), r.cursor_shape());
        self.pending |=
            r.run_slice(2048) || before != (r.cursor_column(), r.cursor_row(), r.cursor_shape());
        if matches!(r.state(), GuestState::YieldedUntilTimer) {
            self.timer = now.saturating_add(16);
        }
    }
    pub fn key(&mut self, key: BiosKey) -> bool {
        self.runtime.inject_key(key)
    }
    pub fn physical(&mut self, event: HostKeyEvent) -> bool {
        let key = self.runtime.translate_host_key(event);
        // Space arrives as a separate committed character.
        if let Some(key) = key.filter(|k| k.ascii != b' ') {
            return self.key(key);
        }
        if event.pressed && event.ctrl && !event.alt && !event.extended {
            // The core handles function/navigation keys. Supply BIOS Ctrl letters.
            for (base, letters) in [
                (0x10, b"qwertyuiop".as_slice()),
                (0x1e, b"asdfghjkl"),
                (0x2c, b"zxcvbnm"),
            ] {
                if let Some(letter) = letters.get(event.keycode.wrapping_sub(base) as usize) {
                    return self.key(BiosKey {
                        ascii: letter & 31,
                        scan_code: event.keycode,
                    });
                }
            }
        }
        false
    }
    pub fn pointer(&mut self, viewport: MouseViewport, x: i32, y: i32, button: Option<(u8, bool)>) {
        let old = self.runtime.mouse().overlay_generation();
        match button {
            Some((b, down)) => self.runtime.inject_mouse_button(viewport, x, y, b, down),
            None => self.runtime.inject_mouse_motion(viewport, x, y),
        };
        self.pending |= old != self.runtime.mouse().overlay_generation();
    }
    fn focus(&mut self, on: bool) {
        if !on {
            self.runtime.release_host_keys();
        }
        self.runtime.mouse_focus_changed(on);
    }
}

/// Original clips centrally. Integer uses Fit below 1x. AdaptiveText
/// currently resolves to Fit since the BIOS only advertises 80x25.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scale {
    Original,
    Integer,
    #[default]
    Fit,
    AdaptiveText,
}

#[derive(Default)]
/// Single-session widget. Layout coordinates are absolute canvas pixels.
/// Dropping the view releases any session still attached to it.
pub struct ChronosView {
    session: Option<Session>,
    focused: bool,
    hidden: bool,
    pub scale: Scale,
    pub padding: u16,
    bounds: Rect,
    cache: paint::Cache,
}
impl ChronosView {
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }
    pub fn session_mut(&mut self) -> Option<&mut Session> {
        self.session.as_mut()
    }
    /// Replacing a session returns the old one with input released.
    pub fn attach(&mut self, mut session: Session) -> Option<Session> {
        let old = self.detach();
        session.focus(false);
        session.pending = true;
        self.session = Some(session);
        old
    }
    pub fn detach(&mut self) -> Option<Session> {
        self.focus(false);
        self.cache = Default::default();
        self.session.take()
    }
    pub fn focus(&mut self, on: bool) {
        self.focused = on && !self.hidden && self.session.is_some();
        if let Some(s) = &mut self.session {
            s.focus(self.focused);
        }
    }
    pub fn visible(&self) -> bool {
        !self.hidden
    }
    pub fn show(&mut self, on: bool) {
        self.hidden = !on;
        if !on {
            self.focus(false);
        }
        self.cache = Default::default();
    }
    pub fn layout(&mut self, b: Rect) {
        if b != self.bounds {
            self.cache.invalidate();
        }
        self.bounds = if b.w > 65535
            || b.h > 65535
            || b.x.unsigned_abs() > 1 << 29
            || b.y.unsigned_abs() > 1 << 29
        {
            Rect::default()
        } else {
            b
        };
    }
    fn inner(&self) -> Option<Rect> {
        let p = self.padding as u32;
        (!self.hidden && self.bounds.w > 2 * p && self.bounds.h > 2 * p)
            .then(|| self.bounds.inset(p as i32))
    }
    /// Exact destination used for both sampling and INT 33h mapping.
    pub fn viewport(&self) -> Option<Rect> {
        let b = self.inner()?;
        let text = self.session()?.display().video_mode() == GuestVideoMode::Text80x25Color;
        let (w, h) = if text { (720, 400) } else { (320, 200) };
        let k = (b.w / w).min(b.h / h);
        let (w, h) = match self.scale {
            Scale::Original => (w, h),
            Scale::Integer if k > 0 => (k * w, k * h),
            _ => {
                let (a, d) = if text { (9, 5) } else { (4, 3) };
                ((b.h * a / d).min(b.w).max(1), (b.w * d / a).min(b.h).max(1))
            }
        };
        Some(Rect::new(
            b.x + (b.w as i32 - w as i32) / 2,
            b.y + (b.h as i32 - h as i32) / 2,
            w,
            h,
        ))
    }
    /// Filter host shortcuts before dispatch. Returns whether to redraw.
    pub fn update(&mut self, event: Event) -> bool {
        if self.hidden {
            return false;
        }
        if let Event::FocusChanged { focused } = event {
            self.focus(focused);
            return true;
        }
        if !self.focused {
            return false;
        }
        let viewport = self.viewport();
        let inner = self.inner();
        let Some(s) = &mut self.session else {
            return false;
        };
        match event {
            Event::PointerOwnership { owned: false, .. } => {
                s.runtime.mouse_pointer_delivery_lost();
                return true;
            }
            Event::Key(c) if c.is_ascii_graphic() || matches!(c, ' ' | '\n' | '\r' | '\x08') => {
                let (ascii, scan_code) = match c {
                    '\n' | '\r' => (13, 28),
                    '\x08' => (8, 14),
                    ' ' => (32, 57),
                    _ => (c as u8, 0),
                };
                s.key(BiosKey { ascii, scan_code });
            }
            Event::KeyPress {
                keycode,
                extended,
                pressed,
                shift,
                ctrl,
                alt,
                super_key,
            } => {
                s.physical(HostKeyEvent {
                    keycode,
                    extended,
                    pressed: pressed && !super_key,
                    shift,
                    ctrl,
                    alt,
                });
            }
            Event::MouseMove { x, y }
            | Event::MouseDown { x, y, .. }
            | Event::MouseUp { x, y, .. }
            | Event::Click { x, y } => {
                let button = match event {
                    Event::MouseDown { button, .. } => Some((button, true)),
                    Event::MouseUp { button, .. } => Some((button, false)),
                    Event::Click { .. } => Some((0, false)),
                    _ => None,
                };
                if let (Some(v), Some(b)) = (viewport, inner) {
                    if b.contains(sunlight_ui::Point::new(x, y)) || s.runtime.mouse().captured() {
                        s.pointer(MouseViewport::new(v.x, v.y, v.w, v.h), x, y, button);
                    } else {
                        s.runtime.mouse_pointer_left();
                    }
                } else {
                    s.runtime.mouse_pointer_delivery_lost();
                }
                return s.runtime.video_mode() == GuestVideoMode::Vga320x200x256;
            }
            _ => {}
        }
        false
    }
}
