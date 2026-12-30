//! Per-session console service. Only the service owns the screen and input editor.
//! Prism uses cell records. Stream clients retain their existing byte interface.
use alloc::{collections::VecDeque, format, string::String};
use sunlight_tui::width::cells;
use sunlight_ui_terminal::{osc::OscParser, Error, Size, TerminalCore};
#[path = "conhost/cells.rs"]
mod cells;
#[path = "conhost/pipe.rs"]
pub mod pipe;
#[cfg(test)]
mod tests;

pub const MAX_SCREEN_BYTES: usize = 3_200_000;
pub fn validate(cols: u16, rows: u16) -> Result<(), Error> {
    if !Size::new(cols, rows, 0, 0).is_valid()
        || TerminalCore::storage_required(cols, rows) > MAX_SCREEN_BYTES
    {
        return Err(Error::Resize);
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Key(char),
    Physical(sunlight_ui_terminal::PhysicalKey),
    CtrlCEvent,
    Resize(u16, u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub size: (u16, u16),
    pub cursor: (u16, u16),
    pub attributes: u8,
    pub window: (u16, u16, u16, u16),
}
#[derive(Debug, PartialEq)]
pub enum Read {
    Text(String),
    CtrlCEvent,
    Pending,
}

/// Windows stores blue in bit zero and red in bit two. The inverse is identical.
pub fn swap_rb(n: u8) -> u8 {
    (n & 0xaa) | ((n & 0x11) << 2) | ((n & 0x44) >> 2)
}
pub struct Host<W> {
    grid: TerminalCore,
    output: W,
    cell_output: bool,
    prompt_start: u64,
    attributes: u8,
    osc: OscParser,
    queue: VecDeque<Event>,
    line: String,
    pub line_mode: bool,
    pub echo: bool,
    pub virtual_terminal_processing: bool,
}

impl<W: FnMut(&[u8])> Host<W> {
    pub fn new(cols: u16, rows: u16, output: W) -> Result<Self, Error> {
        validate(cols, rows)?;
        Ok(Self {
            grid: TerminalCore::with_unicode_cells(cols.into(), rows.into()),
            output,
            cell_output: false,
            prompt_start: 0,
            attributes: 7,
            osc: OscParser::new(),
            queue: VecDeque::new(),
            line: String::new(),
            line_mode: true,
            echo: true,
            virtual_terminal_processing: false,
        })
    }
    pub fn screen(&self) -> &TerminalCore {
        &self.grid
    }
    fn send(&mut self, bytes: &[u8]) {
        self.grid.feed(bytes);
        (self.output)(bytes)
    }
    pub fn start_prism(&mut self) {
        self.cell_output = true;
        self.send_title(b"2;Prism Shell");
    }
    fn send_title(&mut self, body: &[u8]) {
        for &b in b"\x1b]".iter().chain(body).chain(b"\x07") {
            (self.output)(&cells::record(cells::TITLE, b.into()));
        }
    }
    /// A foreground program may supply a title. Keep all other OSC commands
    /// out of the console editor and preserve split sequences across reads.
    pub fn write_child(&mut self, parser: &mut OscParser, text: &str) {
        let mut buf = alloc::vec![0;text.len()+1];
        let mut len = 0;
        parser.feed(text.as_bytes(), &mut buf, &mut len, |plain, body| {
            self.write_console_w(&String::from_utf8_lossy(plain));
            if body.starts_with(b"0;") || body.starts_with(b"2;") {
                self.send_title(body);
            }
        });
        self.write_console_w(&String::from_utf8_lossy(&buf[..len]));
    }
    pub fn begin_prompt(&mut self) {
        self.prompt_start = self.grid.history_lines() + self.grid.cursor().0 as u64;
    }
    pub fn clear_prompt(&mut self) {
        let row = self.grid.cursor().0;
        let wrapped = (self.grid.history_lines() + row as u64)
            .saturating_sub(self.prompt_start)
            .min(row as u64);
        self.grid.clear_console_prompt(wrapped as usize);
        (self.output)(&cells::record(cells::CLEAR_ROW, wrapped as u32));
    }
    pub fn prompt_ready(&mut self) {
        self.write_console_w(&self.line.clone());
        (self.output)(&cells::record(cells::PROMPT, self.grid.cols as u32));
    }
    pub fn write_console_w(&mut self, text: &str) {
        if self.cell_output {
            let mut buf = [0; 1000];
            let mut used = 0;
            for ch in text.chars() {
                self.grid.write_console_cell(ch, swap_rb(self.attributes));
                let value = ch as u32 | (u32::from(self.attributes) << 24);
                buf[used..used + 5].copy_from_slice(&cells::record(cells::CELL, value));
                used += 5;
                if used == buf.len() {
                    (self.output)(&buf);
                    used = 0;
                }
            }
            if used != 0 {
                (self.output)(&buf[..used]);
            }
            return;
        }
        if self.virtual_terminal_processing {
            // Strip OSC (including clipboard requests) even across fragmented writes.
            for part in text.as_bytes().chunks(1024) {
                let mut buf = [0; 1025];
                let mut len = 0;
                let (grid, output) = (&mut self.grid, &mut self.output);
                self.osc.feed(part, &mut buf, &mut len, |bytes, _| {
                    grid.feed(bytes);
                    output(bytes)
                });
                self.send(&buf[..len]);
            }
        } else {
            // Share the grid's Unicode, delayed wrap, tab and history semantics.
            let mut start = 0;
            for (i, c) in text.char_indices() {
                if c.is_control() && !matches!(c, '\r' | '\n' | '\t' | '\x08') {
                    self.send(&text.as_bytes()[start..i]);
                    start = i + c.len_utf8();
                }
            }
            self.send(&text.as_bytes()[start..]);
        }
    }
    pub fn set_console_cursor_position(&mut self, x: u16, y: u16) -> Result<(), Error> {
        if x as usize >= self.grid.cols || y as usize >= self.grid.rows {
            return Err(Error::Resize);
        }
        if self.cell_output {
            self.grid.set_console_cursor(x, y);
            (self.output)(&cells::record(
                cells::CURSOR,
                u32::from(x) | (u32::from(y) << 16),
            ));
            return Ok(());
        }
        self.send(format!("\x1b[{};{}H", y + 1, x + 1).as_bytes());
        Ok(())
    }
    pub fn set_console_text_attribute(&mut self, attr: u8) {
        if self.cell_output {
            self.attributes = attr;
            return;
        }
        let a = swap_rb(attr);
        let sgr = |n: u8| 30 + n % 8 + 60 * (n / 8);
        self.send(format!("\x1b[0;{};{}m", sgr(a & 15), 10 + sgr(a >> 4)).as_bytes());
        self.attributes = attr
    }
    pub fn get_console_screen_buffer_info(&self) -> Info {
        let (r, c) = self.grid.cursor();
        let (x, y) = (self.grid.cols as u16, self.grid.rows as u16);
        Info {
            size: (x, y),
            cursor: (c as u16, r as u16),
            attributes: self.attributes,
            window: (0, 0, x - 1, y - 1),
        }
    }
    /// A wide glyph occupies two CHAR_INFO entries. Skip its trailing slot.
    pub fn write_console_output_w(
        &mut self,
        x: u16,
        y: u16,
        width: u16,
        data: &[(char, u8)],
    ) -> Result<usize, Error> {
        let info = self.get_console_screen_buffer_info();
        if width == 0
            || data.len() % usize::from(width) != 0
            || usize::from(x) + usize::from(width) > self.grid.cols
            || usize::from(y) + data.len() / usize::from(width) > self.grid.rows
        {
            return Err(Error::Resize);
        }
        let mut changed = 0;
        let indices = core::array::from_fn(|i| i as u32);
        for (row, line) in data.chunks(width.into()).enumerate() {
            let mut col = 0;
            while col < line.len() {
                let (mut ch, attr) = line[col];
                let mut span = cells(ch.encode_utf8(&mut [0; 4]));
                if ch.is_control() || span == 0 || col + span > line.len() {
                    ch = ' ';
                    span = 1
                }
                let (cx, cy) = (x + col as u16, y + row as u16);
                let old = self.grid.cell(cy.into(), cx.into());
                let a = swap_rb(attr);
                if old.ch != ch
                    || old.mark.is_some()
                    || old.colors(&indices, false) != ((a & 15).into(), (a >> 4).into())
                {
                    self.set_console_cursor_position(cx, cy)?;
                    if self.attributes != attr {
                        self.set_console_text_attribute(attr)
                    }
                    self.write_console_w(ch.encode_utf8(&mut [0; 4]));
                    changed += span;
                }
                col += span;
            }
        }
        if changed != 0 {
            if self.attributes != info.attributes {
                self.set_console_text_attribute(info.attributes)
            }
            self.set_console_cursor_position(info.cursor.0, info.cursor.1)?;
        }
        Ok(changed)
    }
    pub fn enqueue(&mut self, event: Event) -> Result<(), Error> {
        match event {
            Event::Resize(x, y) => {
                validate(x, y)?;
                if self.cell_output {
                    if !self.grid.resize_console(x.into(), y.into()) {
                        return Err(Error::Resize);
                    }
                    (self.output)(&cells::record(
                        cells::RESIZE,
                        u32::from(x) | (u32::from(y) << 16),
                    ));
                } else if !self.grid.resize(x.into(), y.into()) {
                    return Err(Error::Resize);
                }
            }
            Event::CtrlCEvent => {
                self.line.clear();
                self.queue.retain(|e| *e == Event::CtrlCEvent);
                if self.queue.len() >= 8192 {
                    return Err(Error::Backpressure);
                }
                self.queue.push_back(event)
            }
            Event::Key(_) | Event::Physical(_) => {
                if self.queue.len() >= 8192 {
                    return Err(Error::Backpressure);
                }
                self.queue.push_back(event)
            }
        }
        Ok(())
    }
    pub fn read_console_input_w(&mut self) -> Option<Event> {
        self.queue.pop_front()
    }
    pub fn read_console_w(&mut self) -> Read {
        while let Some(event) = self.read_console_input_w() {
            let c = match event {
                Event::CtrlCEvent => {
                    if self.cell_output {
                        (self.output)(&cells::record(cells::INTERRUPT, 0));
                    }
                    return Read::CtrlCEvent;
                }
                Event::Key(c) => c,
                Event::Physical(key) => match editing_char(key) {
                    Some(c) => c,
                    None => continue,
                },
                _ => continue,
            };
            if self.line_mode && matches!(c, '\x08' | '\x7f') {
                if let Some(ch) = self.line.pop() {
                    if self.echo {
                        for _ in 0..cells(ch.encode_utf8(&mut [0; 4])) {
                            self.write_console_w("\x08 \x08")
                        }
                    }
                }
                continue;
            }
            if self.line_mode && matches!(c, '\r' | '\n') {
                if self.echo {
                    self.write_console_w("\r\n")
                }
                return Read::Text(core::mem::take(&mut self.line));
            }
            if self.line.len() < 8192 {
                self.line.push(c);
                if self.echo {
                    self.write_console_w(c.encode_utf8(&mut [0; 4]))
                }
            }
            if !self.line_mode {
                return Read::Text(core::mem::take(&mut self.line));
            }
        }
        Read::Pending
    }
}

/// Only the cooked editor translates physical editing keys.
pub fn editing_char(key: sunlight_ui_terminal::PhysicalKey) -> Option<char> {
    if !key.pressed || key.ctrl || key.alt || key.super_key {
        return None;
    }
    match key.keycode {
        14 => Some('\x08'),
        15 => Some('\t'),
        28 => Some('\r'),
        _ => None,
    }
}
