#![cfg(all(target_os = "linux", feature = "hosted"))]
use std::{
    fs,
    process::Command,
    thread,
    time::{Duration, Instant},
};
use sunlight_ui::{Canvas, Event, Rect, Theme};
use sunlight_ui_terminal::{hosted::LinuxPtyBackend, *};
const SIZE: Size = Size::new(80, 24, 720, 480);
fn shell(code: &str) -> LinuxPtyBackend {
    LinuxPtyBackend::spawn(Command::new("/bin/sh").args(["-c", code]), SIZE).unwrap()
}
fn until(t: &mut Terminal<LinuxPtyBackend>, done: impl Fn(&Terminal<LinuxPtyBackend>) -> bool) {
    let start = Instant::now();
    while !done(t) {
        assert!(start.elapsed() < Duration::from_secs(8));
        if !t.pump().unwrap() {
            thread::sleep(Duration::from_millis(1))
        }
    }
}
fn line(g: &TerminalCore, row: usize) -> String {
    (0..g.cols)
        .map(|c| g.cell(row, c).ch)
        .collect::<String>()
        .trim_end()
        .to_string()
}
#[test]
fn concurrent_output_resize_and_exit() {
    let mut a = Terminal::new(shell("read x; stty size; printf 'LEFT'; exit 7"), SIZE).unwrap();
    let mut b = Terminal::new(shell("yes RIGHT | head -n 10000"), SIZE).unwrap();
    a.resize(Size::new(74, 19, 666, 380)).unwrap();
    a.submit(b"go\r").unwrap();
    let start = Instant::now();
    while a.status() == Status::Running || b.status() == Status::Running {
        assert!(start.elapsed() < Duration::from_secs(10));
        if !(a.pump().unwrap() | b.pump().unwrap()) {
            thread::sleep(Duration::from_millis(1))
        }
    }
    assert_eq!(a.status(), Status::Exited(Some(7)));
    assert_eq!(line(a.core(), 1), "19 74");
    assert_eq!(line(a.core(), 2), "LEFT");
    assert_eq!(line(b.core(), 1), "RIGHT");
    assert_eq!(b.core().scrollback_len(), 64);
}
#[test]
fn close_with_pending_output() {
    let mut t = Terminal::new(shell("exec yes"), SIZE).unwrap();
    until(&mut t, |t| t.core().scrollback_len() > 0);
    t.close().unwrap();
    t.close().unwrap();
    assert_eq!(t.status(), Status::Closed);
    assert!(t.backend().descriptor().is_none());
}
fn usage() -> (usize, usize) {
    let rss = fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|l| l.starts_with("VmRSS:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    (rss, fs::read_dir("/proc/self/fd").unwrap().count())
}
#[test]
#[ignore = "run serialized for process metrics"]
fn profile() {
    let mut pixels = vec![0; 724 * 484];
    let mut v = TerminalView::new(PilotFont::new(14));
    v.layout(Rect::new(0, 0, 724, 484));
    v.set_focus(true);
    let mut draw = |v: &mut TerminalView, g: &TerminalCore| {
        v.draw(
            &mut Canvas::new(&mut pixels, 724, 724, 484),
            &Theme::sunlight_dark(),
            g,
        )
    };
    let mut t = Terminal::new(shell("exec cat"), SIZE).unwrap();
    for _ in 0..5 {
        draw(&mut v, t.core())
    }
    let mut times = Vec::new();
    for _ in 0..25 {
        let start = Instant::now();
        v.update(Event::key('x'), &mut t).unwrap();
        t.pump().unwrap();
        while !t.pump().unwrap() {
            assert!(start.elapsed() < Duration::from_secs(1));
            thread::yield_now()
        }
        draw(&mut v, t.core());
        times.push(start.elapsed().as_micros())
    }
    times.sort();
    println!(
        "input echo to canvas us p50={} p95={}",
        times[12], times[23]
    );
    t.close().unwrap();
    drop(t);
    let mut axis = TerminalCore::with_unicode_cells(80, 24);
    let chunk = b"0123456789abcdef".repeat(256);
    let start = Instant::now();
    for _ in 0..1024 {
        axis.feed(&chunk)
    }
    println!(
        "4MiB parser us={} history={} cell={} termcell={} view={} terminal={} backend={}",
        start.elapsed().as_micros(),
        axis.scrollback_len(),
        std::mem::size_of::<sunlight_tty::grid::Cell>(),
        std::mem::size_of::<sunlight_tty::grid::TermCell>(),
        std::mem::size_of::<TerminalView>(),
        std::mem::size_of::<Terminal<LinuxPtyBackend>>(),
        std::mem::size_of::<LinuxPtyBackend>()
    );
    let start = Instant::now();
    for _ in 0..100 {
        axis.feed(&chunk);
        draw(&mut v, &axis)
    }
    println!("100 rapid frames us={}", start.elapsed().as_micros());
    let base = usage();
    println!("rss KiB and fd before {base:?}");
    for i in 1..=100 {
        let mut t = Terminal::new(shell("printf READY; exec cat"), SIZE).unwrap();
        until(&mut t, |t| t.core().cell(0, 4).ch == 'Y');
        for n in 1..=10 {
            t.resize(Size::new(70 + n, 20 + n, 0, 0)).unwrap()
        }
        if i == 1 {
            println!("active {:?}", usage())
        }
        t.close().unwrap();
        drop(t);
        if i % 10 == 0 {
            println!("cycle {i} {:?}", usage())
        }
    }
    assert_eq!(usage().1, base.1);
}

#[cfg(feature = "demo")]
#[test]
#[ignore = "requires a Wayland compositor"]
fn wayland_smoke() {
    use sunlight_ui::{request_close, wayland, App, DesktopShortcut};
    use sunlight_ui_terminal::demo;
    // Feed toolkit events to the real demo after the compositor has presented
    // the first frame. Each shell must receive its own line through its PTY.
    struct Driver<A> {
        app: A,
        step: u8,
        start: Instant,
        frames: usize,
    }
    impl<A: App> App for Driver<A> {
        fn desktop_shortcut(&mut self, _: DesktopShortcut) -> Option<bool> {
            None
        }
        fn on_ready(&mut self) -> bool {
            self.app.on_ready()
        }
        fn view(&mut self, c: &mut Canvas, theme: &Theme) {
            self.app.view(c, theme);
            self.frames += 1;
        }
        fn poll_timeout_ms(&self) -> u64 {
            100
        }
        fn wayland_inputs(&self) -> Vec<std::os::fd::BorrowedFd<'_>> {
            self.app.wayland_inputs()
        }
        fn update(&mut self, e: Event) -> bool {
            if e != Event::Tick {
                return false;
            }
            let mut dirty = self.app.update(e);
            let elapsed = self.start.elapsed().as_millis();
            if elapsed > u128::from(self.step + 1) * 200 {
                let mut send = |e| dirty |= self.app.update(e);
                match self.step {
                    0 => {
                        send(Event::FocusChanged { focused: true });
                        send(Event::key('L'));
                        send(Event::key('\n'))
                    }
                    1 => send(Event::click(20, 15)),
                    2 => {
                        send(Event::key('R'));
                        send(Event::key('\n'))
                    }
                    3 => {
                        send(Event::mouse_wheel(100, 120, 1));
                        send(Event::mouse_down(10, 55, 0));
                        send(Event::mouse_move(95, 55));
                        send(Event::mouse_up(95, 55, 0))
                    }
                    4 => send(Event::key_press(5, true, true, true, true, false)),
                    5 => send(Event::click(20, 15)),
                    6 => request_close(),
                    _ => {}
                }
                self.step += 1;
            }
            dirty
        }
    }
    let count = std::cell::Cell::new(0);
    let mut driver = Driver {
        app: demo::Demo::new(|size| {
            let i = count.get();
            count.set(i + 1);
            let mut cmd = Command::new("/bin/sh");
            cmd.args([
                "-c",
                if i == 0 {
                    "read line; test \"$line\" = L || exit 1; yes LEFT | head -n 120"
                } else {
                    "read line; test \"$line\" = R || exit 1; echo RIGHT"
                },
            ]);
            LinuxPtyBackend::spawn(&mut cmd, size).map_err(|_| Error::Launch)
        }),
        step: 0,
        start: Instant::now(),
        frames: 0,
    };
    wayland::run(&mut driver, demo::config()).unwrap();
    assert_eq!(count.get(), 2);
    for i in 0..2 {
        let t = driver.app.session(i).unwrap();
        assert_eq!(t.status(), Status::Exited(Some(0)));
        assert_eq!(line(t.core(), 1), if i == 0 { "LEFT" } else { "RIGHT" });
    }
    assert!(driver.frames >= 6);
    println!("presented {} demo frames", driver.frames);
}

#[test]
#[ignore = "requires a disposable compositor and wl-clipboard"]
fn isolated_clipboard() {
    // Never touch the interactive desktop's selection during a normal test run.
    assert_eq!(
        std::env::var("WAYLAND_DISPLAY").as_deref(),
        Ok("sunterm-disposable")
    );
    let mut source = Terminal::new(shell("printf token"), SIZE).unwrap();
    until(&mut source, |t| t.status() != Status::Running);
    let mut destination = Terminal::new(shell("read x; test \"$x\" = token"), SIZE).unwrap();
    let mut view = TerminalView::new(None);
    view.layout(Rect::new(0, 0, 724, 484));
    for e in [
        Event::mouse_down(3, 3, 0),
        Event::mouse_up(40, 3, 0),
        Event::key_press(0x2e, true, true, true, false, false),
    ] {
        view.update(e, &mut source).unwrap();
    }
    let mut second = TerminalView::new(None);
    second.set_focus(true);
    second
        .update(
            Event::key_press(0x2f, true, true, true, false, false),
            &mut destination,
        )
        .unwrap();
    second.update(Event::key('\n'), &mut destination).unwrap();
    until(&mut destination, |t| t.status() != Status::Running);
    assert_eq!(destination.status(), Status::Exited(Some(0)));
}

#[test]
#[ignore = "serialized process and descriptor accounting"]
fn direct_console_cycles() {
    let before = usage();
    let start = Instant::now();
    for _ in 0..100 {
        let backend = LinuxPtyBackend::spawn(
            Command::new("/usr/bin/printf").args(["%s", "literal ; $HOME"]),
            SIZE,
        )
        .unwrap();
        let mut term = Terminal::new(backend, SIZE).unwrap();
        until(&mut term, |t| t.status() != Status::Running);
        assert_eq!(line(term.core(), 0), "literal ; $HOME");
        term.close().unwrap();
        assert!(term.backend().descriptor().is_none());
    }
    let after = usage();
    std::println!(
        "100 direct console PTYs {:?}, (KiB, descriptors) {before:?} -> {after:?}",
        start.elapsed()
    );
    assert_eq!(before.1, after.1);
}

#[test]
fn titles_never_reach_the_grid() {
    for (code, title) in [
        ("printf 'AB'", None),
        ("printf 'A\\033]0;custom title\\007B'", Some("custom title")),
        (
            "printf 'A\\033]0;first\\007\\033]2;next\\033\\\\\\033]52;c;AAAA\\007B'",
            Some("next"),
        ),
    ] {
        let mut t = Terminal::new(shell(code), SIZE).unwrap();
        until(&mut t, |t| t.status() != Status::Running);
        assert_eq!(t.backend().title(), title);
        assert_eq!(line(t.core(), 0), "AB");
    }
}
