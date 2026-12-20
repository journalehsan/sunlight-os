//! TOP-01 native ANSI backend: position changed runs, batch SGR and writes,
//! and leave an empty Ratatui diff entirely silent.
use alloc::vec::Vec;
use core::fmt::{self, Write};
use ratatui_core::{
    backend::{Backend, ClearType, WindowSize},
    buffer::Cell,
    layout::{Position, Size},
    style::Color,
};

pub const ENTER: &[u8] = b"\x1b[?1049h\x1b[?25l\x1b[?7l\x1b[0m\x1b[2J\x1b[H";
pub const LEAVE: &[u8] = b"\x1b[0m\x1b[?7h\x1b[?1049l\x1b[?25h";
const BATCH: usize = 16 * 1024;

#[derive(Debug)]
pub struct Io;

impl fmt::Display for Io {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("terminal I/O unavailable")
    }
}
impl core::error::Error for Io {}

pub trait Wire {
    fn write(&mut self, bytes: &[u8]) -> Result<usize, Io>;
    fn window_size(&self) -> Result<WindowSize, Io>;
}

#[derive(Default, Clone, Copy)]
pub struct Receipt {
    pub bytes: usize,
    pub writes: usize,
    pub cells: usize,
    pub draws: usize,
    pub empty: usize,
    pub clears: usize,
}

pub fn write_wire(wire: &mut impl Wire, mut bytes: &[u8], receipt: &mut Receipt) -> Result<(), Io> {
    while !bytes.is_empty() {
        let chunk = &bytes[..bytes.len().min(4096)];
        receipt.writes += 1;
        let count = wire.write(chunk)?;
        if count == 0 || count > chunk.len() {
            return Err(Io);
        }
        receipt.bytes += count;
        bytes = &bytes[count..];
    }
    Ok(())
}

pub struct Pty<W> {
    wire: W,
    output: Vec<u8>,
    pub receipt: Receipt,
    cursor: Position,
    hidden: bool,
}

impl<W: Wire> Pty<W> {
    pub fn new(wire: W) -> Self {
        Self {
            wire,
            output: Vec::with_capacity(BATCH),
            receipt: Receipt::default(),
            cursor: Position::ORIGIN,
            hidden: true,
        }
    }

    fn color(&mut self, color: Color, foreground: bool) {
        let lead = if foreground { 38 } else { 48 };
        match color {
            Color::Rgb(red, green, blue) => {
                let _ = write!(self, "\x1b[{lead};2;{red};{green};{blue}m");
            }
            Color::Indexed(index) => {
                let _ = write!(self, "\x1b[{lead};5;{index}m");
            }
            _ => {
                let offset = match color {
                    Color::Black => 0,
                    Color::Red => 1,
                    Color::Green => 2,
                    Color::Yellow => 3,
                    Color::Blue => 4,
                    Color::Magenta => 5,
                    Color::Cyan => 6,
                    Color::Gray => 7,
                    Color::DarkGray => 60,
                    Color::LightRed => 61,
                    Color::LightGreen => 62,
                    Color::LightYellow => 63,
                    Color::LightBlue => 64,
                    Color::LightMagenta => 65,
                    Color::LightCyan => 66,
                    Color::White => 67,
                    _ => 9,
                };
                let _ = write!(self, "\x1b[{}m", lead - 8 + offset);
            }
        }
    }
}

impl<W> Write for Pty<W> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        self.output.extend_from_slice(value.as_bytes());
        Ok(())
    }
}

impl<W: Wire> Backend for Pty<W> {
    type Error = Io;

    fn draw<'a, I: Iterator<Item = (u16, u16, &'a Cell)>>(&mut self, content: I) -> Result<(), Io> {
        let before = self.receipt.cells;
        let mut next = None;
        let mut style = None;
        for (col, row, cell) in content {
            if self.output.len() > BATCH - 80 {
                self.flush()?;
            }
            if next != Some((col, row)) {
                self.set_cursor_position((col, row))?;
            }
            if style != Some((cell.fg, cell.bg)) {
                self.color(cell.fg, true);
                self.color(cell.bg, false);
                style = Some((cell.fg, cell.bg));
            }
            let symbol = cell.symbol();
            let _ = self.write_str(if symbol.len() <= 4 { symbol } else { "?" });
            next = Some((col + 1, row));
            self.receipt.cells += 1;
        }
        self.receipt.draws += 1;
        self.receipt.empty += usize::from(self.receipt.cells == before);
        Ok(())
    }

    fn hide_cursor(&mut self) -> Result<(), Io> {
        if !self.hidden {
            self.output.extend_from_slice(b"\x1b[?25l");
            self.hidden = true;
        }
        Ok(())
    }

    fn show_cursor(&mut self) -> Result<(), Io> {
        if self.hidden {
            self.output.extend_from_slice(b"\x1b[?25h");
            self.hidden = false;
        }
        Ok(())
    }

    fn get_cursor_position(&mut self) -> Result<Position, Io> {
        Ok(self.cursor)
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> Result<(), Io> {
        let position = position.into();
        let _ = write!(self, "\x1b[{};{}H", position.y + 1, position.x + 1);
        self.cursor = position;
        Ok(())
    }

    fn clear(&mut self) -> Result<(), Io> {
        self.output.extend_from_slice(b"\x1b[0m\x1b[2J\x1b[H");
        self.receipt.clears += 1;
        Ok(())
    }

    fn clear_region(&mut self, region: ClearType) -> Result<(), Io> {
        if region == ClearType::All {
            self.clear()
        } else {
            Err(Io)
        }
    }

    fn size(&self) -> Result<Size, Io> {
        self.window_size_inner().map(|window| window.columns_rows)
    }

    fn window_size(&mut self) -> Result<WindowSize, Io> {
        self.window_size_inner()
    }

    fn flush(&mut self) -> Result<(), Io> {
        write_wire(&mut self.wire, &self.output, &mut self.receipt)?;
        self.output.clear();
        Ok(())
    }
}

impl<W: Wire> Pty<W> {
    fn window_size_inner(&self) -> Result<WindowSize, Io> {
        let mut window = self.wire.window_size()?;
        if window.columns_rows.width == 0 || window.columns_rows.height == 0 {
            return Err(Io);
        }
        window.columns_rows.width = window.columns_rows.width.min(200);
        window.columns_rows.height = window.columns_rows.height.min(70);
        Ok(window)
    }
}
