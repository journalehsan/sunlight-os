use crate::ui::FONT_UI_MEDIUM;
use alloc::{string::String, vec::Vec};
use sunlight_ui::font::label::wrap_label;
use sunlight_ui::{
    widgets::{TextBuffer, TextEditor, TextEditorState},
    Canvas, Event, Rect, Theme, VecText,
};
pub struct Composer {
    pub rect: Rect,
    pub active: bool,
    text: String,
    buffer: TextBuffer,
    state: TextEditorState,
}
impl Composer {
    pub fn new() -> Self {
        let mut state = TextEditorState::new();
        state.focused = true;
        Self {
            rect: Rect::new(0, 0, 0, 0),
            active: true,
            text: String::new(),
            buffer: TextBuffer::new(),
            state,
        }
    }
    fn rows(&self, width: u32) -> Vec<(usize, usize, String)> {
        let mut rows = Vec::new();
        for (line, s) in self.buffer.lines().iter().enumerate() {
            let mut start = 0;
            if s.is_empty() {
                rows.push((line, 0, String::new()));
            }
            for part in wrap_label(s, width.saturating_sub(34), &FONT_UI_MEDIUM) {
                let len = part.chars().count();
                rows.push((line, start, part));
                start += len;
            }
        }
        rows
    }
    pub fn height(&self, width: u32) -> u32 {
        (self.rows(width).len().min(5) as u32 * FONT_UI_MEDIUM.line_height() + 20).max(44)
    }
    pub fn value(&self) -> &str {
        &self.text
    }
    pub fn set_text(&mut self, s: &str) {
        self.buffer = TextBuffer::from_utf8(s);
        self.buffer.cursor_line = self.buffer.line_count() - 1;
        self.buffer.move_end();
        self.text = String::from(s);
        self.state = TextEditorState::new();
        self.state.focused = true;
        self.active = true;
    }
    fn editor(&mut self) -> TextEditor<'_> {
        TextEditor::new(
            self.rect.inset(if self.rect.h < 40 { 0 } else { 9 }),
            &mut self.buffer,
            &mut self.state,
        )
        .with_font(&FONT_UI_MEDIUM)
        .with_clipboard_source(b"wiseowl")
    }
    pub fn draw(&mut self, c: &mut Canvas, t: &Theme) {
        c.fill_rounded_rect(self.rect, 10, t.panel);
        c.stroke_rounded_rect(
            self.rect,
            10,
            1,
            if self.active { t.accent } else { t.border },
        );
        let mut surface = t.clone();
        surface.bg = t.panel;
        let rows = self.rows(self.rect.w);
        if rows.len() == self.buffer.line_count() {
            let visible = self.editor().visible_line_count();
            self.state.scroll_line = self
                .state
                .scroll_line
                .min(rows.len().saturating_sub(visible));
            self.editor().draw(c, &surface);
        } else {
            // The editor retains logical lines for clipboard and undo. Soft
            // breaks are presentation only, so they never enter the request.
            let caret = rows
                .iter()
                .rposition(|(line, start, _)| {
                    *line == self.buffer.cursor_line && *start <= self.buffer.cursor_col
                })
                .unwrap_or(0);
            let f = &FONT_UI_MEDIUM;
            let h = f.line_height();
            let count = (self.rect.h.saturating_sub(16) / h).max(1) as usize;
            let first = (caret + 1).saturating_sub(count);
            for (i, (_, start, s)) in rows.iter().enumerate().skip(first).take(count) {
                let x = self.rect.x + 15;
                let y = self.rect.y + 9 + (i - first) as i32 * h as i32;
                f.draw(c, s, x, y, t.text);
                if self.active && i == caret {
                    let byte = s
                        .char_indices()
                        .nth(self.buffer.cursor_col - *start)
                        .map_or(s.len(), |(i, _)| i);
                    let dx = sunlight_ui::widgets::caret_x_at_byte(Some(f), s, byte);
                    c.vline(x + dx as i32, y, h, t.accent);
                }
            }
            self.editor().draw_context_menu(c, t);
        }
        if self.text.is_empty() {
            FONT_UI_MEDIUM.draw_vcenter(
                c,
                "Ask Wise Owl…",
                self.rect.x + 21,
                self.rect.y,
                self.rect.h,
                t.text_dim,
            );
        }
    }
    pub fn update(&mut self, e: Event) -> bool {
        if matches!(e, Event::FocusChanged { focused: true }) {
            self.state.focused = true;
        }
        let r = self.editor().update(e);
        if r.changed {
            self.text = self.buffer.to_utf8_string();
        }
        self.active = self.state.focused;
        r.changed || r.consumed || r.selection_changed
    }
}
