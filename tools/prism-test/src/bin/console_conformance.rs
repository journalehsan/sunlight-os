use prism_test::{
    conhost::{
        pipe::{ConsoleBackend, Service, CTRL_PRESSED},
        swap_rb, Event, Host, Info,
    },
    grid::CellWidth,
    PollState, TerminalBackend, TerminalCore,
};
use std::{
    fmt::Write,
    process::Command,
    time::{Duration, Instant},
};

fn dump(grid: &TerminalCore, info: Info) -> String {
    let (cols, rows) = info.size;
    let (x, y) = info.cursor;
    assert_eq!(
        (info.size, info.cursor, info.attributes, info.window.1),
        ((80, 25), (14, 5), 7, 0)
    );
    let mut out = format!(
        r#"{{
  "size": [{cols}, {rows}],
  "cursor": [{y}, {x}],
  "attributes": {},
  "window_top": {},
  "rows": [
"#,
        info.attributes, info.window.1
    );
    out.push_str("    ");
    out.push_str(&rows_and_attrs(grid));
    out
}

fn rows_and_attrs(grid: &TerminalCore) -> String {
    let (rows, cols) = (grid.rows, grid.cols);
    let mut out = String::new();
    let mut attrs = Vec::new();
    let palette = core::array::from_fn(|i| i as u32);
    for row in 0..rows {
        if row > 0 {
            out.push_str(if matches!(row, 5 | 10 | 20) {
                ",\n    "
            } else {
                ", "
            });
        }
        let mut line = String::new();
        for col in 0..cols {
            let cell = grid.cell(row, col);
            assert_ne!(cell.ch, '\x03');
            let (fg, bg) = cell.colors(&palette, false);
            let attr = swap_rb((fg | bg << 4) as u8);
            if attr != 7 {
                attrs.push([row, col, attr as usize]);
            }
            if cell.width != CellWidth::Continuation {
                line.push(cell.ch);
                if let Some(mark) = cell.mark {
                    line.push(mark);
                }
            }
        }
        // The reference presents the rectangle relative to its left edge.
        let text = if matches!(row, 10 | 11) {
            line.strip_prefix(' ').unwrap()
        } else {
            &line
        };
        write!(out, "{:?}", text.trim_end_matches(' ')).unwrap();
    }
    writeln!(out, "\n  ],\n  \"attrs\": {attrs:?}\n}}").unwrap();
    out
}

fn client() {
    let pipe = std::cell::RefCell::new(Service::from_stdio().unwrap());
    let mut host = Host::new(80, 25, |bytes| assert!(pipe.borrow_mut().send(bytes))).unwrap();
    assert!(!host.virtual_terminal_processing);
    host.write_console_w("Hello, Sanlight!");
    host.write_console_w("\r\n");
    host.set_console_cursor_position(2, 5).unwrap();
    host.write_console_w("αβγ 中文 😀");
    assert_eq!(host.get_console_screen_buffer_info().cursor, (13, 5));
    for col in [6, 8, 11] {
        assert_eq!(host.screen().cell(5, col).width, CellWidth::Wide);
        assert_eq!(
            host.screen().cell(5, col + 1).width,
            CellWidth::Continuation
        );
    }
    host.set_console_text_attribute(0x1e);
    host.write_console_w("X");
    host.set_console_text_attribute(7);
    let before = host.get_console_screen_buffer_info();
    assert_eq!(
        host.write_console_output_w(1, 10, 2, &[('A', 10), ('B', 11), ('C', 12), ('D', 13)]),
        Ok(4)
    );
    assert_eq!(host.get_console_screen_buffer_info(), before);
    let snapshot = dump(host.screen(), host.get_console_screen_buffer_info());
    std::fs::write("target/dump.json", &snapshot).unwrap();
    let event = pipe.borrow_mut().next_event(true).unwrap().unwrap();
    host.enqueue(event).unwrap();
    assert_eq!(host.read_console_input_w(), Some(Event::CtrlCEvent));
    assert_eq!(host.read_console_input_w(), None);
    assert_eq!(pipe.borrow_mut().next_event(false).unwrap(), None);
    let after = dump(host.screen(), host.get_console_screen_buffer_info());
    std::fs::write("target/after.json", &after).unwrap();
    assert_eq!(snapshot, after);
    std::process::exit(42);
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--client") {
        return client();
    }
    std::env::set_current_dir(env!("CARGO_MANIFEST_DIR")).unwrap();
    std::fs::create_dir_all("target").unwrap();
    let mut backend = ConsoleBackend::spawn(|pipe| {
        pipe.run_process(Command::new(std::env::current_exe().unwrap()).arg("--client"))
            .unwrap()
    })
    .unwrap();
    let mut grid = TerminalCore::with_unicode_cells(80, 25);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut injected = false;
    loop {
        let (state, _) = backend.poll_grid(&mut grid).unwrap();
        if let PollState::Eof { exit_status } = state {
            assert_eq!(exit_status, 42);
            assert!(injected);
            break;
        }
        if !injected && grid.cell(11, 2).ch == 'D' && grid.cursor() == (5, 14) {
            backend.key_event('\x03', CTRL_PRESSED).unwrap();
            injected = true;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(grid.cursor(), (5, 14));
    let snapshot = std::fs::read_to_string("target/dump.json").unwrap();
    assert!(snapshot.ends_with(&rows_and_attrs(&grid)));
    for path in ["target/dump.json", "target/after.json"] {
        assert!(Command::new("cmp")
            .args(["golden/dump.json", path])
            .status()
            .unwrap()
            .success());
    }
    println!("cmp before/after Ctrl+C: 0, interrupts=1, Eof exit_status=42");
}
