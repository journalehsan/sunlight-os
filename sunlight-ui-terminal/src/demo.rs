//! Development host. The same layout and routing run on both platforms.
use super::*;
#[cfg(target_os = "none")]
mod cycles;
use sun_font::{FontRole, TextStyle, VecFont};
use sunlight_ui::{
    widgets::Button, App, DesktopShortcut, Event, Theme, WindowConfig, WindowDecoration,
};

pub fn config() -> WindowConfig {
    WindowConfig {
        title: "TerminalView Demo",
        width: 960,
        height: 540,
        decoration: WindowDecoration::Normal,
    }
}

#[cfg(target_os = "linux")]
type Backend = crate::hosted::LinuxPtyBackend;
#[cfg(not(target_os = "linux"))]
type Backend = crate::native::NativePtyBackend;

struct Pane {
    terminal: Option<Terminal<Backend>>,
    view: TerminalView,
    size: Size,
    error: Option<Error>,
}
impl Pane {
    fn new() -> Self {
        let mut view = TerminalView::new(PilotFont::new(14));
        let size = view.layout(Rect::new(0, 0, 960, 494));
        Self {
            terminal: None,
            view,
            size,
            error: None,
        }
    }
    fn failed(&self) -> bool {
        matches!(
            self.error,
            Some(Error::Transport | Error::Closed | Error::Wait | Error::Timeout | Error::Rejected)
        )
    }
    fn close(&mut self) {
        if let Some(mut t) = self.terminal.take() {
            self.error = t.close().err()
        }
    }
}
pub struct Demo<F> {
    open: F,
    #[cfg(target_os = "none")]
    cycles: Option<cycles::Cycles>,
    panes: [Pane; 2],
    dual: bool,
    light: bool,
    active: usize,
    busy: bool,
    width: u32,
}
impl<F: Fn(Size) -> Result<Backend, Error>> Demo<F> {
    pub fn new(open: F) -> Self {
        Self {
            open,
            #[cfg(target_os = "none")]
            cycles: None,
            panes: [Pane::new(), Pane::new()],
            dual: false,
            light: false,
            active: 0,
            busy: false,
            width: 960,
        }
    }
    pub fn session(&self, index: usize) -> Option<&Terminal<Backend>> {
        self.panes.get(index)?.terminal.as_ref()
    }
    fn focus(&mut self, index: usize) {
        self.active = index;
        for (i, p) in self.panes.iter_mut().enumerate() {
            p.view.set_focus(i == index)
        }
    }
    fn start(&mut self, index: usize) {
        let pane = &mut self.panes[index];
        pane.close();
        pane.view = TerminalView::new(PilotFont::new(14));
        match (self.open)(pane.size).and_then(|b| Terminal::new(b, pane.size)) {
            Ok(t) => {
                pane.terminal = Some(t);
                pane.error = None
            }
            Err(e) => pane.error = Some(e),
        }
        self.focus(index);
    }
    fn button(&self, i: usize) -> Button<'static> {
        let w = (self.width / 4).min(128);
        let text = [
            if self.dual { "Single" } else { "Dual" },
            "Focus",
            "Close / open",
            if self.light { "Dark" } else { "Light" },
        ][i];
        Button::secondary(
            Rect::new((i as u32 * w + 3) as i32, 5, w.saturating_sub(6), 30),
            text,
        )
    }
    fn action(&mut self, index: usize) {
        match index {
            0 => {
                self.dual = !self.dual;
                if self.dual && self.panes[1].terminal.is_none() {
                    self.start(1)
                } else {
                    self.focus(0)
                }
            }
            1 if self.dual => self.focus(1 - self.active),
            2 => {
                let pane = &mut self.panes[self.active];
                if pane
                    .terminal
                    .as_ref()
                    .is_some_and(|t| t.status() == Status::Running)
                    && pane.error.is_none()
                {
                    pane.close()
                } else {
                    self.start(self.active)
                }
            }
            3 => self.light = !self.light,
            _ => {}
        }
    }
}
impl<F: Fn(Size) -> Result<Backend, Error>> App for Demo<F> {
    fn on_ready(&mut self) -> bool {
        self.start(0);
        true
    }
    fn desktop_shortcut(&mut self, _: DesktopShortcut) -> Option<bool> {
        None
    }
    fn view(&mut self, canvas: &mut Canvas, theme: &Theme) {
        self.width = canvas.width;
        let light = Theme::sunlight_light();
        let theme = if self.light { &light } else { theme };
        canvas.fill_rect(Rect::new(0, 0, canvas.width, canvas.height), theme.bg);
        for i in 0..4 {
            self.button(i)
                .with_font(&VecFont(FontRole::UiSmall))
                .draw(canvas, theme)
        }
        let count = if self.dual { 2 } else { 1 };
        let w = canvas.width / count;
        for (i, p) in self.panes.iter_mut().take(count as usize).enumerate() {
            let rect = Rect::new(
                (i as u32 * w + 3) as i32,
                40,
                w.saturating_sub(6),
                canvas.height.saturating_sub(66),
            );
            let size = p.view.layout(rect);
            if let Some(t) = &mut p.terminal {
                if size != p.size && t.status() == Status::Running {
                    if let Err(e) = t.resize(size) {
                        p.error = Some(e)
                    }
                }
                p.view.draw(canvas, theme, t.core());
            }
            p.size = size;
            let status = if let Some(e) = p.error {
                alloc::format!("Error {e:?}")
            } else {
                alloc::format!(
                    "{} × {}   {:?}",
                    size.columns,
                    size.rows,
                    p.terminal.as_ref().map_or(Status::Closed, Terminal::status)
                )
            };
            sun_font::draw_text(
                canvas,
                &status,
                rect.x + 4,
                rect.bottom() + 4,
                &TextStyle::new(FontRole::UiSmall, theme.text),
            );
        }
    }
    fn update(&mut self, event: Event) -> bool {
        #[cfg(target_os = "none")]
        if let Event::KeyPress {
            ctrl: true,
            shift: true,
            alt: true,
            pressed: true,
            keycode: 6,
            ..
        } = event
        {
            self.cycles.get_or_insert_with(Default::default);
            return false;
        }
        if let Event::Click { x, y } = event {
            for i in 0..4 {
                if self.button(i).hit_test(x, y) {
                    self.action(i);
                    return true;
                }
            }
        }
        if let Event::KeyPress {
            ctrl: true,
            shift: true,
            alt: true,
            pressed: true,
            keycode: keycode @ 2..=5,
            ..
        } = event
        {
            self.action((keycode - 2) as usize);
            return true;
        }
        if matches!(event,Event::MouseDown{y,..} if y<40) {
            return false;
        }
        let mut dirty = false;
        if event == Event::Tick {
            self.busy = false;
            #[cfg(target_os = "none")]
            if let Some(cycles) = &mut self.cycles {
                match cycles.step(&self.open) {
                    Ok(false) => self.busy = true,
                    Ok(true) => self.cycles = None,
                    Err(error) => {
                        sunlight_ipc::debug_log(&alloc::format!(
                            "[SUNTERM] cycles aborted {error:?}\n"
                        ));
                        self.cycles = None;
                    }
                }
            }
        }
        for (i, p) in self.panes.iter_mut().enumerate() {
            let visible = self.dual || i == 0;
            if p.failed() {
                continue;
            }
            let Some(t) = &mut p.terminal else {
                if let Event::MouseDown { x, y, button: 0 } = event {
                    if visible && p.view.rect().contains(sunlight_ui::Point::new(x, y)) {
                        self.active = i;
                        dirty = true
                    }
                }
                continue;
            };
            let result = if event == Event::Tick {
                let result = t.pump();
                self.busy |= matches!(result, Ok(true)) || t.pending() > 0;
                result
            } else if visible || matches!(event, Event::FocusChanged { .. }) {
                let result = p.view.update(event, t);
                if p.view.focused() {
                    self.active = i
                }
                result
            } else {
                continue;
            };
            match result {
                Ok(change) => {
                    dirty |= change && visible;
                    if event != Event::Tick
                        && matches!(p.error, Some(Error::Clipboard | Error::Backpressure))
                    {
                        p.error = None
                    }
                }
                Err(e) => {
                    p.error = Some(e);
                    dirty = true
                }
            }
        }
        dirty
    }
    #[cfg(target_os = "linux")]
    fn wayland_inputs(&self) -> alloc::vec::Vec<std::os::fd::BorrowedFd<'_>> {
        self.panes
            .iter()
            .filter(|p| !p.failed())
            .filter_map(|p| p.terminal.as_ref()?.backend().descriptor())
            .collect()
    }
    fn poll_timeout_ms(&self) -> u64 {
        if self
            .panes
            .iter()
            .any(|p| !p.failed() && p.terminal.as_ref().is_some_and(|t| t.pending() > 0))
        {
            return 4;
        }
        #[cfg(target_os = "linux")]
        if self.panes.iter().all(|p| {
            p.terminal
                .as_ref()
                .is_none_or(|t| t.status() != Status::Running || t.backend().descriptor().is_some())
        }) {
            return 60_000;
        }
        if self.busy {
            8
        } else {
            100
        }
    }
}
