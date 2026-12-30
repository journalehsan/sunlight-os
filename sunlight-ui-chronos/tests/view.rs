use chronos_core::{CHRONOS_INTERACTIVE_COM, DEFAULT_VGA_PALETTE, VIDEO_SEGMENT};
use sunlight_ui::{Canvas, Color, Event, Rect};
use sunlight_ui_chronos::*;

fn guest(code: &[u8]) -> ChronosView {
    let mut v = ChronosView::default();
    v.attach(Session::new(Runtime::from_com(code).unwrap()));
    v.focus(true);
    v.layout(Rect::new(0, 0, 720, 400));
    v
}
fn tick(v: &mut ChronosView, t: u64) {
    v.session_mut().unwrap().pump(t)
}
fn runtime(v: &ChronosView) -> &Runtime {
    v.session().unwrap().display()
}
fn key(scan: u8) -> Event {
    Event::key_press(scan, true, false, false, false, false)
}

#[test]
fn clipping_padding_modes_and_invalid_bounds() {
    let mut v = guest(CHRONOS_INTERACTIVE_COM);
    v.layout(Rect::new(0, 0, 1600, 900));
    v.scale = Scale::Integer;
    assert_eq!(v.viewport(), Some(Rect::new(80, 50, 1440, 800)));
    v.layout(Rect::new(5, 6, 36, 22));
    v.padding = 1;
    assert_eq!(v.viewport(), Some(Rect::new(6, 8, 34, 18)));
    v.scale = Scale::Original;
    assert_eq!(v.viewport().unwrap().w, 720);
    let mut pixels = [123; 50 * 32];
    v.paint(&mut Canvas::new(&mut pixels, 50, 50, 32), 0, false);
    for (i, p) in pixels.iter().enumerate() {
        assert_eq!(
            *p != 123,
            (5..41).contains(&(i % 50)) && (6..28).contains(&(i / 50))
        );
    }
    for b in [
        Rect::default(),
        Rect::new(0, 0, u32::MAX, 1),
        Rect::new(i32::MAX, 0, 10, 10),
    ] {
        v.layout(b);
        assert!(v.viewport().is_none());
        v.paint(&mut Canvas::new(&mut pixels, 50, 50, 32), 0, true);
    }
}
#[test]
fn blink_box_drawing_and_retained_updates() {
    let mut r = Runtime::from_com(&[0xb4, 0, 0xcd, 0x16, 0xf4]).unwrap();
    for x in 0..2 {
        r.memory.write_u16(VIDEO_SEGMENT, x * 2, 0x9fc4);
    }
    let mut v = ChronosView::default();
    v.attach(Session::new(r));
    v.layout(Rect::new(0, 0, 720, 400));
    tick(&mut v, 0);
    let mut pixels = vec![0; 720 * 400];
    let mut c = Canvas::new(&mut pixels, 720, 720, 400);
    v.paint(&mut c, 0, false);
    let white = Color::rgb(255, 255, 255).0;
    assert!((0..16).any(|y| c.pixels[y * 720..y * 720 + 18].iter().all(|p| *p == white)));
    c.pixels[300] = 123;
    assert!(v.needs_paint(500));
    v.paint(&mut c, 500, true);
    assert_eq!(c.pixels[300], 123);
    for y in 0..16 {
        assert!(c.pixels[y * 720..y * 720 + 18]
            .iter()
            .all(|p| *p == Color::rgb(0, 0, 170).0))
    }
}

#[test]
fn graphics_transition_and_mouse_mapping() {
    // Mode 13h, plot color 4, wait for a key, restore mode 3, exit.
    let mut v = guest(&[
        0xb8, 19, 0, 0xcd, 16, 0xb8, 0, 0xa0, 0x8e, 0xc0, 0x31, 0xff, 0xb0, 4, 0xaa, 0xb4, 0, 0xcd,
        22, 0xb8, 3, 0, 0xcd, 16, 0xb8, 0, 76, 0xcd, 33,
    ]);
    tick(&mut v, 0);
    assert_eq!(v.viewport(), Some(Rect::new(93, 0, 533, 400)));
    let mut pixels = vec![0; 720 * 400];
    let mut c = Canvas::new(&mut pixels, 720, 720, 400);
    v.paint(&mut c, 0, false);
    let p = DEFAULT_VGA_PALETTE[4];
    assert_eq!(c.pixels[93], Color::rgb(p.r, p.g, p.b).0);
    for mode in [
        Scale::Integer,
        Scale::Original,
        Scale::Fit,
        Scale::AdaptiveText,
    ] {
        v.scale = mode;
        let b = v.viewport().unwrap();
        let (_, max_x, _, max_y) = runtime(&v).mouse().ranges();
        v.update(Event::mouse_down(b.x - 1, b.y, 0));
        assert_eq!(runtime(&v).mouse().buttons().bits(), 0);
        v.update(Event::mouse_move(b.x, b.y));
        assert_eq!(runtime(&v).mouse().position(), (0, 0));
        v.update(Event::mouse_down(b.right() - 1, b.bottom() - 1, 0));
        assert_eq!(runtime(&v).mouse().position(), (max_x, max_y));
        assert!(runtime(&v).mouse().captured());
        v.focus(false);
        assert_eq!(runtime(&v).mouse().buttons().bits(), 0);
        v.focus(true);
    }
    v.update(key(28));
    tick(&mut v, 10);
    assert_eq!(runtime(&v).video_mode(), GuestVideoMode::Text80x25Color);
    assert!(matches!(
        runtime(&v).state(),
        GuestState::Exited { code: 0 }
    ));
    v.paint(&mut c, 10, true);
    assert_ne!(c.pixels[93], Color::rgb(p.r, p.g, p.b).0);
}

#[test]
fn keyboard_isolation_and_release() {
    for (scan, ctrl, alt, expected) in [
        (0x48, false, false, 0x4800),
        (0x50, false, false, 0x5000),
        (0x4b, false, false, 0x4b00),
        (0x4d, false, false, 0x4d00),
        (1, false, false, 0x011b),
        (14, false, false, 0x0e08),
        (15, false, false, 0x0f09),
        (28, false, false, 0x1c0d),
        (0x44, false, false, 0x4400),
        (0x2e, true, false, 0x2e03),
        (0x2d, false, true, 0x2d00),
    ] {
        let mut a = guest(&[0xb4, 0, 0xcd, 22, 0xf4]);
        let mut b = guest(CHRONOS_INTERACTIVE_COM);
        b.focus(false);
        let e = Event::key_press(scan, true, false, ctrl, alt, false);
        for v in [&mut a, &mut b] {
            v.update(e);
            v.update(Event::key_press(scan, false, false, false, false, false));
        }
        assert_eq!(runtime(&b).queued_key_count(), 0);
        tick(&mut a, 0);
        assert_eq!(runtime(&a).cpu.ax, expected);
        a.update(Event::key_press(0x2a, true, true, false, false, false));
        a.focus(false);
        assert_eq!(runtime(&a).memory.read_u8(0x40, 0x17) & 15, 0);
    }
}

#[test]
fn lifecycle_and_resize() {
    let mut v = ChronosView::default();
    v.layout(Rect::new(0, 0, 820, 450));
    let mut pixels = vec![0; 820 * 450];
    let mut c = Canvas::new(&mut pixels, 820, 820, 450);
    for n in 0..100 {
        let mut other = guest(CHRONOS_INTERACTIVE_COM);
        v.attach(other.detach().unwrap());
        v.focus(true);
        tick(&mut v, 0);
        v.update(Event::Key('X'));
        v.show(false);
        tick(&mut v, 10);
        assert!(!v.needs_paint(1000));
        let retired = runtime(&v).instructions_retired();
        v.show(true);
        assert!(v.needs_paint(20));
        for (i, mode) in [
            Scale::Original,
            Scale::Integer,
            Scale::Fit,
            Scale::AdaptiveText,
        ]
        .into_iter()
        .enumerate()
        {
            v.scale = mode;
            v.layout(Rect::new(0, 0, 410 + n * 4 + i as u32, 250 + n * 2));
            v.paint(&mut c, 30, true);
            assert_eq!(runtime(&v).instructions_retired(), retired);
        }
        v.focus(true);
        v.update(key(1));
        tick(&mut v, 31);
        assert!(v.needs_paint(31));
        assert!(matches!(
            v.detach().unwrap().status(),
            GuestState::Exited { .. }
        ));
    }
}

#[test]
fn mines_receives_the_same_logical_click_at_each_scale() {
    let image = include_bytes!("../../ChronosDosShell.sunapp/Program/TESTS/SUNMINE.EXE");
    for mode in [
        Scale::Original,
        Scale::Integer,
        Scale::Fit,
        Scale::AdaptiveText,
    ] {
        let mut v = ChronosView::default();
        let mut r = Runtime::from_program(image, b"").unwrap();
        r.set_executable_path(b"C:\\SUNMINE.EXE");
        r.set_application_id(b"org.sunlight.chronos.mines");
        v.attach(Session::new(r));
        v.focus(true);
        v.scale = mode;
        v.layout(Rect::new(13, 21, 1641, 968));
        for n in 0..5000 {
            tick(&mut v, n);
            if matches!(runtime(&v).state(), GuestState::YieldedUntilTimer) {
                break;
            }
        }
        let b = v.viewport().unwrap();
        let x = b.x + (b.w * 63 / 160) as i32;
        let y = b.y + (b.h * 7 / 50) as i32;
        assert_eq!(runtime(&v).cell(31, 3).character, 0xdb);
        assert_eq!(runtime(&v).cell(31, 3).attribute, 0x07);
        assert_eq!(runtime(&v).cell(29, 0).attribute, 0x1e);
        v.update(Event::mouse_down(x, y, 1));
        for n in 0..100 {
            tick(&mut v, 5000 + n);
            if runtime(&v).cell(31, 3).character == b'F' {
                break;
            }
        }
        assert_eq!(runtime(&v).mouse().last_state_query(), (2, 31, 3));
        assert_eq!(runtime(&v).cell(31, 3).character, b'F');
        v.update(Event::mouse_up(x, y, 1));
        assert!(!runtime(&v).mouse().captured());
    }
}

#[test]
fn rapid_b800_and_hidden_guest_progress() {
    // ES=B800. Change the character in cell 0 continuously.
    let mut v = guest(&[
        0xb8, 0, 0xb8, 0x8e, 0xc0, 0x31, 0xff, 0x40, 0x26, 0x88, 0x05, 0xeb, 0xfa,
    ]);
    let mut pixels = vec![0; 720 * 400];
    let mut c = Canvas::new(&mut pixels, 720, 720, 400);
    v.show(false);
    for n in 0..500 {
        tick(&mut v, n);
        assert!(!v.needs_paint(n));
    }
    assert_eq!(runtime(&v).instructions_retired(), 500 * 2048);
    v.show(true);
    for n in 500..700 {
        tick(&mut v, n);
        if v.needs_paint(n) {
            v.paint(&mut c, n, true)
        }
    }
    v.paint(&mut c, 700, true);
    let mut reference = vec![0; 720 * 400];
    v.paint(&mut Canvas::new(&mut reference, 720, 720, 400), 700, false);
    assert_eq!(pixels, reference);
    let mut failure = guest(&[0x0f, 0xff]);
    tick(&mut failure, 0);
    assert!(matches!(runtime(&failure).state(), GuestState::Trapped(_)));
    failure.detach();
    assert!(matches!(runtime(&v).state(), GuestState::Running));
}

#[test]
fn focus_switching_releases_both_modifier_sides() {
    let mut panes = [
        guest(CHRONOS_INTERACTIVE_COM),
        guest(CHRONOS_INTERACTIVE_COM),
    ];
    for n in 0..200 {
        let i = n % 2;
        panes[1 - i].focus(false);
        panes[i].focus(true);
        for code in [0x2a, 0x36] {
            let event = Event::key_press(code, true, true, false, false, false);
            for v in &mut panes {
                v.update(event);
            }
        }
        let shifts = |v: &ChronosView| runtime(v).memory.read_u8(0x40, 0x17) & 3;
        assert_eq!(shifts(&panes[1 - i]), 0);
        assert_eq!(shifts(&panes[i]), 3);
    }
}

#[cfg(feature = "bundles")]
#[test]
fn shell_runs_packaged_guests() {
    for command in [b"DN.COM\r".as_slice(), b"TESTS\\SUNMINE.EXE\r"] {
        let mut r = sunlight_ui_chronos::bundles::shell()
            .unwrap()
            .into_runtime();
        r.run_slice(10_000_000);
        for &c in command {
            r.inject_ascii(c);
            r.run_slice(1_000_000);
        }
        let mut text = String::new();
        for _ in 0..100 {
            r.wake_from_timer();
            r.run_slice(100_000);
            text.clear();
            for y in 0..25 {
                for x in 0..80 {
                    text.push(r.cell(x, y).character as char)
                }
                text.push('\n');
            }
            if text.contains("F10 Menu") || text.contains("Left=Reveal") {
                break;
            }
        }
        if command.starts_with(b"DN") {
            assert!(text.contains("F10 Menu"), "{:?} {text}", r.state())
        } else {
            assert!(
                text.contains("SUNLIGHT MINES") && text.contains("Left=Reveal"),
                "{text}"
            );
        }
    }
}
