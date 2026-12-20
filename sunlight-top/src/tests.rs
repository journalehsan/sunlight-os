use alloc::vec::Vec;
use core::cell::Cell;
use ratatui_core::{backend::WindowSize, layout::Size, terminal::Terminal};
use sunlight_telemetry::Monitor;

use crate::{
    backend::{write_wire, Io, Pty, Receipt, Wire},
    input::{Decoder, Key},
    view::{Action, View},
};

struct TestWire<'a> {
    size: &'a Cell<Size>,
    limit: usize,
    bytes: Vec<u8>,
}
impl Wire for TestWire<'_> {
    fn write(&mut self, bytes: &[u8]) -> Result<usize, Io> {
        let count = self.limit.min(bytes.len());
        self.bytes.extend_from_slice(&bytes[..count]);
        Ok(count)
    }
    fn window_size(&self) -> Result<WindowSize, Io> {
        Ok(WindowSize {
            columns_rows: self.size.get(),
            pixels: Size::ZERO,
        })
    }
}

#[test]
fn exact_layouts_resize_and_repeat_without_output() {
    let size = Cell::new(Size::new(80, 24));
    let mut terminal = Terminal::new(Pty::new(TestWire {
        size: &size,
        limit: 4096,
        bytes: Vec::new(),
    }))
    .unwrap();
    let mut view = View::default();
    let monitor = Monitor::unavailable();
    for (width, height) in [
        (80, 24),
        (100, 30),
        (120, 40),
        (160, 50),
        (200, 60),
        (200, 70),
        (52, 16),
        (40, 12),
        (1, 1),
    ] {
        size.set(Size::new(width, height));
        let completed = terminal.draw(|frame| view.render(frame, &monitor)).unwrap();
        assert_eq!(
            (completed.area.width, completed.area.height),
            (width, height)
        );
        assert_eq!(
            completed.buffer[(if width >= 52 { 2 } else { 1.min(width - 1) }, 0)].symbol(),
            if width == 1 { " " } else { "S" }
        );
        if width == 40 {
            assert_eq!(completed.buffer[(1, 2)].symbol(), "E");
        }
        let first = terminal.backend().receipt;
        terminal.draw(|frame| view.render(frame, &monitor)).unwrap();
        let repeat = terminal.backend().receipt;
        assert_eq!(first.bytes, repeat.bytes);
        assert_eq!(first.writes, repeat.writes);
        assert_eq!(first.clears, repeat.clears);
        assert_eq!(repeat.empty, first.empty + 1);
    }
}

#[test]
fn short_writes_are_lossless_and_closure_is_reported() {
    let size = Cell::new(Size::new(80, 24));
    let mut wire = TestWire {
        size: &size,
        limit: 7,
        bytes: Vec::new(),
    };
    let data = [b'x'; 8193];
    let mut stats = Receipt::default();
    write_wire(&mut wire, &data, &mut stats).unwrap();
    assert_eq!(wire.bytes, data);
    assert_eq!(stats.bytes, data.len());
    assert_eq!(stats.writes, data.len().div_ceil(7));
    wire.limit = 0;
    assert!(write_wire(&mut wire, b"end", &mut stats).is_err());
}

#[test]
fn fragmented_navigation_and_function_keys_do_not_leak_as_printable_input() {
    let mut decoder = Decoder::default();
    for (bytes, key) in [
        (&b"\x1b[A"[..], Key::Up),
        (b"\x1b[B", Key::Down),
        (b"\x1b[C", Key::Right),
        (b"\x1b[D", Key::Left),
        (b"\x1b[5~", Key::PageUp),
        (b"\x1b[6~", Key::PageDown),
        (b"\x1b[H", Key::Home),
        (b"\x1bOF", Key::End),
        (b"\x1bOP", Key::Function(1)),
        (b"\x1b[13~", Key::Function(3)),
        (b"\x1b[14~", Key::Function(4)),
        (b"\x1b[15~", Key::Function(5)),
        (b"\x1b[17~", Key::Function(6)),
    ] {
        for &byte in &bytes[..bytes.len() - 1] {
            assert_eq!(decoder.push(byte), None);
            assert!(decoder.pending());
        }
        assert_eq!(decoder.push(bytes[bytes.len() - 1]), Some(key));
        assert!(!decoder.pending());
    }
    assert_eq!(decoder.push(27), None);
    assert_eq!(decoder.expire(), Some(Key::Escape));
    assert_eq!(decoder.push(b'q'), Some(Key::Char(b'q')));
    assert_eq!(decoder.push(27), None);
    for &byte in b"[123456789012345678q" {
        assert_eq!(decoder.push(byte), None);
    }
    assert!(!decoder.pending());
}

#[test]
fn pause_manual_refresh_and_resume_are_distinct_actions() {
    let mut view = View::default();
    let monitor = Monitor::unavailable();
    assert!(matches!(
        view.key(Key::Char(b' '), &monitor),
        Action::Redraw
    ));
    assert!(view.paused);
    assert!(matches!(
        view.key(Key::Char(b'R'), &monitor),
        Action::Refresh
    ));
    assert!(view.paused);
    assert!(matches!(
        view.key(Key::Char(b' '), &monitor),
        Action::Resume
    ));
    assert!(!view.paused);
    assert!(matches!(view.key(Key::Char(b'Q'), &monitor), Action::Quit));
}
