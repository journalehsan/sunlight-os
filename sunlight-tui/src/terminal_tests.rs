use super::{
    columns::{columns, Layout},
    formatting::*,
    glyphs::Glyph,
    output::*,
    theme::Role,
    width::*,
};
use core::fmt::Write;
use std::{format, string::ToString, vec::Vec};
fn profile(depth: Depth) -> Output {
    Output::resolve(ColorMode::Auto, true, 97, depth, false)
}

#[test]
fn palette_and_resets() {
    for (depth, expected) in [
        (Depth::Rgb, "38;2;255;182;56"),
        (Depth::Indexed, "38;5;221"),
        (Depth::Ansi, "93"),
        (Depth::Mono, "1"),
    ] {
        assert_eq!(
            format!("{}!", profile(depth).style(Role::Accent, "a")),
            format!("\x1b[{expected}ma\x1b[0m!")
        );
    }
    assert_eq!(
        format!("{}", profile(Depth::Plain).style(Role::Accent, "a")),
        "a"
    );
}
#[test]
fn pipe_and_stderr_are_independent() {
    let auto = ColorMode::parse("--color=auto").unwrap();
    let stdout = Output::resolve(auto, false, 12, Depth::Rgb, false);
    assert_eq!(
        format!("{}", stdout.style(Role::Directory, "one\n")),
        "one\n"
    );
    assert_eq!(stdout.columns, 80);
    assert_eq!(profile(Depth::Ansi).depth, Depth::Ansi);
    assert_eq!(
        Output::resolve(auto, true, 30, Depth::Rgb, true).depth,
        Depth::Plain
    );
    assert_eq!(
        Output::resolve(
            ColorMode::parse("--color=always").unwrap(),
            false,
            0,
            Depth::Plain,
            true
        )
        .depth,
        Depth::Ansi
    );
    assert_eq!(
        Output::resolve(
            ColorMode::parse("--color=never").unwrap(),
            true,
            0,
            Depth::Rgb,
            false
        )
        .depth,
        Depth::Plain
    );
    assert!(ColorMode::parse("--color=wrong").is_none());
}
#[test]
fn unicode_fields() {
    assert_eq!(cells(""), 0);
    assert_eq!(cells("e\u{301}界"), 3);
    assert_eq!(prefix("e\u{301}界", 2), "e\u{301}");
    assert_eq!(prefix("界", 1), "");
    assert_eq!(prefix("👩‍💻!", 2), "👩‍💻");
    assert_eq!(Field("界ab", 3, Align::Left, "…").to_string(), "界…");
    assert_eq!(Field("abc", 0, Align::Right, "…").to_string(), "");
    assert_eq!(Field("7", 4, Align::Right, "").to_string(), "   7");
    assert_eq!(Field("é", 3, Align::Center, "").to_string(), " é ");
    assert_eq!(
        Field("abcd", 2, Align::Left, Glyph::Ellipsis.get(false)).to_string(),
        ".."
    );
}
#[test]
fn text_capacity_and_recovery() {
    let mut text = Text::<4>::new();
    text.write_str("a界").unwrap();
    assert!(text.write_str("b").is_err());
    text.pop();
    assert_eq!(text.as_str(), "a");
    text.clear();
    text.pop();
    assert_eq!(text.as_str(), "");
}
#[test]
fn units_and_time() {
    for (bytes, label) in [
        (0, "0 B"),
        (1024, "1 KiB"),
        (1572864, "1.5 MiB"),
        (u64::MAX, "15.9 EiB"),
    ] {
        assert_eq!(Bytes(Some(bytes)).to_string(), label);
    }
    assert_eq!(Bytes(None).to_string(), "N/A");
    assert_eq!(Duration(Some(0)).to_string(), "00:00:00");
    assert_eq!(Duration(Some(90060)).to_string(), "1d 01:01");
    assert_eq!(Percent(Some(9999)).to_string(), "99.9%");
    assert_eq!(Percent(None).to_string(), "N/A");
}
#[test]
fn responsive_columns() {
    assert_eq!(columns(0, 2, 12, [5, 6].into_iter()), (0, 1));
    assert_eq!(columns(20, 2, 12, [5, 6].into_iter()), (1, 1));
    assert_eq!(columns(200, 2, 12, [5, 6].into_iter()), (2, 10));
    assert_eq!(Layout::new(95, 24).split, 0);
    assert_eq!(Layout::new(100, 24).split, 41);
}
#[test]
fn meter_edges() {
    assert_eq!(ratio(Some(0), Some(0)), None);
    assert_eq!(ratio(Some(2), Some(1)), None);
    assert_eq!(ratio(Some(u64::MAX), Some(u64::MAX)), Some(10000));
    for (basis, width, expected) in [
        (0, 4, "----"),
        (1, 4, "#---"),
        (5000, 4, "##--"),
        (10000, 4, "####"),
        (65535, 4, "####"),
        (9000, 0, ""),
    ] {
        assert_eq!(Meter(basis, width, false).to_string(), expected);
    }
}
#[test]
fn partial_flush_preserves_only_unsent_tail() {
    let mut bytes = Vec::new();
    let mut stall = true;
    let mut stream = Buffered::<_, 4>::new(|chunk| {
        if bytes.len() == 2 && stall {
            stall = false;
            return Ok(0);
        }
        let count = chunk.len().min(2);
        bytes.extend_from_slice(&chunk[..count]);
        Ok(count)
    });
    stream.write_str("a界").unwrap();
    assert!(stream.flush().is_err());
    stream.flush().unwrap();
    stream.flush().unwrap();
    assert_eq!((stream.writes, stream.sent), (3, 4));
    assert_eq!(bytes, "a界".as_bytes());
}
#[cfg(feature = "ratatui")]
#[test]
fn segments_require_conservation() {
    use super::{
        ratatui::{buffer::Buffer, layout::Rect, style::Color},
        widgets::{Screen, PALETTES},
    };
    let mut buffer = Buffer::empty(Rect::new(0, 0, 4, 1));
    let mut screen = Screen {
        buffer: &mut buffer,
        colors: PALETTES[0],
        unicode: false,
    };
    screen.right(0, 0, 0, "1", Color::Red);
    screen.segments(0, 0, 4, 2, &[(1, Color::Red)]);
    assert_eq!(screen.buffer[(0, 0)].symbol(), " ");
    screen.segments(0, 0, 4, 4, &[(1, Color::Red), (3, Color::Blue)]);
    assert_eq!(screen.buffer[(0, 0)].fg, Color::Red);
    assert_eq!(screen.buffer[(1, 0)].fg, Color::Blue);
    assert_eq!(screen.buffer[(3, 0)].symbol(), "#");
}

#[cfg(feature = "shaped-grid")]
#[test]
fn panel_ink_stays_in_its_cell_rectangle() {
    use super::{framebuffer::Framebuffer, paint_grid, terminal_cell_metrics, TermCell};
    let (cw, ch) = terminal_cell_metrics();
    for sample in ["abcلطفا", "test-سلام", "عربي", "─┌│┘", "\u{e430}\u{e0b0}"] {
        let cells = sample
            .chars()
            .map(|ch| TermCell {
                ch,
                fg: 0xffffff,
                bg: 0,
            })
            .collect::<Vec<_>>();
        let width = cells.len() as u32 * cw;
        let pitch = width + 13;
        let mut pixels = std::vec![0x12345678;(pitch*(ch+8)) as usize];
        let mut fb =
            unsafe { Framebuffer::from_limine(pixels.as_mut_ptr(), width + 8, ch + 8, pitch * 4) };
        paint_grid(&mut fb, 4, 4, cells.len(), 1, 1, &cells, (1, 0), true);
        for (i, &pixel) in pixels.iter().enumerate() {
            let (x, y) = (i as u32 % pitch, i as u32 / pitch);
            assert_eq!(
                pixel != 0x12345678,
                (4..4 + width).contains(&x) && (4..4 + ch).contains(&y),
                "{sample} at {x},{y}"
            );
        }
    }
}
