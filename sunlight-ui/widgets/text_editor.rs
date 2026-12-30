//! Reusable editable or read-only selectable multiline text surface.

use alloc::string::String;

use crate::event::Event;
use crate::font::VecText;
use crate::geom::{Point, Rect};
use crate::paint::Canvas;
use crate::theme::Theme;

use super::editor_document::{DecorationStyle, History};
use super::text_buffer::{TextBuffer, TextPosition, TextRange};
use super::text_context_menu::{TextCommand, TextContextMenu, TextMenuState, TextWidgetKind};

const KEY_A: u8 = 0x1E;
const KEY_C: u8 = 0x2E;
const KEY_V: u8 = 0x2F;
const KEY_X: u8 = 0x2D;
const KEY_LEFT: u8 = 0x4B;
const KEY_RIGHT: u8 = 0x4D;
const KEY_UP: u8 = 0x48;
const KEY_DOWN: u8 = 0x50;
const KEY_HOME: u8 = 0x47;
const KEY_END: u8 = 0x4F;
const KEY_DELETE: u8 = 0x53;
const KEY_ESC: u8 = 0x01;
const DOUBLE_CLICK_MS: u64 = 350;
const TRIPLE_CLICK_MS: u64 = 520;
const WHEEL_SCROLL_LINES: usize = 3;

#[derive(Debug)]
pub struct TextEditorState {
    pub anchor: Option<TextPosition>,
    pub drag_anchor: Option<TextPosition>,
    pub drag_active: bool,
    pub preferred_col: Option<usize>,
    #[cfg(feature = "rich-label")]
    affinity: core::cell::Cell<usize>,
    pub scroll_line: usize,
    pub scroll_x: u32,
    pub focused: bool,
    last_click_ms: u64,
    last_click_pos: Option<TextPosition>,
    click_count: u8,
    hovered: bool,
    menu: Option<TextContextMenu>,
}

impl TextEditorState {
    pub const fn new() -> Self {
        Self {
            anchor: None,
            drag_anchor: None,
            drag_active: false,
            preferred_col: None,
            #[cfg(feature = "rich-label")]
            affinity: core::cell::Cell::new(usize::MAX),
            scroll_line: 0,
            scroll_x: 0,
            focused: false,
            last_click_ms: 0,
            last_click_pos: None,
            click_count: 0,
            hovered: false,
            menu: None,
        }
    }

    pub fn selection_range(&self, buffer: &TextBuffer) -> Option<TextRange> {
        let anchor = self.anchor?;
        let range = buffer.normalized_range(anchor, buffer.cursor());
        (range.start != range.end).then_some(range)
    }

    pub fn clear_selection(&mut self) {
        self.anchor = None;
        self.drag_anchor = None;
        self.drag_active = false;
    }

    pub fn has_selection(&self, buffer: &TextBuffer) -> bool {
        self.selection_range(buffer).is_some()
    }

    pub fn selected_text(&self, buffer: &TextBuffer) -> Option<String> {
        self.selection_range(buffer)
            .map(|range| buffer.extract_range(range.start, range.end))
    }

    pub fn close_context_menu(&mut self) {
        self.menu = None;
    }

    pub fn context_menu_open(&self) -> bool {
        self.menu.is_some()
    }
}

impl Default for TextEditorState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextEditorResponse {
    pub consumed: bool,
    pub changed: bool,
    pub selection_changed: bool,
    pub command: Option<TextCommand>,
    #[cfg(feature = "app")]
    pub clipboard_error: Option<crate::clipboard::ClipboardError>,
}

impl TextEditorResponse {
    fn consumed() -> Self {
        Self {
            consumed: true,
            ..Self::default()
        }
    }

    fn changed() -> Self {
        Self {
            consumed: true,
            changed: true,
            ..Self::default()
        }
    }

    fn selection() -> Self {
        Self {
            consumed: true,
            selection_changed: true,
            ..Self::default()
        }
    }
}

pub struct TextEditor<'a> {
    pub rect: Rect,
    pub(super) history: Option<&'a mut History>,
    buffer: &'a mut TextBuffer,
    state: &'a mut TextEditorState,
    font: Option<&'a dyn VecText>,
    editable: bool,
    highlight_line: bool,
    caret_visible: bool,
    scheme: Option<&'a super::editor_scheme::EditorScheme>,
    gutter_width: u32,
    menu_bounds: Option<Rect>,
    clipboard_source: &'a [u8],
}

impl<'a> TextEditor<'a> {
    pub fn new(rect: Rect, buffer: &'a mut TextBuffer, state: &'a mut TextEditorState) -> Self {
        Self {
            rect,
            history: None,
            buffer,
            state,
            font: None,
            editable: true,
            highlight_line: false,
            caret_visible: true,
            scheme: None,
            gutter_width: 0,
            menu_bounds: None,
            clipboard_source: b"sunlight-ui",
        }
    }

    /// Construct a read-only multiline surface that still supports selection,
    /// copy, select-all, a text context menu, and the I-beam cursor.
    pub fn selectable(
        rect: Rect,
        buffer: &'a mut TextBuffer,
        state: &'a mut TextEditorState,
    ) -> Self {
        Self::new(rect, buffer, state).read_only()
    }

    pub fn read_only(mut self) -> Self {
        self.editable = false;
        self
    }

    pub fn with_scheme(mut self, scheme: &'a super::editor_scheme::EditorScheme) -> Self {
        self.scheme = Some(scheme);
        self
    }

    pub fn with_current_line(mut self) -> Self {
        self.highlight_line = true;
        self
    }

    pub fn with_editable(mut self, editable: bool) -> Self {
        self.editable = editable && (self.history.is_none() || self.editable);
        self
    }

    pub fn with_font(mut self, font: &'a dyn VecText) -> Self {
        self.font = Some(font);
        self
    }

    pub fn with_caret_visible(mut self, visible: bool) -> Self {
        self.caret_visible = visible;
        self
    }

    pub fn with_gutter_width(mut self, width: u32) -> Self {
        self.gutter_width = width.min(self.rect.w);
        self
    }

    pub fn with_menu_bounds(mut self, bounds: Rect) -> Self {
        self.menu_bounds = Some(bounds);
        self
    }

    pub fn with_clipboard_source(mut self, source: &'a [u8]) -> Self {
        self.clipboard_source = source;
        self
    }

    pub fn visible_line_count(&self) -> usize {
        (self.rect.h / self.line_height().max(1)).max(1) as usize
    }

    pub fn draw(&self, canvas: &mut Canvas, theme: &Theme) {
        self.draw_surface(canvas, theme);
        self.draw_context_menu(canvas, theme);
    }

    pub fn draw_surface(&self, canvas: &mut Canvas, theme: &Theme) {
        let surface = self.scheme.map(|s| s.surface(theme));
        let theme = surface.as_ref().unwrap_or(theme);
        canvas.fill_rect(self.rect, theme.bg);
        if self.gutter_width > 0 {
            let gutter = Rect::new(self.rect.x, self.rect.y, self.gutter_width, self.rect.h);
            if !self.highlight_line || self.scheme.is_some() {
                canvas.fill_rect(gutter, theme.panel_alt);
            }
            canvas.vline(gutter.right() - 1, gutter.y, gutter.h, theme.border);
        }
        if self.highlight_line {
            if let Some(row) = self.buffer.cursor_line.checked_sub(self.state.scroll_line) {
                let top = row as u32 * self.line_height();
                if top < self.rect.h {
                    canvas.fill_rect(
                        Rect::new(
                            self.rect.x,
                            self.rect.y + top as i32,
                            self.rect.w,
                            self.line_height().min(self.rect.h - top),
                        ),
                        self.scheme
                            .map_or_else(|| theme.bg.mix(theme.text, 18), |s| s.current_line),
                    );
                }
            }
        }
        if let Some(range) = self.state.selection_range(self.buffer) {
            self.draw_range(canvas, theme, range, None);
        }

        let line_h = self.line_height() as i32;
        let text_x = self.text_x();
        for row in 0..self.visible_line_count() {
            let line_index = self.state.scroll_line + row;
            let y = self.rect.y + row as i32 * line_h;
            if y + line_h > self.rect.bottom() {
                break;
            }
            let Some(line) = self.buffer.line(line_index) else {
                break;
            };
            if self.gutter_width > 0 {
                let mut number = [0u8; 20];
                let label = decimal(line_index + 1, &mut number);
                let width = self.measure(label) as i32;
                if width + 6 <= self.gutter_width as i32 {
                    self.draw_text(
                        canvas,
                        label,
                        self.rect.x + self.gutter_width as i32 - width - 6,
                        y,
                        theme.text_dim,
                    );
                }
            }
            if text_x >= self.rect.right()
                || text_x >= canvas.width as i32
                || y >= canvas.height as i32
            {
                continue;
            }
            let mut row_canvas = canvas.sub_canvas(Rect::new(
                text_x,
                y,
                (self.rect.right() - text_x) as u32,
                line_h as u32,
            ));
            self.draw_text(
                &mut row_canvas,
                line,
                -(self.state.scroll_x as i32),
                0,
                theme.text,
            );
            if self.state.focused
                && self.editable
                && self.caret_visible
                && line_index == self.buffer.cursor_line
            {
                let prefix = prefix_chars(line, self.buffer.cursor_col);
                let x = self.caret_x(line, prefix) as i32 - self.state.scroll_x as i32;
                row_canvas.vline(
                    x,
                    0,
                    self.line_height().saturating_sub(2),
                    self.scheme.map_or(theme.text, |s| s.cursor),
                );
            }
        }
        if let Some(history) = &self.history {
            let limit = self.state.scroll_line + self.visible_line_count();
            for (_, layer) in &history.layers {
                for item in layer.visible(self.state.scroll_line, limit) {
                    self.draw_range(canvas, theme, item.range, Some(item.style));
                }
            }
        }
    }

    /// Paint sorted, single-line matches without copying the search index.
    pub fn draw_search(
        &self,
        canvas: &mut Canvas,
        theme: &Theme,
        matches: &[TextRange],
        current: Option<usize>,
    ) {
        let first = matches.partition_point(|r| r.start.line < self.state.scroll_line);
        let limit = self.state.scroll_line + self.visible_line_count();
        for (i, &range) in matches
            .iter()
            .enumerate()
            .skip(first)
            .take_while(|(_, r)| r.start.line < limit)
        {
            self.draw_range(
                canvas,
                theme,
                range,
                Some(DecorationStyle::Search {
                    current: current == Some(i),
                }),
            );
        }
    }

    pub fn draw_context_menu(&self, canvas: &mut Canvas, theme: &Theme) {
        if let Some(menu) = self.state.menu {
            menu.draw(canvas, theme, self.font);
        }
    }

    fn draw_range(
        &self,
        canvas: &mut Canvas,
        theme: &Theme,
        range: TextRange,
        style: Option<DecorationStyle>,
    ) {
        use DecorationStyle::*;
        let line_h = self.line_height() as i32;
        let text_x = self.text_x();
        for line_index in range.start.line.max(self.state.scroll_line)
            ..=range.end.line.min(self.buffer.line_count() - 1)
        {
            let row = line_index - self.state.scroll_line;
            let y = self.rect.y + row as i32 * line_h;
            if y >= self.rect.bottom() {
                break;
            }
            let line = self.buffer.line(line_index).unwrap_or("");
            let h = self
                .line_height()
                .saturating_sub(1)
                .min((self.rect.bottom() - y) as u32);
            if let Some(Gutter(color)) = style {
                canvas.fill_rect(
                    Rect::new(self.rect.x, y, self.gutter_width.min(3), h),
                    color,
                );
                continue;
            }
            let start_col = if line_index == range.start.line {
                range.start.col
            } else {
                0
            };
            let end_col = if line_index == range.end.line {
                range.end.col
            } else {
                self.buffer.line_len_chars(line_index)
            };
            let before = prefix_chars(line, start_col);
            let selected = char_slice(line, start_col, end_col);
            let mut paint = |offset: i32, width: u32| {
                let start = text_x + offset - self.state.scroll_x as i32;
                let x = start.max(text_x);
                let end = (start + width.max(4) as i32).min(self.rect.right());
                if end > x {
                    let rect = Rect::new(x, y, (end - x) as u32, h);
                    match style {
                        None => canvas.fill_rect(rect, theme.chrome.selection),
                        Some(Diagnostic(color)) if h > 0 => {
                            canvas.hline(x, rect.bottom() - 1, rect.w, color)
                        }
                        Some(Foreground(color))
                            if x >= 0
                                && y >= 0
                                && x < canvas.width as i32
                                && y < canvas.height as i32 =>
                        {
                            let mut clip = canvas.sub_canvas(rect);
                            self.draw_text(
                                &mut clip,
                                line,
                                text_x - self.state.scroll_x as i32 - x,
                                0,
                                color,
                            );
                        }
                        Some(Search { .. } | Background(_)) => {
                            let fill = match style {
                                Some(Background(color)) => color,
                                _ => {
                                    let current = matches!(style, Some(Search { current: true }));
                                    let c = if current {
                                        self.scheme.map_or(theme.accent, |s| s.search_current)
                                    } else {
                                        self.scheme.map_or(theme.text_dim, |s| s.search)
                                    };
                                    crate::Color::rgba(
                                        c.r(),
                                        c.g(),
                                        c.b(),
                                        if current { 110 } else { 60 },
                                    )
                                }
                            };
                            for py in y..rect.bottom() {
                                for px in x..end {
                                    canvas.blend_pixel(px, py, fill);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            };
            #[cfg(feature = "rich-label")]
            if let Some(layout) = self.font.and_then(|font| font.editing_line(line)) {
                layout.highlight(before.len()..before.len() + selected.len(), &mut paint);
                continue;
            }
            paint(self.measure(before) as i32, self.measure(selected));
        }
    }

    pub fn update(&mut self, event: Event) -> TextEditorResponse {
        if self.state.menu.is_some() {
            match event {
                // Commands are selected by the release-side Click. Retain
                // menu ownership through the preceding button press.
                Event::MouseDown { .. } => return TextEditorResponse::consumed(),
                Event::MouseMove { .. } => {
                    #[cfg(feature = "app")]
                    crate::set_client_cursor(crate::CursorShape::Pointer);
                    self.state.hovered = false;
                    return TextEditorResponse::default();
                }
                _ => {}
            }
        }
        let response = match event {
            Event::Click { x, y } => self.handle_click(x, y),
            Event::MouseDown { x, y, button: 0 } => self.handle_left_down(x, y),
            Event::MouseDown { x, y, button: 1 } => self.handle_right_down(x, y),
            Event::MouseUp { button: 0, .. } => {
                self.state.drag_anchor = None;
                self.state.drag_active = false;
                TextEditorResponse::default()
            }
            Event::MouseMove { x, y } => {
                self.update_text_cursor(x, y);
                self.handle_drag(x, y)
            }
            Event::MouseWheel { x, y, delta } => self.handle_mouse_wheel(x, y, delta),
            Event::Key(ch) if self.state.focused && self.editable && self.state.menu.is_none() => {
                self.handle_text(ch)
            }
            Event::KeyPress {
                keycode,
                pressed: true,
                shift,
                ctrl,
                alt: false,
                super_key: false,
                ..
            } if self.state.focused => {
                if keycode == KEY_ESC && self.state.menu.take().is_some() {
                    TextEditorResponse::consumed()
                } else if ctrl {
                    self.handle_shortcut(keycode, shift)
                } else if self.state.menu.is_none() {
                    self.handle_navigation_or_delete(keycode, shift)
                } else {
                    TextEditorResponse::default()
                }
            }
            Event::FocusChanged { focused: false } => {
                self.state.focused = false;
                self.state.drag_anchor = None;
                self.state.drag_active = false;
                self.state.menu = None;
                TextEditorResponse::consumed()
            }
            Event::PointerOwnership { owned: false, .. } => {
                self.state.drag_anchor = None;
                self.state.drag_active = false;
                self.state.hovered = false;
                TextEditorResponse::default()
            }
            _ => TextEditorResponse::default(),
        };
        if response.changed || response.selection_changed {
            self.ensure_cursor_visible();
        }
        response
    }

    fn handle_mouse_wheel(&mut self, x: i32, y: i32, delta: i16) -> TextEditorResponse {
        if delta == 0 || !self.rect.contains(Point::new(x, y)) {
            return TextEditorResponse::default();
        }

        let detents = if delta.unsigned_abs() >= 120 {
            delta as i32 / 120
        } else {
            delta.signum() as i32
        };
        let line_delta = detents.saturating_mul(WHEEL_SCROLL_LINES as i32);
        let old_scroll = self.state.scroll_line;
        let max_scroll = self
            .buffer
            .line_count()
            .saturating_sub(self.visible_line_count());
        self.state.scroll_line = if line_delta > 0 {
            old_scroll
                .saturating_add(line_delta as usize)
                .min(max_scroll)
        } else {
            old_scroll.saturating_sub(line_delta.unsigned_abs() as usize)
        };

        if self.state.scroll_line != old_scroll {
            TextEditorResponse::consumed()
        } else {
            TextEditorResponse::default()
        }
    }

    /// Execute a widget-local editing command (for example from an application
    /// toolbar) through the same path used by shortcuts and the context menu.
    pub fn command(&mut self, command: TextCommand) -> TextEditorResponse {
        let response = self.execute(command);
        if response.changed || response.selection_changed {
            self.ensure_cursor_visible();
        }
        response
    }

    fn handle_click(&mut self, x: i32, y: i32) -> TextEditorResponse {
        let point = Point::new(x, y);
        if let Some(menu) = self.state.menu.take() {
            if let Some(command) = menu.command_at(point) {
                return self.execute(command);
            }
            return TextEditorResponse::consumed();
        }
        if self.state.drag_anchor.take().is_some() {
            self.state.drag_active = false;
            return TextEditorResponse::selection();
        }
        if !self.rect.contains(point) {
            let consumed = self.state.focused;
            self.state.focused = false;
            return TextEditorResponse {
                consumed,
                ..TextEditorResponse::default()
            };
        }
        self.state.focused = true;
        self.state.clear_selection();
        self.buffer.set_cursor(self.position_at(x, y));
        TextEditorResponse::selection()
    }

    fn handle_left_down(&mut self, x: i32, y: i32) -> TextEditorResponse {
        if !self.rect.contains(Point::new(x, y)) {
            return TextEditorResponse::default();
        }
        self.state.focused = true;
        self.state.menu = None;
        let position = self.position_at(x, y);
        let now = current_millis();
        let same_spot = self.state.last_click_pos == Some(position);
        let elapsed = now.saturating_sub(self.state.last_click_ms);
        if same_spot && elapsed <= TRIPLE_CLICK_MS && self.state.click_count >= 2 {
            if let Some(range) = self.buffer.line_range_at(position.line) {
                self.buffer.set_cursor(range.end);
                self.state.anchor = Some(range.start);
            }
            self.state.click_count = 3;
        } else if same_spot && elapsed <= DOUBLE_CLICK_MS {
            if let Some(range) = self.buffer.word_range_at(position) {
                self.buffer.set_cursor(range.end);
                self.state.anchor = Some(range.start);
            } else {
                self.buffer.set_cursor(position);
                self.state.clear_selection();
            }
            self.state.click_count = 2;
        } else {
            self.buffer.set_cursor(position);
            self.state.clear_selection();
            self.state.drag_anchor = Some(position);
            self.state.click_count = 1;
        }
        self.state.last_click_ms = now;
        self.state.last_click_pos = Some(position);
        TextEditorResponse::selection()
    }

    fn handle_right_down(&mut self, x: i32, y: i32) -> TextEditorResponse {
        if !self.rect.contains(Point::new(x, y)) {
            return TextEditorResponse::default();
        }
        self.state.focused = true;
        let position = self.position_at(x, y);
        let inside_selection = self
            .state
            .selection_range(self.buffer)
            .is_some_and(|range| position >= range.start && position <= range.end);
        if !inside_selection {
            self.buffer.set_cursor(position);
            self.state.clear_selection();
        }
        let kind = if self.editable {
            TextWidgetKind::EditableMultiline
        } else {
            TextWidgetKind::SelectableReadOnly
        };
        let state = TextMenuState {
            kind,
            has_selection: self.state.has_selection(self.buffer),
            has_text: !self.buffer.is_content_empty(),
            can_paste: self.editable && clipboard_text_available(),
            can_delete: self.editable
                && (self.state.has_selection(self.buffer)
                    || self.buffer.cursor() != self.buffer.document_end()),
            can_undo: self.editable && self.history.as_ref().is_some_and(|h| h.can_step(false)),
            can_redo: self.editable && self.history.as_ref().is_some_and(|h| h.can_step(true)),
        };
        self.state.menu = Some(TextContextMenu::open_at(
            x,
            y,
            self.resolved_menu_bounds(),
            state,
        ));
        TextEditorResponse::consumed()
    }

    fn handle_drag(&mut self, x: i32, y: i32) -> TextEditorResponse {
        let Some(anchor) = self.state.drag_anchor else {
            return TextEditorResponse::default();
        };
        if !self.rect.contains(Point::new(x, y)) {
            return TextEditorResponse::default();
        }
        let position = self.position_at(x, y);
        self.state.drag_active = true;
        self.state.anchor = Some(anchor);
        self.buffer.set_cursor(position);
        TextEditorResponse::selection()
    }

    fn handle_shortcut(&mut self, keycode: u8, shift: bool) -> TextEditorResponse {
        if matches!(keycode, KEY_LEFT | KEY_RIGHT | KEY_HOME | KEY_END) {
            let before = self.buffer.cursor();
            let moved = match keycode {
                KEY_LEFT => self.buffer.move_word_left(),
                KEY_RIGHT => self.buffer.move_word_right(),
                KEY_HOME => self.buffer.move_document_home(),
                _ => self.buffer.move_document_end(),
            };
            return self.finish_navigation(before, moved, shift, false);
        }
        let command = match keycode {
            0x2c if self.history.is_some() && !shift => Some(TextCommand::Undo),
            0x2c | 0x15 if self.history.is_some() => Some(TextCommand::Redo),
            KEY_A => Some(TextCommand::SelectAll),
            KEY_C => Some(TextCommand::Copy),
            KEY_X if self.editable => Some(TextCommand::Cut),
            KEY_V if self.editable => Some(TextCommand::Paste),
            _ => None,
        };
        command
            .map(|command| self.execute(command))
            .unwrap_or_default()
    }

    fn handle_navigation_or_delete(&mut self, keycode: u8, shift: bool) -> TextEditorResponse {
        if keycode == KEY_DELETE && self.editable {
            let changed = self.delete_adjacent(false);
            return if changed {
                TextEditorResponse::changed()
            } else {
                TextEditorResponse::consumed()
            };
        }
        let before = self.buffer.cursor();
        let moved = match keycode {
            KEY_LEFT | KEY_RIGHT => self.horizontal(keycode == KEY_LEFT),
            KEY_UP => {
                let preferred = self.state.preferred_col.unwrap_or(self.buffer.cursor_col);
                let moved = self.buffer.move_up();
                if moved {
                    self.buffer.cursor_col =
                        preferred.min(self.buffer.line_len_chars(self.buffer.cursor_line));
                    self.state.preferred_col = Some(preferred);
                }
                moved
            }
            KEY_DOWN => {
                let preferred = self.state.preferred_col.unwrap_or(self.buffer.cursor_col);
                let moved = self.buffer.move_down();
                if moved {
                    self.buffer.cursor_col =
                        preferred.min(self.buffer.line_len_chars(self.buffer.cursor_line));
                    self.state.preferred_col = Some(preferred);
                }
                moved
            }
            KEY_HOME => self.buffer.move_home(),
            KEY_END => self.buffer.move_end(),
            _ => false,
        };
        if !matches!(
            keycode,
            KEY_LEFT | KEY_RIGHT | KEY_HOME | KEY_END | KEY_UP | KEY_DOWN
        ) {
            return TextEditorResponse::default();
        }
        self.finish_navigation(before, moved, shift, matches!(keycode, KEY_UP | KEY_DOWN))
    }
    fn finish_navigation(
        &mut self,
        before: TextPosition,
        moved: bool,
        shift: bool,
        vertical: bool,
    ) -> TextEditorResponse {
        if !moved && (shift || !self.state.has_selection(self.buffer)) {
            return TextEditorResponse::default();
        }
        if !vertical {
            self.state.preferred_col = None;
        }
        if shift {
            self.state.anchor.get_or_insert(before);
        } else {
            self.state.clear_selection();
        }
        TextEditorResponse::selection()
    }

    fn handle_text(&mut self, ch: char) -> TextEditorResponse {
        let anchor = self.state.anchor;
        let changed = match ch {
            '\u{8}' => self.delete_adjacent(true),
            '\n' => self.replace_selection_with("\n"),
            '\r' => false,
            value if !value.is_control() => {
                let mut bytes = [0u8; 4];
                self.replace_selection_with(value.encode_utf8(&mut bytes))
            }
            _ => false,
        };
        if changed {
            self.state.preferred_col = None;
            TextEditorResponse::changed()
        } else if anchor != self.state.anchor {
            TextEditorResponse::selection()
        } else {
            TextEditorResponse::default()
        }
    }

    fn execute(&mut self, command: TextCommand) -> TextEditorResponse {
        let mut response = TextEditorResponse {
            consumed: true,
            command: Some(command),
            ..TextEditorResponse::default()
        };
        match command {
            TextCommand::Copy => {
                let Some(text) = self.state.selected_text(self.buffer) else {
                    response.command = None;
                    return response;
                };
                #[cfg(not(feature = "app"))]
                let _ = &text;
                #[cfg(feature = "app")]
                if let Err(error) = crate::clipboard::set_text_from(self.clipboard_source, &text) {
                    response.clipboard_error = Some(error);
                }
            }
            TextCommand::Cut if self.editable => {
                let Some(text) = self.state.selected_text(self.buffer) else {
                    response.command = None;
                    return response;
                };
                #[cfg(not(feature = "app"))]
                let _ = &text;
                #[cfg(feature = "app")]
                match crate::clipboard::set_text_from(self.clipboard_source, &text) {
                    Ok(()) => response.changed = self.delete_selection(),
                    Err(error) => response.clipboard_error = Some(error),
                }
            }
            TextCommand::Paste if self.editable =>
            {
                #[cfg(feature = "app")]
                match crate::clipboard::get_text() {
                    Ok(text) => {
                        let anchor = self.state.anchor;
                        response.changed = self.replace_selection_with(&text);
                        response.selection_changed = anchor != self.state.anchor;
                    }
                    Err(error) => response.clipboard_error = Some(error),
                }
            }
            TextCommand::Delete if self.editable => {
                response.changed = self.delete_adjacent(false);
                if !response.changed {
                    response.command = None;
                }
            }
            TextCommand::SelectAll => {
                if self.buffer.is_content_empty() {
                    response.command = None;
                    return response;
                }
                let range = self.buffer.select_all_range();
                self.buffer.set_cursor(range.end);
                self.state.anchor = Some(range.start);
                response.selection_changed = true;
            }
            TextCommand::Undo | TextCommand::Redo if self.editable && self.history.is_some() => {
                response.changed = self.history.as_mut().unwrap().step(
                    self.buffer,
                    self.state,
                    command == TextCommand::Redo,
                );
            }
            TextCommand::Undo
            | TextCommand::Redo
            | TextCommand::Cut
            | TextCommand::Paste
            | TextCommand::Delete => {}
        }
        response
    }

    // TextPosition stays scalar-based for persistence and undo. The widget
    // advances only between extended graphemes, even without an outline font.
    fn logical_step(&mut self, back: bool) -> bool {
        use unicode_segmentation::UnicodeSegmentation;
        let pos = self.buffer.cursor();
        if let Some(text) = self.buffer.line(pos.line).filter(|s| !s.is_ascii()) {
            if let Some(byte) = self.buffer.byte_in_line(pos) {
                let next = if back {
                    text.grapheme_indices(true)
                        .rev()
                        .find(|&(i, _)| i < byte)
                        .map(|(i, _)| i)
                } else {
                    text.grapheme_indices(true)
                        .map(|(i, g)| i + g.len())
                        .find(|&i| i > byte)
                };
                if let Some(target) = next.and_then(|i| self.buffer.position_at_byte(pos.line, i)) {
                    self.buffer.set_cursor(target);
                    return true;
                }
            }
        }
        if back {
            self.buffer.move_left()
        } else {
            self.buffer.move_right()
        }
    }

    #[cfg(feature = "rich-label")]
    fn current_stop(&self, layout: &dyn crate::font::EditingLine, byte: usize) -> Option<usize> {
        let index = self.state.affinity.get();
        if index < layout.stops() && layout.stop(index).0 == byte {
            Some(index)
        } else {
            (0..layout.stops()).find(|&i| layout.stop(i).0 == byte)
        }
    }

    fn horizontal(&mut self, left: bool) -> bool {
        #[cfg(feature = "rich-label")]
        {
            let pos = self.buffer.cursor();
            if let Some(layout) = self
                .buffer
                .line(pos.line)
                .and_then(|text| self.font?.editing_line(text))
            {
                if let Some(i) = self
                    .buffer
                    .byte_in_line(pos)
                    .and_then(|byte| self.current_stop(&*layout, byte))
                {
                    let next = if left {
                        i.checked_sub(1)
                    } else {
                        (i + 1 < layout.stops()).then_some(i + 1)
                    };
                    if let Some(index) = next {
                        if let Some(target) =
                            self.buffer.position_at_byte(pos.line, layout.stop(index).0)
                        {
                            self.state.affinity.set(index);
                            self.buffer.set_cursor(target);
                            return true;
                        }
                    }
                    // Cross a line only at a logical endpoint.
                    let byte = layout.stop(i).0;
                    if byte == 0 {
                        return self.logical_step(true);
                    }
                    if self
                        .buffer
                        .line(pos.line)
                        .is_some_and(|line| byte == line.len())
                    {
                        return self.logical_step(false);
                    }
                    return false;
                }
            }
        }
        self.logical_step(left)
    }

    fn delete_adjacent(&mut self, back: bool) -> bool {
        if self.state.has_selection(self.buffer) {
            return self.delete_selection();
        }
        let start = self.buffer.cursor();
        self.logical_step(back);
        let end = self.buffer.cursor();
        self.buffer.set_cursor(start);
        self.replace(TextRange { start, end }, "")
    }

    fn delete_selection(&mut self) -> bool {
        let Some(range) = self.state.selection_range(self.buffer) else {
            return false;
        };
        self.replace(range, "")
    }

    fn replace_selection_with(&mut self, text: &str) -> bool {
        let start = self.buffer.cursor();
        let range = self
            .state
            .selection_range(self.buffer)
            .unwrap_or(TextRange { start, end: start });
        let changed = self.replace(range, text);
        // Retyping the selected text still collapses the selection. It
        // does not invalidate provider results or consume an undo entry.
        if !changed && range.start != range.end {
            self.buffer.set_cursor(range.end);
            self.state.clear_selection();
            self.state.preferred_col = None;
        }
        changed
    }

    fn replace(&mut self, range: TextRange, text: &str) -> bool {
        if let Some(history) = &mut self.history {
            return history.edit(self.buffer, self.state, range, text);
        }
        let changed = self.buffer.replace_range(range.start, range.end, text);
        self.state.clear_selection();
        changed
    }

    fn caret_x(&self, _line: &str, prefix: &str) -> u32 {
        #[cfg(feature = "rich-label")]
        if let Some(layout) = self.font.and_then(|font| font.editing_line(_line)) {
            if let Some(i) = self.current_stop(&*layout, prefix.len()) {
                return layout.stop(i).1.max(0) as u32;
            }
        }
        self.measure(prefix)
    }

    pub fn reveal_column(&mut self) {
        let line = self.buffer.line(self.buffer.cursor_line).unwrap_or("");
        let x = self.caret_x(line, prefix_chars(line, self.buffer.cursor_col));
        let width = (self.rect.right() - self.text_x()).max(1) as u32;
        self.state.scroll_x = self.state.scroll_x.clamp(x.saturating_sub(width - 1), x);
    }

    /// Scroll independently of the caret. Horizontal units are pixels.
    pub fn scroll_to(&mut self, line: usize, x: u32) {
        self.state.scroll_line = line.min(
            self.buffer
                .line_count()
                .saturating_sub(self.visible_line_count()),
        );
        self.state.scroll_x = x.min(i32::MAX as u32);
    }

    pub fn ensure_cursor_visible(&mut self) {
        self.reveal_column();
        let visible = self.visible_line_count();
        if self.buffer.cursor_line < self.state.scroll_line {
            self.state.scroll_line = self.buffer.cursor_line;
        } else if self.buffer.cursor_line >= self.state.scroll_line + visible {
            self.state.scroll_line = self.buffer.cursor_line + 1 - visible;
        }
    }

    fn position_at(&self, x: i32, y: i32) -> TextPosition {
        let line_h = self.line_height().max(1) as i32;
        let row = ((y - self.rect.y).max(0) / line_h) as usize;
        let line = (self.state.scroll_line + row).min(self.buffer.line_count().saturating_sub(1));
        let relative_x = (x - self.text_x()).max(0) as u32 + self.state.scroll_x;
        let text = self.buffer.line(line).unwrap_or("");
        #[cfg(feature = "rich-label")]
        if let Some(layout) = self.font.and_then(|font| font.editing_line(text)) {
            if layout.stops() > 0 {
                let index = layout.hit(relative_x as i32);
                self.state.affinity.set(index);
                let (byte, _) = layout.stop(index);
                if let Some(prefix) = text.get(..byte) {
                    return TextPosition {
                        line,
                        col: prefix.chars().count(),
                    };
                }
            }
        }
        let mut col = 0usize;
        for (index, ch) in text.char_indices() {
            let end = index + ch.len_utf8();
            let left = self.measure(&text[..index]);
            let right = self.measure(&text[..end]);
            if relative_x < left + (right.saturating_sub(left) / 2) {
                return TextPosition { line, col };
            }
            col += 1;
            if relative_x < right {
                return TextPosition { line, col };
            }
        }
        TextPosition { line, col }
    }

    fn text_x(&self) -> i32 {
        self.rect.x + self.gutter_width as i32 + if self.gutter_width > 0 { 8 } else { 6 }
    }

    fn line_height(&self) -> u32 {
        self.font
            .map(|font| font.line_height().max(1))
            .unwrap_or(crate::paint::font::GLYPH_H.max(1))
    }

    fn measure(&self, text: &str) -> u32 {
        self.font
            .map(|font| font.measure_w(text))
            .unwrap_or_else(|| Canvas::measure_text(text))
    }

    fn draw_text(
        &self,
        canvas: &mut Canvas,
        text: &str,
        x: i32,
        y: i32,
        color: crate::theme::Color,
    ) {
        if let Some(font) = self.font {
            font.draw(canvas, text, x, y, color);
        } else {
            canvas.draw_text(x, y, text, color);
        }
    }

    fn update_text_cursor(&mut self, x: i32, y: i32) {
        let hovered = self.rect.contains(Point::new(x, y));
        #[cfg(feature = "app")]
        if hovered != self.state.hovered {
            crate::set_client_cursor(if hovered {
                crate::CursorShape::Text
            } else {
                crate::CursorShape::Pointer
            });
        }
        self.state.hovered = hovered;
    }

    fn resolved_menu_bounds(&self) -> Rect {
        if let Some(bounds) = self.menu_bounds {
            return bounds;
        }
        #[cfg(feature = "app")]
        if let Some(bounds) = crate::app::active_client_bounds() {
            return bounds;
        }
        Rect::new(0, 0, 4096, 4096)
    }
}

fn clipboard_text_available() -> bool {
    #[cfg(feature = "app")]
    {
        crate::clipboard::text_available()
    }
    #[cfg(not(feature = "app"))]
    {
        false
    }
}

fn prefix_chars(text: &str, count: usize) -> &str {
    let end = text
        .char_indices()
        .nth(count)
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    &text[..end]
}

fn char_slice(text: &str, start: usize, end: usize) -> &str {
    let start = text
        .char_indices()
        .nth(start)
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    let end = text
        .char_indices()
        .nth(end)
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    &text[start..end.max(start)]
}

fn decimal(mut value: usize, buffer: &mut [u8; 20]) -> &str {
    if value == 0 {
        buffer[19] = b'0';
        return core::str::from_utf8(&buffer[19..]).unwrap_or("0");
    }
    let mut index = buffer.len();
    while value > 0 && index > 0 {
        index -= 1;
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    core::str::from_utf8(&buffer[index..]).unwrap_or("")
}

#[cfg(all(feature = "wayland", target_os = "linux"))]
fn current_millis() -> u64 {
    use std::{sync::OnceLock, time::Instant};
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

#[cfg(all(feature = "app", not(all(feature = "wayland", target_os = "linux"))))]
fn current_millis() -> u64 {
    sunlight_ipc::monotonic_millis()
}

#[cfg(not(feature = "app"))]
fn current_millis() -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::{TextEditor, TextEditorState, KEY_A, KEY_DELETE, KEY_LEFT};
    use crate::widgets::TextBuffer;
    use crate::{Event, Rect};

    #[test]
    fn editable_surface_handles_selection_and_deletion() {
        let mut buffer = TextBuffer::from_utf8("hello\nworld");
        let mut state = TextEditorState::new();
        state.focused = true;
        buffer.move_end();
        let mut editor = TextEditor::new(Rect::new(0, 0, 200, 100), &mut buffer, &mut state);
        assert!(
            editor
                .update(Event::key_press(KEY_LEFT, true, true, false, false, false))
                .selection_changed
        );
        assert!(
            editor
                .update(Event::key_press(
                    KEY_DELETE, true, false, false, false, false
                ))
                .changed
        );
        assert_eq!(buffer.line(0), Some("hell"));
    }

    #[test]
    fn read_only_surface_selects_but_does_not_delete() {
        let mut buffer = TextBuffer::from_utf8("hello");
        let mut state = TextEditorState::new();
        state.focused = true;
        let mut editor =
            TextEditor::new(Rect::new(0, 0, 200, 100), &mut buffer, &mut state).read_only();
        assert!(
            editor
                .update(Event::key_press(KEY_A, true, false, true, false, false))
                .selection_changed
        );
        assert!(
            !editor
                .update(Event::key_press(
                    KEY_DELETE, true, false, false, false, false
                ))
                .changed
        );
        assert_eq!(buffer.to_utf8_string(), "hello");
    }

    #[test]
    fn context_menu_keeps_mouse_press_until_click() {
        let mut buffer = TextBuffer::from_utf8("hello");
        let mut state = TextEditorState::new();
        let rect = Rect::new(0, 0, 200, 100);
        let mut editor = TextEditor::new(rect, &mut buffer, &mut state);
        assert!(editor.update(Event::mouse_down(10, 10, 1)).consumed);
        assert!(editor.state.context_menu_open());
        assert!(editor.update(Event::mouse_down(12, 12, 0)).consumed);
        assert!(editor.state.context_menu_open());
    }

    #[test]
    fn horizontal_reveal_preserves_unicode_hit_testing() {
        let mut buffer = TextBuffer::from_utf8("abcسلامdefghijklmnopqrstuvwxyz");
        buffer.move_end();
        let mut state = TextEditorState::new();
        let mut editor = TextEditor::new(Rect::new(0, 0, 90, 50), &mut buffer, &mut state);
        editor.reveal_column();
        assert!(editor.state.scroll_x > 0);
        assert_eq!(editor.position_at(89, 0), editor.buffer.cursor());
        editor.buffer.move_home();
        editor.reveal_column();
        assert_eq!(editor.state.scroll_x, 0);
    }

    #[test]
    fn mouse_wheel_scrolls_and_clamps_inside_editor() {
        let mut buffer = TextBuffer::from_utf8("0\n1\n2\n3\n4\n5\n6\n7\n8\n9");
        let mut state = TextEditorState::new();
        let rect = Rect::new(0, 0, 200, 1);
        let mut editor = TextEditor::new(rect, &mut buffer, &mut state);

        assert!(editor.update(Event::mouse_wheel(10, 0, 1)).consumed);
        assert_eq!(editor.state.scroll_line, 3);

        assert!(editor.update(Event::mouse_wheel(10, 0, 120)).consumed);
        assert_eq!(editor.state.scroll_line, 6);

        assert!(editor.update(Event::mouse_wheel(10, 0, -1)).consumed);
        assert_eq!(editor.state.scroll_line, 3);

        assert!(!editor.update(Event::mouse_wheel(250, 0, 1)).consumed);
        assert_eq!(editor.state.scroll_line, 3);

        assert!(editor.update(Event::mouse_wheel(10, 0, 1200)).consumed);
        assert_eq!(editor.state.scroll_line, 9);
        assert!(!editor.update(Event::mouse_wheel(10, 0, 1)).consumed);
    }
}
