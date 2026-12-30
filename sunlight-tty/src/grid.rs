//! 2D character-grid terminal emulator with VT100/ANSI escape support.
//!
//! Maintains a `(cols x rows)` grid of styled characters, plus scrollback
//! history for the normal screen. Feeds bytes through the VT parser,
//! interprets output events, and updates screen state.

use crate::vt100::{Vt100Parser, VtOutput, MAX_PARAMS};
use alloc::vec::Vec;
pub use sunlight_tui::{paint_terminal_symbol, TermCell};

const SCROLLBACK_LINES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    #[cfg(feature = "unicode-cells")]
    pub width: CellWidth,
    #[cfg(feature = "unicode-cells")]
    pub mark: Option<char>,
    fg: CellColor,
    bg: CellColor,
    pub bold: bool,
    pub inverse: bool,
    pub underline: bool,
    // Last cell before a soft break introduced by console reflow.
    panel_wrap: bool,
}

#[cfg(feature = "unicode-cells")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CellWidth {
    #[default]
    Single,
    Wide,
    Continuation,
}

impl Cell {
    const fn blank() -> Self {
        Self {
            ch: ' ',
            #[cfg(feature = "unicode-cells")]
            width: CellWidth::Single,
            #[cfg(feature = "unicode-cells")]
            mark: None,
            fg: CellColor::Ansi(7),
            bg: CellColor::Ansi(0),
            bold: false,
            inverse: false,
            underline: false,
            panel_wrap: false,
        }
    }

    pub fn colors(self, palette: &[u32; 16], cursor: bool) -> (u32, u32) {
        let fg = self.fg.resolve(palette, self.bold);
        let bg = self.bg.resolve(palette, false);
        if self.inverse ^ cursor {
            (bg, fg)
        } else {
            (fg, bg)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CellColor {
    Ansi(u8),
    Rgb(u32),
}

impl CellColor {
    fn resolve(self, palette: &[u32; 16], bold: bool) -> u32 {
        match self {
            Self::Ansi(index) => {
                palette[usize::from(if bold && index < 8 { index + 8 } else { index })]
            }
            Self::Rgb(rgb) => rgb,
        }
    }
}

pub struct TerminalGrid {
    pub cols: usize,
    pub rows: usize,
    main_cells: Vec<Cell>,
    alt_cells: Vec<Cell>,
    scrollback: Vec<Cell>,
    scrollback_head: usize,
    scrollback_count: usize,
    history_lines: u64,
    margins: (usize, usize),
    bracketed_paste: bool,
    term_cells: Vec<TermCell>,
    main_cursor_row: usize,
    main_cursor_col: usize,
    alt_cursor_row: usize,
    alt_cursor_col: usize,
    main_wrap_pending: bool,
    alt_wrap_pending: bool,
    saved_cursor: Option<(usize, usize)>,
    saved_main_cursor: (usize, usize),
    cur_fg: CellColor,
    cur_bg: CellColor,
    cur_bold: bool,
    cur_inverse: bool,
    cur_underline: bool,
    cursor_visible: bool,
    use_alt_screen: bool,
    parser: Vt100Parser,
    utf8: [u8; 4],
    utf8_len: usize,
    utf8_width: usize,
    #[cfg(feature = "unicode-cells")]
    unicode_cells: bool,
}

impl TerminalGrid {
    /// Storage for both screens, the history ring and the paint cache.
    pub fn storage_required(cols: u16, rows: u16) -> usize {
        let n = usize::from(cols) * usize::from(rows);
        (2 * n + SCROLLBACK_LINES * usize::from(cols)) * core::mem::size_of::<Cell>()
            + n * core::mem::size_of::<TermCell>()
    }

    pub fn scrollback_bytes(&self) -> usize {
        self.scrollback.capacity() * core::mem::size_of::<Cell>()
    }

    pub fn allocated_bytes(&self) -> usize {
        (self.main_cells.capacity() + self.alt_cells.capacity() + self.scrollback.capacity())
            * core::mem::size_of::<Cell>()
            + self.term_cells.capacity() * core::mem::size_of::<TermCell>()
    }

    pub fn new(cols: usize, rows: usize) -> Self {
        Self::try_new(cols, rows).expect("terminal grid allocation")
    }

    /// Reserve all screens before publishing an optional panel.
    pub fn try_new(cols: usize, rows: usize) -> Option<Self> {
        let n = cols.checked_mul(rows)?;
        let history = SCROLLBACK_LINES.checked_mul(cols)?;
        let mut main_cells = Vec::new();
        main_cells.try_reserve_exact(n).ok()?;
        main_cells.resize(cols * rows, Cell::blank());

        let mut alt_cells = Vec::new();
        alt_cells.try_reserve_exact(n).ok()?;
        alt_cells.resize(cols * rows, Cell::blank());

        let mut scrollback = Vec::new();
        scrollback.try_reserve_exact(history).ok()?;
        scrollback.resize(SCROLLBACK_LINES * cols, Cell::blank());

        let mut term_cells = Vec::new();
        term_cells.try_reserve_exact(n).ok()?;
        term_cells.resize(
            cols * rows,
            TermCell {
                ch: ' ',
                fg: 0,
                bg: 0,
            },
        );

        Some(Self {
            cols,
            rows,
            main_cells,
            alt_cells,
            scrollback,
            scrollback_head: 0,
            scrollback_count: 0,
            history_lines: 0,
            margins: (0, rows),
            bracketed_paste: false,
            term_cells,
            main_cursor_row: 0,
            main_cursor_col: 0,
            alt_cursor_row: 0,
            alt_cursor_col: 0,
            main_wrap_pending: false,
            alt_wrap_pending: false,
            saved_cursor: None,
            saved_main_cursor: (0, 0),
            cur_fg: CellColor::Ansi(7),
            cur_bg: CellColor::Ansi(0),
            cur_bold: false,
            cur_inverse: false,
            cur_underline: false,
            cursor_visible: true,
            use_alt_screen: false,
            parser: Vt100Parser::new(),
            utf8: [0; 4],
            utf8_len: 0,
            utf8_width: 0,
            #[cfg(feature = "unicode-cells")]
            unicode_cells: false,
        })
    }

    #[cfg(feature = "unicode-cells")]
    pub fn with_unicode_cells(cols: usize, rows: usize) -> Self {
        let mut grid = Self::new(cols, rows);
        grid.unicode_cells = true;
        grid
    }

    /// Direct console writes share the normal cell, wrap and history machinery.
    /// The low and high nibbles are foreground and background palette indices.
    pub fn write_console_cell(&mut self, ch: char, colors: u8) {
        match ch {
            '\r' => self.carriage_return(),
            '\n' => self.newline(),
            '\x08' => self.backspace(),
            '\t' => self.tab(),
            c if c.is_control() => {}
            c => {
                self.cur_fg = CellColor::Ansi(colors & 15);
                self.cur_bg = CellColor::Ansi(colors >> 4);
                self.write_char(c);
            }
        }
    }

    pub fn set_console_cursor(&mut self, x: u16, y: u16) {
        self.set_cursor(y.into(), x.into());
    }

    pub fn clear_console_prompt(&mut self, wrapped_rows: usize) {
        let last = self.cursor().0;
        let first = last.saturating_sub(wrapped_rows);
        for row in first..=last {
            self.set_cursor(row, 0);
            self.clear_line_all();
        }
        self.set_cursor(first, 0);
    }

    /// Console output is sequential. Preserve completed lines through the
    /// cursor, wrapping long rows into the existing bounded history ring.
    pub fn resize_console(&mut self, cols: usize, rows: usize) -> bool {
        if cols == 0 || rows == 0 || self.use_alt_screen {
            return false;
        }
        if self.rows == 0 || self.cols == 0 || (cols == self.cols && rows > self.main_cursor_row) {
            return self.resize(cols, rows);
        }
        let old_cols = self.cols;
        let old_row = self.main_cursor_row;
        let old_col = self.main_cursor_col + usize::from(self.main_wrap_pending);
        let history = self.scrollback_count;
        let mut saved = Vec::new();
        if saved
            .try_reserve_exact((history + old_row + 1) * old_cols)
            .is_err()
        {
            return false;
        }
        for offset in (1..=history).rev() {
            saved.extend((0..old_cols).map(|col| self.viewport_cell(0, col, offset)));
        }
        saved.extend_from_slice(&self.main_cells[..(old_row + 1) * old_cols]);
        if !self.resize(cols, rows) {
            return false;
        }
        self.main_cells.fill(Cell::blank());
        self.scrollback_count = 0;
        self.scrollback_head = 0;
        let mut row = 0;
        let mut next = 0;
        while next <= history + old_row {
            // Reassemble only our own soft breaks, including breaks at the
            // history boundary. Compact in the existing scratch allocation.
            let base = next * old_cols;
            let mut len = 0;
            let mut cursor = 0;
            loop {
                let src = next * old_cols;
                let physical = &saved[src..src + old_cols];
                let used = physical
                    .iter()
                    .rposition(|c| *c != Cell::blank())
                    .map_or(0, |n| n + 1);
                let current = next == history + old_row;
                let take = if current {
                    cursor = len + old_col;
                    used.max(old_col)
                } else {
                    used
                };
                let join = used > 0 && physical[used - 1].panel_wrap && !current;
                if join {
                    saved[src + used - 1].panel_wrap = false;
                }
                saved.copy_within(src..src + take, base + len);
                len += take;
                next += 1;
                if !join {
                    break;
                }
            }
            let i = next - 1;
            let current = i == history + old_row;
            let line = &saved[base..base + len];
            let mut start = 0;
            loop {
                let mut end = (start + cols).min(len);
                #[cfg(feature = "unicode-cells")]
                if end < len && cols > 1 && line[end - 1].width == CellWidth::Wide {
                    end -= 1;
                }
                let (cells, dst) = if i < history {
                    let dst = self.next_history_slot() * cols;
                    self.scrollback[dst..dst + cols].fill(Cell::blank());
                    (&mut self.scrollback, dst)
                } else {
                    (&mut self.main_cells, row * cols)
                };
                #[cfg(not(feature = "unicode-cells"))]
                cells[dst..dst + end - start].copy_from_slice(&line[start..end]);
                #[cfg(feature = "unicode-cells")]
                if cols == 1 && start < len && line[start].width == CellWidth::Wide {
                    cells[dst] = Cell {
                        ch: char::REPLACEMENT_CHARACTER,
                        width: CellWidth::Single,
                        ..line[start]
                    };
                    end += 1;
                } else {
                    cells[dst..dst + end - start].copy_from_slice(&line[start..end]);
                }
                if end < len {
                    cells[dst + (end - start).min(cols) - 1].panel_wrap = true;
                }
                if current && end == len {
                    let col = cursor.saturating_sub(start);
                    self.set_cursor(row, col);
                    self.main_wrap_pending = col >= cols;
                    return true;
                }
                if i >= history {
                    if row + 1 == rows {
                        self.scroll_up();
                    } else {
                        row += 1;
                    }
                }
                if end == len {
                    break;
                }
                start = end;
            }
        }
        true
    }

    pub fn feed(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            if self.utf8_len != 0 {
                if byte & 0xc0 == 0x80 {
                    self.utf8[self.utf8_len] = byte;
                    self.utf8_len += 1;
                    if self.utf8_len == self.utf8_width {
                        let ch = core::str::from_utf8(&self.utf8[..self.utf8_len])
                            .ok()
                            .and_then(|text| text.chars().next())
                            .unwrap_or(char::REPLACEMENT_CHARACTER);
                        self.utf8_len = 0;
                        self.write_char(ch);
                    }
                    continue;
                }
                self.utf8_len = 0;
                self.write_char(char::REPLACEMENT_CHARACTER);
            }
            let output = self.parser.feed(byte);
            self.handle_output(output);
        }
    }

    /// Resize the renderer/model grid while preserving the overlapping visible
    /// cells. Partial old rows are never reinterpreted with the new stride.
    /// Crop or pad history at the new stride. On invalid geometry or failed
    /// reservation, return false without changing contents or dimensions.
    pub fn resize(&mut self, cols: usize, rows: usize) -> bool {
        if cols == 0 || rows == 0 || (cols == self.cols && rows == self.rows) {
            return cols == self.cols && rows == self.rows;
        }
        let Some(cell_count) = cols.checked_mul(rows) else {
            return false;
        };
        let Some(scrollback_count) = SCROLLBACK_LINES.checked_mul(cols) else {
            return false;
        };

        // Reserve before moving any cells so a failed growth leaves the
        // geometry, cursor and contents usable. Keep physical ring slots.
        fn reserve<T>(v: &mut Vec<T>, len: usize) -> bool {
            v.try_reserve_exact(len.saturating_sub(v.len())).is_ok()
        }
        if !reserve(&mut self.main_cells, cell_count)
            || !reserve(&mut self.alt_cells, cell_count)
            || !reserve(&mut self.scrollback, scrollback_count)
            || !reserve(&mut self.term_cells, cell_count)
        {
            return false;
        }
        fn restride(v: &mut Vec<Cell>, old: usize, new: usize, len: usize) {
            let rows = v.len().checked_div(old).unwrap_or(0).min(len / new);
            let overlap = old.min(new);
            v.resize(v.len().max(len), Cell::blank());
            // Move away from unread source rows. Widen from the bottom,
            // narrow from the top, then clear newly exposed cells.
            for i in 0..rows {
                let row = if new > old { rows - 1 - i } else { i };
                let start = row * new;
                v.copy_within(row * old..row * old + overlap, start);
                v[start + overlap..start + new].fill(Cell::blank());
                #[cfg(feature = "unicode-cells")]
                if v[start + overlap - 1].width == CellWidth::Wide {
                    v[start + overlap - 1] = Cell::blank();
                }
            }
            v.truncate(len);
            v[rows * new..].fill(Cell::blank());
            v.shrink_to_fit();
        }
        restride(&mut self.main_cells, self.cols, cols, cell_count);
        restride(&mut self.alt_cells, self.cols, cols, cell_count);
        restride(&mut self.scrollback, self.cols, cols, scrollback_count);
        // The paint cache is fully regenerated by to_term_cells.
        self.term_cells.resize(
            cell_count,
            TermCell {
                ch: ' ',
                fg: 0,
                bg: 0,
            },
        );
        self.term_cells.shrink_to_fit();
        self.margins = (0, rows);
        self.cols = cols;
        self.rows = rows;
        self.main_wrap_pending = false;
        self.alt_wrap_pending = false;
        self.main_cursor_row = self.main_cursor_row.min(rows - 1);
        self.main_cursor_col = self.main_cursor_col.min(cols - 1);
        self.alt_cursor_row = self.alt_cursor_row.min(rows - 1);
        self.alt_cursor_col = self.alt_cursor_col.min(cols - 1);
        self.saved_main_cursor.0 = self.saved_main_cursor.0.min(rows - 1);
        self.saved_main_cursor.1 = self.saved_main_cursor.1.min(cols - 1);
        if let Some((row, col)) = self.saved_cursor {
            self.saved_cursor = Some((row.min(rows - 1), col.min(cols - 1)));
        }
        true
    }

    fn handle_output(&mut self, output: VtOutput) {
        match output {
            VtOutput::Char(byte) => {
                self.utf8_width = match byte {
                    0x20..=0x7e => {
                        self.write_char(char::from(byte));
                        return;
                    }
                    0xc2..=0xdf => 2,
                    0xe0..=0xef => 3,
                    0xf0..=0xf4 => 4,
                    0x80..=0xff => {
                        self.write_char(char::REPLACEMENT_CHARACTER);
                        return;
                    }
                    _ => return,
                };
                self.utf8[0] = byte;
                self.utf8_len = 1;
            }
            VtOutput::MoveCursor { row, col } => self.move_cursor(row, col),
            VtOutput::SetCursor { row, col } => self.set_cursor(row as usize, col as usize),
            VtOutput::ClearScreen { mode } => self.clear_screen_mode(mode),
            VtOutput::ClearLine { mode } => self.clear_line_mode(mode),
            VtOutput::Sgr { params, count } => self.apply_sgr(&params, count),
            VtOutput::DecPrivateMode { mode, enabled } => self.set_private_mode(mode, enabled),
            VtOutput::Margins(top, bottom) => {
                let top = usize::from(top.saturating_sub(1));
                let bottom = if bottom == 0 {
                    self.rows
                } else {
                    usize::from(bottom)
                };
                if top + 1 < bottom && bottom <= self.rows {
                    self.margins = (top, bottom);
                    self.set_cursor(0, 0);
                }
            }
            VtOutput::SaveCursor => self.saved_cursor = Some(self.cursor()),
            VtOutput::RestoreCursor => {
                if let Some((row, col)) = self.saved_cursor {
                    self.set_cursor(row, col);
                }
            }
            VtOutput::CarriageReturn => self.carriage_return(),
            VtOutput::Newline => self.newline(),
            VtOutput::Backspace => self.backspace(),
            VtOutput::Tab => self.tab(),
            VtOutput::Bell | VtOutput::Nothing => {}
        }
    }

    fn active_cells(&self) -> &[Cell] {
        if self.use_alt_screen {
            &self.alt_cells
        } else {
            &self.main_cells
        }
    }

    fn active_cells_mut(&mut self) -> &mut [Cell] {
        if self.use_alt_screen {
            &mut self.alt_cells
        } else {
            &mut self.main_cells
        }
    }

    fn cursor_mut(&mut self) -> (&mut usize, &mut usize) {
        if self.use_alt_screen {
            (&mut self.alt_cursor_row, &mut self.alt_cursor_col)
        } else {
            (&mut self.main_cursor_row, &mut self.main_cursor_col)
        }
    }

    fn write_char(&mut self, ch: char) {
        let wrap_pending = if self.use_alt_screen {
            self.alt_wrap_pending
        } else {
            self.main_wrap_pending
        };
        #[cfg(feature = "unicode-cells")]
        let (ch, width) = if self.unicode_cells && !ch.is_ascii() {
            use unicode_width::UnicodeWidthChar;
            match ch.width() {
                Some(0) => {
                    let (row, col) = self.cursor();
                    if matches!(ch, '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{180b}'..='\u{180f}'
                        | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                        | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
                        | '\u{e0000}'..='\u{e0fff}')
                        || (col == 0 && !wrap_pending)
                        || self.cols == 0
                    {
                        return;
                    }
                    let mut pos = row * self.cols + if wrap_pending { col } else { col - 1 };
                    let cells = self.active_cells_mut();
                    if cells[pos].width == CellWidth::Continuation {
                        pos -= 1;
                    }
                    if cells[pos].ch != ' ' && cells[pos].mark.is_none() {
                        cells[pos].mark = Some(ch);
                    }
                    return;
                }
                Some(2) if self.cols >= 2 => (ch, 2),
                Some(1) => (ch, 1),
                _ => (char::REPLACEMENT_CHARACTER, 1),
            }
        } else {
            (ch, 1)
        };
        #[cfg(not(feature = "unicode-cells"))]
        let width = 1;
        if wrap_pending || (width == 2 && self.cursor().1 + 1 == self.cols) {
            self.newline();
        }
        let (row, col) = self.cursor();
        let cell = Cell {
            ch,
            #[cfg(feature = "unicode-cells")]
            width: if width == 2 {
                CellWidth::Wide
            } else {
                CellWidth::Single
            },
            #[cfg(feature = "unicode-cells")]
            mark: None,
            fg: self.cur_fg,
            bg: self.cur_bg,
            bold: self.cur_bold,
            inverse: self.cur_inverse,
            underline: self.cur_underline,
            panel_wrap: false,
        };
        if row >= self.rows || col >= self.cols {
            return;
        }
        let idx = row * self.cols + col;
        #[cfg(feature = "unicode-cells")]
        if self.unicode_cells {
            let cols = self.cols;
            let line = &mut self.active_cells_mut()[row * cols..(row + 1) * cols];
            erase_cells(line, col, col + width);
            if width == 2 {
                line[col + 1] = Cell {
                    ch: ' ',
                    width: CellWidth::Continuation,
                    ..cell
                };
            }
        }
        if let Some(slot) = self.active_cells_mut().get_mut(idx) {
            *slot = cell;
        }

        let cols = self.cols;
        let (_, cursor_col) = self.cursor_mut();
        if *cursor_col + width < cols {
            *cursor_col += width;
        } else {
            *cursor_col = cols - 1;
            if self.use_alt_screen {
                self.alt_wrap_pending = true;
            } else {
                self.main_wrap_pending = true;
            }
        }
    }

    fn cancel_wrap(&mut self) {
        if self.use_alt_screen {
            self.alt_wrap_pending = false;
        } else {
            self.main_wrap_pending = false;
        }
    }

    fn newline(&mut self) {
        self.cancel_wrap();
        let row = self.cursor().0;
        if row + 1 == self.margins.1 {
            self.scroll_up();
            self.set_cursor(row, 0);
        } else {
            self.set_cursor(row + 1, 0);
        }
    }

    fn carriage_return(&mut self) {
        self.cancel_wrap();
        let (_, cursor_col) = self.cursor_mut();
        *cursor_col = 0;
    }

    fn backspace(&mut self) {
        self.cancel_wrap();
        let (_, cursor_col) = self.cursor_mut();
        *cursor_col = cursor_col.saturating_sub(1);
    }

    fn tab(&mut self) {
        self.cancel_wrap();
        let cols = self.cols;
        let (_, cursor_col) = self.cursor_mut();
        let next = ((*cursor_col / 8) + 1) * 8;
        *cursor_col = next.min(cols.saturating_sub(1));
    }

    fn set_cursor(&mut self, row: usize, col: usize) {
        self.cancel_wrap();
        let rows = self.rows;
        let cols = self.cols;
        let (cursor_row, cursor_col) = self.cursor_mut();
        *cursor_row = row.min(rows.saturating_sub(1));
        *cursor_col = col.min(cols.saturating_sub(1));
    }

    fn move_cursor(&mut self, drow: i16, dcol: i16) {
        let (row, col) = self.cursor();
        let new_row = (row as i32 + i32::from(drow)).max(0) as usize;
        let new_col = (col as i32 + i32::from(dcol)).max(0) as usize;
        self.set_cursor(new_row, new_col);
    }

    pub fn clear_screen(&mut self) {
        for cell in &mut self.main_cells {
            *cell = Cell::blank();
        }
        for cell in &mut self.alt_cells {
            *cell = Cell::blank();
        }
        self.main_cursor_row = 0;
        self.main_cursor_col = 0;
        self.alt_cursor_row = 0;
        self.alt_cursor_col = 0;
        self.main_wrap_pending = false;
        self.alt_wrap_pending = false;
        self.scrollback_head = 0;
        self.scrollback_count = 0;
        self.saved_cursor = None;
        self.saved_main_cursor = (0, 0);
        self.cursor_visible = true;
        self.margins = (0, self.rows);
        self.use_alt_screen = false;
        self.reset_attrs();
        self.margins = (0, self.rows);
        self.bracketed_paste = false;
        self.parser = Vt100Parser::new();
        self.utf8_len = 0;
    }

    fn clear_screen_mode(&mut self, mode: u16) {
        match mode {
            0 => self.clear_from_cursor_to_screen_end(),
            1 => self.clear_from_screen_start_to_cursor(),
            2 | 3 => self.clear_active_screen(),
            _ => self.clear_active_screen(),
        }
    }

    fn clear_active_screen(&mut self) {
        for cell in self.active_cells_mut() {
            *cell = Cell::blank();
        }
        self.set_cursor(0, 0);
    }

    fn clear_from_cursor_to_screen_end(&mut self) {
        let (row, col) = self.cursor();
        let rows = self.rows;
        let cols = self.cols;
        let cells = self.active_cells_mut();
        for r in row..rows {
            let start_col = if r == row { col } else { 0 };
            erase_cells(&mut cells[r * cols..(r + 1) * cols], start_col, cols);
        }
    }

    fn clear_from_screen_start_to_cursor(&mut self) {
        let (row, col) = self.cursor();
        let rows = self.rows;
        let cols = self.cols;
        let cells = self.active_cells_mut();
        for r in 0..=row.min(rows.saturating_sub(1)) {
            let end_col = if r == row { col + 1 } else { cols };
            erase_cells(&mut cells[r * cols..(r + 1) * cols], 0, end_col.min(cols));
        }
    }

    fn clear_line_mode(&mut self, mode: u16) {
        match mode {
            0 => self.clear_line_right(),
            1 => self.clear_line_left(),
            2 => self.clear_line_all(),
            _ => self.clear_line_right(),
        }
    }

    fn clear_line_right(&mut self) {
        let (row, col) = self.cursor();
        if row >= self.rows {
            return;
        }
        let cols = self.cols;
        erase_cells(
            &mut self.active_cells_mut()[row * cols..(row + 1) * cols],
            col.min(cols),
            cols,
        );
    }

    fn clear_line_left(&mut self) {
        let (row, col) = self.cursor();
        if row >= self.rows {
            return;
        }
        let cols = self.cols;
        erase_cells(
            &mut self.active_cells_mut()[row * cols..(row + 1) * cols],
            0,
            (col + 1).min(cols),
        );
    }

    fn clear_line_all(&mut self) {
        let (row, _) = self.cursor();
        if row >= self.rows {
            return;
        }
        let start = row * self.cols;
        let end = start + self.cols;
        for idx in start..end {
            self.active_cells_mut()[idx] = Cell::blank();
        }
    }

    fn apply_sgr(&mut self, params: &[u16; MAX_PARAMS], count: usize) {
        if count == 0 {
            self.reset_attrs();
            return;
        }

        let mut i = 0usize;
        while i < count {
            match params[i] {
                0 => self.reset_attrs(),
                1 => self.cur_bold = true,
                4 => self.cur_underline = true,
                7 => self.cur_inverse = true,
                22 => self.cur_bold = false,
                24 => self.cur_underline = false,
                27 => self.cur_inverse = false,
                30..=37 => self.cur_fg = CellColor::Ansi((params[i] - 30) as u8),
                39 => self.cur_fg = CellColor::Ansi(7),
                40..=47 => self.cur_bg = CellColor::Ansi((params[i] - 40) as u8),
                49 => self.cur_bg = CellColor::Ansi(0),
                90..=97 => self.cur_fg = CellColor::Ansi((params[i] - 90 + 8) as u8),
                100..=107 => self.cur_bg = CellColor::Ansi((params[i] - 100 + 8) as u8),
                38 => {
                    if i + 2 < count && params[i + 1] == 5 {
                        self.cur_fg = map_extended_color(params[i + 2]);
                        i += 2;
                    } else if i + 4 < count && params[i + 1] == 2 {
                        self.cur_fg = rgb(params[i + 2], params[i + 3], params[i + 4]);
                        i += 4;
                    }
                }
                48 => {
                    if i + 2 < count && params[i + 1] == 5 {
                        self.cur_bg = map_extended_color(params[i + 2]);
                        i += 2;
                    } else if i + 4 < count && params[i + 1] == 2 {
                        self.cur_bg = rgb(params[i + 2], params[i + 3], params[i + 4]);
                        i += 4;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }

    fn set_private_mode(&mut self, mode: u16, enabled: bool) {
        match mode {
            2004 => self.bracketed_paste = enabled,
            25 => self.cursor_visible = enabled,
            47 | 1047 | 1049 => {
                if enabled {
                    self.enter_alt_screen();
                } else {
                    self.exit_alt_screen();
                }
            }
            _ => {}
        }
    }

    fn enter_alt_screen(&mut self) {
        if self.use_alt_screen {
            return;
        }
        self.saved_main_cursor = (self.main_cursor_row, self.main_cursor_col);
        self.margins = (0, self.rows);
        self.use_alt_screen = true;
        self.alt_wrap_pending = false;
        self.alt_cursor_row = 0;
        self.alt_cursor_col = 0;
        for cell in &mut self.alt_cells {
            *cell = Cell::blank();
        }
    }

    fn exit_alt_screen(&mut self) {
        if !self.use_alt_screen {
            return;
        }
        self.margins = (0, self.rows);
        self.use_alt_screen = false;
        self.main_cursor_row = self.saved_main_cursor.0.min(self.rows.saturating_sub(1));
        self.main_cursor_col = self.saved_main_cursor.1.min(self.cols.saturating_sub(1));
    }

    /// Return to shell presentation even when a foreground app exited before
    /// it could restore the main screen.
    pub fn finish_foreground_app(&mut self) {
        self.exit_alt_screen();
        self.reset_attrs();
        self.cursor_visible = true;
        self.margins = (0, self.rows);
        self.bracketed_paste = false;
        self.parser = Vt100Parser::new();
        self.utf8_len = 0;
        self.utf8_width = 0;
    }

    pub(crate) fn append_result(&mut self, label: &str, mark: char, color: u32) {
        let (row, col) = self.cursor();
        let target = row.saturating_sub(usize::from(col == 0));
        let line = &self.main_cells[target * self.cols..(target + 1) * self.cols];
        let end = line
            .iter()
            .rposition(|cell| cell.ch != ' ')
            .map_or(0, |pos| pos + 1);
        if end + label.len() + 3 <= self.cols {
            self.set_cursor(target, end + usize::from(end > 0));
        } else if col != 0 {
            self.newline();
        }
        self.cur_fg = CellColor::Rgb(color);
        for glyph in label.chars().chain([' ', mark]) {
            self.write_char(glyph);
        }
        self.newline();
        self.reset_attrs();
    }

    fn reset_attrs(&mut self) {
        self.cur_fg = CellColor::Ansi(7);
        self.cur_bg = CellColor::Ansi(0);
        self.cur_bold = false;
        self.cur_inverse = false;
        self.cur_underline = false;
    }

    fn next_history_slot(&mut self) -> usize {
        if self.scrollback_count == SCROLLBACK_LINES {
            let oldest = self.scrollback_head;
            self.scrollback_head = (self.scrollback_head + 1) % SCROLLBACK_LINES;
            oldest
        } else {
            let next = (self.scrollback_head + self.scrollback_count) % SCROLLBACK_LINES;
            self.scrollback_count += 1;
            next
        }
    }

    fn scroll_up(&mut self) {
        let slot = if !self.use_alt_screen && self.margins == (0, self.rows) {
            self.history_lines = self.history_lines.wrapping_add(1);
            Some(self.next_history_slot())
        } else {
            None
        };
        let cells = if self.use_alt_screen {
            &mut self.alt_cells
        } else {
            &mut self.main_cells
        };

        let (top, bottom) = self.margins;
        if let Some(slot) = slot {
            let dst = slot * self.cols;
            for i in 0..self.cols {
                self.scrollback[dst + i] = cells[i];
            }
        }

        cells.copy_within((top + 1) * self.cols..bottom * self.cols, top * self.cols);
        cells[(bottom - 1) * self.cols..bottom * self.cols].fill(Cell::blank());
    }

    /// Lifetime counter, including evicted history, for anchoring a scrolled viewport.
    pub fn history_lines(&self) -> u64 {
        self.history_lines
    }

    pub fn bracketed_paste(&self) -> bool {
        self.bracketed_paste
    }

    pub fn cursor(&self) -> (usize, usize) {
        if self.use_alt_screen {
            (self.alt_cursor_row, self.alt_cursor_col)
        } else {
            (self.main_cursor_row, self.main_cursor_col)
        }
    }

    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    pub fn in_alt_screen(&self) -> bool {
        self.use_alt_screen
    }

    pub fn scrollback_len(&self) -> usize {
        self.scrollback_count
    }

    pub fn cell(&self, row: usize, col: usize) -> Cell {
        let cells = self.active_cells();
        if row >= self.rows || col >= self.cols {
            return Cell::blank();
        }
        cells[row * self.cols + col]
    }

    pub fn to_term_cells(&mut self, ansi_colors: &[u32; 16]) -> &[TermCell] {
        let len = self.term_cells.len();
        for idx in 0..len {
            self.term_cells[idx] = resolve_cell(self.active_cells()[idx], ansi_colors);
        }
        &self.term_cells
    }

    pub fn viewport_cell(&self, row: usize, col: usize, offset: usize) -> Cell {
        if row >= self.rows || col >= self.cols {
            return Cell::blank();
        }
        if self.use_alt_screen || offset == 0 {
            return self.cell(row, col);
        }
        let history_row = self.scrollback_count - offset.min(self.scrollback_count) + row;
        if history_row < self.scrollback_count {
            let slot = (self.scrollback_head + history_row) % SCROLLBACK_LINES;
            self.scrollback[slot * self.cols + col]
        } else {
            self.main_cells[(history_row - self.scrollback_count) * self.cols + col]
        }
    }

    pub fn to_term_cells_with_offset(
        &mut self,
        ansi_colors: &[u32; 16],
        viewport_offset: usize,
    ) -> &[TermCell] {
        if viewport_offset == 0 || self.use_alt_screen {
            return self.to_term_cells(ansi_colors);
        }

        for screen_row in 0..self.rows {
            let dst_start = screen_row * self.cols;
            for col in 0..self.cols {
                self.term_cells[dst_start + col] = resolve_cell(
                    self.viewport_cell(screen_row, col, viewport_offset),
                    ansi_colors,
                );
            }
        }

        &self.term_cells
    }
}

fn erase_cells(line: &mut [Cell], start: usize, end: usize) {
    #[cfg(feature = "unicode-cells")]
    let (start, end) = (
        start
            - usize::from(
                line.get(start)
                    .is_some_and(|cell| cell.width == CellWidth::Continuation),
            ),
        end + usize::from(
            line.get(end)
                .is_some_and(|cell| cell.width == CellWidth::Continuation),
        ),
    );
    line[start..end].fill(Cell::blank());
}

fn resolve_cell(cell: Cell, ansi_colors: &[u32; 16]) -> TermCell {
    let (fg, bg) = cell.colors(ansi_colors, false);
    TermCell {
        ch: cell.ch,
        fg,
        bg,
    }
}

fn map_extended_color(color: u16) -> CellColor {
    match color {
        0..=15 => CellColor::Ansi(color as u8),
        16..=231 => {
            let index = color - 16;
            let levels = [0, 95, 135, 175, 215, 255];
            rgb(
                levels[(index / 36) as usize],
                levels[(index / 6 % 6) as usize],
                levels[(index % 6) as usize],
            )
        }
        232..=255 => {
            let gray = 8 + (color - 232) * 10;
            rgb(gray, gray, gray)
        }
        _ => CellColor::Ansi(7),
    }
}

fn rgb(red: u16, green: u16, blue: u16) -> CellColor {
    CellColor::Rgb(
        u32::from(red.min(255)) << 16 | u32::from(green.min(255)) << 8 | u32::from(blue.min(255)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSI_COLORS: [u32; 16] = [
        0x000000, 0xaa0000, 0x00aa00, 0xaa5500, 0x0000aa, 0xaa00aa, 0x00aaaa, 0xaaaaaa, 0x555555,
        0xff5555, 0x55ff55, 0xffff55, 0x5555ff, 0xff55ff, 0x55ffff, 0xffffff,
    ];

    #[test]
    fn plain_text_writes_cells() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.feed(b"ab");
        assert_eq!(grid.cell(0, 0).ch, 'a');
        assert_eq!(grid.cell(0, 1).ch, 'b');
    }

    #[test]
    fn utf8_graphics_keep_cell_alignment_across_reads() {
        let mut grid = TerminalGrid::new(8, 2);
        let bytes = "╭─⣿╮X".as_bytes();
        for byte in bytes {
            grid.feed(core::slice::from_ref(byte));
        }
        for (col, expected) in "╭─⣿╮X".chars().enumerate() {
            assert_eq!(grid.cell(0, col).ch, expected);
        }
        assert_eq!(grid.cursor(), (0, 5));
    }

    #[test]
    fn incomplete_utf8_does_not_consume_escape_sequence() {
        let mut grid = TerminalGrid::new(8, 2);
        grid.feed(b"\xe2\x94");
        grid.feed(b"\x1b[2;3HX");
        assert_eq!(grid.cell(0, 0).ch, char::REPLACEMENT_CHARACTER);
        assert_eq!(grid.cell(1, 2).ch, 'X');
    }

    #[test]
    fn sgr_keeps_rgb_background_and_indexed_foreground() {
        let mut grid = TerminalGrid::new(4, 1);
        grid.feed(b"\x1b[1;38;2;12;34;56;48;2;8;9;10mA\x1b[38;5;67mB\x1b[0mC");
        let cells = grid.to_term_cells(&ANSI_COLORS);
        assert_eq!((cells[0].fg, cells[0].bg), (0x0c2238, 0x08090a));
        assert_eq!((cells[1].fg, cells[1].bg), (0x5f87af, 0x08090a));
        assert_eq!((cells[2].fg, cells[2].bg), (ANSI_COLORS[7], ANSI_COLORS[0]));
    }

    #[test]
    fn newline_and_carriage_return_work() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.feed(b"ab\rZ\nQ");
        assert_eq!(grid.cell(0, 0).ch, 'Z');
        assert_eq!(grid.cell(1, 0).ch, 'Q');
    }

    #[test]
    fn cursor_movement_updates_in_place() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.feed(b"ab\x1b[1D!");
        assert_eq!(grid.cell(0, 0).ch, 'a');
        assert_eq!(grid.cell(0, 1).ch, '!');
    }

    #[test]
    fn clear_screen_resets_cells() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.feed(b"ab\x1b[2J");
        assert_eq!(grid.cell(0, 0).ch, ' ');
        assert_eq!(grid.cursor(), (0, 0));
    }

    #[test]
    fn clear_line_mode_two_clears_current_row() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.feed(b"ab\ncd\x1b[2K");
        assert_eq!(grid.cell(1, 0).ch, ' ');
        assert_eq!(grid.cell(1, 1).ch, ' ');
    }

    #[test]
    fn sgr_color_reset_restores_defaults() {
        let mut grid = TerminalGrid::new(4, 1);
        grid.feed(b"\x1b[31mA\x1b[0mB");
        assert_eq!(grid.cell(0, 0).fg, CellColor::Ansi(1));
        assert_eq!(grid.cell(0, 1).fg, CellColor::Ansi(7));
    }

    #[test]
    fn alternate_screen_enter_exit_restores_main_buffer() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.feed(b"main\x1b[?1049hALT\x1b[?1049l");
        assert_eq!(grid.cell(0, 0).ch, 'm');
        let cells = grid.to_term_cells(&ANSI_COLORS);
        assert_eq!(cells[0].ch, 'm');
    }

    #[test]
    fn resize_like_clear_screen_keeps_parser_sane() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.clear_screen();
        grid.feed(b"\x1b[31mX");
        assert_eq!(grid.cell(0, 0).ch, 'X');
        assert_eq!(grid.cell(0, 0).fg, CellColor::Ansi(1));
    }

    #[test]
    fn resize_preserves_overlap_and_clamps_cursor() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.feed(b"ab");
        assert!(grid.resize(8, 4));
        assert_eq!(grid.cell(0, 0).ch, 'a');
        assert_eq!(grid.cell(0, 1).ch, 'b');
        assert!(grid.resize(2, 1));
        assert_eq!(grid.cell(0, 0).ch, 'a');
        let (row, col) = grid.cursor();
        assert!(row < grid.rows && col < grid.cols);
    }

    #[test]
    fn repeated_resize_transitions_remain_bounded_and_consistent() {
        let mut grid = TerminalGrid::new(80, 25);
        for (cols, rows) in [(170, 50), (40, 25), (80, 80), (12, 6), (170, 50)] {
            assert!(grid.resize(cols, rows));
            assert_eq!((grid.cols, grid.rows), (cols, rows));
            assert_eq!(grid.to_term_cells(&ANSI_COLORS).len(), cols * rows);
            let (cursor_row, cursor_col) = grid.cursor();
            assert!(cursor_row < rows && cursor_col < cols);
        }
    }

    #[test]
    fn resize_rejects_zero_without_mutating_grid() {
        let mut grid = TerminalGrid::new(4, 2);
        assert!(!grid.resize(0, 2));
        assert_eq!((grid.cols, grid.rows), (4, 2));
    }

    #[test]
    fn unknown_escape_does_not_crash_or_print() {
        let mut grid = TerminalGrid::new(4, 2);
        grid.feed(b"\x1b[?9999hA");
        assert_eq!(grid.cell(0, 0).ch, 'A');
    }
}
#[cfg(feature = "unicode-cells")]
#[test]
fn pilot_fragmented_clusters_and_double_cell_edits() {
    let mut grid = TerminalGrid::with_unicode_cells(6, 3);
    for byte in "e\u{301}\u{200d}界😀Z".bytes() {
        grid.feed(&[byte]);
    }
    assert_eq!(grid.cell(0, 0).mark, Some('\u{301}'));
    assert_eq!(grid.cell(0, 1).width, CellWidth::Wide);
    assert_eq!(grid.cell(0, 2).width, CellWidth::Continuation);
    assert_eq!(grid.cell(0, 3).width, CellWidth::Wide);
    assert_eq!(grid.cell(0, 5).ch, 'Z');
    grid.feed(b"\x1b[1;3Hx");
    assert_eq!(grid.cell(0, 1), Cell::blank());
    assert_eq!(grid.cell(0, 2).ch, 'x');
    grid.feed(b"\x1b[1;4H\x1b[1K");
    assert_eq!(grid.cell(0, 4), Cell::blank());
    assert_eq!(grid.cell(0, 5).ch, 'Z');
    grid.feed(b"\x1b[1;6H");
    grid.feed("界\u{301}!".as_bytes());
    assert_eq!(grid.cell(1, 0).mark, Some('\u{301}'));
    assert_eq!(grid.cell(1, 2).ch, '!');
    assert!(grid.resize(1, 3));
    assert_eq!(grid.cell(1, 0), Cell::blank());
}
