use super::*;
use alloc::string::String;
use sunlight_tty::grid::CellWidth;
use sunlight_ui::{clipboard, Event, Point, Theme};

pub const DARK: [u32; 16] = [
    0xFF15191F, 0xFFE06C75, 0xFF98C379, 0xFFE5C07B, 0xFF61AFEF, 0xFFC678DD, 0xFF56B6C2, 0xFFD7DAE0,
    0xFF697383, 0xFFEF8790, 0xFFB3D994, 0xFFF2D399, 0xFF8BC8FF, 0xFFDDA2F0, 0xFF83D4DD, 0xFFF4F6FA,
];
const LIGHT: [u32; 16] = [
    0xfffafafa, 0xffa82026, 0xff23632b, 0xff805900, 0xff1649a0, 0xff733e91, 0xff036268, 0xff292e36,
    0xff595e66, 0xffba2222, 0xff0f7225, 0xff946500, 0xff1054bd, 0xff89339f, 0xff007379, 0xff101418,
];

/// One viewport per terminal. Broadcast pointer events to sibling views and
/// pass keys only to the focused view. Hidden views require no updates.
pub struct TerminalView {
    rect: Rect,
    font: Option<PilotFont>,
    pub selection_color: Option<u32>,
    pub cursor_color: Option<u32>,
    pub palette: Option<[u32; 16]>,
    focused: bool,
    active: bool,
    dragging: bool,
    selection: Option<(usize, usize)>,
    offset: usize,
    pub scrollback_limit: usize,
    history: u64,
    alt: bool,
    dimensions: (usize, usize),
}
impl TerminalView {
    /// None selects the toolkit's built-in MiniType monospace face.
    pub fn new(font: Option<PilotFont>) -> Self {
        Self {
            font,
            rect: Rect::new(0, 0, 0, 0),
            selection_color: None,
            cursor_color: None,
            palette: None,
            focused: false,
            active: true,
            dragging: false,
            selection: None,
            offset: 0,
            scrollback_limit: usize::MAX,
            history: 0,
            alt: false,
            dimensions: (0, 0),
        }
    }
    pub fn set_focus(&mut self, focus: bool) {
        self.focused = focus;
        if !focus {
            self.dragging = false
        }
    }
    pub fn focused(&self) -> bool {
        self.focused && self.active
    }
    pub fn rect(&self) -> Rect {
        self.rect
    }
    pub fn offset(&self) -> usize {
        self.offset
    }
    fn metrics(&self) -> (u32, u32) {
        #[cfg(feature = "fira")]
        if let Some(font) = &self.font {
            return (font.columns_px, font.rows_px);
        }
        (9, 20)
    }
    /// Lay out inside a nonnegative client rectangle. Return the cell geometry.
    pub fn layout(&mut self, rect: Rect) -> Size {
        self.rect = rect;
        let (w, h) = self.metrics();
        let cols = (rect.w.saturating_sub(4) / w).clamp(1, 512);
        let rows = (rect.h.saturating_sub(4) / h).clamp(1, 128);
        Size::new(
            cols as u16,
            rows as u16,
            (cols * w) as u16,
            (rows * h) as u16,
        )
    }
    fn sync(&mut self, g: &TerminalCore) {
        let delta = g.history_lines().wrapping_sub(self.history) as usize;
        if self.alt != g.in_alt_screen() || self.dimensions != (g.cols, g.rows) {
            self.selection = None;
            self.dragging = false;
            self.dimensions = (g.cols, g.rows);
            self.alt = g.in_alt_screen();
            if self.alt {
                self.offset = 0
            }
        }
        if self.offset != 0 {
            self.offset = self
                .offset
                .saturating_add(delta)
                .min(g.scrollback_len().min(self.scrollback_limit));
        } else if delta != 0 {
            self.selection = None
        }
        self.history = g.history_lines();
    }
    fn cell_at(&self, x: i32, y: i32, g: &TerminalCore) -> usize {
        let (w, h) = self.metrics();
        let col = ((x - self.rect.x - 2).max(0) as u32 / w) as usize;
        let row = ((y - self.rect.y - 2).max(0) as u32 / h) as usize;
        row.min(g.rows - 1) * g.cols + col.min(g.cols - 1)
    }
    fn range(&self) -> Option<(usize, usize)> {
        self.selection.map(|(a, b)| (a.min(b), a.max(b)))
    }
    pub fn has_selection(&self) -> bool {
        self.selection.is_some()
    }
    pub fn selected_text(&self, g: &TerminalCore) -> String {
        let mut text = String::new();
        if let Some((start, end)) = self.range() {
            for i in start..=end.min(g.cols * g.rows - 1) {
                if i != start && i % g.cols == 0 {
                    text.push('\n')
                }
                let cell = g.viewport_cell(i / g.cols, i % g.cols, self.offset);
                if cell.width != CellWidth::Continuation {
                    text.push(cell.ch);
                    if let Some(mark) = cell.mark {
                        text.push(mark)
                    }
                }
            }
        }
        text
    }
    pub fn draw(&mut self, canvas: &mut Canvas, theme: &Theme, g: &TerminalCore) {
        self.sync(g);
        let palette = self.palette.unwrap_or_else(|| {
            if theme.bg == Theme::sunlight_light().bg {
                LIGHT
            } else {
                DARK
            }
        });
        let focus = self.focused();
        let selected = self.range();
        let (w, h) = self.metrics();
        canvas.fill_rect(self.rect, if focus { theme.accent } else { theme.border });
        let inner = self.rect.inset(2);
        canvas.fill_rect(inner, Color(palette[0]));
        let Some(area) = inner.intersect(Rect::new(0, 0, canvas.width, canvas.height)) else {
            return;
        };
        let mut surface = canvas.sub_canvas(area);
        for row in 0..g.rows {
            if row as u32 * h >= area.h {
                break;
            }
            #[cfg(feature = "fira")]
            let mut painted_until = 0;
            for col in 0..g.cols {
                #[cfg(feature = "fira")]
                if col < painted_until {
                    continue;
                }
                if col as u32 * w >= area.w {
                    break;
                }
                let cell = g.viewport_cell(row, col, self.offset);
                let span = match cell.width {
                    CellWidth::Continuation => continue,
                    CellWidth::Wide => 2,
                    _ => 1,
                };
                let (r, c) = g.cursor();
                let cursor = focus
                    && g.cursor_visible()
                    && self.offset == 0
                    && r == row
                    && (col..col + span).contains(&c);
                let i = row * g.cols + col;
                let (fg, bg) = if selected.is_some_and(|(a, b)| i <= b && i + span > a) {
                    self.selection_color
                        .map(|bg| (palette[15], bg))
                        .unwrap_or((theme.text_on_accent.0, theme.accent.0))
                } else {
                    if cursor && self.cursor_color.is_some() {
                        (palette[0], self.cursor_color.unwrap_or(palette[7]))
                    } else {
                        cell.colors(&palette, cursor)
                    }
                };
                #[cfg(feature = "fira")]
                if let Some(font) = self.font.as_ref().filter(|_| {
                    cell.width == CellWidth::Single
                        && sun_font::advanced::grid::arabic_cell(cell.ch)
                }) {
                    // An addressed row, TUI screen or partial selection requires
                    // an unambiguous one-to-one cell mapping.
                    let addressed = g.in_alt_screen()
                        || selected.is_some()
                        || (g.cursor_visible()
                            && self.offset == 0
                            && r == row
                            && c >= col
                            && c < g.cols
                            && sun_font::advanced::grid::arabic_cell(
                                g.viewport_cell(row, c, 0).ch,
                            ));
                    let limit = if addressed { col + 1 } else { g.cols };
                    let cells = (col..limit)
                        .map(|n| g.viewport_cell(row, n, self.offset))
                        .take_while(|next| {
                            next.width == CellWidth::Single
                                && next.bold == cell.bold
                                && next.underline == cell.underline
                                && next.colors(&palette, false) == cell.colors(&palette, false)
                        })
                        .map(|next| (next.ch, next.mark));
                    if let Some(run) =
                        sun_font::advanced::grid::GridRun::shape(cells, w, h, font.pixels)
                    {
                        let width = w * run.cells as u32;
                        let mut target = surface.sub_canvas(Rect::new(
                            (col as u32 * w) as i32,
                            (row as u32 * h) as i32,
                            width,
                            h,
                        ));
                        target.fill_rect(Rect::new(0, 0, width, h), Color(bg | 0xff000000));
                        run.paint(|x, y, alpha| {
                            font_pilot::blend_opaque_pixel(
                                &mut target,
                                x as i32,
                                y as i32,
                                Color(fg),
                                alpha,
                            )
                        });
                        if cell.underline {
                            target.hbar(0, h as i32 - 3, width, 1, Color(fg | 0xff000000));
                        }
                        painted_until = col + run.cells;
                        continue;
                    }
                }
                let mut target = surface.sub_canvas(Rect::new(
                    (col as u32 * w) as i32,
                    (row as u32 * h) as i32,
                    w * span as u32,
                    h,
                ));
                paint_cell(
                    &mut target,
                    cell,
                    fg | 0xff000000,
                    bg | 0xff000000,
                    self.font.as_mut(),
                );
            }
        }
    }
    /// Returns whether the view needs repainting. The owner drives pump separately.
    pub fn update<S: TerminalBackend>(
        &mut self,
        event: Event,
        t: &mut Terminal<S>,
    ) -> Result<bool, Error> {
        self.sync(t.core());
        // Preserve physical edges before the stream encoder translates them.
        if let Event::KeyPress {
            keycode,
            extended,
            pressed,
            shift,
            ctrl,
            alt,
            super_key,
        } = event
        {
            let shortcut =
                ctrl && !alt && !super_key && (keycode == 0x2e || (shift && keycode == 0x2f));
            if self.focused() && !shortcut && !t.backend().raw_control_keys() {
                t.flush_before_control()?;
                if t.session.physical_key(PhysicalKey {
                    keycode,
                    extended,
                    pressed,
                    shift,
                    ctrl,
                    alt,
                    super_key,
                })? {
                    let redraw = pressed && (self.offset != 0 || self.has_selection());
                    if pressed {
                        self.offset = 0;
                        self.selection = None;
                    }
                    return Ok(redraw);
                }
            }
        }
        let g = t.core();
        match event {
            Event::FocusChanged { focused } => {
                self.active = focused;
                self.dragging = false;
            }
            Event::MouseDown { x, y, button: 0 } => {
                self.set_focus(self.rect.contains(Point::new(x, y)));
                if self.focused() {
                    let i = self.cell_at(x, y, g);
                    self.selection = Some((i, i));
                    self.dragging = true;
                }
            }
            Event::MouseMove { x, y }
            | Event::Click { x, y }
            | Event::MouseUp { x, y, button: 0 }
                if self.dragging =>
            {
                let i = self.cell_at(x, y, g);
                if let Some((_, end)) = &mut self.selection {
                    *end = i
                }
                if matches!(event, Event::MouseUp { .. } | Event::Click { .. }) {
                    self.dragging = false
                }
            }
            Event::MouseWheel { x, y, delta }
                if self.rect.contains(Point::new(x, y)) && !g.in_alt_screen() =>
            {
                self.offset = self
                    .offset
                    .saturating_add_signed(3 * delta.signum() as isize)
                    .min(g.scrollback_len().min(self.scrollback_limit));
                self.selection = None;
            }
            Event::Key('\x03')
            | Event::KeyPress {
                keycode: 0x2e,
                ctrl: true,
                shift: false,
                alt: false,
                super_key: false,
                pressed: true,
                ..
            } if self.focused() && !t.backend().raw_control_keys() => {
                t.interrupt()?;
                self.offset = 0;
                self.selection = None;
            }
            Event::Key(ch) if self.focused() => {
                let ch = match ch {
                    c if !t.backend().raw_control_keys() => c,
                    '\n' => '\r',
                    '\x08' => '\x7f',
                    c => c,
                };
                t.submit(ch.encode_utf8(&mut [0; 4]).as_bytes())?;
                self.offset = 0;
                self.selection = None;
            }
            Event::KeyPress {
                keycode: 0x2e,
                pressed: false,
                ctrl: true,
                shift: false,
                alt: false,
                super_key: false,
                ..
            } if !t.backend().raw_control_keys() => return Ok(false),
            Event::KeyPress {
                keycode,
                pressed: true,
                ctrl,
                shift,
                alt,
                super_key: false,
                ..
            } if self.focused() => {
                match (ctrl, shift, alt, keycode) {
                    (true, true, false, 0x2e) => {
                        let text = self.selected_text(g);
                        if !text.is_empty() {
                            clipboard::set_text_from(b"TerminalView", &text)
                                .map_err(|_| Error::Clipboard)?
                        }
                        return Ok(false);
                    }
                    (true, true, false, 0x2f) => {
                        t.paste(&clipboard::get_text().map_err(|_| Error::Clipboard)?)?
                    }
                    _ => {
                        let mut bytes = [0; 8];
                        let Some(input) = encode_key(keycode, ctrl, alt, shift, &mut bytes) else {
                            return Ok(false);
                        };
                        t.submit(input)?;
                    }
                }
                self.offset = 0;
                self.selection = None;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn encode_key(code: u8, ctrl: bool, alt: bool, shift: bool, out: &mut [u8; 8]) -> Option<&[u8]> {
    let key: &[u8] = match code {
        1 => b"\x1b",
        14 => b"\x7f",
        15 if shift => b"\x1b[Z",
        15 => b"\t",
        28 => b"\r",
        0x47 => b"\x1b[H",
        0x4f => b"\x1b[F",
        0x49 => b"\x1b[5~",
        0x51 => b"\x1b[6~",
        0x48 => b"\x1b[A",
        0x50 => b"\x1b[B",
        0x4d => b"\x1b[C",
        0x4b => b"\x1b[D",
        0x52 => b"\x1b[2~",
        0x53 => b"\x1b[3~",
        0x3b..=0x3e => &[27, b'O', b'P' + code - 0x3b],
        0x3f..=0x44 => [
            b"\x1b[15~",
            b"\x1b[17~",
            b"\x1b[18~",
            b"\x1b[19~",
            b"\x1b[20~",
            b"\x1b[21~",
        ][(code - 0x3f) as usize],
        0x57 => b"\x1b[23~",
        0x58 => b"\x1b[24~",
        _ if ctrl || alt => {
            let ch = match code {
                2..=11 => b"1234567890"[(code - 2) as usize],
                0x10..=0x1b => b"qwertyuiop[]"[(code - 0x10) as usize],
                0x1e..=0x26 => b"asdfghjkl"[(code - 0x1e) as usize],
                0x2c..=0x32 => b"zxcvbnm"[(code - 0x2c) as usize],
                0x2b => b'\\',
                0x39 => b' ',
                _ => return None,
            };
            &[if ctrl {
                ch & 31
            } else if shift {
                ch.to_ascii_uppercase()
            } else {
                ch
            }]
        }
        _ => return None,
    };
    let start = usize::from(alt);
    out[0] = 27;
    out[start..start + key.len()].copy_from_slice(key);
    Some(&out[..start + key.len()])
}
