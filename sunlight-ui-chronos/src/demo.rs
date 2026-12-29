//! Development host only. Ctrl+Alt+1..4 selects scale. Ctrl+Alt+5 toggles
//! split, 6 switches focus, 7 hides/restores, 8 closes/reopens, 9 releases.
#![cfg_attr(target_os = "none", no_std, no_main)]
extern crate alloc;
#[cfg(target_os = "none")]
use alloc::format;
use alloc::vec::Vec;
use chronos_core::{CpuProfile, DosDrive, DriveAccess};
use sunlight_ui::{App, Canvas, Event, Rect, Theme, WindowConfig, WindowDecoration};
use sunlight_ui_chronos::{ChronosView, GuestState, Runtime, Scale, Session};

#[cfg(target_os = "none")]
use sunlight_ipc::{monotonic_millis as now, ProcessExit};
#[cfg(target_os = "linux")]
fn now() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}
#[cfg(target_os = "linux")]
fn read(path: &str) -> Option<Vec<u8>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .canonicalize()
        .ok()?;
    let file = root.join(path).canonicalize().ok()?;
    if !file.starts_with(root) || file.metadata().ok()?.len() > 1048576 {
        return None;
    }
    std::fs::read(file).ok()
}
#[cfg(target_os = "none")]
fn read(path: &str) -> Option<Vec<u8>> {
    let fd = sunlight_libc::open(format!("/Applications/{path}").as_bytes()).ok()?;
    let result = (|| {
        let mut bytes = Vec::new();
        let mut buf = [0; 4096];
        loop {
            let n = sunlight_libc::read(fd, &mut buf).ok()?;
            if n == 0 {
                return Some(bytes);
            }
            if bytes.len() + n > 1048576 {
                return None;
            }
            bytes.extend_from_slice(&buf[..n]);
        }
    })();
    let _ = sunlight_libc::close(fd);
    result
}

// Only import fixed repository fixture paths. No guest-controlled host I/O,
// overlay persistence, documents drive or sharing between the two guests.
fn open() -> Option<Session> {
    let launcher = read("DosNavigator.sunapp/Program/DN.COM")?;
    let mut r = Runtime::from_program(&launcher, b"").ok()?;
    r.set_executable_path(b"C:\\DN.COM");
    r.set_cpu_profile(CpuProfile::I80386RealMode);
    #[cfg(target_os = "none")]
    r.set_guest_unix_time(sunlight_ipc::get_time_utc());
    let drives = r.drives_mut();
    drives.set_access(DosDrive::D, DriveAccess::ReadOnly);
    let mut last = "";
    for line in include_str!("../../docs/audit/chronos-dn/dn-27/package.sha256").lines() {
        let (_, file) = line.split_once("  ")?;
        let Some(name) = file.strip_prefix("DosNavigator.sunapp/Program/") else {
            continue;
        };
        if let Some((dir, _)) = name.split_once('/') {
            if dir != last {
                drives.add_base_directory(DosDrive::C, dir).ok()?;
                last = dir
            }
        }
        drives.add_base_file(DosDrive::C, name, read(file)?).ok()?;
    }
    Some(Session::new(r))
}

#[derive(Default)]
struct Demo {
    views: [ChronosView; 2],
    active: usize,
    split: bool,
    midpoint: i32,
    focused: bool,
    failed: [bool; 2],
    shell: [bool; 2],
    #[cfg(target_os = "none")]
    metrics: Option<sunlight_telemetry::Telemetry>,
    #[cfg(target_os = "none")]
    sample_at: u64,
    frames: u64,
}
impl Demo {
    fn select(&mut self, i: usize) {
        if self.active != i {
            self.views[self.active].focus(false);
        }
        self.active = i;
        self.views[i].focus(self.focused);
    }
    fn start(&mut self, i: usize) {
        self.shell[i] = false;
        if let Some(s) = open() {
            self.views[i].attach(s);
            self.views[i].show(true);
            self.failed[i] = false;
        } else {
            self.failed[i] = true
        }
        self.select(i);
    }
    fn command(&mut self, key: u8) {
        let i = self.active;
        let view = &mut self.views[i];
        match key {
            2..=5 => {
                view.scale = [
                    Scale::Original,
                    Scale::Integer,
                    Scale::Fit,
                    Scale::AdaptiveText,
                ][key as usize - 2]
            }
            6 => {
                self.split = !self.split;
                self.views[1].show(self.split);
                if self.split && self.views[1].session().is_none() {
                    self.start(1)
                } else {
                    self.select(0)
                }
            }
            7 if self.split => self.select(1 - i),
            8 => {
                view.show(!view.visible());
                self.select(i)
            }
            9 => {
                if view.detach().is_none() {
                    self.start(i)
                }
            }
            10 => view.focus(false),
            // Pointer qualification uses the existing INT 33h test guest.
            11 if view.session().is_none() => {
                let mines = read("SunlightMines.sunapp/Program/SUNMINE.EXE")
                    .and_then(|bytes| Runtime::from_program(&bytes, b"").ok());
                if let Some(mut mines) = mines {
                    mines.set_executable_path(b"C:\\SUNMINE.EXE");
                    mines.set_application_id(b"org.sunlight.chronos.mines");
                    view.attach(Session::new(mines));
                    view.show(true);
                    view.focus(self.focused);
                    self.shell[i] = false;
                    self.failed[i] = false;
                } else {
                    self.failed[i] = true
                }
            }
            _ => {}
        }
    }
}
impl App for Demo {
    fn window_event(&mut self, _: sunlight_ui::WindowEvent) -> bool {
        true
    }
    fn on_ready(&mut self) -> bool {
        #[cfg(target_os = "none")]
        {
            self.metrics = sunlight_telemetry::Telemetry::init().ok();
        }
        self.focused = true;
        self.start(0);
        true
    }
    fn view(&mut self, c: &mut Canvas, t: &Theme) {
        self.frames += 1;
        self.midpoint = (c.width / 2) as i32;
        for i in 0..=self.split as usize {
            let v = &mut self.views[i];
            let x = i as i32 * self.midpoint;
            let w = if self.split && i == 0 {
                self.midpoint as u32
            } else {
                c.width - x as u32
            };
            let b = Rect::new(x, 0, w, c.height);
            v.layout(b);
            let message = if self.failed[i] {
                "Guest load failed"
            } else if !v.visible() {
                "Hidden   Ctrl+Alt+7"
            } else if let Some(s) = v.session() {
                match s.status() {
                    GuestState::Trapped(_) => "Trapped   Ctrl+Alt+8 to close",
                    GuestState::Exited { .. } | GuestState::Halted => {
                        "Stopped   Ctrl+Alt+8 to close"
                    }
                    _ => {
                        v.paint(c, now(), false);
                        continue;
                    }
                }
            } else {
                "Ctrl+Alt+8  Navigator    Ctrl+Alt+0  Mines"
            };
            c.fill_rect(b, t.bg);
            if w >= Canvas::measure_text(message) {
                c.draw_text_centered(b, message, t.text);
            }
        }
    }
    fn update(&mut self, e: Event) -> bool {
        let mut changed = false;
        match e {
            Event::FocusChanged { focused } => {
                self.focused = focused;
                self.select(self.active);
                changed = true
            }
            Event::KeyPress {
                ctrl: true,
                alt: true,
                keycode: code @ 2..=11,
                pressed: true,
                ..
            } => {
                self.command(code);
                changed = true
            }
            _ => {
                if let Event::MouseDown { x, .. } = e {
                    self.select((self.split && x >= self.midpoint) as usize);
                }
                changed |= self.views[self.active].update(e);
            }
        }
        let time = now();
        #[cfg(target_os = "none")]
        if time >= self.sample_at {
            self.sample_at = time + 5000;
            let h = sunlight_libc::alloc::heap_stats();
            let sessions = self.views.iter().filter(|v| v.session().is_some()).count();
            let queries = self
                .views
                .iter()
                .filter_map(|v| v.session())
                .map(|s| s.display().mouse().int33_state_query_count())
                .sum::<u64>();
            sunlight_ipc::debug_log(&format!("[ChronosView] ms={time} guests={sessions} frames={} queries={queries} live={} bytes={} failed={}\n",self.frames,h.live_allocation_count,h.requested_user_bytes,h.failed_allocation_count));
            if let Some(t) = &mut self.metrics {
                if t.poll() {
                    let snap = t.snapshot();
                    for p in &snap.procs[..snap.proc_count] {
                        if p.pid as u64 == sunlight_ipc::getpid()
                            || p.name_str() == "sunlight-chronos"
                        {
                            sunlight_ipc::debug_log(&format!(
                                "[ChronosView] pid={} cpu_bp={} private={}\n",
                                p.pid, p.cpu_bp, p.metrics.private_bytes
                            ));
                        }
                    }
                }
            }
        }
        for (i, v) in self.views.iter_mut().enumerate() {
            if let Some(s) = v.session_mut() {
                let old = s.display().state_kind();
                s.pump(time);
                // EXEC is one level deep. DN.COM itself needs that level for
                // DN.PRG, so start a fresh private SUNSH after natural exit.
                if !self.shell[i] && matches!(s.status(), GuestState::Exited { .. }) {
                    v.detach();
                    let shell = read("ChronosDosShell.sunapp/Program/SUNSH.EXE")
                        .and_then(|bytes| Runtime::from_program(&bytes, b"").ok());
                    if let Some(mut shell) = shell {
                        shell.set_executable_path(b"C:\\SUNSH.EXE");
                        v.attach(Session::new(shell));
                        v.focus(self.focused && i == self.active);
                        self.shell[i] = true;
                    } else {
                        self.failed[i] = true
                    }
                    changed = true;
                    continue;
                }
                let stopped = matches!(
                    s.status(),
                    GuestState::Exited { .. } | GuestState::Halted | GuestState::Trapped(_)
                );
                changed |= if stopped {
                    v.visible() && old != v.session().unwrap().display().state_kind()
                } else {
                    v.needs_paint(time)
                };
            }
        }
        changed
    }
    fn poll_timeout_ms(&self) -> u64 {
        let time = now();
        self.views
            .iter()
            .filter_map(|v| v.session())
            .map(|s| s.timeout(time))
            .fold(200, u64::min)
    }
}
fn config() -> WindowConfig {
    WindowConfig {
        title: "ChronosView Demo",
        width: 960,
        height: 540,
        decoration: WindowDecoration::Normal,
    }
}
#[cfg(all(target_os = "linux", feature = "hosted"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    sunlight_ui::wayland::run(&mut Demo::default(), config())
}
#[cfg(all(target_os = "linux", not(feature = "hosted")))]
fn main() {
    eprintln!("Enable hosted to run the Wayland demo")
}
#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    sunlight_ipc::debug_log("[ChronosView] panic\n");
    ProcessExit::exit(1)
}
#[cfg(target_os = "none")]
#[no_mangle]
pub extern "C" fn _start(_: u64, _: *const *const u8, env: *const *const u8) -> ! {
    sunlight_libc::env::init(env);
    if let Some(mut window) = sunlight_ui::Window::connect(config()) {
        window.use_physical_keyboard_controls();
        window.run(&mut Demo::default());
    }
    ProcessExit::exit(0)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    fn screen(s: &Session) -> String {
        (0..25)
            .map(|row| {
                (0..80)
                    .map(|col| chronos_core::display_char(s.display().cell(col, row).character))
                    .collect::<String>()
                    + "\n"
            })
            .collect()
    }
    #[test]
    fn navigator() {
        let mut s = open().unwrap();
        for n in 0..50000 {
            s.pump(n * 16);
            if matches!(
                s.status(),
                GuestState::WaitingForInput | GuestState::Trapped(_) | GuestState::Exited { .. }
            ) {
                break;
            }
            if n % 500 == 0
                && screen(&s).contains("F10 Menu")
                && screen(&s).matches("No files selected").count() == 2
            {
                break;
            }
        }
        let text = screen(&s);
        println!(
            "{:?} {}\n{}",
            s.status(),
            s.display().instructions_retired(),
            text
        );
        assert_eq!(text.matches("No files selected").count(), 2);
        assert!(text.contains("F10 Menu"));
    }
}

#[cfg(all(test, feature = "hosted", target_os = "linux"))]
mod qualification {
    use super::*;
    use std::time::Instant;

    fn usage() -> (usize, usize) {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let kib = status
            .lines()
            .find(|line| line.starts_with("VmRSS:"))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        (kib, std::fs::read_dir("/proc/self/fd").unwrap().count())
    }
    fn panel(v: &ChronosView) -> bool {
        let r = v.session().unwrap().display();
        (0..80)
            .map(|x| r.cell(x, 24).character as char)
            .collect::<String>()
            .contains("F10 Menu")
    }
    #[test]
    #[ignore = "run alone with --nocapture for Linux measurements"]
    fn profile() {
        println!(
            "view {} session {} runtime {} rss/fds {:?}",
            size_of::<ChronosView>(),
            size_of::<Session>(),
            size_of::<Runtime>(),
            usage()
        );
        let mut v = ChronosView::default();
        let mut pixels = vec![0; 960 * 540];
        let mut c = Canvas::new(&mut pixels, 960, 960, 540);
        v.layout(Rect::new(0, 0, 960, 540));
        v.attach(open().unwrap());
        v.focus(true);
        println!("attached {:?}", usage());
        let start = Instant::now();
        for n in 0..20000 {
            v.session_mut().unwrap().pump(n);
            if n % 100 == 0 && panel(&v) {
                break;
            }
        }
        assert!(panel(&v));
        println!(
            "boot {:?} retired {}",
            start.elapsed(),
            v.session().unwrap().display().instructions_retired()
        );
        let start = Instant::now();
        for i in 0..10000 {
            v.session_mut().unwrap().pump(50000 + i)
        }
        println!("10k guest slices {:?} {:?}", start.elapsed(), usage());
        let start = Instant::now();
        for i in 0..100 {
            v.paint(&mut c, i, false);
        }
        println!("100 full {:?} {:?}", start.elapsed(), usage());
        let start = Instant::now();
        for i in 0..100 {
            v.paint(&mut c, i, true);
        }
        println!("100 retained {:?}", start.elapsed());
        let mut latencies = Vec::new();
        for i in 0..200 {
            let start = Instant::now();
            v.layout(Rect::new(0, 0, 560 + i * 2, 340 + i));
            v.paint(&mut c, 0, true);
            latencies.push(start.elapsed().as_micros());
        }
        latencies.sort();
        println!("resize us {}/{}", latencies[100], latencies[190]);
        latencies.clear();
        for i in 0..30 {
            let row = if i % 2 == 0 { 3 } else { 2 };
            let before = v.session().unwrap().display().cell(41, row);
            let start = Instant::now();
            v.update(Event::key_press(
                if row == 3 { 0x50 } else { 0x48 },
                true,
                false,
                false,
                false,
                false,
            ));
            for n in 0..1000 {
                v.session_mut().unwrap().pump(70000 + i * 1000 + n);
                if v.session().unwrap().display().cell(41, row) != before {
                    break;
                }
            }
            assert_ne!(v.session().unwrap().display().cell(41, row), before);
            v.paint(&mut c, 0, true);
            latencies.push(start.elapsed().as_micros());
            for n in 0..50 {
                v.session_mut().unwrap().pump(70000 + i * 1000 + 950 + n)
            }
        }
        latencies.sort();
        println!("key to retained us {}/{}", latencies[15], latencies[28]);
        v.detach();
        let base = usage();
        for i in 1..=100 {
            v.attach(open().unwrap());
            v.session_mut().unwrap().pump(i);
            v.paint(&mut c, i, true);
            v.detach();
            if i % 10 == 0 {
                println!("cycle {i} {:?}", usage())
            }
        }
        assert_eq!(base.1, usage().1);
    }

    #[test]
    #[ignore = "requires a Wayland compositor"]
    fn wayland() {
        #[derive(Default)]
        struct Smoke {
            app: Demo,
            frames: usize,
            steps: usize,
            initial: Option<chronos_core::TextCell>,
            compact: bool,
        }
        impl App for Smoke {
            fn on_ready(&mut self) -> bool {
                self.app.on_ready()
            }
            fn view(&mut self, c: &mut Canvas, t: &Theme) {
                let mut client = Canvas::new(
                    c.pixels,
                    c.stride,
                    if self.compact { 480 } else { c.width },
                    c.height,
                );
                self.app.view(&mut client, t);
                self.frames += 1;
            }
            fn poll_timeout_ms(&self) -> u64 {
                0
            }
            fn update(&mut self, e: Event) -> bool {
                self.steps += 1;
                assert!(self.steps < 50000);
                let mut dirty = self.app.update(e);
                if self.steps % 100 == 0 && panel(&self.app.views[0]) {
                    match self.app.views[0].scale {
                        Scale::Fit => {
                            self.initial =
                                Some(self.app.views[0].session().unwrap().display().cell(41, 3));
                            self.app.command(2);
                            self.app.update(Event::mouse_down(300, 200, 0));
                            assert_eq!(
                                self.app.views[0]
                                    .session()
                                    .unwrap()
                                    .display()
                                    .mouse()
                                    .buttons()
                                    .bits(),
                                0,
                                "DN did not request a visible INT 33h pointer"
                            );
                            self.app.update(Event::mouse_up(300, 200, 0));
                            self.app
                                .update(Event::key_press(0x50, true, false, false, false, false));
                        }
                        Scale::Original => {
                            assert_ne!(
                                self.initial.unwrap(),
                                self.app.views[0].session().unwrap().display().cell(41, 3)
                            );
                            self.compact = true;
                            self.app.command(3)
                        }
                        Scale::Integer if self.app.views[0].visible() => self.app.command(8),
                        Scale::Integer => {
                            self.app.command(8);
                            self.compact = false;
                            self.app.command(5)
                        }
                        Scale::AdaptiveText => {
                            // DN leaves the driver hidden. Exercise actual mouse delivery
                            // in a second guest that requests INT 33h cell coordinates.
                            self.app.split = true;
                            self.app.select(1);
                            self.app.command(11);
                            let v = &mut self.app.views[1];
                            v.layout(Rect::new(480, 0, 480, 540));
                            for n in 0..5000 {
                                let s = v.session_mut().unwrap();
                                s.pump(n);
                                if matches!(s.status(), GuestState::YieldedUntilTimer) {
                                    break;
                                }
                            }
                            self.app.update(Event::mouse_down(669, 174, 1));
                            for _ in 0..100 {
                                self.app.update(Event::Tick);
                            }
                            let guest = self.app.views[1].session().unwrap().display();
                            assert_eq!(guest.cell(31, 3).character, b'F');
                            self.app.update(Event::mouse_up(669, 174, 1));
                            sunlight_ui::request_close()
                        }
                    }
                    dirty = true;
                }
                dirty
            }
        }
        let mut app = Smoke::default();
        sunlight_ui::wayland::run(&mut app, config()).unwrap();
        assert!(panel(&app.app.views[0]));
        println!("{} frames {} events", app.frames, app.steps);
        assert!(app.frames >= 3);
    }
}
