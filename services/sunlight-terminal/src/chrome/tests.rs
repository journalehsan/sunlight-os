use super::*;
use std::fs;
use std::time::{Duration, Instant};

fn paint(h: &mut Host, w: u32, height: u32) {
    let mut pixels = vec![0; (w * height) as usize];
    h.view(
        &mut Canvas::new(&mut pixels, w, w, height),
        &Theme::sunlight_dark(),
    );
}
fn screen(tab: &Tab) -> String {
    let Pane::Shell { term, .. } = &tab.pane else {
        panic!("expected shell")
    };
    let g = term.core();
    (0..g.rows)
        .flat_map(|r| (0..g.cols).map(move |c| g.cell(r, c).ch))
        .collect()
}
fn wait(h: &mut Host, ready: impl Fn(&Host) -> bool) {
    let start = Instant::now();
    while !ready(h) {
        assert!(start.elapsed() < Duration::from_secs(8));
        h.update(Event::Tick);
        std::thread::sleep(Duration::from_millis(1));
    }
}
#[test]
fn settings() {
    let mut s = Settings::default();
    s.parse("default_profile=chronos\nscale=integer\ntheme=light\nscrollback=32\nfont_size=18\ncwd=/tmp");
    assert_eq!(
        (s.default.id, s.history, s.light, s.pixels),
        ("chronos", 32, Some(true), Some(18))
    );
    assert_eq!(s.scale, sunlight_ui_chronos::Scale::Integer);
    s.parse("default_profile=unknown\nfont_size=500\ncwd=relative");
    assert_eq!(s.cwd.as_deref(), Some("/tmp"));
    assert_eq!(s.pixels, Some(18));
}
#[test]
fn failure_and_recovery() {
    let mut h = Host::new(Settings {
        cwd: Some("/missing-sunterm02".into()),
        ..Settings::default()
    });
    h.on_ready();
    assert!(matches!(h.tabs[0].pane, Pane::End(_)));
    h.settings.cwd = None;
    h.open(PROFILES[0]);
    h.request(Close::Tab(0));
    assert_eq!(h.tabs.len(), 1);
    assert_eq!(h.active, 0);
    h.close_requested();
    h.update(Event::key_press(1, true, false, false, false, false));
    assert!(h.confirm.is_none());
    for c in "exit 7\r".chars() {
        h.update(Event::Key(c));
    }
    wait(
        &mut h,
        |h| matches!(&h.tabs[0].pane,Pane::End(msg) if msg.contains('7')),
    );
}
#[test]
fn mixed_tabs() {
    let mut h = Host::new(Settings::default());
    h.on_ready();
    h.open(PROFILES[2]);
    h.open(PROFILES[1]);
    for _ in 0..400 {
        h.step(false);
        h.update(Event::Tick);
    }
    h.select(0);
    for c in "echo $((600+34))\r".chars() {
        assert!(!h.update(Event::Key(c)), "redrew before PTY echo");
    }
    wait(&mut h, |h| screen(&h.tabs[0]).contains("634"));
    for _ in 0..3600 {
        h.update(Event::Tick);
    }
    let Pane::Guest(dn) = &h.tabs[1].pane else {
        panic!()
    };
    assert!(!dn.visible());
    assert!(!dn.needs_paint(now()));
    let g = dn.session().unwrap().display();
    let row: String = (0..80).map(|x| g.cell(x, 24).character as char).collect();
    assert!(row.contains("F10 Menu"), "{row}");
    h.update(Event::mouse_down(60, 12, 0));
    h.update(Event::mouse_move(265, 12));
    h.update(Event::click(265, 12));
    h.update(Event::mouse_move(60, 12));
    assert_eq!(h.active, 1);
    assert_eq!(h.tabs[1].number, 1);
    assert!(screen(&h.tabs[1]).contains("634"));
    h.request(Close::Tab(0));
    h.update(Event::Key('y'));
    assert_eq!(h.active, 0);
    assert!(screen(&h.tabs[0]).contains("634"));
}
#[test]
fn navigator_pointer_uses_only_the_visible_viewport() {
    use sunlight_ui_chronos::Scale;
    let mut h = Host::new(Settings::default());
    h.on_ready();
    h.open(PROFILES[2]);
    for _ in 0..4000 {
        h.update(Event::Tick);
    }
    for (mode, w, height, row, name) in [
        (Scale::Fit, 960, 560, 3, "COLORS"),
        (Scale::Original, 900, 520, 4, "ENG"),
        (Scale::Integer, 1500, 900, 5, "RUS"),
    ] {
        let Pane::Guest(view) = &mut h.tabs[1].pane else {
            panic!()
        };
        view.scale = mode;
        paint(&mut h, w, height);
        let Pane::Guest(view) = &h.tabs[1].pane else {
            panic!()
        };
        let r = view.viewport().unwrap();
        let x = r.x + (r.w * 45 / 80) as i32;
        let y = r.y + (r.h * (2 * row + 1) / 50) as i32;
        let original = view.session().unwrap().display().mouse().position();
        h.update(Event::mouse_down(r.x - 1, y, 0));
        h.update(Event::mouse_up(r.x - 1, y, 0));
        h.select(0);
        h.update(Event::mouse_down(x, y, 0));
        h.update(Event::mouse_up(x, y, 0));
        h.select(1);
        let Pane::Guest(view) = &h.tabs[1].pane else {
            panic!()
        };
        let mouse = view.session().unwrap().display().mouse();
        assert_eq!(mouse.position(), original);
        assert_eq!(mouse.buttons().bits(), 0);
        for event in [
            Event::mouse_move(x, y),
            Event::mouse_down(x, y, 0),
            Event::mouse_up(x, y, 0),
        ] {
            h.update(event);
            for _ in 0..500 {
                h.update(Event::Tick);
            }
        }
        let Pane::Guest(view) = &h.tabs[1].pane else {
            panic!()
        };
        let g = view.session().unwrap().display();
        let line: String = (0..80).map(|x| g.cell(x, 19).character as char).collect();
        assert!(
            line.chars().skip(1).take(2).eq("CD".chars())
                && line.chars().skip(41).take(name.len()).eq(name.chars()),
            "{mode:?} {line}"
        );
    }
}

fn usage() -> (usize, usize) {
    let rss = fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|line| line.starts_with("VmRSS:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    (rss, fs::read_dir("/proc/self/fd").unwrap().count())
}
#[test]
#[ignore = "run serialized for Linux process metrics"]
fn profile() {
    let mut h = Host::new(Settings::default());
    let start = Instant::now();
    for i in 1..=8 {
        let at = Instant::now();
        h.open(PROFILES[0]);
        let open = at.elapsed();
        wait(&mut h, |h| !screen(&h.tabs[h.active]).trim().is_empty());
        paint(&mut h, 960, 560);
        println!(
            "tabs={i} open={open:?} first_text_and_paint={:?} rss_kib_fd={:?}",
            at.elapsed(),
            usage()
        );
        for ch in format!("echo $(({}+1))\r", 8000 + i * 10).chars() {
            h.update(Event::Key(ch));
        }
    }
    wait(&mut h, |h| {
        h.tabs
            .iter()
            .enumerate()
            .all(|(i, t)| screen(t).contains(&(8011 + i * 10).to_string()))
    });
    let switch = Instant::now();
    for _ in 0..100 {
        h.step(false);
        paint(&mut h, 960, 560);
    }
    println!("100 switches with paint {:?}", switch.elapsed());
    while h.tabs.len() > 1 {
        h.close(Close::Tab(1));
    }
    let echo = Instant::now();
    h.update(Event::Key('Z'));
    wait(&mut h, |h| screen(&h.tabs[0]).contains('Z'));
    paint(&mut h, 960, 560);
    println!("echo and paint {:?}", echo.elapsed());
    let settled = usage().1;
    for i in 1..=100 {
        h.open(PROFILES[0]);
        paint(&mut h, 480, 320);
        paint(&mut h, 960, 560);
        for ch in "echo pending\r".chars() {
            h.update(Event::Key(ch));
        }
        h.update(Event::Tick);
        h.request(Close::Tab(1));
        h.update(Event::Key('y'));
        assert_eq!(h.tabs.len(), 1);
        assert_eq!(usage().1, settled);
        if i % 10 == 0 {
            println!("cycle={i} rss_kib_fd={:?}", usage());
        }
    }
    println!("total {:?}", start.elapsed());
}
#[test]
#[ignore = "requires a Wayland compositor"]
fn wayland() {
    struct Smoke(Host, usize, usize);
    impl App for Smoke {
        fn on_ready(&mut self) -> bool {
            self.0.on_ready()
        }
        fn view(&mut self, c: &mut Canvas, t: &Theme) {
            self.0.view(c, t);
            self.2 += 1;
        }
        fn poll_timeout_ms(&self) -> u64 {
            1
        }
        fn update(&mut self, e: Event) -> bool {
            let dirty = self.0.update(e);
            if e != Event::Tick {
                return dirty;
            }
            self.1 += 1;
            match self.1 {
                5 => {
                    for ch in "echo $((71+25))\r".chars() {
                        self.0.update(Event::Key(ch));
                    }
                }
                80 => {
                    self.0.update(Event::mouse_down(270, 15, 0));
                    assert!(self.0.menu.is_some())
                }
                120 => {
                    self.0.update(Event::mouse_down(120, 88, 0));
                    assert_eq!(self.0.tabs[1].profile.id, "chronos")
                }
                180 => {
                    self.0.desktop_shortcut(DesktopShortcut::NewTab);
                    assert_eq!(self.0.tabs.len(), 2);
                    self.0.step(true);
                    self.0.settings.light = Some(true);
                }
                240 => {
                    assert!(screen(&self.0.tabs[0]).contains("96"));
                    self.0.open(PROFILES[0]);
                }
                320 => {
                    assert_eq!(self.0.tabs.len(), 3);
                    assert!(self.2 >= 5);
                    println!("frames={}", self.2);
                    request_close()
                }
                _ => return dirty,
            }
            true
        }
    }
    sunlight_ui::wayland::run(&mut Smoke(Host::new(Settings::default()), 0, 0), config()).unwrap()
}
#[test]
fn overflow_and_menu() {
    let mut h = Host::new(Settings::default());
    for _ in 0..8 {
        h.tabs.push(Tab {
            number: h.tabs.len() + 1,
            profile: PROFILES[0],
            console: None,
            pane: Pane::End(String::new()),
        })
    }
    h.select(7);
    for w in [320, 480, 640, 960, 1280] {
        paint(&mut h, w, 300);
        let s = chrome::Strip::new(w, 8, 7);
        assert!(s
            .tabs()
            .any(|(i, r, close)| i == 7 && close.right() <= r.right()));
        assert!(s.menu.right() < s.controls.minimize.x);
        for _ in 0..20 {
            h.update(Event::mouse_down(s.menu.x + 1, 12, 0));
            assert!(h.menu.is_some());
            h.update(Event::key_press(1, true, false, false, false, false));
            assert!(h.menu.is_none());
        }
    }
}

#[test]
fn simultaneous_guests_and_termination() {
    let mut h = Host::new(Settings::default());
    h.open(PROFILES[2]);
    h.open(PROFILES[2]);
    assert_eq!(h.tabs.len(), 2);
    for _ in 0..4000 {
        h.update(Event::Tick);
    }
    let character = |t: &Tab| {
        let Pane::Guest(view) = &t.pane else {
            panic!("Navigator unavailable")
        };
        view.session().unwrap().display().cell(41, 3)
    };
    let initial = character(&h.tabs[0]);
    assert_eq!(initial, character(&h.tabs[1]));
    h.update(Event::key_press(0x50, true, false, false, false, false));
    for _ in 0..400 {
        h.update(Event::Tick);
    }
    assert_ne!(initial, character(&h.tabs[1]));
    assert_eq!(initial, character(&h.tabs[0]));
    h.step(false);
    h.request(Close::Tab(1));
    h.update(Event::Key('y'));
    assert_eq!(initial, character(&h.tabs[0]));
    h.open(PROFILES[1]);
    for _ in 0..200 {
        h.update(Event::Tick);
    }
    for ch in "exit".chars() {
        h.update(Event::Key(ch));
    }
    h.update(Event::key_press(28, true, false, false, false, false));
    for _ in 0..1000 {
        h.update(Event::Tick);
    }
    assert!(matches!(h.tabs[1].pane, Pane::End(_)));
}

#[test]
#[ignore = "requires the isolated, running SUNTERM-02 VM"]
fn ssh_stream() {
    // Exercise OpenSSH as an ordinary hosted PTY application. No SSH
    // profile, credentials or separate protocol implementation in Terminal.
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let mut h = Host::new(Settings::default());
    h.settings.cwd = Some(repo.to_str().unwrap().into());
    h.on_ready();
    let type_line = |h: &mut Host, line: &str| {
        for ch in line.chars().chain(['\r']) {
            h.update(Event::Key(ch));
        }
    };
    type_line(
        &mut h,
        "exec ssh -o BatchMode=yes -F .sunterm-02-vm/ssh/config sunlight-dev",
    );
    wait(&mut h, |h| screen(&h.tabs[0]).contains("user@sunlight:~$"));
    type_line(&mut h, "prompt set sunrise");
    wait(&mut h, |h| screen(&h.tabs[0]).contains("* user@sunlight"));
    for ch in "pd".chars() {
        h.update(Event::Key(ch));
    }
    h.update(Event::key_press(0x4b, true, false, false, false, false));
    type_line(&mut h, "w");
    wait(&mut h, |h| screen(&h.tabs[0]).contains("/home/user"));
    h.update(Event::key_press(0x48, true, false, false, false, false));
    type_line(&mut h, "");
    wait(&mut h, |h| {
        screen(&h.tabs[0]).matches("/home/user").count() == 2
    });
    let mut pixels = vec![0; 960 * 560];
    h.view(
        &mut Canvas::new(&mut pixels, 960, 960, 560),
        &Theme::sunlight_dark(),
    );
    let mut ppm = b"P6\n960 560\n255\n".to_vec();
    for pixel in pixels {
        ppm.extend_from_slice(&pixel.to_be_bytes()[1..]);
    }
    fs::write(repo.join("target/sunterm02/ssh.ppm"), ppm).unwrap();
    type_line(&mut h, "exit");
    wait(&mut h, |h| matches!(h.tabs[0].pane, Pane::End(_)));
}

#[test]
fn pty_titles_are_per_tab() {
    let mut h = Host::new(Settings::default());
    for i in 0..2 {
        h.open(PROFILES[0]);
        assert_eq!(h.tabs[i].title(), "Sunlight Shell");
        let Pane::Shell { term, .. } = &mut h.tabs[i].pane else {
            panic!()
        };
        term.submit(b"printf '\\033]0;custom title\\007'\r")
            .unwrap();
        wait(&mut h, |h| h.tabs[i].title() == "custom title");
    }
    assert_eq!(h.tab_label(0, 160), "custom title");
    assert_eq!(h.tab_label(1, 160), "custom title 2");
    assert_eq!(h.tabs[1].title(), "custom title");
    paint(&mut h, 420, 280);
}

#[test]
fn wide_title_boundary() {
    let unit = sun_font::measure_text("0", FontRole::UiSmall).w;
    assert_eq!(clipped_title("0界x", 1, 2 * unit), "0");
    assert_eq!(clipped_title("0界x", 1, 3 * unit), "0界");
}

#[test]
fn prism_profile_builtins_child_interrupt_and_exit() {
    let mut h = Host::new(Settings::default());
    h.on_ready();
    h.menu = Some(1);
    h.update(Event::Key('\r'));
    assert_eq!(h.tabs[1].profile.kind, Kind::Windows);
    let Pane::Shell { term, view, .. } = &h.tabs[1].pane else {
        panic!("missing console")
    };
    assert!(matches!(
        term.backend(),
        crate::transport::Transport::Console(_)
    ));
    assert_eq!(view.palette, Some(moonlight().ansi));
    let send = |h: &mut Host, s: &str| {
        for c in s.chars().chain(['\r']) {
            h.update(Event::Key(c));
        }
    };
    wait(&mut h, |h| screen(&h.tabs[1]).contains("> "));
    send(&mut h, "echo hello");
    wait(&mut h, |h| screen(&h.tabs[1]).matches("hello").count() == 2);
    send(&mut h, "cd /tmp");
    wait(&mut h, |h| screen(&h.tabs[1]).contains("/tmp +"));
    send(&mut h, "help");
    wait(&mut h, |h| screen(&h.tabs[1]).contains("set NAME=value"));
    send(&mut h, "pwd");
    send(&mut h, "set FOO=bar");
    send(&mut h, "set");
    wait(&mut h, |h| {
        screen(&h.tabs[1]).matches("FOO=bar").count() == 2
    });
    send(&mut h, "/bin/sh -c 'exit 23'");
    wait(&mut h, |h| screen(&h.tabs[1]).contains("!23"));
    send(&mut h, "/bin/sh -c 'echo running-$FOO; exec sleep 30'");
    wait(&mut h, |h| screen(&h.tabs[1]).contains("running-bar"));
    h.update(Event::key_press(0x2e, true, false, true, false, false));
    wait(&mut h, |h| screen(&h.tabs[1]).contains("!130"));
    send(&mut h, "echo resumed");
    wait(&mut h, |h| {
        screen(&h.tabs[1]).matches("resumed").count() == 2
    });
    assert!(h.poll_timeout_ms() > 0);
    h.select(0);
    h.select(1);
    assert!(screen(&h.tabs[1]).contains("!130"));
    let Pane::Shell { term, .. } = &h.tabs[1].pane else {
        panic!()
    };
    let grid = term.core();
    for row in 0..grid.rows {
        let text = (0..grid.cols)
            .map(|col| grid.cell(row, col).ch)
            .collect::<String>();
        if !text.trim().is_empty() {
            println!("{}", text.trim_end())
        }
    }
    send(&mut h, "exit 7");
    wait(
        &mut h,
        |h| matches!(&h.tabs[1].pane,Pane::End(msg) if msg=="Process exited with status 7"),
    );
}

#[test]
fn prism_m1_tab() {
    use crate::transport::Transport;
    let mut h = Host::new(Settings {
        pixels: None,
        ..Settings::default()
    });
    h.on_ready();
    paint(&mut h, 4 + 9 * 120, 560);
    h.open(MENU[1]);
    let grid = |h: &Host| {
        let Pane::Shell { term, view, .. } = &h.tabs[1].pane else {
            panic!()
        };
        assert_eq!(view.palette.unwrap()[0], 0xff0b1533);
        let g = term.core();
        let Transport::Console(b) = term.backend() else {
            panic!()
        };
        let cells = (0..g.rows)
            .flat_map(|r| (0..g.cols).map(move |c| g.cell(r, c)))
            .collect::<Vec<_>>();
        (cells, g.cursor(), b.worker_id(), g.history_lines(), g.cols)
    };
    wait(&mut h, |h| screen(&h.tabs[1]).contains("> "));
    assert_eq!(h.tabs[1].title(), "Prism Shell");
    assert_eq!(h.tabs[1].title_revision(), 1);
    for c in "echo marker\r".chars() {
        h.update(Event::Key(c));
    }
    wait(&mut h, |h| screen(&h.tabs[1]).matches("> ").count() == 2);
    let before = grid(&h);
    assert_eq!(
        before.0[before.4..before.4 + 6]
            .iter()
            .map(|c| c.ch)
            .collect::<String>(),
        "marker"
    );
    for down in [true, false] {
        h.update(Event::key_press(0x2e, down, false, true, false, false));
    }
    wait(&mut h, |h| {
        let Pane::Shell { term, .. } = &h.tabs[1].pane else {
            panic!()
        };
        matches!(term.backend(), Transport::Console(b) if b.interrupts()==1)
    });
    assert_eq!(grid(&h), before);
    for cols in [112, 132, 160] {
        paint(&mut h, 4 + 9 * cols, 560);
        wait(&mut h, |h| {
            let Pane::Shell { term, .. } = &h.tabs[1].pane else {
                panic!()
            };
            matches!(term.backend(),Transport::Console(b) if b.prompt_width()==cols as u16)
        });
        let (cells, (row, col), _, _, width) = grid(&h);
        assert_eq!(width, cols as usize);
        assert_eq!(row, 2);
        assert!(col >= 2 && col < width);
        assert_eq!(cells[row * width + col - 2].ch, '>');
        assert_eq!(&cells[width..width + 6], &before.0[before.4..before.4 + 6]);
    }
    for c in "echo history\r".repeat(36).chars() {
        h.update(Event::Key(c));
    }
    wait(&mut h, |h| {
        let Pane::Shell { term, .. } = &h.tabs[1].pane else {
            panic!()
        };
        let g = term.core();
        g.history_lines() + g.cursor().0 as u64 == 74
            && screen(&h.tabs[1]).trim_end().ends_with('>')
    });
    let history = |h: &Host| {
        let Pane::Shell { term, .. } = &h.tabs[1].pane else {
            panic!()
        };
        let g = term.core();
        (1..=g.scrollback_len())
            .rev()
            .flat_map(|offset| (0..g.cols).map(move |col| g.viewport_cell(0, col, offset)))
            .collect::<Vec<_>>()
    };
    let saved_history = history(&h);
    assert!(!saved_history.is_empty());
    let saved = grid(&h);
    assert!(saved.3 > 0);
    h.desktop_shortcut(DesktopShortcut::CloseTab);
    assert_eq!(h.tabs.len(), 1);
    h.desktop_shortcut(DesktopShortcut::ReopenTab);
    assert_eq!(grid(&h), saved);
    assert_eq!(history(&h), saved_history);
    println!(
        "Prism worker={:?} scrollback={} cells cols=112,132,160",
        saved.2,
        saved_history.len()
    );
    for c in "exit 7\r".chars() {
        h.update(Event::Key(c));
    }
    wait(
        &mut h,
        |h| matches!(&h.tabs[1].pane,Pane::End(msg) if msg=="Process exited with status 7"),
    );
}

#[test]
fn prism_m1_last_tab_keeps_live_child() {
    let mut h = Host::new(Settings {
        pixels: None,
        ..Settings::default()
    });
    h.open(MENU[1]);
    wait(&mut h, |h| screen(&h.tabs[0]).contains("> "));
    for c in "/bin/sh -c 'echo start-$$; read reply; echo end-$$'\r".chars() {
        h.update(Event::Key(c));
    }
    let pid = |h: &Host, prefix: &str| {
        let text = screen(&h.tabs[0]);
        text.split_whitespace()
            .find_map(|s| s.strip_prefix(prefix)?.parse::<u32>().ok())
    };
    wait(&mut h, |h| pid(h, "start-").is_some());
    let before = pid(&h, "start-").unwrap();
    h.desktop_shortcut(DesktopShortcut::CloseTab);
    assert!(h.tabs.is_empty());
    h.update(Event::Tick);
    paint(&mut h, 960, 560);
    h.desktop_shortcut(DesktopShortcut::ReopenTab);
    h.update(Event::Key('\n'));
    wait(&mut h, |h| pid(h, "end-").is_some());
    assert_eq!(pid(&h, "end-"), Some(before));
    println!("Prism foreground child PID before={before} after={before}");
}
