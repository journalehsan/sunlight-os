use super::*;
use sunlight_ui_chronos::{ChronosView, GuestState};
#[cfg(target_os = "linux")]
use sunlight_ui_terminal::hosted::LinuxPtyBackend as Backend;
#[cfg(target_os = "none")]
use sunlight_ui_terminal::native::NativePtyBackend as Backend;
use sunlight_ui_terminal::{Error, Status, Terminal, TerminalView};

pub enum Pane {
    Shell {
        view: TerminalView,
        term: Terminal<Backend>,
        due: u64,
    },
    Guest(ChronosView),
    End(String),
}

impl Pane {
    pub fn open(
        profile: Profile,
        settings: &Settings,
        area: Rect,
        startup: Option<&[u8]>,
    ) -> Result<Self, Error> {
        match profile.launch {
            Launch::Dos(open) => {
                let mut v = ChronosView::default();
                v.scale = settings.scale;
                v.layout(area);
                v.attach(open().ok_or(Error::Launch)?);
                Ok(Self::Guest(v))
            }
            Launch::Pty => {
                #[cfg(feature = "font-pilot")]
                let font = settings
                    .pixels
                    .and_then(|n| sunlight_ui_terminal::PilotFont::load(n, settings.symbols));
                #[cfg(not(feature = "font-pilot"))]
                let font = None;
                #[cfg(all(target_os = "none", feature = "font-pilot"))]
                let symbols = font.as_ref().is_some_and(|f| f.symbols());
                #[cfg(all(target_os = "none", not(feature = "font-pilot")))]
                let symbols = false;
                let mut view = TerminalView::new(font);
                view.scrollback_limit = settings.history;
                let size = view.layout(area);
                #[cfg(target_os = "none")]
                let backend = {
                    let cap = sunlight_ipc::nameserver_lookup("pty").ok_or(Error::Launch)?;
                    let cwd = settings.cwd.as_ref().map(|p| format!("--cwd={p}"));
                    Backend::open_with(
                        cap,
                        size,
                        settings.pixels,
                        symbols,
                        startup.or_else(|| cwd.as_ref().map(String::as_bytes)),
                    )?
                };
                #[cfg(target_os = "linux")]
                let backend = {
                    let _ = startup;
                    let mut cmd = std::process::Command::new("/bin/sh");
                    cmd.arg("-i").env("TERM", "vt100");
                    if let Some(dir) = &settings.cwd {
                        cmd.current_dir(dir);
                    }
                    Backend::spawn(&mut cmd, size).map_err(|_| Error::Launch)?
                };
                Ok(Self::Shell {
                    term: Terminal::new(backend, size)?,
                    view,
                    due: 0,
                })
            }
        }
    }
    pub fn focus(&mut self, visible: bool, focus: bool) {
        match self {
            Self::Shell { view, .. } => view.set_focus(visible && focus),
            Self::Guest(v) => {
                if v.visible() != visible {
                    v.show(visible)
                }
                v.focus(visible && focus)
            }
            _ => {}
        }
    }
    pub fn reserved_input(&self) -> bool {
        match self {
            Self::Guest(_) => true,
            Self::Shell { term, .. } => {
                #[cfg(target_os = "none")]
                {
                    term.backend().foreground() || term.core().in_alt_screen()
                }
                #[cfg(target_os = "linux")]
                {
                    term.core().in_alt_screen()
                }
            }
            _ => false,
        }
    }
    pub fn timeout(&self, time: u64) -> u64 {
        match self {
            Self::Shell { term, due, .. } => {
                if term.pending() > 0 {
                    return 1;
                }
                #[cfg(target_os = "linux")]
                if term.backend().descriptor().is_some() {
                    return 60000;
                }
                due.saturating_sub(time)
            }
            Self::Guest(v) => {
                v.session()
                    .unwrap()
                    .timeout(time)
                    .min(if v.visible() { 200 } else { 60000 })
            }
            _ => 60000,
        }
    }
    pub fn update(&mut self, event: Event, time: u64) -> bool {
        match self {
            Self::Shell { term, view, due } => {
                let result = if event == Event::Tick {
                    if cfg!(target_os = "none") && time < *due && term.pending() == 0 {
                        return false;
                    }
                    let sending = term.pending() > 0;
                    let r = term.pump();
                    *due = time + if r == Ok(true) || sending { 4 } else { 75 };
                    r
                } else {
                    view.update(event, term)
                };
                match term.status() {
                    Status::Running => {}
                    Status::Exited(Some(code)) => {
                        *self = Self::End(format!("Shell exited with status {code}"));
                        return true;
                    }
                    _ => {
                        *self = Self::End("Shell disconnected".into());
                        return true;
                    }
                }
                match result {
                    Ok(dirty) => dirty,
                    Err(Error::Clipboard | Error::Backpressure) => false,
                    Err(e) => {
                        *self = Self::End(format!("PTY error: {e:?}"));
                        true
                    }
                }
            }
            Self::Guest(v) => {
                if event != Event::Tick {
                    return v.update(event);
                }
                let s = v.session_mut().unwrap();
                s.pump(time);
                let end = match s.status() {
                    GuestState::Exited { code } => Some(format!("DOS exited ({code})")),
                    GuestState::Halted | GuestState::Trapped(_) => Some("DOS stopped".into()),
                    _ => None,
                };
                if let Some(reason) = end {
                    *self = Self::End(reason);
                    true
                } else {
                    v.visible() && v.needs_paint(time)
                }
            }
            Self::End(_) => false,
        }
    }
    pub fn draw(&mut self, c: &mut Canvas, t: &Theme, area: Rect) {
        match self {
            Self::Shell { term, view, .. } => {
                if term.resize(view.layout(area)).is_err() {
                    *self = Self::End("PTY resize failed".into());
                    self.draw(c, t, area);
                } else {
                    view.draw(c, t, term.core())
                }
            }
            Self::Guest(v) => {
                v.layout(area);
                v.paint(c, now(), false)
            }
            Self::End(message) => text(c, message, 16, area.y + 16, t.text),
        }
    }
}
