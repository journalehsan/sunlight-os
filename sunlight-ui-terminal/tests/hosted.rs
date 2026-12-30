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

#[test]
#[ignore = "requires bubblewrap with user namespaces and the packaged x86_64 btop"]
fn packaged_btop_proc_and_memory() {
    let size = Size::new(160, 48, 1440, 960);
    let mut cmd = Command::new("bwrap");
    // Keep host processes out of the results. Only the meminfo file is synthetic.
    cmd.args([
        "--die-with-parent",
        "--unshare-pid",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
    ]);
    for path in ["/usr", "/bin", "/lib", "/lib64", "/etc/passwd", "/sys"] {
        cmd.args(["--ro-bind", path, path]);
    }
    cmd.args(["--ro-bind", "../Btop.sunapp/Program/btop", "/btop"])
        .args(["--ro-bind", "tests/btop_meminfo.txt", "/proc/meminfo"])
        .args(["--tmpfs", "/tmp", "--", "/bin/sh", "-c"])
        .arg(
            r#"
export TERM=xterm-256color HOME=/tmp LANG=C.UTF-8
setsid sleep 30 & sleeper=$!
setsid sh -c 'sleep 20; exit' & shell=$!
(sleep 1; sleep 15; exit) &
printf '\033]2;%s %s %s %s\007' "$$" "$sleeper" "$shell" "$(id -un)"
exec /btop
"#,
        );
    let mut t = Terminal::new(LinuxPtyBackend::spawn(&mut cmd, size).unwrap(), size).unwrap();
    let screen = |t: &Terminal<LinuxPtyBackend>| {
        (0..t.core().rows)
            .map(|r| line(t.core(), r))
            .collect::<Vec<_>>()
            .join("\n")
    };
    until(&mut t, |t| {
        let text = screen(t);
        text.contains("sleep 30")
            && text.contains("Cached:")
            && text.contains("sleep 1 ")
            && text.contains("Free:")
    });
    let first = screen(&t);
    let ids = t
        .backend()
        .title()
        .unwrap()
        .split_whitespace()
        .collect::<Vec<_>>();
    for (pid, program, command) in [
        (ids[0], "btop", "/btop"),
        (ids[1], "sleep", "sleep 30"),
        (ids[2], "sh", "sh -c sleep 20"),
    ] {
        let row = first
            .lines()
            .find(|row| {
                row.contains(&format!(" {pid} {program} "))
                    && row.contains(command)
                    && row.contains(ids[3])
            })
            .expect(&first);
        println!("{}", row.split('│').rev().nth(1).unwrap());
    }
    for (key, value) in [
        ("Total:", "8.00"),
        ("Used:", "5.00"),
        ("Available:", "3.00"),
        ("Cached:", "2.00"),
        ("Free:", "1.00"),
    ] {
        let row = first.lines().find(|row| row.contains(key)).expect(&first);
        assert!(
            row.split_once(key)
                .unwrap()
                .1
                .split_once("GiB")
                .unwrap()
                .0
                .contains(value),
            "{row}"
        );
        println!("{key} {value} GiB");
    }
    until(&mut t, |t| {
        let text = screen(t);
        text.contains("sleep 15 ") && !text.contains("sleep 1 ")
    });
    println!("exit observed");
    for cols in [112, 178, 132, 160] {
        t.resize(Size::new(cols, 48, cols * 9, 960)).unwrap();
        let start = Instant::now();
        until(&mut t, |t| {
            assert!(start.elapsed() < Duration::from_secs(4), "{}", screen(t));
            line(t.core(), 0).ends_with('╮')
                && line(t.core(), 0).chars().count() == cols as usize
                && screen(t).contains("btop")
        });
        println!("redrawn CPU border at {cols}");
    }
    t.submit(b"q").unwrap();
    until(&mut t, |t| t.status() != Status::Running);
}

#[test]
fn resize_redraw_matches_fresh_cells_and_pixels() {
    let code = r#"
stty -echo
printf '\033[?1049h\033[?25lREADY'
while read token; do
    set -- $(stty size)
    printf '\033[H\033[2J%s\033[%s;%sH#' "$token" "$1" "$2"
done
"#;
    let mut t = Terminal::new(shell(code), SIZE).unwrap();
    until(&mut t, |t| line(t.core(), 0) == "READY");
    let mut view = TerminalView::new(None);
    let mut pixels = vec![0; 1200 * 720];
    for (w, h, pattern) in [
        (900, 504, "048597.63"),
        (580, 324, "X"),
        (1100, 650, "CPU"),
        (734, 414, "Y"),
    ] {
        let rect = Rect::new(0, 0, w, h);
        let size = view.layout(rect);
        t.resize(size).unwrap();
        t.submit(format!("{pattern}\n").as_bytes()).unwrap();
        let (cols, rows) = (size.columns as usize, size.rows as usize);
        until(&mut t, |t| {
            line(t.core(), 0) == pattern && t.core().cell(rows - 1, cols - 1).ch == '#'
        });
        let mut fresh = TerminalCore::with_unicode_cells(cols, rows);
        fresh.feed(format!("\x1b[?1049h\x1b[?25l{pattern}\x1b[{rows};{cols}H#").as_bytes());
        for r in 0..rows {
            for c in 0..cols {
                assert_eq!(
                    t.core().cell(r, c),
                    fresh.cell(r, c),
                    "{cols}x{rows} at {r},{c}"
                );
            }
        }
        let mut expected = vec![0; pixels.len()];
        let mut reference = TerminalView::new(None);
        reference.layout(rect);
        let draw = |v: &mut TerminalView, g: &TerminalCore, p: &mut [u32]| {
            v.draw(
                &mut Canvas::new(p, 1200, 1200, 720),
                &Theme::sunlight_dark(),
                g,
            )
        };
        draw(&mut view, t.core(), &mut pixels);
        draw(&mut reference, &fresh, &mut expected);
        for y in 0..h as usize {
            let span = y * 1200..y * 1200 + w as usize;
            assert_eq!(pixels[span.clone()], expected[span]);
        }
    }
    t.close().unwrap();
}

#[test]
fn persian_filename_round_trip() {
    use std::os::unix::ffi::OsStrExt;
    let folder = std::env::temp_dir().join(format!("ui-text-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    let name = "خورشید.txt";
    let path = folder.join(name);
    fs::write(&path, b"sun").unwrap();
    let entry = fs::read_dir(&folder).unwrap().next().unwrap().unwrap();
    assert_eq!(entry.file_name().as_bytes(), name.as_bytes());
    let backend = LinuxPtyBackend::spawn(
        Command::new("/bin/sh")
            .args(["-c", "printf '%s' *"])
            .current_dir(&folder),
        SIZE,
    )
    .unwrap();
    let mut term = Terminal::new(backend, SIZE).unwrap();
    until(&mut term, |t| t.status() != Status::Running);
    assert_eq!(line(term.core(), 0), name);
    term.close().unwrap();
    let renamed = folder.join("نور.txt");
    fs::rename(path, &renamed).unwrap();
    assert_eq!(fs::read(&renamed).unwrap(), b"sun");
    fs::remove_file(renamed).unwrap();
    fs::remove_dir(folder).unwrap();
}
