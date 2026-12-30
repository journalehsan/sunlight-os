use std::collections::VecDeque;
use sunlight_ui::{Canvas, Event, Rect, Theme};
use sunlight_ui_terminal::*;

#[derive(Default)]
struct Pipe {
    output: VecDeque<u8>,
    input: Vec<u8>,
    blocked: bool,
    closed: bool,
}
impl TerminalSession for Pipe {
    fn status(&self) -> Status {
        if self.closed {
            Status::Closed
        } else {
            Status::Running
        }
    }
    fn write(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        if self.blocked {
            return Ok(0);
        }
        let n = bytes.len().min(2);
        self.input.extend(&bytes[..n]);
        Ok(n)
    }
    fn read(&mut self, out: &mut [u8]) -> Result<usize, Error> {
        let n = out.len().min(self.output.len());
        for (slot, b) in out.iter_mut().zip(self.output.drain(..n)) {
            *slot = b
        }
        Ok(n)
    }
    fn resize(&mut self, _: Size) -> Result<(), Error> {
        if self.blocked {
            Err(Error::Resize)
        } else {
            Ok(())
        }
    }
    fn close(&mut self) -> Result<(), Error> {
        self.closed = true;
        Ok(())
    }
}
fn pair(x: i32, output: &[u8]) -> (TerminalView, Terminal<Pipe>) {
    let mut v = TerminalView::new(None);
    let mut t = Terminal::new(
        Pipe {
            output: output.iter().copied().collect(),
            ..Pipe::default()
        },
        v.layout(Rect::new(x, 0, 184, 84)),
    )
    .unwrap();
    t.pump().unwrap();
    (v, t)
}
#[test]
fn selection_stops_on_native_left_release() {
    let (mut view, mut term) = pair(0, b"left");
    view.update(Event::mouse_down(3, 3, 0), &mut term).unwrap();
    view.update(Event::click(34, 3), &mut term).unwrap();
    let selected = view.selected_text(term.core());
    assert!(selected.starts_with("left"));
    view.update(Event::mouse_move(3, 3), &mut term).unwrap();
    assert_eq!(view.selected_text(term.core()), selected);
}
#[test]
fn routed_keys_selection_and_hidden_output() {
    let (mut a, mut left) = pair(0, b"left");
    let (mut b, mut right) = pair(184, b"right");
    for e in [
        Event::mouse_down(3, 3, 0),
        Event::mouse_move(34, 3),
        Event::mouse_up(34, 3, 0),
    ] {
        a.update(e, &mut left).unwrap();
        b.update(e, &mut right).unwrap();
    }
    assert_eq!(a.selected_text(left.core()), "left");
    assert!(b.selected_text(right.core()).is_empty());
    for e in [
        Event::key_press(0x2e, true, false, true, false, false),
        Event::mouse_down(200, 2, 0),
        Event::key('ش'),
        Event::key('\n'),
        Event::FocusChanged { focused: false },
        Event::key('X'),
    ] {
        a.update(e, &mut left).unwrap();
        b.update(e, &mut right).unwrap();
    }
    for _ in 0..4 {
        left.pump().unwrap();
        right.pump().unwrap();
    }
    assert_eq!(left.backend().input, b"\x03");
    assert_eq!(right.backend().input, "ش\r".as_bytes());
    left.close().unwrap();
    assert_eq!(right.status(), Status::Running);
}
#[test]
fn bounded_and_atomic() {
    let mut t = Terminal::new(
        Pipe {
            blocked: true,
            ..Pipe::default()
        },
        Size::new(80, 24, 0, 0),
    )
    .unwrap();
    t.submit(&[1; INPUT_LIMIT]).unwrap();
    for _ in 0..1000 {
        assert!(!t.pump().unwrap());
        assert_eq!(t.submit(b"X"), Err(Error::Backpressure))
    }
    assert_eq!(t.pending(), INPUT_LIMIT);
    assert_eq!(t.resize(Size::new(20, 10, 0, 0)), Err(Error::Resize));
    assert_eq!(t.core().cols, 80);
    t.close().unwrap();
    assert_eq!(t.pending(), 0);
    assert_eq!(t.submit(b"x"), Err(Error::Closed));
}
#[test]
fn control_keys_and_paste() {
    let (mut view, mut t) = pair(0, b"\x1b[?2004h");
    view.set_focus(true);
    for code in [
        1, 14, 15, 28, 0x47, 0x48, 0x49, 0x4b, 0x4d, 0x4f, 0x50, 0x51, 0x53, 0x3b, 0x3f, 0x58,
    ] {
        view.update(
            Event::key_press(code, true, false, false, false, false),
            &mut t,
        )
        .unwrap();
    }
    view.update(
        Event::key_press(0x1e, true, false, false, true, false),
        &mut t,
    )
    .unwrap();
    t.paste("ok\x1b[201~").unwrap();
    while t.pending() > 0 {
        t.pump().unwrap();
    }
    assert_eq!(t.backend().input,b"\x1b\x7f\t\r\x1b[H\x1b[A\x1b[5~\x1b[D\x1b[C\x1b[F\x1b[B\x1b[6~\x1b[3~\x1bOP\x1b[15~\x1b[24~\x1ba\x1b[200~ok[201~\x1b[201~");
}
#[test]
fn margins_osc_utf8_and_history() {
    let mut g = TerminalCore::with_unicode_cells(12, 4);
    for byte in "A\nB\nC\nD\x1b[2;3r\x1b[3;1H\n\x1b]52;c;Zm9v\x1b\\界e\u{301}سلام".bytes() {
        g.feed(&[byte])
    }
    assert_eq!(
        (g.cell(0, 0).ch, g.cell(1, 0).ch, g.cell(3, 0).ch),
        ('A', 'C', 'D')
    );
    assert_eq!(g.cell(2, 0).ch, '界');
    assert_eq!(g.cell(2, 2).mark, Some('\u{301}'));
    assert_eq!(g.cell(2, 3).ch, 'س');
    assert_eq!(g.scrollback_len(), 0);
    g.feed(b"\x1b[r\x1b[32768A\x1b[999999999B\x1b[;m\xff\x1b[0;0H");
    for i in 0..1000 {
        g.feed(format!("{i:04}\n").as_bytes());
    }
    assert_eq!(g.scrollback_len(), 64);
    let before = g.viewport_cell(0, 3, 64);
    assert!(g.resize(8, 3));
    assert_eq!(g.viewport_cell(0, 3, 64), before);
    for i in 0..300 {
        assert!(g.resize(i % 90 + 1, i % 40 + 1));
        g.feed("界".as_bytes())
    }
}
#[test]
fn viewport_remains_anchored_and_clipped() {
    let text = (0..100).map(|i| format!("{i:03}\n")).collect::<String>();
    let (mut view, mut t) = pair(0, &text.as_bytes()[..396]);
    view.update(Event::mouse_wheel(50, 50, 1), &mut t).unwrap();
    let mut g = TerminalCore::new(20, 4);
    g.feed(&text.as_bytes()[..396]);
    let first = g.viewport_cell(0, 2, view.offset());
    g.feed(b"099\n");
    for theme in [Theme::sunlight_light(), Theme::sunlight_dark()] {
        let mut pixels = vec![0; 200 * 100];
        view.draw(&mut Canvas::new(&mut pixels, 200, 200, 100), &theme, &g);
        assert_eq!(view.offset(), 4);
        assert_eq!(first, g.viewport_cell(0, 2, 4));
        assert_eq!(pixels[184], 0);
        assert_ne!(pixels[0], 0);
    }
}

#[test]
fn palette_cursor_and_both_themes() {
    let (mut v, mut t) = pair(0, b"\x1b[31;44;1;4mX\x1b[0m");
    v.set_focus(true);
    for theme in [Theme::sunlight_light(), Theme::sunlight_dark()] {
        let mut pixels = vec![0; 184 * 84];
        v.draw(
            &mut Canvas::new(&mut pixels, 184, 184, 84),
            &theme,
            t.core(),
        );
        let background = pixels[2 * 184 + 22];
        let cursor = pixels[2 * 184 + 11];
        assert_ne!(cursor, background);
        assert_ne!(pixels[2 * 184 + 2], background);
        v.update(Event::FocusChanged { focused: false }, &mut t)
            .unwrap();
        v.draw(
            &mut Canvas::new(&mut pixels, 184, 184, 84),
            &theme,
            t.core(),
        );
        assert_eq!(pixels[2 * 184 + 11], background);
        v.update(Event::FocusChanged { focused: true }, &mut t)
            .unwrap();
    }
    let mut palette = DARK;
    palette[4] = 0xff123456;
    v.palette = Some(palette);
    let mut pixels = vec![0; 184 * 84];
    v.draw(
        &mut Canvas::new(&mut pixels, 184, 184, 84),
        &Theme::sunlight_light(),
        t.core(),
    );
    assert_eq!(pixels[2 * 184 + 2], 0xff123456);
    assert_eq!(pixels[19 * 184 + 2], DARK[9]);
}

#[test]
fn function_keys_and_partial_writes_are_lossless() {
    let (mut v, mut t) = pair(0, b"");
    v.set_focus(true);
    for code in (0x3b..=0x44).chain([0x57, 0x58]) {
        v.update(
            Event::key_press(code, true, false, false, false, false),
            &mut t,
        )
        .unwrap();
    }
    while t.pending() != 0 {
        t.pump().unwrap();
    }
    assert_eq!(
        t.backend().input,
        b"\x1bOP\x1bOQ\x1bOR\x1bOS\x1b[15~\x1b[17~\x1b[18~\x1b[19~\x1b[20~\x1b[21~\x1b[23~\x1b[24~"
    );
}

#[test]
fn oversized_osc_cannot_write_to_clipboard_or_inject_text() {
    let mut grid = TerminalCore::with_unicode_cells(12, 2);
    grid.feed(b"\x1b]52;c;");
    for _ in 0..1024 {
        grid.feed(b"not-visible")
    }
    grid.feed(b"\x1b");
    grid.feed(b"\\OK");
    assert_eq!(grid.cursor(), (0, 2));
    assert_eq!(grid.cell(0, 0).ch, 'O');
    assert_eq!(grid.scrollback_len(), 0);
}

#[test]
fn segmented_rgb_indexed_and_unicode_cursor() {
    let mut grid = TerminalCore::with_unicode_cells(32, 3);
    for byte in "\x1b[30;48;2;255;228;128m \u{e430} \x1b[38;2;255;228;128;48;5;214m\u{e0b0}\x1b[30m四e\u{301}\x1b[0m> ".bytes(){
        grid.feed(&[byte]);
    }
    assert_eq!(grid.cursor(), (0, 9));
    assert_eq!(grid.cell(0, 3).ch, '\u{e0b0}');
    assert_eq!(grid.cell(0, 7).ch, '>');
    assert_eq!(
        grid.cell(0, 0).colors(&[0; 16], false).1,
        grid.cell(0, 3).colors(&[0; 16], false).0
    );
    assert_ne!(
        grid.cell(0, 0).colors(&[0; 16], false).1,
        grid.cell(0, 3).colors(&[0; 16], false).1
    );
}

#[cfg(feature = "fira")]
#[test]
fn persian_filename_is_shaped_without_rewriting_pty_cells() {
    let filename = "خورشید.txt";
    let font = PilotFont::new(14).unwrap();
    let w = font.columns_px as i32;
    let mut view = TerminalView::new(Some(font));
    let size = view.layout(Rect::new(0, 0, 364, 84));
    let mut term = Terminal::new(
        Pipe {
            output: filename.bytes().collect(),
            ..Pipe::default()
        },
        size,
    )
    .unwrap();
    term.pump().unwrap();
    assert_eq!(term.core().cursor(), (0, filename.chars().count()));
    let render = |view: &mut TerminalView, grid: &TerminalCore| {
        let mut pixels = vec![0; 364 * 84];
        view.draw(
            &mut Canvas::new(&mut pixels, 364, 364, 84),
            &Theme::sunlight_dark(),
            grid,
        );
        pixels
    };
    let actual = render(&mut view, term.core());
    let mut missing = TerminalCore::with_unicode_cells(term.core().cols, term.core().rows);
    missing.feed(b"??????.txt");
    assert_ne!(actual, render(&mut view, &missing));
    for event in [
        Event::mouse_down(3, 4, 0),
        Event::mouse_move(3 + 9 * w, 4),
        Event::mouse_up(3 + 9 * w, 4, 0),
    ] {
        view.update(event, &mut term).unwrap();
    }
    assert_eq!(view.selected_text(term.core()), filename);
}
