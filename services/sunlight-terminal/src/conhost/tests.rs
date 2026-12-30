use super::*;
use sunlight_ui_terminal::{Status, Terminal, TerminalBackend, TerminalView};
#[test]
fn fake_client_widget_resize_control_and_exit() {
    let mut backend = pipe::ConsoleBackend::spawn(|mut service| {
        let mut bytes = Vec::new();
        let mut host = Host::new(80, 24, |b| bytes.extend_from_slice(b)).unwrap();
        host.write_console_w("Hello, Sanlight!\r\n");
        host.enqueue(service.next_event(true).unwrap().unwrap())
            .unwrap();
        let info = host.get_console_screen_buffer_info();
        assert_eq!(info.size, (90, 30));
        assert_eq!(info.window, (0, 0, 89, 29));
        host.enqueue(service.next_event(true).unwrap().unwrap())
            .unwrap();
        assert_eq!(host.read_console_w(), Read::CtrlCEvent);
        assert!(service.send(&bytes));
        7
    })
    .unwrap();
    backend.resize(90, 30).unwrap();
    let mut session = Terminal::new(backend, Size::new(90, 30, 0, 0)).unwrap();
    session.interrupt().unwrap();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while session.status() == Status::Running {
        session.pump().unwrap();
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(std::time::Duration::from_millis(2))
    }
    assert_eq!(session.status(), Status::Exited(Some(7)));
    let g = session.core();
    assert_eq!(g.cursor(), (1, 0));
    assert_eq!(
        (0..90)
            .map(|x| g.cell(0, x).ch)
            .collect::<String>()
            .trim_end(),
        "Hello, Sanlight!"
    );
    let mut view = TerminalView::new(None);
    view.layout(sunlight_ui::Rect::new(0, 0, 720, 480));
    let mut pixels = vec![0; 720 * 480];
    view.draw(
        &mut sunlight_ui::Canvas::new(&mut pixels, 720, 720, 480),
        &sunlight_ui::Theme::sunlight_dark(),
        g,
    );
    assert!(pixels
        .chunks(720)
        .take(16)
        .skip(3)
        .any(|row| row[3..100].iter().any(|p| *p != row[300])));
}
#[test]
fn red_rect_only_changes_one_cell() {
    let mut g = TerminalCore::with_unicode_cells(80, 24);
    let mut h = Host::new(80, 24, |b| g.feed(b)).unwrap();
    h.write_console_w("ab\r\ncd");
    h.set_console_cursor_position(0, 0).unwrap();
    h.set_console_text_attribute(4);
    let rect = [('Z', 4), ('b', 7), ('c', 7), ('d', 7)];
    assert_eq!(h.write_console_output_w(0, 0, 2, &rect), Ok(1));
    assert_eq!(h.write_console_output_w(0, 0, 2, &rect), Ok(0));
    assert_eq!(g.cell(0, 0).ch, 'Z');
    let palette = crate::profile::moonlight().ansi;
    assert_eq!(
        g.cell(0, 0).colors(&palette, false),
        (palette[1], palette[0])
    );
    assert_eq!(g.cell(1, 0).ch, 'c');
    assert_eq!(g.cursor(), (0, 0));
}
#[test]
fn bounded_hundred_thousand_lines() {
    let mut h = Host::new(80, 25, |_| {}).unwrap();
    let n = h.grid.allocated_bytes();
    for _ in 0..100_000 {
        h.write_console_w("line\r\n")
    }
    assert_eq!(h.grid.allocated_bytes(), n);
    assert!(n <= MAX_SCREEN_BYTES);
    assert!(h.grid.history_lines() > 99000);
    println!("100000 lines: {n} bytes");
    assert!(validate(512, 256).is_err());
}
#[test]
fn editing_echo_unicode_controls_and_vt() {
    let mut h = Host::new(12, 4, |_| {}).unwrap();
    for c in "ab\x08界\r".chars() {
        h.enqueue(Event::Key(c)).unwrap()
    }
    assert_eq!(h.read_console_w(), Read::Text("a界".into()));
    assert_eq!(h.grid.cell(0, 1).ch, '界');
    h.write_console_w("e\u{301}\tX\x08Y");
    assert_eq!(h.grid.cell(1, 0).mark, Some('\u{301}'));
    assert_eq!(h.grid.cell(1, 8).ch, 'Y');
    h.echo = false;
    h.line_mode = false;
    h.enqueue(Event::Key('z')).unwrap();
    assert_eq!(h.read_console_w(), Read::Text("z".into()));
    assert_eq!(h.grid.cursor(), (1, 9));
    h.virtual_terminal_processing = true;
    h.write_console_w("\x1b]52;c;");
    h.write_console_w("AAAA\x07\x1b[3;1HOK");
    assert_eq!(h.grid.cell(2, 0).ch, 'O');
    assert!(!h.grid.bracketed_paste());
}

#[test]
fn prism_m1_input_records() {
    let backend = pipe::ConsoleBackend::spawn(|mut service| {
        let mut host = Host::new(80, 24, |_| {}).unwrap();
        for ch in "A界\x08\n\t".chars() {
            host.enqueue(service.next_event(true).unwrap().unwrap())
                .unwrap();
            assert_eq!(host.read_console_input_w(), Some(Event::Key(ch)));
        }
        7
    })
    .unwrap();
    let mut view = TerminalView::new(None);
    view.set_focus(true);
    let mut t = Terminal::new(backend, Size::new(80, 24, 0, 0)).unwrap();
    for ch in "A界\x08\n\t".chars() {
        view.update(sunlight_ui::Event::Key(ch), &mut t).unwrap();
    }
    let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while t.status() == Status::Running {
        t.pump().unwrap();
        assert!(std::time::Instant::now() < end);
        std::thread::yield_now();
    }
    assert_eq!(t.status(), Status::Exited(Some(7)));
}

#[test]
fn prism_m1_physical_keys_and_interrupt() {
    use sunlight_ui_terminal::PhysicalKey;
    let mut backend = pipe::ConsoleBackend::spawn(|mut service| {
        let mut host = Host::new(80, 24, |_| {}).unwrap();
        for expected in [
            Event::Key('z'),
            Event::Physical(PhysicalKey {
                keycode: 0x4b,
                extended: true,
                pressed: true,
                ctrl: true,
                shift: true,
                alt: false,
                super_key: false,
            }),
            Event::CtrlCEvent,
            Event::Key('!'),
        ] {
            host.enqueue(service.next_event(true).unwrap().unwrap())
                .unwrap();
            assert_eq!(host.read_console_input_w(), Some(expected));
        }
        7
    })
    .unwrap();
    backend.cells = Some(Default::default());
    let mut t = Terminal::new(backend, Size::new(80, 24, 0, 0)).unwrap();
    let mut view = TerminalView::new(None);
    view.set_focus(true);
    for e in [
        sunlight_ui::Event::Key('z'),
        sunlight_ui::Event::KeyPress {
            keycode: 0x4b,
            extended: true,
            pressed: true,
            ctrl: true,
            shift: true,
            alt: false,
            super_key: false,
        },
        sunlight_ui::Event::key_press(0x2e, true, false, true, false, false),
        sunlight_ui::Event::key_press(0x2e, false, false, true, false, false),
        sunlight_ui::Event::Key('!'),
    ] {
        view.update(e, &mut t).unwrap();
    }
    let end = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while t.status() == Status::Running {
        t.pump().unwrap();
        assert!(std::time::Instant::now() < end);
        std::thread::yield_now();
    }
    assert_eq!(t.status(), Status::Exited(Some(7)));
}

#[test]
fn prism_m1_fragmented_cells_and_titles() {
    let mut wire = Vec::new();
    let mut host = Host::new(160, 24, |b| wire.extend_from_slice(b)).unwrap();
    host.start_prism();
    host.set_console_text_attribute(4);
    host.write_console_w(&"x".repeat(111));
    host.write_console_w("界\u{301}tail\r\n");
    host.enqueue(Event::Resize(112, 24)).unwrap();
    let mut grid = TerminalCore::with_unicode_cells(160, 24);
    let mut decoder = cells::Decoder::default();
    for b in wire {
        decoder.apply(&mut grid, &[b]).unwrap();
    }
    assert_eq!(decoder.osc.title(), Some("Prism Shell"));
    for &b in b"\x1b]0;Second\x1b\\\x1b]52;c;AAAA\x07" {
        decoder
            .apply(&mut grid, &cells::record(cells::TITLE, b.into()))
            .unwrap();
    }
    assert_eq!(decoder.osc.title(), Some("Second"));
    assert_eq!(grid.cols, 112);
    assert_eq!(grid.cursor(), (2, 0));
    assert_eq!(grid.cell(1, 0).ch, '界');
    assert_eq!(grid.cell(1, 0).mark, Some('\u{301}'));
    assert_eq!(grid.cell(1, 5).ch, 'l');
    assert_eq!(
        grid.cell(1, 5)
            .colors(&core::array::from_fn(|i| i as u32), false),
        (1, 0)
    );
}

#[test]
fn prism_m1_child_title_is_session_local() {
    let mut wire = Vec::new();
    let mut host = Host::new(80, 24, |b| wire.extend_from_slice(b)).unwrap();
    host.start_prism();
    let mut parser = OscParser::new();
    host.write_child(&mut parser, "a\x1b]0;child");
    host.write_child(&mut parser, " title\x07b\x1b]52;c;AAAA\x07c");
    let mut grid = TerminalCore::with_unicode_cells(80, 24);
    let mut decoder = cells::Decoder::default();
    decoder.apply(&mut grid, &wire).unwrap();
    assert_eq!(decoder.osc.title(), Some("child title"));
    assert_eq!(decoder.osc.title_revision(), 2);
    assert_eq!(grid.cursor(), (0, 3));
    assert_eq!(
        (0..3).map(|c| grid.cell(0, c).ch).collect::<String>(),
        "abc"
    );
    assert_eq!(cells::Decoder::default().osc.title(), None);
}
