use crate::{glyphs::Glyph, theme::Role};
use ratatui_core::{buffer::Buffer, style::Color};
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub panel: Color,
    pub gold: Color,
    pub line: Color,
    pub blue: Color,
    pub purple: Color,
    pub white: Color,
    pub muted: Color,
    pub selection: Color,
    pub activity: [Color; 3],
}

const fn palette(depth: u8) -> Palette {
    const fn color(role: Role, depth: u8) -> Color {
        let ((red, green, blue), index, basic) = role.colors();
        match depth {
            0 => Color::Rgb(red, green, blue),
            1 => Color::Indexed(index),
            _ => match basic {
                0 => Color::Black,
                7 => Color::Gray,
                8 => Color::DarkGray,
                9 => Color::LightRed,
                10 => Color::LightGreen,
                11 => Color::LightYellow,
                13 => Color::LightMagenta,
                14 => Color::LightCyan,
                _ => Color::White,
            },
        }
    }
    use Role::*;
    Palette {
        bg: color(Canvas, depth),
        panel: color(Panel, depth),
        gold: color(Accent, depth),
        line: color(Border, depth),
        blue: color(Info, depth),
        purple: color(Media, depth),
        white: color(Primary, depth),
        muted: color(Muted, depth),
        selection: color(Selection, depth),
        activity: [
            color(Success, depth),
            color(Warning, depth),
            color(Error, depth),
        ],
    }
}
pub const PALETTES: [Palette; 3] = [palette(0), palette(1), palette(2)];
pub struct Screen<'a> {
    pub buffer: &'a mut Buffer,
    pub colors: Palette,
    pub unicode: bool,
}
impl Screen<'_> {
    pub fn fill(&mut self, row: u16, background: Color) {
        for col in 0..self.buffer.area.width {
            if let Some(cell) = self.buffer.cell_mut((col, row)) {
                cell.set_bg(background);
            }
        }
    }
    pub fn heading(&mut self, x: u16, y: u16, width: u16, label: &str) {
        for col in x..x.saturating_add(width).min(self.buffer.area.width) {
            if let Some(cell) = self.buffer.cell_mut((col, y)) {
                cell.set_bg(self.colors.panel);
            }
        }
        self.text(x, y, width, label, self.colors.gold);
    }
    pub fn text(&mut self, x: u16, y: u16, width: u16, text: &str, color: Color) {
        for (offset, glyph) in text
            .chars()
            .take(usize::from(
                width.min(self.buffer.area.width.saturating_sub(x)),
            ))
            .enumerate()
        {
            if let Some(cell) = self.buffer.cell_mut((x + offset as u16, y)) {
                cell.set_char(glyph).set_fg(color);
            }
        }
    }
    pub fn activity(&self, bp: u16) -> Color {
        self.colors.activity[if bp >= 8500 {
            2
        } else if bp >= 6000 {
            1
        } else {
            0
        }]
    }
    pub fn meter(&mut self, x: u16, y: u16, width: u16, bp: Option<u16>) {
        let Some(bp) = bp else { return };
        let active = crate::formatting::active_cells(bp, width);
        for slot in 0..width {
            let on = slot < active;
            let glyph = match (self.unicode, on) {
                (true, _) => "▌",
                (false, true) => "#",
                _ => "-",
            };
            self.text(
                x + slot,
                y,
                1,
                glyph,
                if on {
                    self.activity((u32::from(slot + 1) * 10000 / u32::from(width)) as u16)
                } else {
                    self.colors.line
                },
            );
        }
    }
}

impl Screen<'_> {
    pub fn rule(&mut self, row: u16) {
        for col in 0..self.buffer.area.width {
            self.text(col, row, 1, Glyph::Rule.get(self.unicode), self.colors.line);
        }
    }
    pub fn right(&mut self, left: u16, row: u16, width: u16, value: &str, color: Color) {
        if width == 0 {
            return;
        }
        let size = value.chars().count().min(usize::from(u16::MAX)) as u16;
        if size > width {
            self.text(left + width - 1, row, 1, ">", color)
        } else {
            self.text(left + width - size, row, size, value, color)
        }
    }
    pub fn segments(
        &mut self,
        left: u16,
        row: u16,
        width: u16,
        total: u64,
        parts: &[(u64, Color)],
    ) {
        if total == 0
            || parts.iter().map(|part| u128::from(part.0)).sum::<u128>() != u128::from(total)
        {
            return;
        }
        let mut sum = 0u128;
        let mut start = 0;
        for &(bytes, color) in parts {
            sum += u128::from(bytes);
            let end =
                ((sum * u128::from(width) + u128::from(total) / 2) / u128::from(total)) as u16;
            for col in start..end {
                self.text(
                    left + col,
                    row,
                    1,
                    if self.unicode { "▀" } else { "#" },
                    color,
                );
            }
            start = end;
        }
    }
}

impl<'buffer> Screen<'buffer> {
    pub fn table_row(&mut self, row: u16, selected: bool, gap: u16) -> TableRow<'_, 'buffer> {
        if selected {
            self.select(row)
        }
        TableRow {
            screen: self,
            row,
            selected,
            gap,
            left: 1,
        }
    }
    pub fn select(&mut self, row: u16) {
        self.fill(row, self.colors.selection);
        self.text(0, row, 1, Glyph::Marker.get(self.unicode), self.colors.gold);
    }
    pub fn shortcuts(&mut self, row: u16, keys: &[(&str, &str)], gap: u16) {
        let mut left = 1;
        for &(key, label) in keys {
            if left >= self.buffer.area.width {
                break;
            }
            self.text(
                left,
                row,
                self.buffer.area.width - left,
                key,
                self.colors.gold,
            );
            left += key.chars().count() as u16;
            if !label.is_empty() {
                self.text(
                    left + 1,
                    row,
                    self.buffer.area.width.saturating_sub(left + 1),
                    label,
                    self.colors.white,
                );
                left += 1 + label.chars().count() as u16;
            }
            left += gap;
        }
    }
}

pub struct TableRow<'screen, 'buffer> {
    screen: &'screen mut Screen<'buffer>,
    row: u16,
    left: u16,
    gap: u16,
    selected: bool,
}
impl TableRow<'_, '_> {
    pub fn activity(&self, bp: u16) -> Color {
        self.screen.activity(bp)
    }
    pub fn remaining(&self) -> u16 {
        self.screen
            .buffer
            .area
            .width
            .saturating_sub(self.left)
            .saturating_sub(1)
    }
    pub fn cell(&mut self, cells: u16, value: &str, color: Color, right: bool) {
        let cells = cells.min(self.remaining());
        let color = if self.selected {
            self.screen.colors.gold
        } else {
            color
        };
        if right {
            self.screen.right(self.left, self.row, cells, value, color)
        } else {
            self.screen.text(self.left, self.row, cells, value, color)
        }
        self.left = self.left.saturating_add(cells).saturating_add(self.gap);
    }
}
