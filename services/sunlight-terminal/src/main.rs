#![cfg_attr(target_os = "none", no_std, no_main)]
extern crate alloc;
use alloc::{format, string::String, vec::Vec};
use sun_font::{FontRole, TextStyle};
use sunlight_ui::{
    request_close, App, Canvas, Color, DesktopShortcut, Event, Point, Rect, Theme, WindowAction,
    WindowConfig, WindowDecoration, WindowEvent,
};
mod chrome;
pub mod conhost;
#[path = "conhost/runtime.rs"]
mod conhost_runtime;
mod pane;
mod prism;
#[path = "storage/scoped.rs"]
mod scoped;
mod profile;
#[cfg(target_os = "none")]
mod storage;
mod transport;
use chrome::*;
use pane::Pane;
use profile::*;
#[cfg(target_os = "none")]
use sunlight_ipc::monotonic_millis as now;
#[cfg(target_os = "linux")]
fn now() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}
fn config() -> WindowConfig {
    WindowConfig {
        title: "Sunlight Terminal",
        width: 960,
        height: 560,
        decoration: WindowDecoration::Client,
    }
}
struct Tab {
    // Stable for the life of this tab, including across drag and close.
    number: usize,
    profile: Profile,
    console: Option<Console>,
    pane: Pane,
}
impl Tab {
    fn title(&self) -> &str {
        if let Pane::Shell { term, .. } = &self.pane {
            if let Some(title) = term.backend().title() {
                return title;
            }
        }
        self.console
            .as_ref()
            .map_or(self.profile.name, |app| app.name.as_str())
    }
    fn title_revision(&self) -> u64 {
        match &self.pane {
            Pane::Shell { term, .. } => term.backend().title_revision(),
            _ => 0,
        }
    }
}
struct Host {
    settings: Settings,
    startup: Option<Vec<u8>>,
    tabs: Vec<Tab>,
    detached: Vec<Tab>,
    active: usize,
    area: Rect,
    focused: bool,
    menu: Option<usize>,
    confirm: Option<Close>,
    drag: bool,
    hover: Option<Point>,
    action: Option<WindowAction>,
    #[cfg(target_os = "none")]
    switch_sample: (u64, u64, Option<u64>),
    #[cfg(target_os = "none")]
    queued_keys: u8,
    notice: Option<&'static str>,
}
#[derive(Clone, Copy)]
enum Close {
    Tab(usize),
    Window,
}
impl Host {
    fn new(settings: Settings) -> Self {
        Self {
            settings,
            startup: None,
            tabs: Vec::new(),
            detached: Vec::new(),
            active: 0,
            area: Rect::new(0, HEIGHT, 960, 560 - HEIGHT as u32),
            focused: true,
            menu: None,
            confirm: None,
            drag: false,
            hover: None,
            action: None,
            #[cfg(target_os = "none")]
            switch_sample: (0, 0, None),
            #[cfg(target_os = "none")]
            queued_keys: 0,
            notice: None,
        }
    }
    fn focus(&mut self) {
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            tab.pane.focus(
                i == self.active,
                self.focused && self.confirm.is_none() && self.menu.is_none(),
            );
        }
    }
    fn select(&mut self, i: usize) {
        self.active = i;
        self.menu = None;
        self.notice = None;
        self.focus()
    }
    fn reopen(&mut self) {
        if let Some(tab) = self.detached.pop() {
            self.tabs.push(tab);
            self.select(self.tabs.len() - 1);
        } else {
            self.open(self.settings.default);
        }
    }
    fn open(&mut self, p: Profile) {
        if p.kind == Kind::Windows && !self.detached.is_empty() {
            self.reopen();
            return;
        }
        self.menu = None;
        self.drag = false;
        // Bound peak allocations in the shared 16 MiB native arena.
        let guests = self
            .tabs
            .iter()
            .filter(|t| matches!(t.pane, Pane::Guest(_)))
            .count();
        if self.tabs.len() + self.detached.len() >= 8 || (p.kind == Kind::Dos && guests >= 2) {
            self.notice = Some("Tab limit reached (8 tabs, 2 DOS sessions)");
            self.focus();
            return;
        }
        #[cfg(target_os = "none")]
        let start = now();
        let startup = self.startup.take();
        let bundle = startup
            .as_deref()
            .and_then(|v| v.strip_prefix(sunlight_libc::sun_exec::TERMINAL_APP_ARG));
        #[cfg(target_os = "none")]
        let console = bundle.and_then(Console::load);
        #[cfg(target_os = "linux")]
        let console: Option<Console> = None;
        let pane = if bundle.is_some() && console.is_none() {
            Err(sunlight_ui_terminal::Error::Launch)
        } else {
            Pane::open(p, &self.settings, self.area, startup.as_deref())
        }
        .unwrap_or_else(|e| {
            if e == sunlight_ui_terminal::Error::Capacity {
                return Pane::End(
                    "Local PTY capacity reached. Close a shell and open a new tab.".into(),
                );
            }
            let name =
                console
                    .as_ref()
                    .map(|app| app.name.as_str())
                    .unwrap_or(if bundle.is_some() {
                        "console application"
                    } else {
                        p.name
                    });
            Pane::End(format!(
                "Could not open {name} ({e:?}). Check installation and storage."
            ))
        });
        #[cfg(target_os = "none")]
        if matches!(pane, Pane::End(_)) {
            sunlight_ipc::debug_log("[SUNTERM02] backend startup failed\n");
        }
        let number = (1..=8)
            .find(|n| {
                self.tabs
                    .iter()
                    .chain(&self.detached)
                    .all(|tab| tab.number != *n)
            })
            .unwrap();
        self.tabs.push(Tab {
            number,
            profile: p,
            console,
            pane,
        });
        self.select(self.tabs.len() - 1);
        #[cfg(target_os = "none")]
        sunlight_ipc::debug_log(&format!(
            "[SUNTERM02] {} opened={}ms tabs={} live={}\n",
            p.id,
            now() - start,
            self.tabs.len(),
            sunlight_libc::alloc::heap_stats().requested_user_bytes
        ));
    }
    fn request(&mut self, target: Close) {
        self.menu = None;
        self.drag = false;
        let running = match target {
            Close::Window => self
                .tabs
                .iter()
                .chain(&self.detached)
                .any(|t| !matches!(t.pane, Pane::End(_))),
            Close::Tab(i) => {
                self.tabs[i].profile.kind != Kind::Windows
                    && !matches!(self.tabs[i].pane, Pane::End(_))
            }
        };
        if running {
            self.confirm = Some(target);
            self.focus()
        } else {
            self.close(target)
        }
    }
    fn close(&mut self, target: Close) {
        #[cfg(target_os = "none")]
        for (i, tab) in self.tabs.iter().enumerate() {
            if matches!(target, Close::Window) || matches!(target,Close::Tab(n) if n==i) {
                if let Pane::Guest(guest) = &tab.pane {
                    if guest.save().is_none() {
                        self.notice = Some("Cannot save DOS workspace. Tab kept open.");
                        return;
                    }
                }
            }
        }
        match target {
            Close::Window => {
                self.detached.clear();
                self.tabs.clear()
            }
            Close::Tab(i) => {
                let mut tab = self.tabs.remove(i);
                if tab.profile.kind == Kind::Windows && matches!(tab.pane, Pane::Shell { .. }) {
                    tab.pane.focus(false, false);
                    self.detached.push(tab);
                }
                if i < self.active || self.active == self.tabs.len() {
                    self.active = self.active.saturating_sub(1)
                }
            }
        }
        #[cfg(target_os = "none")]
        sunlight_ipc::debug_log(&format!(
            "[SUNTERM02] closed tabs={} live={}\n",
            self.tabs.len(),
            sunlight_libc::alloc::heap_stats().requested_user_bytes
        ));
        if self.tabs.is_empty() {
            if self.detached.is_empty() {
                request_close()
            } else {
                self.notice = Some("Prism is running. Press Ctrl+Shift+T to reopen.");
            }
        } else {
            self.select(self.active)
        }
    }
    fn step(&mut self, back: bool) {
        let n = self.tabs.len();
        if n > 0 {
            #[cfg(target_os = "none")]
            if n > 1 {
                self.switch_sample.2 = Some(now());
            }
            self.select((self.active + if back { n - 1 } else { 1 }) % n)
        }
    }
}
impl App for Host {
    fn console_activation(&mut self, key: [u64; 3]) -> bool {
        let mut buf = [0; 48];
        let Some(bundle) = sunlight_libc::sun_exec::console::decode(key, &mut buf) else {
            return false;
        };
        if self.tabs.len() + self.detached.len() >= 8 || self.confirm.is_some() {
            self.notice = Some("Cannot open application. Finish closing or free a tab.");
            return true;
        }
        if bundle == sunlight_libc::sun_exec::console::CHRONOS {
            self.open(PROFILES[1]);
            return true;
        }
        let mut arg = sunlight_libc::sun_exec::TERMINAL_APP_ARG.to_vec();
        arg.extend_from_slice(bundle);
        self.startup = Some(arg);
        self.open(PROFILES[0]);
        true
    }

    fn on_ready(&mut self) -> bool {
        self.open(if self.startup.as_deref() == Some(b"--profile=chronos") {
            PROFILES[1]
        } else if self.startup.is_some() {
            PROFILES[0]
        } else {
            self.settings.default
        });
        true
    }
    fn window_event(&mut self, _: WindowEvent) -> bool {
        true
    }
    fn take_window_action(&mut self) -> Option<WindowAction> {
        self.action.take()
    }
    fn close_requested(&mut self) -> bool {
        self.request(Close::Window);
        true
    }
    fn desktop_shortcut(&mut self, key: DesktopShortcut) -> Option<bool> {
        use DesktopShortcut::*;
        if self.confirm.is_some() {
            return Some(false);
        }
        match key {
            NextTab | PreviousTab => self.step(key == PreviousTab),
            ReopenTab => self.reopen(),
            _ if self.tabs.is_empty() && !matches!(key, NewTab | Quit | NewWindow) => {
                return Some(false)
            }
            _ if self
                .tabs
                .get(self.active)
                .is_some_and(|t| t.pane.reserved_input()) =>
            {
                return None
            }
            NewTab => self.open(self.settings.default),
            CloseTab => self.request(Close::Tab(self.active)),
            Quit => self.request(Close::Window),
            NewWindow => {
                #[cfg(target_os = "none")]
                if sunlight_libc::sun_exec::launch_new_window(b"sunlight-terminal", &[]).is_err() {
                    self.notice = Some("Unable to open window")
                }
                #[cfg(target_os = "linux")]
                return None;
            }
        }
        Some(true)
    }
    #[cfg(target_os = "none")]
    fn idle_wait(&mut self, ms: u64) -> bool {
        // An empty snapshot ends a burst immediately. The pending
        // write is runnable, so no extra sleep is needed.
        (self.queued_keys != 0 && ms == 1) || sunlight_ipc::pty::relay::wait_masters(ms)
    }
    fn poll_timeout_ms(&self) -> u64 {
        let time = now();
        let timeout = self
            .tabs
            .iter()
            .chain(&self.detached)
            .map(|t| t.pane.timeout(time))
            .min()
            .unwrap_or(60000);
        // Display queues physical edges and text separately. If input is
        // ready to write, drain already queued events before painting echo.
        // Bound the burst so held keys cannot starve the other backends.
        #[cfg(target_os = "none")]
        if timeout == 0 && (1..16).contains(&self.queued_keys) {
            return 1;
        }
        timeout
    }
    #[cfg(target_os = "linux")]
    fn wayland_inputs(&self) -> Vec<std::os::fd::BorrowedFd<'_>> {
        self.tabs
            .iter()
            .filter_map(|tab| match &tab.pane {
                Pane::Shell { term, .. } => term.backend().descriptor(),
                _ => None,
            })
            .collect()
    }
    fn update(&mut self, event: Event) -> bool {
        if self.tabs.is_empty() && self.detached.is_empty() {
            return false;
        }
        let time = now();
        #[cfg(target_os = "none")]
        {
            self.queued_keys = match event {
                Event::Key(_) | Event::KeyPress { .. }
                    if self
                        .tabs
                        .get(self.active)
                        .is_some_and(|t| matches!(t.pane, Pane::Shell { .. })) =>
                {
                    self.queued_keys.saturating_add(1)
                }
                _ => 0,
            };
        }
        if event == Event::Tick {
            #[cfg(target_os = "none")]
            let ready = sunlight_ipc::pty::relay::take_masters();
            let mut dirty = false;
            for (i, tab) in self.tabs.iter_mut().enumerate() {
                #[cfg(target_os = "none")]
                if let Pane::Shell { term, due, .. } = &mut tab.pane {
                    if ready & term.backend().master_bit() != 0 {
                        *due = 0;
                    }
                }
                let revision = tab.title_revision();
                dirty |= tab.pane.update(event, time) && i == self.active;
                dirty |= revision != tab.title_revision();
            }
            for tab in &mut self.detached {
                tab.pane.update(event, time);
            }
            return dirty;
        }
        if let Event::FocusChanged { focused } = event {
            self.focused = focused;
            self.menu = None;
            self.drag = false;
            self.focus();
            return true;
        }
        if !self.focused {
            return false;
        }
        if let Some(target) = self.confirm {
            let (_, yes, no) = self.dialog();
            let accept = match event {
                Event::Click { x, y } if yes.hit_test(x, y) => true,
                Event::Click { x, y } if no.hit_test(x, y) => false,
                Event::Key('y' | 'Y') => true,
                Event::Key('n' | 'N' | '\r' | '\n' | '\x1b') => false,
                Event::KeyPress {
                    keycode: 1 | 28 | 49,
                    pressed: true,
                    ..
                } => false,
                _ => return false,
            };
            self.confirm = None;
            if accept {
                self.close(target)
            } else {
                self.focus()
            }
            return true;
        }
        if self.tabs.is_empty() {
            return self.chrome_input(event).unwrap_or(false);
        }
        if let Event::KeyPress {
            ctrl: true,
            shift: true,
            alt: false,
            super_key: false,
            pressed: true,
            keycode,
            ..
        } = event
        {
            match keycode {
                2..=5 => self.open(MENU[keycode as usize - 2]),
                17 => self.request(Close::Tab(self.active)),
                25 => {
                    self.menu = if self.menu.is_none() { Some(0) } else { None };
                    self.focus();
                }
                38 => self.settings.light = Some(!self.settings.light.unwrap_or(false)),
                _ => return self.tabs[self.active].pane.update(event, time),
            }
            return true;
        }
        if let Some(result) = self.chrome_input(event) {
            return result;
        }
        self.tabs[self.active].pane.update(event, time)
    }
    fn view(&mut self, c: &mut Canvas, theme: &Theme) {
        let own = self.settings.light.map(|light| {
            if light {
                Theme::sunlight_light()
            } else {
                Theme::sunlight_dark()
            }
        });
        let t = own.as_ref().unwrap_or(theme);
        self.area = Rect::new(0, HEIGHT, c.width, c.height.saturating_sub(HEIGHT as u32));
        c.fill_rect(Rect::new(0, 0, c.width, c.height), t.bg);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.pane.draw(c, t, self.area);
            #[cfg(target_os = "none")]
            if let (Some(app), Pane::Shell { term, .. }) = (&mut tab.console, &tab.pane) {
                if app.started.is_some() && term.core().in_alt_screen() {
                    let elapsed = now().saturating_sub(app.started.take().unwrap());
                    sunlight_ipc::debug_log(&format!(
                        "[SUNTERM03] first alternate canvas ms={elapsed}\n"
                    ));
                }
            }
        }
        self.chrome(c, t);
        #[cfg(target_os = "none")]
        if let Some(start) = self.switch_sample.2.take() {
            let (count, total, _) = &mut self.switch_sample;
            *count += 1;
            *total += now().saturating_sub(start);
            if *count % 20 == 0 {
                sunlight_ipc::debug_log(&format!(
                    "[SUNTERM02] switches={count} paint_ms={total}\n"
                ));
            }
        }
    }
}
#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    sunlight_ui::wayland::run(&mut Host::new(Settings::load()), config())
}
#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    sunlight_ipc::debug_log("[SUNTERM02] panic\n");
    sunlight_ipc::ProcessExit::exit(1)
}
#[cfg(target_os = "none")]
#[no_mangle]
pub extern "C" fn _start(argc: u64, argv: *const *const u8, env: *const *const u8) -> ! {
    use sunlight_ipc::ProcessExit;
    use sunlight_libc as libc;
    libc::env::init(env);
    libc::launch_trace::init_from_argv(argc, argv);
    #[cfg(feature = "terminal-view-demo")]
    if let Some(cap) = sunlight_ipc::nameserver_lookup("pty") {
        use sunlight_ui_terminal::{demo, native::NativePtyBackend};
        if let Some(mut w) = sunlight_ui::Window::connect(demo::config()) {
            w.run(&mut demo::Demo::new(move |size| {
                NativePtyBackend::open(cap, size, Some(14))
            }));
        }
        ProcessExit::exit(0)
    }
    let mut host = Host::new(Settings::load());
    let mut raw = [core::ptr::null(); libc::MAX_ARGS + 1];
    let count = unsafe { libc::crt0::collect_raw_args(argc, argv, &mut raw) };
    for &ptr in raw[..count].iter().skip(1) {
        let n = unsafe { libc::crt0::cstr_len(ptr, 128) };
        if n == 128 {
            continue;
        }
        let arg = unsafe { core::slice::from_raw_parts(ptr, n) };
        if arg == b"--prism-conhost" {
            ProcessExit::exit(conhost_runtime::run(conhost::pipe::Service::native()).into())
        }
        if arg == b"--profile=prism" {
            host.settings.default = PROFILES[3];
            continue;
        }
        if arg == b"--profile=chronos"
            || arg.starts_with(libc::sun_exec::TERMINAL_APP_ARG)
            || arg.starts_with(b"--cwd=/")
        {
            host.startup.get_or_insert_with(|| arg.to_vec());
        } else if arg.starts_with(b"--symbols=") || arg.starts_with(b"--font-pilot=") {
            if let Some(value) = core::str::from_utf8(arg).ok().filter(|v| !v.contains('\n')) {
                host.settings.parse(value)
            }
        }
    }
    if let Some(mut window) = sunlight_ui::Window::connect(config()) {
        window.use_physical_keyboard_controls();
        window.run(&mut host);
    }
    drop(host);
    ProcessExit::exit(0)
}
