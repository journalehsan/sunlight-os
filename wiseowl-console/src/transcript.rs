use crate::{
    conversation::{direction_for_text, Message, TextDirection},
    markdown_table::{self, Align},
    ui::{self, FONT_UI_MEDIUM as BODY, FONT_UI_SMALL as SMALL, FONT_UI_TITLE as TITLE},
};
use alloc::{string::String, vec, vec::Vec};
use core::ops::Range;
use sunlight_ui::{font::label::wrap_label, Canvas, Point, Rect, Theme, VecText};
const LINE: u32 = 26;
#[derive(Clone, Copy, PartialEq)]
enum Style {
    Author,
    User,
    Body,
    Heading,
    Source,
    Code,
    Error,
    Block,
    TableHeader,
    TableBody,
    TableScroll,
}
struct Row {
    style: Style,
    text: String,
    copy: Option<String>,
    newline: bool,
    cells: Vec<Cell>,
    table_width: u32,
    table_bottom: bool,
}
struct Cell {
    range: Range<usize>,
    left: i32,
    width: u32,
    inset: u32,
    code: Vec<Range<usize>>,
}

impl Row {
    fn font(&self) -> &'static dyn VecText {
        match self.style {
            Style::Heading => &TITLE,
            Style::Author | Style::Source | Style::Block => &SMALL,
            _ => &BODY,
        }
    }
    fn x(&self, r: Rect) -> i32 {
        if self.style == Style::Author && self.text == "Wise Owl" {
            r.x + 44
        } else if self.style == Style::User || direction_for_text(&self.text) == TextDirection::Rtl
        {
            r.right() - 16 - self.font().measure_w(&self.text) as i32
        } else {
            r.x + 14
        }
    }
    fn hit(&self, r: Rect, x: i32) -> usize {
        let f = self.font();
        let dx = (x - self.x(r)).max(0) as u32;
        let rtl = direction_for_text(&self.text) == TextDirection::Rtl;
        let d = if rtl {
            f.measure_w(&self.text).saturating_sub(dx)
        } else {
            dx
        };
        self.text
            .char_indices()
            .map(|(i, _)| i)
            .find(|i| f.measure_w(&self.text[..*i]) >= d)
            .unwrap_or(self.text.len())
    }
}
type Cursor = (usize, usize);
#[derive(Default)]
pub struct Transcript {
    rows: Vec<Row>,
    width: u32,
    details_expanded: bool,
    built: usize,
    visible: usize,
    pub max: usize,
    selection: Option<(Cursor, Cursor)>,
    dragging: bool,
    table_offset: u32,
}
impl Transcript {
    pub fn evict(&mut self) -> usize {
        let n = self
            .rows
            .iter()
            .skip(1)
            .position(|r| r.style == Style::Author)
            .map_or(self.rows.len(), |i| i + 1);
        self.rows.drain(..n);
        self.built = self.built.saturating_sub(1);
        self.selection = None;
        n
    }
    fn append(&mut self, m: &Message) {
        let (name, body, style, source) = match m {
            Message::User { text, .. } => ("You", text, Style::User, None),
            Message::Assistant(s) => ("Wise Owl", s, Style::Body, None),
            Message::AssistantGrounded { body, citation, .. } => {
                ("Wise Owl", body, Style::Body, Some(citation))
            }
            Message::Error(s) => ("Error", s, Style::Error, None),
            Message::ActionResult(s) | Message::SystemStatus(s) => {
                ("Status", s, Style::Source, None)
            }
        };
        self.rows.push(Row {
            style: Style::Author,
            text: name.into(),
            copy: Some(body.clone()),
            newline: true,
            cells: Vec::new(),
            table_width: 0,
            table_bottom: false,
        });
        let mut lines = body
            .split('\n')
            .map(|s| s.trim_end_matches('\r'))
            .peekable();
        while let Some(line) = lines.next() {
            if style == Style::Body {
                if let Some(lang) = line.strip_prefix("```") {
                    let code: Vec<_> = lines
                        .by_ref()
                        .take_while(|s| !s.starts_with("```"))
                        .collect();
                    self.rows.push(Row {
                        style: Style::Block,
                        text: alloc::format!("Code  {}", lang.chars().take(12).collect::<String>()),
                        copy: Some(code.join("\n")),
                        newline: true,
                        cells: Vec::new(),
                        table_width: 0,
                        table_bottom: false,
                    });
                    for s in code {
                        self.wrap(s, Style::Code)
                    }
                    continue;
                }
                if line.starts_with('#') && line.trim_start_matches('#').starts_with(' ') {
                    self.wrap(line.trim_start_matches('#').trim_start(), Style::Heading);
                    continue;
                }
                if let Some(s) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
                    self.wrap(&alloc::format!("• {s}"), style);
                    continue;
                }
                if let Some(headers) = markdown_table::cells(line) {
                    if let Some(align) = lines
                        .peek()
                        .and_then(|line| markdown_table::alignment(line))
                        .filter(|align| align.len() == headers.len())
                    {
                        lines.next();
                        let mut grid = vec![headers];
                        while let Some(row) = lines
                            .peek()
                            .and_then(|line| markdown_table::cells(line))
                            .filter(|row| row.len() == align.len())
                        {
                            lines.next();
                            grid.push(row);
                        }
                        self.append_table(grid, &align);
                        continue;
                    }
                }
            }
            self.wrap(line, style);
        }
        if let Some(s) = source {
            for line in s.lines() {
                self.wrap(line, Style::Source);
            }
        }
        if let Message::AssistantGrounded {
            explanation: Some(details),
            ..
        } = m
        {
            if self.details_expanded && !details.is_empty() {
                self.wrap("Evidence and verification", Style::Heading);
                for line in details.lines() {
                    self.wrap(line, Style::Body);
                }
            }
        }
        self.wrap("", Style::Body);
        self.built += 1;
    }
    fn append_table(&mut self, grid: Vec<Vec<String>>, align: &[Align]) {
        const PAD: u32 = 8;
        let viewport = self.width.saturating_sub(28);
        let columns = align.len();
        // Keep narrow cells compact and let long cells wrap. At minimum column
        // width, expose a scrollbar instead of reducing text to single glyphs.
        let mut widths = vec![90_u32; columns];
        for row in &grid {
            for (width, value) in widths.iter_mut().zip(row) {
                let sample = value
                    .char_indices()
                    .nth(80)
                    .map_or(value.as_str(), |(end, _)| &value[..end]);
                *width = (*width).max((BODY.measure_w(sample) + 2 * PAD).min(360));
            }
        }
        let mut total: u32 = widths.iter().sum();
        while total > viewport && widths.iter().any(|width| *width > 90) {
            let widest = widths.iter_mut().max().unwrap();
            let reduce = (*widest - 90).min(total - viewport).min(16);
            *widest -= reduce;
            total -= reduce;
        }
        for (row_index, row) in grid.into_iter().enumerate() {
            let style = if row_index == 0 {
                Style::TableHeader
            } else {
                Style::TableBody
            };
            let mut laid_out = Vec::with_capacity(columns);
            let mut height = 1;
            for (cell, width) in row.into_iter().zip(&widths) {
                let mut plain = String::new();
                let mut ranges = Vec::new();
                let mut rest = cell.as_str();
                while let Some((before, after)) = rest.split_once('`') {
                    let Some((code, tail)) = after.split_once('`') else {
                        break;
                    };
                    plain.push_str(before);
                    let start = plain.len();
                    plain.push_str(code);
                    ranges.push(start..plain.len());
                    rest = tail;
                }
                plain.push_str(rest);
                let lines = wrap_label(&plain, width - 2 * PAD, &BODY);
                height = height.max(lines.len());
                laid_out.push((lines.into_iter(), ranges.into_iter().peekable(), 0));
            }
            for line_index in 0..height {
                let mut text = String::new();
                let mut cells = Vec::with_capacity(columns);
                let mut left = 0;
                for (column, (lines, ranges, consumed)) in laid_out.iter_mut().enumerate() {
                    if column > 0 {
                        text.push('\t');
                    }
                    let start = text.len();
                    let line = lines.next().unwrap_or_default();
                    let end = *consumed + line.len();
                    let mut code = Vec::new();
                    while let Some(range) = ranges.peek().filter(|range| range.start < end) {
                        let from = range.start.max(*consumed);
                        let to = range.end.min(end);
                        if from < to {
                            code.push((start + from - *consumed)..(start + to - *consumed));
                        }
                        if range.end > end {
                            break;
                        }
                        ranges.next();
                    }
                    *consumed = end;
                    text.push_str(&line);
                    let space = widths[column].saturating_sub(2 * PAD + BODY.measure_w(&line));
                    let inset = PAD
                        + match align[column] {
                            Align::Left => 0,
                            Align::Center => space / 2,
                            Align::Right => space,
                        };
                    cells.push(Cell {
                        range: start..text.len(),
                        left,
                        width: widths[column],
                        inset,
                        code,
                    });
                    left += widths[column] as i32;
                }
                self.rows.push(Row {
                    style,
                    text,
                    copy: None,
                    newline: true,
                    cells,
                    table_width: total,
                    table_bottom: line_index + 1 == height,
                });
            }
        }
        if total > viewport {
            self.rows.push(Row {
                style: Style::TableScroll,
                text: String::new(),
                copy: None,
                newline: false,
                cells: Vec::new(),
                table_width: total,
                table_bottom: false,
            });
        }
    }

    pub fn scroll_table(&mut self, top: usize, delta: i32) -> bool {
        let viewport = self.width.saturating_sub(28);
        let max = self
            .rows
            .iter()
            .skip(top)
            .take(self.visible)
            .map(|row| row.table_width.saturating_sub(viewport))
            .max()
            .unwrap_or(0);
        let previous = self.table_offset;
        self.table_offset = self.table_offset.saturating_add_signed(delta).min(max);
        previous != self.table_offset
    }

    fn wrap(&mut self, s: &str, style: Style) {
        let f: &dyn VecText = if style == Style::Heading {
            &TITLE
        } else {
            &BODY
        };
        let mut parts = wrap_label(s, self.width.saturating_sub(38), f);
        if parts.is_empty() {
            parts.push(String::new())
        }
        for (i, text) in parts.into_iter().enumerate() {
            self.rows.push(Row {
                style,
                text,
                copy: None,
                newline: i == 0,
                cells: Vec::new(),
                table_width: 0,
                table_bottom: false,
            })
        }
    }
    fn range(&self) -> Option<(Cursor, Cursor)> {
        let (a, b) = self.selection?;
        Some((a.min(b), a.max(b)))
    }
    pub fn selected(&self) -> Option<String> {
        let (a, b) = self.range()?;
        if a == b {
            return None;
        }
        let mut s = String::new();
        for i in a.0..=b.0 {
            let r = self.rows.get(i)?;
            if i > a.0 && r.newline {
                s.push('\n')
            }
            s.push_str(
                &r.text[if i == a.0 { a.1 } else { 0 }..if i == b.0 { b.1 } else { r.text.len() }],
            );
        }
        Some(s)
    }
    pub fn press(&mut self, p: Point, r: Rect, offset: usize, drag: bool) -> Option<String> {
        let i = offset + (p.y - r.y).max(0) as usize / LINE as usize;
        let row = self.rows.get(i)?;
        let viewport = r.w.saturating_sub(28);
        let max_x = row.table_width.saturating_sub(viewport);
        if row.style == Style::TableScroll {
            if !drag && viewport > 0 {
                let x = (p.x - r.x - 14).clamp(0, viewport as i32) as u32;
                self.table_offset = x * max_x / viewport;
            }
            return None;
        }
        let hit = if row.cells.is_empty() {
            row.hit(r, p.x)
        } else {
            let x = p.x - r.x - 14 + self.table_offset.min(max_x) as i32;
            let cell = row
                .cells
                .iter()
                .find(|cell| x < cell.left + cell.width as i32)
                .unwrap_or_else(|| row.cells.last().unwrap());
            let text = &row.text[cell.range.clone()];
            let dx = (x - cell.left - cell.inset as i32).max(0) as u32;
            let d = if direction_for_text(text) == TextDirection::Rtl {
                BODY.measure_w(text).saturating_sub(dx)
            } else {
                dx
            };
            cell.range.start
                + text
                    .char_indices()
                    .map(|(i, _)| i)
                    .find(|i| BODY.measure_w(&text[..*i]) >= d)
                    .unwrap_or(text.len())
        };
        let end = (i, hit);
        if !drag {
            if p.x >= r.right() - 104 && row.copy.is_some() {
                self.dragging = false;
                return row.copy.clone();
            }
            self.selection = Some((end, end));
            self.dragging = true
        } else if let Some(pair) = &mut self.selection {
            pair.1 = end
        }
        None
    }
    pub fn dragging(&self) -> bool {
        self.dragging
    }
    pub fn release(&mut self) {
        self.dragging = false
    }
    pub fn clear(&mut self) {
        self.selection = None;
        self.release()
    }
    pub fn draw(
        &mut self,
        c: &mut Canvas,
        t: &Theme,
        r: Rect,
        messages: &[Message],
        offset: &mut usize,
        follow: bool,
        details_expanded: bool,
    ) {
        if self.width != r.w || self.details_expanded != details_expanded {
            *self = Self {
                width: r.w,
                details_expanded,
                ..Self::default()
            }
        }
        for m in &messages[self.built..] {
            self.append(m)
        }
        self.visible = (r.h / LINE) as usize;
        self.max = self.rows.len().saturating_sub(self.visible);
        *offset = if follow {
            self.max
        } else {
            (*offset).min(self.max)
        };
        if messages.is_empty() && r.h > 120 {
            let x = r.x + r.w as i32 / 2;
            let y = r.y + r.h as i32 / 2 - 58;
            ui::logo(c, x - 24, y, true);
            for (s, dy, f) in [
                ("How can I help?", 57, &TITLE),
                ("Ask about SunlightOS or local knowledge.", 91, &SMALL),
            ] {
                let w = f.measure_w(s);
                if w < r.w {
                    f.draw(c, s, x - w as i32 / 2, y + dy, t.text);
                }
            }
        }
        for (j, row) in self
            .rows
            .iter()
            .skip(*offset)
            .take(self.visible)
            .enumerate()
        {
            let i = j + *offset;
            let y = r.y + j as i32 * LINE as i32;
            if row.table_width > 0 {
                let viewport = r.w.saturating_sub(28);
                if viewport > 0 {
                    self.draw_table_line(
                        c,
                        t,
                        Rect::new(r.x + 14, y, viewport.min(row.table_width), LINE),
                        i,
                        row,
                    );
                }
                continue;
            }
            let x = row.x(r);
            let f = row.font();
            if row.style == Style::Author && row.text == "Wise Owl" {
                ui::logo(c, r.x + 11, y + 1, false);
            }
            let ink = match row.style {
                Style::Author | Style::Source => t.accent,
                Style::Error => t.danger,
                Style::Block => t.text_dim,
                _ => t.text,
            };
            if matches!(row.style, Style::Code | Style::User | Style::Block) {
                c.fill_rect(
                    if row.style == Style::User {
                        Rect::new(x - 10, y, (r.right() - x + 2) as u32, LINE)
                    } else {
                        Rect::new(r.x + 4, y, r.w - 12, LINE)
                    },
                    if row.style == Style::User {
                        t.panel.mix(t.accent, 22)
                    } else {
                        t.panel_alt
                    },
                );
            }
            if let Some((a, b)) = self.range().filter(|(a, b)| a.0 <= i && i <= b.0) {
                let left = if i == a.0 { a.1 } else { 0 };
                let right = if i == b.0 { b.1 } else { row.text.len() };
                let w = f.measure_w(&row.text[left..right]);
                let start = if direction_for_text(&row.text) == TextDirection::Rtl {
                    f.measure_w(&row.text[right..])
                } else {
                    f.measure_w(&row.text[..left])
                };
                c.fill_rect(Rect::new(x + start as i32, y, w, LINE), t.chrome.selection);
            }
            if row.style == Style::Body && row.text.contains('`') {
                let mut at = x;
                for (k, s) in row.text.split_inclusive('`').enumerate() {
                    f.draw_vcenter(c, s, at, y, LINE, if k % 2 == 1 { t.accent } else { ink });
                    at += f.measure_w(s) as i32
                }
            } else {
                f.draw_vcenter(c, &row.text, x, y, LINE, ink);
            }
            if row.copy.is_some() {
                sunlight_icons::Symbol::Copy.draw(
                    c,
                    sunlight_icons::Provider::Tabler,
                    Rect::new(r.right() - 100, y + 5, 16, 16),
                    t.icon_muted,
                );
                SMALL.draw_vcenter(
                    c,
                    if row.style == Style::Block {
                        "Copy code"
                    } else {
                        "Copy"
                    },
                    r.right() - 82,
                    y,
                    LINE,
                    t.text_dim,
                );
            }
        }
        if self.max > 0 {
            let h = (r.h * self.visible as u32 / self.rows.len() as u32).max(10);
            let y = r.y + ((r.h.saturating_sub(h)) as usize * *offset / self.max) as i32;
            c.fill_rounded_rect(Rect::new(r.right() - 4, y, 4, h), 2, t.border);
        }
    }
    fn draw_table_line(&self, c: &mut Canvas, t: &Theme, rect: Rect, i: usize, row: &Row) {
        let max_x = row.table_width.saturating_sub(rect.w);
        let offset = self.table_offset.min(max_x);
        let mut view = c.sub_canvas(rect);
        if row.style == Style::TableScroll {
            let thumb = (rect.w * rect.w / row.table_width).max(8).min(rect.w);
            let left = offset * (rect.w - thumb) / max_x.max(1);
            view.fill_rect(Rect::new(0, 7, rect.w, 6), t.panel_alt);
            view.fill_rounded_rect(Rect::new(left as i32, 7, thumb, 6), 3, t.border);
            return;
        }
        view.fill_rect(
            Rect::new(0, 0, rect.w, LINE),
            if row.style == Style::TableHeader {
                t.panel_alt
            } else {
                t.panel
            },
        );
        let selection = self.range().filter(|(a, b)| a.0 <= i && i <= b.0);
        for cell in &row.cells {
            let left = cell.left - offset as i32;
            if left >= rect.w as i32 || left + cell.width as i32 <= 0 {
                continue;
            }
            let x = left + cell.inset as i32;
            let text = &row.text[cell.range.clone()];
            if let Some((a, b)) = selection {
                let start = if i == a.0 {
                    a.1.max(cell.range.start)
                } else {
                    cell.range.start
                };
                let end = if i == b.0 {
                    b.1.min(cell.range.end)
                } else {
                    cell.range.end
                };
                if start < end {
                    let before = if direction_for_text(text) == TextDirection::Rtl {
                        &row.text[end..cell.range.end]
                    } else {
                        &row.text[cell.range.start..start]
                    };
                    view.fill_rect(
                        Rect::new(
                            x + BODY.measure_w(before) as i32,
                            0,
                            BODY.measure_w(&row.text[start..end]),
                            LINE,
                        ),
                        t.chrome.selection,
                    );
                }
            }
            let ink = if row.style == Style::TableHeader {
                t.accent
            } else {
                t.text
            };
            if cell.code.is_empty() || direction_for_text(text) == TextDirection::Rtl {
                BODY.draw_vcenter(&mut view, text, x, 0, LINE, ink);
            } else {
                let mut start = cell.range.start;
                let mut x = x;
                for span in &cell.code {
                    let before = &row.text[start..span.start];
                    BODY.draw_vcenter(&mut view, before, x, 0, LINE, ink);
                    x += BODY.measure_w(before) as i32;
                    let code = &row.text[span.clone()];
                    let width = BODY.measure_w(code);
                    view.fill_rounded_rect(Rect::new(x, 3, width, LINE - 6), 3, t.panel_alt);
                    BODY.draw_vcenter(&mut view, code, x, 0, LINE, t.accent);
                    x += width as i32;
                    start = span.end;
                }
                BODY.draw_vcenter(&mut view, &row.text[start..cell.range.end], x, 0, LINE, ink);
            }
            view.fill_rect(
                Rect::new(left + cell.width as i32 - 1, 0, 1, LINE),
                t.border,
            );
        }
        if row.table_bottom {
            view.fill_rect(Rect::new(0, LINE as i32 - 1, rect.w, 1), t.border);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn proof_details_expand_and_collapse_with_the_activity_strip() {
        let messages = [Message::AssistantGrounded {
            body: "A verified answer".into(),
            citation: "Reviewed source".into(),
            explanation: Some("Two premises support the goal.".into()),
        }];
        let mut view = Transcript::default();
        let mut pixels = vec![0; 680 * 480];
        let mut canvas = Canvas::new(&mut pixels, 680, 680, 480);
        let theme = Theme::sunlight_light();
        let rect = Rect::new(0, 0, 680, 480);
        let mut offset = 0;
        for expanded in [false, true, false] {
            view.draw(
                &mut canvas,
                &theme,
                rect,
                &messages,
                &mut offset,
                false,
                expanded,
            );
            assert!(view.rows.iter().any(|row| row.text == "Reviewed source"));
            assert_eq!(
                view.rows
                    .iter()
                    .any(|row| row.text == "Two premises support the goal."),
                expanded
            );
        }
    }

    #[test]
    fn tables_keep_structure_selection_and_literal_pipes() {
        let text = concat!(
            "Use A | B.\n\n",
            "| Name | Meaning | Count |\n",
            "| :--- | :---: | ---: |\n",
            "| `a|b` | سلام \\| café | 42 |\n",
            "A | B\n",
            "| A | B |\n| bad | --- |\n",
            "```text\n| Code | stays |\n```",
        );
        let mut view = Transcript {
            width: 440,
            ..Default::default()
        };
        view.append(&Message::Assistant(text.into()));
        let body = view
            .rows
            .iter()
            .position(|row| row.style == Style::TableBody)
            .unwrap();
        let row = &view.rows[body];
        assert_eq!(row.text, "a|b\tسلام | café\t42");
        assert_eq!(row.cells[0].code[0], 0..3);
        assert!(row.cells[2].inset > row.cells[1].inset);
        view.selection = Some(((body, 0), (body, row.text.len())));
        assert_eq!(view.selected().as_deref(), Some("a|b\tسلام | café\t42"));
        assert!(view
            .rows
            .iter()
            .any(|row| row.style == Style::Body && row.text == "Use A | B."));
        assert!(view
            .rows
            .iter()
            .any(|row| row.style == Style::Body && row.text == "| bad | --- |"));
        assert!(view
            .rows
            .iter()
            .any(|row| row.style == Style::Code && row.text == "| Code | stays |"));
    }

    #[test]
    fn table_resize_and_maximum_response_render() {
        use std::{println, time::Instant};
        let prefix = "| Français | RHS | Note |\n| :--- | ---: | :---: |\n| ";
        let limit = wiseowl_brain::protocol::CONSOLE_UI_MAX_RESPONSE_TEXT_BYTES;
        let end = " | `code` | 長いセル |";
        let message = alloc::format!(
            "{prefix}{}{end}",
            "x".repeat(limit - prefix.len() - end.len())
        );
        assert_eq!(message.len(), limit);
        let mut view = Transcript::default();
        let mut pixels = vec![0; 680 * 480];
        let messages = [Message::Assistant(message)];
        for (width, theme) in [
            (240, Theme::sunlight_dark()),
            (680, Theme::sunlight_light()),
        ] {
            let rect = Rect::new(0, 0, width, 480);
            let mut canvas = Canvas::new(&mut pixels, 680, 680, 480);
            let mut offset = 0;
            let start = Instant::now();
            view.draw(
                &mut canvas,
                &theme,
                rect,
                &messages,
                &mut offset,
                false,
                false,
            );
            let layout = start.elapsed();
            assert!(view.max > 0);
            let scrolls = view.scroll_table(0, 64);
            assert_eq!(scrolls, width == 240);
            let start = Instant::now();
            for _ in 0..30 {
                view.draw(
                    &mut canvas,
                    &theme,
                    rect,
                    &messages,
                    &mut offset,
                    false,
                    false,
                );
            }
            println!(
                "table width={width} bytes={limit} layout_us={} mean_paint_us={}",
                layout.as_micros(),
                start.elapsed().as_micros() / 30
            );
        }
    }

    #[test]
    fn fenced_copy_preserves_whitespace_and_unicode() {
        let mut view = Transcript {
            width: 320,
            ..Default::default()
        };
        let text = "# Heading\n- list\n\n```rust\n  let s = \"سلام\";\n  f(s);\n```\nEnd";
        view.append(&Message::Assistant(text.into()));
        assert_eq!(view.rows[0].copy.as_deref(), Some(text));
        assert!(view.rows[1].style == Style::Heading);
        assert_eq!(view.rows[2].text, "• list");
        let code = view.rows.iter().find(|r| r.style == Style::Block).unwrap();
        assert_eq!(code.copy.as_deref(), Some("  let s = \"سلام\";\n  f(s);"));
    }
    #[test]
    fn wrapping_selection_and_eviction_use_visual_rows() {
        let mut view = Transcript {
            width: 250,
            ..Default::default()
        };
        let s = "Paragraph with `code` and mixed سلام text. ".repeat(20);
        view.append(&Message::Assistant(s.clone()));
        let n = view.rows.len();
        assert!(n > 5);
        view.selection = Some(((n - 2, view.rows[n - 2].text.len()), (1, 0)));
        assert_eq!(view.selected().as_deref(), Some(s.as_str()));
        view.append(&Message::Assistant("Next".into()));
        assert_eq!(view.evict(), n);
        assert!(view.selected().is_none());
    }
}
