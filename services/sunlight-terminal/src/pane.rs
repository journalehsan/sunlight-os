use super::*;
use crate::transport::Transport;
use sunlight_ui_chronos::{ChronosView, GuestState};
#[cfg(target_os = "linux")]
use sunlight_ui_terminal::hosted::LinuxPtyBackend as Backend;
#[cfg(target_os = "none")]
use sunlight_ui_terminal::native::NativePtyBackend as Backend;
use sunlight_ui_terminal::TerminalBackend;
use sunlight_ui_terminal::{Error, Status, Terminal, TerminalView};

pub struct Guest {
    view: ChronosView,
    #[cfg(target_os = "none")]
    storage: storage::Workspace,
    #[cfg(target_os = "none")]
    save_failed: bool,
}
impl core::ops::Deref for Guest {
    type Target = ChronosView;
    fn deref(&self) -> &ChronosView {
        &self.view
    }
}
impl core::ops::DerefMut for Guest {
    fn deref_mut(&mut self) -> &mut ChronosView {
        &mut self.view
    }
}
#[cfg(target_os = "none")]
impl Guest {
    pub fn save(&self) -> Option<()> {
        self.storage.save(self.view.session()?)
    }
}
pub enum Pane {
    Shell {
        view: TerminalView,
        term: Terminal<Transport>,
        due: u64,
    },
    Guest(Guest),
    End(String),
}

impl Pane {
    pub fn open(
        profile: Profile,
        settings: &Settings,
        area: Rect,
        startup: Option<&[u8]>,
    ) -> Result<Self, Error> {
        match profile.backend {
            Launch::Vga(open) => {
                let mut v = ChronosView::default();
                v.scale = settings.scale;
                v.layout(area);
                v.attach(open().ok_or(Error::Launch)?);
                #[cfg(target_os = "none")]
                let storage = storage::Workspace::acquire(v.session_mut().ok_or(Error::Launch)?)
                    .ok_or(Error::Launch)?;
                Ok(Self::Guest(Guest {
                    view: v,
                    #[cfg(target_os = "none")]
                    storage,
                    #[cfg(target_os = "none")]
                    save_failed: false,
                }))
            }
            Launch::Console | Launch::Ssh | Launch::Pty => {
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
                if matches!(profile.backend, Launch::Console) {
                    if profile.theme != "moonlight" || profile.default_program != "prism" {
                        return Err(Error::Launch);
                    }
                    let palette = moonlight();
                    view.palette = Some(palette.ansi);
                    view.selection_color = Some(palette.selection);
                    view.cursor_color = Some(palette.cursor);
                    use crate::conhost::pipe::ConsoleBackend;
                    #[cfg(target_os = "linux")]
                    let mut backend = ConsoleBackend::spawn(crate::conhost_runtime::run)?;
                    #[cfg(target_os = "none")]
                    let mut backend = ConsoleBackend::spawn()?;
                    backend.cells = Some(Default::default());
                    backend.resize(size.columns, size.rows)?;
                    return Ok(Self::Shell {
                        term: Terminal::new(Transport::Console(backend), size)?,
                        view,
                        due: 0,
                    });
                }
                #[cfg(target_os = "none")]
                let backend = {
                    if profile.kind == Kind::Ssh {
                        return Err(Error::Launch);
                    }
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
                    let mut cmd = if profile.kind == Kind::Ssh {
                        let mut ssh = std::process::Command::new(profile.default_program);
                        ssh.arg("--")
                            .arg(settings.ssh_host.as_ref().ok_or(Error::Launch)?);
                        ssh
                    } else {
                        let mut sh = std::process::Command::new("/bin/sh");
                        sh.arg("-i");
                        sh
                    };
                    cmd.env("TERM", "vt100");
                    if let Some(dir) = &settings.cwd {
                        cmd.current_dir(dir);
                    }
                    Backend::spawn(&mut cmd, size).map_err(|_| Error::Launch)?
                };
                Ok(Self::Shell {
                    term: Terminal::new(Transport::Stream(backend), size)?,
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
                if cfg!(target_os = "linux") && term.pending() > 0 {
                    return 1;
                }
                #[cfg(target_os = "linux")]
                if term.backend().descriptor().is_some() {
                    return 60000;
                }
                // Display publishes button levels in snapshots. Preserve the
                // previous idle input latency independently of PTY readiness.
                due.saturating_sub(time).min(75)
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
                    if cfg!(target_os = "none") && time < *due {
                        return false;
                    }
                    let before = term.pending();
                    let r = term.pump();
                    #[cfg(target_os = "none")]
                    {
                        // Drain until empty. A blocked input queue waits for the
                        // full-to-writable transition instead of spinning.
                        *due = if term.backend().retry_read() {
                            time + 10
                        } else if r == Ok(true) || (term.pending() != 0 && term.pending() < before)
                        {
                            0
                        } else {
                            if matches!(term.backend(), Transport::Console(_)) {
                                time + 75
                            } else {
                                u64::MAX
                            }
                        };
                    }
                    #[cfg(target_os = "linux")]
                    {
                        *due = time + if r == Ok(true) || before != 0 { 4 } else { 75 };
                    }
                    r
                } else {
                    let before = term.pending();
                    // PTY echo owns the glyphs. Submitting input alone changes
                    // no pixels unless it clears selection or scrollback.
                    let input_only = matches!(event, Event::Key(_) | Event::KeyPress { .. })
                        && view.offset() == 0
                        && !view.has_selection();
                    if matches!(event, Event::Key(_) | Event::KeyPress { pressed: true, .. }) {
                        *due = 0;
                    }
                    let r = view.update(event, term);
                    if term.pending() > before {
                        *due = 0;
                        if input_only {
                            return false;
                        }
                    }
                    r
                };
                match term.status() {
                    Status::Running => {}
                    Status::Exited(Some(code)) => {
                        *self = Self::End(format!("Process exited with status {code}"));
                        return true;
                    }
                    _ => {
                        *self = Self::End("Process disconnected".into());
                        return true;
                    }
                }
                match result {
                    Ok(dirty) => dirty,
                    Err(Error::Clipboard | Error::Backpressure) => false,
                    Err(e) => {
                        *self = Self::End(format!("Terminal error: {e:?}"));
                        true
                    }
                }
            }
            Self::Guest(v) => {
                if event != Event::Tick {
                    return v.update(event);
                }
                #[cfg(target_os = "none")]
                if v.save_failed {
                    return false; // Retry only on explicit close.
                }
                let s = v.session_mut().unwrap();
                s.pump(time);
                let end = match s.status() {
                    GuestState::Exited { code } => Some(format!("DOS exited ({code})")),
                    GuestState::Halted | GuestState::Trapped(_) => Some("DOS stopped".into()),
                    _ => None,
                };
                if let Some(reason) = end {
                    #[cfg(target_os = "none")]
                    if v.save().is_none() {
                        v.save_failed = true;
                        return false;
                    }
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
                    *self = Self::End("Terminal resize failed".into());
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
