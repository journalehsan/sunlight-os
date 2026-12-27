use crate::{
    conversation::{direction_for_text, Message, TextDirection},
    ui::{self, FONT_UI_MEDIUM as BODY, FONT_UI_SMALL as SMALL, FONT_UI_TITLE as TITLE},
};
use alloc::{string::String, vec::Vec};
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
}
struct Row {
    style: Style,
    text: String,
    copy: Option<String>,
    newline: bool,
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
    built: usize,
    visible: usize,
    pub max: usize,
    selection: Option<(Cursor, Cursor)>,
    dragging: bool,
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
            Message::AssistantGrounded { body, citation } => {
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
        });
        let mut lines = body.split('\n').map(|s| s.trim_end_matches('\r'));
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
                if line.starts_with('|') {
                    self.wrap(line, Style::Code);
                    continue;
                }
            }
            self.wrap(line, style);
        }
        if let Some(s) = source {
            for line in s.lines() {
                self.wrap(line, Style::Source);
            }
        }
        self.wrap("", Style::Body);
        self.built += 1;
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
        let end = (i, row.hit(r, p.x));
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
    ) {
        if self.width != r.w {
            *self = Self {
                width: r.w,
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
}

#[cfg(test)]
mod tests {
    use super::*;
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
