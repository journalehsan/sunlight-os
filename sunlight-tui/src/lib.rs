//! Native terminal presentation and the original optional boot framebuffer UI.

#![no_std]
#![allow(dead_code)]

#[cfg(test)]
extern crate std;
pub mod columns;
pub mod file_style;
pub mod formatting;
pub mod glyphs;
pub mod icons;
pub mod output;
#[cfg(test)]
mod terminal_tests;
pub mod theme;
pub mod width;
#[cfg(feature = "ratatui")]
extern crate alloc;
#[cfg(feature = "ratatui")]
pub use ratatui_core as ratatui;
#[cfg(feature = "ratatui")]
pub mod backend;
#[cfg(feature = "ratatui")]
pub mod input;
#[cfg(all(feature = "ratatui", feature = "native"))]
pub mod session;
#[cfg(feature = "ratatui")]
pub mod widgets;
#[cfg(feature = "native")]
pub fn is_terminal(fd: i32) -> bool {
    unsafe { sunlight_libc::fd::isatty(fd) == 1 }
}

#[cfg(feature = "framebuffer")]
mod draw;
#[cfg(feature = "framebuffer")]
pub mod fmt;
#[cfg(feature = "framebuffer")]
pub mod font;
#[cfg(feature = "framebuffer")]
pub mod fontatlas;
#[cfg(feature = "framebuffer")]
pub mod framebuffer;
#[cfg(feature = "framebuffer")]
pub mod interaction;
#[cfg(feature = "framebuffer")]
pub mod layout;
#[cfg(feature = "framebuffer")]
mod modes;
#[cfg(feature = "framebuffer")]
mod splash;
#[cfg(feature = "framebuffer")]
pub mod tga;

#[cfg(feature = "framebuffer")]
pub use layout::ANSI_COLORS;
#[cfg(feature = "framebuffer")]
pub use modes::debug::LogBuffer;
#[cfg(feature = "framebuffer")]
pub use splash::{BootMode, SplashScreen};

#[cfg(feature = "framebuffer")]
mod chrome;

#[cfg(feature = "framebuffer")]
pub unsafe fn refresh_login_header(
    addr: *mut u32,
    width: u32,
    height: u32,
    pitch: u32,
    status: &[u8],
) {
    let mut fb = framebuffer::Framebuffer::from_limine(addr, width, height, pitch);
    fb.fill_rect(0, 0, width, layout::HEADER_HEIGHT, layout::palette::SURFACE);
    chrome::header(&mut fb, core::str::from_utf8(status).unwrap_or(""), None);
}

#[cfg(feature = "framebuffer")]
mod terminal_cell;
#[cfg(feature = "framebuffer")]
pub use terminal_cell::{paint_terminal_symbol, TermCell};

#[cfg(feature = "framebuffer")]
fn draw_terminal_glyph(
    fb: &mut framebuffer::Framebuffer,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    ch: char,
    color: u32,
) {
    if ch == ' '
        || paint_terminal_symbol(ch, width, height, |left, top, w, h| {
            fb.fill_rect(x + left, y + top, w, h, color);
        })
    {
        return;
    }
    #[cfg(feature = "shaped-grid")]
    if !ch.is_ascii() {
        use icons::{Icon, MaterialV1, SymbolProfile};
        if MaterialV1
            .symbol(Icon::PowerlineRight)
            .is_some_and(|s| s.glyph == ch)
        {
            sun_font::advanced::grid::powerline(ch, width, height, |left, row, count| {
                fb.fill_rect(x + left, y + row, count, 1, color)
            });
            return;
        }
        if MaterialV1
            .symbol(Icon::Sunlight)
            .is_some_and(|s| s.glyph == ch)
        {
            let size = width.min(height);
            chrome::SUN_22.draw_cell(fb, x, y + (height - size) / 2, size, color);
            return;
        }
    }
    let ascii = match ch {
        '!'..='~' => ch as u8,
        '⁰' => b'0',
        '¹' => b'1',
        '²' => b'2',
        '³' => b'3',
        '⁴'..='⁹' => b'4' + (ch as u32 - '⁴' as u32) as u8,
        '←' => b'<',
        '→' => b'>',
        '↑' => b'^',
        '↓' => b'v',
        '↵' => b'<',
        _ => b'?',
    };
    fontatlas::draw_mono_char(
        fb,
        x,
        y,
        height,
        ascii,
        color,
        fontatlas::FontSize::MonoRegular,
    );
}

/// Display info for a single tab in the tab bar.
///
/// `name`/`name_len` hold the title text (e.g. "SHELL" or "TOP"). `running`
/// marks a tab whose foreground app is still alive — the renderer appends a
/// `*` when such a tab is not the active one.
#[derive(Clone, Copy)]
#[cfg(feature = "framebuffer")]
pub struct TabLabel {
    pub name: [u8; 24],
    pub name_len: usize,
    pub running: bool,
}

#[cfg(feature = "framebuffer")]
impl TabLabel {
    pub const fn empty() -> Self {
        Self {
            name: [0; 24],
            name_len: 0,
            running: false,
        }
    }
}

#[cfg(feature = "framebuffer")]
pub const TERMINAL_TAB_WIDGET_BASE: u16 = 0x0300;
#[cfg(feature = "framebuffer")]
pub const TERMINAL_ADD_TAB_WIDGET: interaction::WidgetId = interaction::WidgetId(0x03ff);
#[cfg(feature = "framebuffer")]
const MAX_TERMINAL_TABS: usize = 10;
#[cfg(feature = "framebuffer")]
const TERMINAL_TAB_H: u32 = TERM_TAB_BAR_H;

#[cfg(feature = "framebuffer")]
pub const fn terminal_tab_widget(index: usize) -> interaction::WidgetId {
    interaction::WidgetId(TERMINAL_TAB_WIDGET_BASE + index as u16)
}

#[cfg(feature = "framebuffer")]
pub const fn terminal_tab_index(id: interaction::WidgetId) -> Option<usize> {
    if id.0 >= TERMINAL_TAB_WIDGET_BASE
        && id.0 < TERMINAL_TAB_WIDGET_BASE + MAX_TERMINAL_TABS as u16
    {
        Some((id.0 - TERMINAL_TAB_WIDGET_BASE) as usize)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg(feature = "framebuffer")]
pub struct TerminalPointerVisual {
    pub hovered: Option<interaction::WidgetId>,
    pub pressed: Option<interaction::WidgetId>,
}

#[cfg(feature = "framebuffer")]
fn terminal_tab_caption(label: &TabLabel, is_active: bool, buf: &mut [u8; 28]) -> usize {
    *buf = [b' '; 28];
    let mut len = 1usize;
    let name = if label.name_len == 0 {
        &b"SHELL"[..]
    } else {
        &label.name[..label.name_len.min(24)]
    };
    for &byte in name {
        if len >= buf.len() - 2 {
            break;
        }
        buf[len] = if byte.is_ascii_lowercase() {
            byte - 32
        } else {
            byte
        };
        len += 1;
    }
    if label.running && !is_active && len < buf.len() - 1 {
        buf[len] = b'*';
        len += 1;
    }
    buf[len] = b' ';
    len + 1
}

/// Final tab-bar pixel geometry shared by rendering and pointer hit testing.
#[cfg(feature = "framebuffer")]
pub struct TerminalTabLayout {
    tab_bounds: [interaction::Rect; MAX_TERMINAL_TABS],
    pub add_tab: interaction::Rect,
    widgets: [interaction::Widget; MAX_TERMINAL_TABS + 1],
    widget_count: usize,
}

#[cfg(feature = "framebuffer")]
impl TerminalTabLayout {
    pub fn new(
        fb_width: u32,
        fb_height: u32,
        labels: &[TabLabel],
        active_tab: usize,
        add_enabled: bool,
    ) -> Self {
        let screen = layout::Layout::new(fb_width, fb_height);
        let tab_y = screen.main.y;
        let empty_rect = interaction::Rect::new(0, 0, 0, 0);
        let empty_widget = interaction::Widget::new(
            interaction::WidgetId(0),
            empty_rect,
            interaction::WidgetKind::Selectable,
        )
        .hidden();
        let mut tab_bounds = [empty_rect; MAX_TERMINAL_TABS];
        let mut widgets = [empty_widget; MAX_TERMINAL_TABS + 1];
        let count = labels.len().min(MAX_TERMINAL_TABS);
        let mut tx = 8u32;
        for (index, label) in labels.iter().take(count).enumerate() {
            let mut caption = [b' '; 28];
            let caption_len = terminal_tab_caption(label, index == active_tab, &mut caption);
            let caption = core::str::from_utf8(&caption[..caption_len]).unwrap_or(" SHELL ");
            let cap = fb_width.saturating_sub(48) / count.max(1) as u32;
            let width = (fontatlas::measure_text(caption, fontatlas::FontSize::MonoBold) + 40)
                .min(cap.saturating_sub(6));
            let bounds = interaction::Rect::new(tx, tab_y, width, TERMINAL_TAB_H);
            tab_bounds[index] = bounds;
            widgets[index] = interaction::Widget::new(
                terminal_tab_widget(index),
                bounds,
                interaction::WidgetKind::Selectable,
            );
            tx = tx.saturating_add(width + 6);
        }

        let add_tab = interaction::Rect::new(tx, tab_y + 4, 26, 26);
        let add_widget = interaction::Widget::new(
            TERMINAL_ADD_TAB_WIDGET,
            add_tab,
            interaction::WidgetKind::Button,
        );
        widgets[count] = if add_enabled {
            add_widget
        } else {
            add_widget.unavailable()
        };

        Self {
            tab_bounds,
            add_tab,
            widgets,
            widget_count: count + 1,
        }
    }

    pub fn tab(&self, index: usize) -> Option<interaction::Rect> {
        self.tab_bounds
            .get(index)
            .copied()
            .filter(|bounds| bounds.w != 0 && bounds.h != 0)
    }

    pub fn widgets(&self) -> &[interaction::Widget] {
        &self.widgets[..self.widget_count]
    }
}

/// Render the TTY shell screen. Called after successful login and on every key event.
///
/// SAFETY: `fb_addr` must point to a valid writable framebuffer mapping.
#[cfg(feature = "framebuffer")]
pub unsafe fn render_tty_shell(
    fb_addr: *mut u32,
    fb_width: u32,
    fb_height: u32,
    fb_pitch: u32,
    tab_count: usize,
    active_tab: usize,
    output: &[u8],
    input_line: &[u8],
    prompt: &[u8],
) {
    let mut fb = framebuffer::Framebuffer::from_limine(fb_addr, fb_width, fb_height, fb_pitch);
    let layout = layout::Layout::new(fb_width, fb_height);
    layout.draw_chrome(&mut fb);

    // Vertically center UI text in header (48px)
    let ui_lh = fontatlas::line_height(fontatlas::FontSize::Regular);
    let hdr_text_y = layout::HEADER_HEIGHT.saturating_sub(ui_lh) / 2;

    // Header — UI atlas for labels, bitmap "*" bullet kept as-is
    font::draw_str(&mut fb, 16, hdr_text_y + 1, "*", layout::palette::ACCENT, 1);
    fontatlas::draw_text(
        &mut fb,
        "SunlightOS",
        32,
        hdr_text_y,
        layout::palette::TEXT,
        fontatlas::FontSize::Regular,
    );
    let mode_label = "TTY";
    let mode_w = fontatlas::measure_text(mode_label, fontatlas::FontSize::Regular);
    fontatlas::draw_text(
        &mut fb,
        mode_label,
        fb_width.saturating_sub(mode_w + 16),
        hdr_text_y,
        layout::palette::ACCENT_DIM,
        fontatlas::FontSize::Regular,
    );

    // Tab bar — 26px high strip immediately below the header separator
    const TAB_H: u32 = 26;
    let tab_y = layout.main.y;
    fb.fill_rect(0, tab_y, fb_width, TAB_H, layout::palette::SURFACE);
    fb.hline(0, tab_y + TAB_H, fb_width, layout::palette::SEPARATOR);

    let tab_text_y = tab_y + (TAB_H.saturating_sub(ui_lh)) / 2;
    let mut tx = 8u32;
    for i in 0..tab_count.min(10) {
        let is_active = i == active_tab;
        let fg = if is_active {
            layout::palette::ACCENT
        } else {
            layout::palette::TEXT_DIM
        };
        let tab_text = " shell ";
        let tw = fontatlas::measure_text(tab_text, fontatlas::FontSize::Regular);
        fb.fill_rect(tx, tab_y + 3, tw + 2, TAB_H - 6, layout::palette::BG);
        fontatlas::draw_text(
            &mut fb,
            tab_text,
            tx + 1,
            tab_text_y,
            fg,
            fontatlas::FontSize::Regular,
        );
        if is_active {
            // Orange underline on active tab
            fb.hline(tx, tab_y + TAB_H - 2, tw + 2, layout::palette::ACCENT);
        }
        tx += tw + 8;
    }

    // Content area — from below tab bar to above footer
    const CHAR_H: u32 = TERM_CHAR_H; // bitmap fallback height for simple shell view
    const MARGIN: u32 = 16;
    let content_y = tab_y + TAB_H + 4;
    let avail_h = layout.footer.y.saturating_sub(content_y + 4);
    let max_visible = (avail_h / CHAR_H) as usize;

    // Split output buffer into lines (collect start offsets)
    let mut line_starts = [0usize; 32];
    let mut line_count = 0usize;
    let mut ls = 0usize;
    for (i, &b) in output.iter().enumerate() {
        if b == b'\n' {
            if line_count < 32 {
                line_starts[line_count] = ls;
                line_count += 1;
            }
            ls = i + 1;
        }
    }
    if ls < output.len() && line_count < 32 {
        line_starts[line_count] = ls;
        line_count += 1;
    }

    let start_line = if line_count > max_visible {
        line_count - max_visible
    } else {
        0
    };
    for li in start_line..line_count {
        let ly = content_y + (li - start_line) as u32 * CHAR_H;
        let lstart = line_starts[li];
        let lend = if li + 1 < line_count {
            line_starts[li + 1].saturating_sub(1)
        } else {
            output.len()
        };
        tty_draw_line(
            &mut fb,
            MARGIN,
            ly,
            &output[lstart..lend.min(output.len())],
            layout::palette::TEXT,
            1,
        );
    }

    // Footer — prompt in accent colour, then current input in white
    let footer_text_y = layout.footer.y + 8;
    tty_draw_line(
        &mut fb,
        MARGIN,
        footer_text_y,
        prompt,
        layout::palette::ACCENT,
        1,
    );
    let prompt_w = prompt.len() as u32 * 8; // scale-1 glyph is always 8px wide
    tty_draw_line(
        &mut fb,
        MARGIN + prompt_w,
        footer_text_y,
        input_line,
        layout::palette::TEXT,
        1,
    );
    // Block cursor
    let cursor_x = MARGIN + (prompt.len() + input_line.len()) as u32 * 8;
    fb.fill_rect(cursor_x, footer_text_y, 8, 16, layout::palette::ACCENT);
}

/// Draw a slice of ASCII bytes as a single line (stops at `\n`, `\r`, or `\0`).
#[cfg(feature = "framebuffer")]
fn tty_draw_line(
    fb: &mut framebuffer::Framebuffer,
    mut x: u32,
    y: u32,
    bytes: &[u8],
    color: u32,
    scale: u32,
) {
    for &b in bytes {
        if b == b'\n' || b == b'\r' || b == 0 {
            break;
        }
        if b >= 0x20 && b <= 0x7E {
            font::draw_char(fb, x, y, b, color, scale);
            x += 8 * scale;
        }
    }
}

/// Render a 2D character grid with full color support (VT100 terminal).
/// Called after successful login to display terminal content with ANSI colors.
///
/// SAFETY: `fb_addr` must point to a valid writable framebuffer mapping.
/// Terminal cell metrics and tab-bar height, shared by the grid sizer and the
/// renderer so they never disagree (a mismatch clips rows off the top).
#[cfg(feature = "framebuffer")]
pub const TERM_CHAR_W: u32 = 8;
#[cfg(feature = "framebuffer")]
pub const TERM_CHAR_H: u32 = 18;
#[cfg(feature = "framebuffer")]
pub const TERM_TAB_BAR_H: u32 = 34;

/// Authoritative terminal renderer cell metrics. Grid sizing and any frontend
/// winsize publication must use this function rather than duplicating atlas
/// fallback constants.
#[cfg(feature = "framebuffer")]
pub fn terminal_cell_metrics() -> (u32, u32) {
    fontatlas::cell_metrics(fontatlas::FontSize::MonoRegular)
}

/// Compute the (cols, rows) of the terminal content area for a framebuffer.
/// Callers must size the grid with exactly these dimensions so the renderer
/// shows every row from the top with no clipping.
///
/// Uses Fira Code mono atlas cell metrics when available; falls back to
/// `TERM_CHAR_W`/`TERM_CHAR_H` (bitmap dimensions) if the atlas is missing.
#[cfg(feature = "framebuffer")]
pub fn terminal_dims(fb_width: u32, fb_height: u32) -> (usize, usize) {
    let layout = layout::Layout::new(fb_width, fb_height);
    let (cell_w, cell_h) = terminal_cell_metrics();
    let content_y = layout.main.y + TERM_TAB_BAR_H + 4;
    let avail_h = layout.footer.y.saturating_sub(content_y + 4);
    let rows = (avail_h / cell_h) as usize;
    // subtract 16px left margin + 16px right margin
    let avail_w = fb_width.saturating_sub(32);
    let cols = (avail_w / cell_w) as usize;
    (cols, rows)
}

#[cfg(feature = "framebuffer")]
pub fn terminal_origin(height: u32) -> (u32, u32) {
    (
        16,
        layout::Layout::new(0, height).main.y + TERMINAL_TAB_H + 4,
    )
}

#[cfg(feature = "framebuffer")]
pub fn paint_grid(
    fb: &mut framebuffer::Framebuffer,
    left: u32,
    content_y: u32,
    cols: usize,
    rows: usize,
    max_visible: usize,
    cells: &[TermCell],
    (cursor_row, cursor_col): (usize, usize),
    shape: bool,
) {
    use chrome::*;
    let (cell_w, cell_h) = terminal_cell_metrics();
    #[cfg(not(feature = "shaped-grid"))]
    let _ = shape;
    // Only show the last `max_visible` rows
    let start_row = if rows > max_visible {
        rows - max_visible
    } else {
        0
    };
    for row in start_row..rows {
        let screen_row = row - start_row;
        let y = content_y + (screen_row as u32) * cell_h;

        #[cfg(feature = "shaped-grid")]
        let mut painted_until = 0;
        for col in 0..cols {
            #[cfg(feature = "shaped-grid")]
            if col < painted_until {
                continue;
            }
            let cell_idx = row * cols + col;
            if cell_idx >= cells.len() {
                break;
            }
            let cell = cells[cell_idx];
            let x = left + (col as u32) * cell_w;

            // Only shell output has a separate prompt. Foreground
            // programs retain their original cell-by-cell renderer.
            #[cfg(feature = "shaped-grid")]
            if shape && sun_font::advanced::grid::arabic_cell(cell.ch) {
                let span = cells[cell_idx..]
                    .iter()
                    .take(cols - col)
                    .take_while(|next| next.fg == cell.fg && next.bg == cell.bg)
                    .map(|next| (next.ch, None));
                if let Some(run) = sun_font::advanced::grid::GridRun::shape(
                    span,
                    cell_w,
                    cell_h,
                    cell_h.min(16) as u8,
                ) {
                    fb.fill_rect(x, y, cell_w * run.cells as u32, cell_h, cell.bg);
                    run.paint(|dx, dy, alpha| {
                        let pixel =
                            fontatlas::alpha_blend(fb.get_pixel(x + dx, y + dy), cell.fg, alpha);
                        fb.put_pixel(x + dx, y + dy, pixel);
                    });
                    painted_until = col + run.cells;
                    continue;
                }
            }
            // Fill cell background first, then alpha-blend the glyph on top
            fb.fill_rect(x, y, cell_w, cell_h, cell.bg);
            let icon = match cell.ch {
                '✓' => Some(SUCCESS_16),
                '⚠' => Some(WARNING_16),
                '✕' => Some(FAILURE_16),
                _ => None,
            };
            if let Some(icon) = icon.filter(|_| col > 0 && cells[cell_idx - 1].ch == ' ') {
                icon.draw(fb, x - cell_w, y + cell_h / 2, cell.fg);
            } else {
                draw_terminal_glyph(fb, x, y, cell_w, cell_h, cell.ch, cell.fg);
            }
        }
    }

    // Draw the grid cursor only when the caller is not rendering a separate
    // prompt/input area. The TTY shell keeps the live prompt in the footer.
    if cols > 0 && cursor_col < cols && cursor_row >= start_row && cursor_row < rows {
        let screen_row = cursor_row - start_row;
        let y = content_y + (screen_row as u32) * cell_h;
        let x = left + (cursor_col as u32) * cell_w;

        // Inverted: swap fg/bg for cursor cell
        let cell_idx = cursor_row * cols + cursor_col.min(cols - 1);
        if cell_idx < cells.len() {
            let cell = cells[cell_idx];
            fb.fill_rect(x, y, cell_w, cell_h, cell.fg); // fg becomes bg
            draw_terminal_glyph(fb, x, y, cell_w, cell_h, cell.ch, cell.bg);
        } else {
            // Empty cell: just draw inverted space
            fb.fill_rect(x, y, cell_w, cell_h, layout::palette::TEXT);
        }
    }
}

#[cfg(feature = "framebuffer")]
pub fn paint_footer(
    fb: &mut framebuffer::Framebuffer,
    width: u32,
    height: u32,
    cells: &[TermCell],
    cursor: usize,
    menu: bool,
) {
    use chrome::*;
    let center = layout::Layout::new(width, height).footer.y + layout::FOOTER_HEIGHT / 2;
    let (cw, ch) = terminal_cell_metrics();
    PROMPT_18.draw(fb, 16, center, layout::palette::ACCENT);
    let capacity = (width.saturating_sub(58) / cw) as usize;
    let offset = (cursor + 1).saturating_sub(capacity).min(cells.len());
    let count = capacity.min(cells.len() - offset);
    paint_grid(
        fb,
        42,
        center.saturating_sub(ch / 2),
        count,
        1,
        1,
        &cells[offset..],
        (1, count),
        true,
    );
    let pen = Some(42 + count as u32 * cw);
    if menu {
        shortcuts(
            fb,
            &[
                ("Ctrl+T", "New tab"),
                ("Ctrl+W", "Close tab"),
                ("Ctrl+Alt+V/H", "Split"),
                ("Ctrl+Alt+N", "Focus"),
                ("Esc", "Back"),
            ],
            pen,
        );
    } else {
        shortcuts(
            fb,
            &[("Tab", "Autocomplete"), ("Up", "History"), ("Esc", "Menu")],
            pen,
        );
    }
}

#[cfg(feature = "framebuffer")]
pub fn paint_terminal_chrome(
    fb: &mut framebuffer::Framebuffer,
    tab_labels: &[TabLabel],
    active_tab: usize,
    clock: &[u8],
    pointer: TerminalPointerVisual,
    add_enabled: bool,
    user: &str,
) {
    let (fb_width, fb_height) = (fb.width(), fb.height());
    let layout = layout::Layout::new(fb_width, fb_height);
    layout.draw_chrome(fb);

    // Mono cell metrics — Fira Code atlas or bitmap fallback (8, 18).
    // Must match terminal_dims() exactly so rows aren't clipped.
    let (cell_w, cell_h) = terminal_cell_metrics();

    use chrome::*;
    use fontatlas::{draw_text, FontSize::*};
    use layout::palette::*;
    header(fb, core::str::from_utf8(clock).unwrap_or(""), Some(user));
    let tab_y = layout.main.y;
    let mid = tab_y + TERMINAL_TAB_H / 2;
    fb.fill_rect(0, tab_y, fb_width, TERMINAL_TAB_H, 0x1c1c1e);
    fb.hline(0, tab_y + TERMINAL_TAB_H, fb_width, SEPARATOR);
    let tabs = TerminalTabLayout::new(fb_width, fb_height, tab_labels, active_tab, add_enabled);
    for (index, label) in tab_labels.iter().take(MAX_TERMINAL_TABS).enumerate() {
        let Some(bounds) = tabs.tab(index) else {
            continue;
        };
        let id = terminal_tab_widget(index);
        let active = index == active_tab;
        let hover = pointer.hovered == Some(id);
        let ink = if active {
            0xffb254
        } else if hover {
            TEXT
        } else {
            TEXT_DIM
        };
        let color = if pointer.pressed == Some(id) {
            0x533519
        } else if active {
            0x33261c
        } else if hover {
            0x302e2c
        } else {
            0x1c1c1e
        };
        fb.fill_rect(bounds.x, bounds.y, bounds.w, bounds.h, color);
        let mut buffer = [0; 28];
        let length = terminal_tab_caption(label, active, &mut buffer);
        let caption = core::str::from_utf8(&buffer[..length])
            .unwrap_or("SHELL")
            .trim();
        let pad = if bounds.w >= 78 {
            TERMINAL_16.draw(fb, bounds.x + 9, mid, ink);
            31
        } else {
            4
        };
        let capacity = (bounds.w.saturating_sub(pad + 5) / cell_w) as usize;
        let title = caption.get(..capacity.min(caption.len())).unwrap_or("");
        draw_text(fb, title, bounds.x + pad, mid - cell_h / 2, ink, MonoBold);
        if active {
            fb.fill_rect(bounds.x, tab_y + TERMINAL_TAB_H - 2, bounds.w, 2, ACCENT);
            if bounds.w > pad + title.len() as u32 * cell_w + 18 {
                rounded(
                    fb,
                    interaction::Rect::new(bounds.x + bounds.w - 15, mid - 3, 6, 6),
                    3,
                    ACCENT,
                    255,
                );
            }
        }
    }
    let add = tabs.add_tab;
    let hover = pointer.hovered == Some(TERMINAL_ADD_TAB_WIDGET);
    rounded(
        fb,
        add,
        5,
        if pointer.pressed == Some(TERMINAL_ADD_TAB_WIDGET) {
            0x6b411d
        } else if hover {
            0x49321b
        } else {
            0x303032
        },
        255,
    );
    ADD_16.draw(
        fb,
        add.x + 5,
        mid,
        if !add_enabled {
            TEXT_DARK
        } else if hover {
            ACCENT
        } else {
            TEXT
        },
    );
}

#[cfg(feature = "framebuffer")]
pub unsafe fn render_terminal_grid_interactive(
    fb_addr: *mut u32,
    fb_width: u32,
    fb_height: u32,
    fb_pitch: u32,
    tab_labels: &[TabLabel],
    active_tab: usize,
    cols: usize,
    rows: usize,
    cells: &[TermCell],
    cursor_row: usize,
    cursor_col: usize,
    input_line: &[u8],
    prompt: &[u8],
    clock: &[u8],
    input_cursor: usize,
    pointer: TerminalPointerVisual,
    add_enabled: bool,
    user: &str,
    menu: bool,
) {
    let mut fb = framebuffer::Framebuffer::from_limine(fb_addr, fb_width, fb_height, fb_pitch);
    paint_terminal_chrome(
        &mut fb,
        tab_labels,
        active_tab,
        clock,
        pointer,
        add_enabled,
        user,
    );
    use chrome::*;
    use fontatlas::FontSize::*;
    use layout::palette::*;
    let layout = layout::Layout::new(fb_width, fb_height);
    let (cell_w, cell_h) = terminal_cell_metrics();
    let tab_y = layout.main.y;
    let content_y = tab_y + TERMINAL_TAB_H + 4;
    let max_visible = terminal_dims(fb_width, fb_height).1;
    paint_grid(
        &mut fb,
        16,
        content_y,
        cols,
        rows,
        max_visible,
        cells,
        if prompt.is_empty() && input_line.is_empty() {
            (cursor_row, cursor_col)
        } else {
            (rows, cols)
        },
        !prompt.is_empty(),
    );
    if prompt.is_empty() && input_line.is_empty() {
        return;
    }
    let center = layout.footer.y + layout::FOOTER_HEIGHT / 2;
    let top = center.saturating_sub(cell_h / 2);
    PROMPT_18.draw(&mut fb, 16, center, ACCENT);
    let capacity = (fb_width.saturating_sub(58) / cell_w) as usize;
    let cursor = prompt.len() + input_cursor.min(input_line.len());
    let offset = (cursor + 1).saturating_sub(capacity);
    let mut pen = 42;
    for (index, &byte) in prompt
        .iter()
        .chain(input_line)
        .chain(core::iter::once(&b' '))
        .enumerate()
        .skip(offset)
        .take(capacity)
    {
        let (face, ink) = if index < prompt.len() {
            (MonoBold, 0xffaf55)
        } else {
            (MonoRegular, TEXT)
        };
        if index == cursor {
            fb.fill_rect(pen, top, cell_w, cell_h, ACCENT);
        }
        fontatlas::draw_mono_char(
            &mut fb,
            pen,
            top,
            cell_h,
            byte,
            if index == cursor { BG } else { ink },
            face,
        );
        pen += cell_w;
    }
    if menu {
        shortcuts(
            &mut fb,
            &[
                ("Ctrl+T", "New tab"),
                ("Ctrl+W", "Close tab"),
                ("Ctrl+1-9", "Switch"),
                ("Esc", "Back"),
            ],
            Some(pen),
        );
    } else {
        shortcuts(
            &mut fb,
            &[("Tab", "Autocomplete"), ("Up", "History"), ("Esc", "Menu")],
            Some(pen),
        );
    }
}

/// Compatibility renderer for terminal users that do not provide pointer
/// interaction state.
#[cfg(feature = "framebuffer")]
pub unsafe fn render_terminal_grid(
    fb_addr: *mut u32,
    fb_width: u32,
    fb_height: u32,
    fb_pitch: u32,
    tab_labels: &[TabLabel],
    active_tab: usize,
    cols: usize,
    rows: usize,
    cells: &[TermCell],
    cursor_row: usize,
    cursor_col: usize,
    input_line: &[u8],
    prompt: &[u8],
    clock: &[u8],
    input_cursor: usize,
) {
    render_terminal_grid_interactive(
        fb_addr,
        fb_width,
        fb_height,
        fb_pitch,
        tab_labels,
        active_tab,
        cols,
        rows,
        cells,
        cursor_row,
        cursor_col,
        input_line,
        prompt,
        clock,
        input_cursor,
        TerminalPointerVisual::default(),
        tab_labels.len() < MAX_TERMINAL_TABS,
        "",
        false,
    );
}

/// Which login widget has keyboard focus (mirrors `sunlight_tty::login::FocusArea`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(feature = "framebuffer")]
pub enum LoginFocus {
    UserSlot(usize),
    Password,
    Dropdown,
    Reboot,
    Shutdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(feature = "framebuffer")]
pub enum LoginUserIcon {
    User,
    Luggage,
}

#[cfg(feature = "framebuffer")]
pub const LOGIN_USER_WIDGET_BASE: u16 = 0x0100;
#[cfg(feature = "framebuffer")]
pub const LOGIN_PASSWORD_WIDGET: interaction::WidgetId = interaction::WidgetId(0x0200);
#[cfg(feature = "framebuffer")]
pub const LOGIN_DROPDOWN_WIDGET: interaction::WidgetId = interaction::WidgetId(0x0201);
#[cfg(feature = "framebuffer")]
pub const LOGIN_REBOOT_WIDGET: interaction::WidgetId = interaction::WidgetId(0x0202);
#[cfg(feature = "framebuffer")]
pub const LOGIN_SHUTDOWN_WIDGET: interaction::WidgetId = interaction::WidgetId(0x0203);
#[cfg(feature = "framebuffer")]
const MAX_LOGIN_USER_WIDGETS: usize = 6;
#[cfg(feature = "framebuffer")]
const MAX_LOGIN_WIDGETS: usize = MAX_LOGIN_USER_WIDGETS + 5;
#[cfg(feature = "framebuffer")]
pub const LOGIN_EYE_WIDGET: interaction::WidgetId = interaction::WidgetId(0x0204);

#[cfg(feature = "framebuffer")]
pub const fn login_user_widget(index: usize) -> interaction::WidgetId {
    interaction::WidgetId(LOGIN_USER_WIDGET_BASE + index as u16)
}

#[cfg(feature = "framebuffer")]
pub const fn login_user_index(id: interaction::WidgetId) -> Option<usize> {
    if id.0 >= LOGIN_USER_WIDGET_BASE
        && id.0 < LOGIN_USER_WIDGET_BASE + MAX_LOGIN_USER_WIDGETS as u16
    {
        Some((id.0 - LOGIN_USER_WIDGET_BASE) as usize)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg(feature = "framebuffer")]
pub struct LoginPointerVisual {
    pub hovered: Option<interaction::WidgetId>,
    pub pressed: Option<interaction::WidgetId>,
}

/// Final pixel geometry for the login controls. Rendering and hit testing both
/// consume this structure so their bounds cannot silently drift apart.
#[cfg(feature = "framebuffer")]
pub struct LoginLayout {
    pub panel: interaction::Rect,
    user_slots: [interaction::Rect; MAX_LOGIN_USER_WIDGETS],
    pub password: interaction::Rect,
    pub eye: interaction::Rect,
    pub dropdown: interaction::Rect,
    pub reboot: interaction::Rect,
    pub shutdown: interaction::Rect,
    widgets: [interaction::Widget; MAX_LOGIN_WIDGETS],
    widget_count: usize,
}

#[cfg(feature = "framebuffer")]
impl LoginLayout {
    pub fn new(fb_width: u32, fb_height: u32, active_count: usize, enabled: bool) -> Self {
        use interaction::Rect;
        let count = active_count.min(MAX_LOGIN_USER_WIDGETS);
        let width = 548.min(fb_width.saturating_sub(24));
        let left = (fb_width - width) / 2;
        let top = fb_height.saturating_sub(366) / 2;
        let panel = Rect::new(left, top, width, 366);
        let slot_width = 102.min(width.saturating_sub(16) / count.max(1) as u32);
        let row = left + (width - slot_width * count as u32) / 2;
        let mut user_slots = [Rect::new(0, 0, 0, 0); MAX_LOGIN_USER_WIDGETS];
        for (index, slot) in user_slots.iter_mut().take(count).enumerate() {
            *slot = Rect::new(row + index as u32 * slot_width, top + 72, slot_width, 70);
        }
        let pad = if width >= 440 { 40 } else { 14 };
        let field = left + pad + 96;
        let field_width = width.saturating_sub(2 * pad + 96);
        let password = Rect::new(field, top + 159, field_width, 34);
        let eye = Rect::new(field + field_width.saturating_sub(34), password.y, 34, 34);
        let dropdown = Rect::new(field, top + 205, 144.min(field_width), 34);
        let shutdown = Rect::new(left + width.saturating_sub(158), top + 305, 132, 38);
        let reboot = Rect::new(shutdown.x.saturating_sub(124), shutdown.y, 112, 38);

        let empty = interaction::Widget::new(
            interaction::WidgetId(0),
            interaction::Rect::new(0, 0, 0, 0),
            interaction::WidgetKind::Button,
        )
        .hidden();
        let mut widgets = [empty; MAX_LOGIN_WIDGETS];
        let mut widget_count = 0;
        for (index, bounds) in user_slots.iter().copied().enumerate().take(count) {
            let widget = interaction::Widget::new(
                login_user_widget(index),
                bounds,
                interaction::WidgetKind::Selectable,
            );
            widgets[widget_count] = if enabled {
                widget
            } else {
                widget.unavailable()
            };
            widget_count += 1;
        }
        for widget in [
            interaction::Widget::new(
                LOGIN_PASSWORD_WIDGET,
                password,
                interaction::WidgetKind::TextInput,
            ),
            interaction::Widget::new(LOGIN_EYE_WIDGET, eye, interaction::WidgetKind::Button),
            interaction::Widget::new(
                LOGIN_DROPDOWN_WIDGET,
                dropdown,
                interaction::WidgetKind::Button,
            ),
            interaction::Widget::new(LOGIN_REBOOT_WIDGET, reboot, interaction::WidgetKind::Button),
            interaction::Widget::new(
                LOGIN_SHUTDOWN_WIDGET,
                shutdown,
                interaction::WidgetKind::Button,
            ),
        ] {
            widgets[widget_count] = if enabled {
                widget
            } else {
                widget.unavailable()
            };
            widget_count += 1;
        }

        Self {
            panel,
            user_slots,
            password,
            eye,
            dropdown,
            reboot,
            shutdown,
            widgets,
            widget_count,
        }
    }

    pub fn user_slot(&self, index: usize) -> Option<interaction::Rect> {
        self.user_slots
            .get(index)
            .copied()
            .filter(|bounds| bounds.w != 0 && bounds.h != 0)
    }

    pub fn widgets(&self) -> &[interaction::Widget] {
        &self.widgets[..self.widget_count]
    }
}

#[cfg(feature = "framebuffer")]
#[allow(clippy::too_many_arguments)]
pub unsafe fn render_login_grid_interactive(
    fb_addr: *mut u32,
    fb_width: u32,
    fb_height: u32,
    fb_pitch: u32,
    bg: Option<LoginBackground<'_>>,
    user_bufs: &[[u8; 64]],
    user_lens: &[usize],
    user_labels: &[&str],
    user_icons: &[LoginUserIcon],
    is_custom: &[bool],
    active_count: usize,
    selected_user_idx: usize,
    focus: LoginFocus,
    session_label: &str,
    password_len: usize,
    message: &str,
    pointer: LoginPointerVisual,
    status: &str,
    revealed: Option<&[u8]>,
) {
    use chrome::*;
    use fontatlas::{draw_text, line_height, measure_text, FontSize::*};
    use interaction::Rect;
    use layout::palette::*;
    let mut fb = framebuffer::Framebuffer::from_limine(fb_addr, fb_width, fb_height, fb_pitch);
    let screen = layout::Layout::new(fb_width, fb_height);
    paint_login_background(&mut fb, &screen, bg, 142);
    let ui = LoginLayout::new(fb_width, fb_height, active_count, true);
    let panel = ui.panel;
    let center = fb_width / 2;
    let middle = fb_height / 2;
    let radius = (fb_height * 3 / 4).max(1);
    for row in screen.main.y..screen.main.y + screen.main.h {
        let distance_y = middle.abs_diff(row).pow(2);
        for col in center.saturating_sub(radius)..fb_width.min(center + radius) {
            let distance = distance_y + center.abs_diff(col).pow(2);
            let fade = 160u32.saturating_sub(distance.saturating_mul(160) / (radius * radius));
            if fade > 0 {
                fb.put_pixel(
                    col,
                    row,
                    fontatlas::alpha_blend(
                        fb.get_pixel(col, row),
                        0x9a410f,
                        (fade * fade / 220) as u8,
                    ),
                );
            }
        }
    }
    header(&mut fb, status, None);
    shortcuts(
        &mut fb,
        &[
            ("Tab", "Navigate"),
            ("Enter", "Select"),
            ("Space/UpDown", "Session"),
            ("Ctrl+F1", "TTY"),
            ("Ctrl+F2", "Desktop"),
        ],
        None,
    );
    rounded(&mut fb, panel, 16, 0xfce1cd, 60);
    rounded(
        &mut fb,
        Rect::new(
            panel.x + 1,
            panel.y + 1,
            panel.w.saturating_sub(2),
            panel.h - 2,
        ),
        15,
        0x161215,
        199,
    );
    let title = "Welcome to SunlightOS";
    let face = if panel.w >= 366 { Title } else { Regular };
    let start = center.saturating_sub((measure_text(title, face) + 38) / 2);
    SUN_28.draw(&mut fb, start, panel.y + 37, ACCENT);
    draw_text(
        &mut fb,
        title,
        start + 38,
        panel.y + 37 - line_height(face) / 2,
        TEXT,
        face,
    );
    let tile = |fb: &mut framebuffer::Framebuffer, bounds, id, focused| {
        control(
            fb,
            bounds,
            focused,
            pointer.hovered == Some(id),
            pointer.pressed == Some(id),
        );
    };
    for index in 0..active_count.min(MAX_LOGIN_USER_WIDGETS) {
        let Some(slot) = ui.user_slot(index) else {
            continue;
        };
        let mid = slot.x + slot.w / 2;
        let focused = focus == LoginFocus::UserSlot(index);
        let selected = index == selected_user_idx;
        let ink = if selected || focused {
            0xffb154
        } else {
            TEXT_DIM
        };
        let rect = Rect::new(mid.saturating_sub(23), slot.y, 46, 46);
        tile(&mut fb, rect, login_user_widget(index), selected);
        let custom = is_custom.get(index) == Some(&true);
        let icon = match user_icons.get(index) {
            Some(LoginUserIcon::Luggage) => GUEST_26,
            _ if custom => ADD_16,
            _ => USER_26,
        };
        icon.draw(
            &mut fb,
            mid.saturating_sub(
                if custom && !matches!(user_icons.get(index), Some(LoginUserIcon::Luggage)) {
                    8
                } else {
                    13
                },
            ),
            slot.y + 23,
            ink,
        );
        let name = user_labels.get(index).copied().unwrap_or("");
        let name = if custom && focused {
            let length = user_lens.get(index).copied().unwrap_or(0).min(64);
            user_bufs
                .get(index)
                .and_then(|buf| core::str::from_utf8(&buf[..length]).ok())
                .filter(|name| !name.is_empty())
                .unwrap_or(name)
        } else {
            name
        };
        let capacity = (slot.w.saturating_sub(10) / measure_text("M", MonoRegular).max(1)) as usize;
        let name = name
            .get(name.len().saturating_sub(capacity)..)
            .unwrap_or("");
        let left = mid.saturating_sub(measure_text(name, MonoRegular) / 2);
        draw_text(
            &mut fb,
            name,
            left,
            slot.y + 51,
            if selected || focused { TEXT } else { TEXT_DIM },
            MonoRegular,
        );
        if focused {
            fb.hline(left, slot.y + 70, measure_text(name, MonoRegular), ACCENT);
        }
    }
    let password = ui.password;
    let dropdown = ui.dropdown;
    let field_top = |rect: Rect| rect.y + (rect.h - line_height(Regular)) / 2;
    draw_text(
        &mut fb,
        "Pass (US)",
        password.x - 96,
        field_top(password),
        TEXT_DIM,
        Regular,
    );
    draw_text(
        &mut fb,
        "Session:",
        dropdown.x - 96,
        field_top(dropdown),
        TEXT_DIM,
        Regular,
    );
    tile(
        &mut fb,
        password,
        LOGIN_PASSWORD_WIDGET,
        focus == LoginFocus::Password,
    );
    LOCK_18.draw(&mut fb, password.x + 10, password.y + 17, TEXT_DIM);
    let eye = if revealed.is_some() {
        HIDE_18
    } else {
        PREVIEW_18
    };
    eye.draw(
        &mut fb,
        ui.eye.x + 8,
        password.y + 17,
        if pointer.hovered == Some(LOGIN_EYE_WIDGET) || revealed.is_some() {
            ACCENT
        } else {
            TEXT_DIM
        },
    );
    let advance = measure_text("M", Regular).max(1);
    let capacity = password.w.saturating_sub(76) / advance;
    let count = password_len.min(capacity as usize);
    let mut pen = password.x + 37;
    for index in password_len - count..password_len {
        if let Some(byte) = revealed.and_then(|bytes| bytes.get(index)) {
            fontatlas::draw_mono_char(
                &mut fb,
                pen,
                field_top(password),
                password.h,
                *byte,
                TEXT,
                Regular,
            );
        } else {
            rounded(
                &mut fb,
                Rect::new(pen + 1, password.y + 15, 5, 5),
                2,
                TEXT,
                255,
            );
        }
        pen += advance;
    }
    if focus == LoginFocus::Password {
        fb.vline(pen, password.y + 8, 18, ACCENT);
    }
    tile(
        &mut fb,
        dropdown,
        LOGIN_DROPDOWN_WIDGET,
        focus == LoginFocus::Dropdown,
    );
    draw_text(
        &mut fb,
        session_label,
        dropdown.x + 12,
        field_top(dropdown),
        TEXT,
        Regular,
    );
    EXPAND_16.draw(
        &mut fb,
        dropdown.x + dropdown.w.saturating_sub(26),
        dropdown.y + 17,
        TEXT_DIM,
    );
    let face = if measure_text(message, MonoRegular) + 16 > panel.w {
        Caption
    } else {
        MonoRegular
    };
    draw_text(
        &mut fb,
        message,
        center.saturating_sub(measure_text(message, face) / 2),
        panel.y + 264,
        TEXT_DIM,
        face,
    );
    for (rect, id, area, icon, label) in [
        (
            ui.reboot,
            LOGIN_REBOOT_WIDGET,
            LoginFocus::Reboot,
            RESTART_20,
            "Reboot",
        ),
        (
            ui.shutdown,
            LOGIN_SHUTDOWN_WIDGET,
            LoginFocus::Shutdown,
            POWER_20,
            "Shutdown",
        ),
    ] {
        tile(&mut fb, rect, id, focus == area);
        let ink = if focus == area || pointer.hovered == Some(id) {
            0xffaf51
        } else {
            TEXT
        };
        icon.draw(&mut fb, rect.x + 14, rect.y + 19, ink);
        draw_text(&mut fb, label, rect.x + 42, field_top(rect), ink, Regular);
    }
}

/// Compatibility renderer for callers that do not yet expose pointer state.
#[allow(clippy::too_many_arguments)]
#[cfg(feature = "framebuffer")]
pub unsafe fn render_login_grid(
    fb_addr: *mut u32,
    fb_width: u32,
    fb_height: u32,
    fb_pitch: u32,
    bg: Option<LoginBackground<'_>>,
    user_bufs: &[[u8; 64]],
    user_lens: &[usize],
    user_labels: &[&str],
    user_icons: &[LoginUserIcon],
    is_custom: &[bool],
    active_count: usize,
    selected_user_idx: usize,
    focus: LoginFocus,
    session_label: &str,
    password_len: usize,
    message: &str,
) {
    unsafe {
        render_login_grid_interactive(
            fb_addr,
            fb_width,
            fb_height,
            fb_pitch,
            bg,
            user_bufs,
            user_lens,
            user_labels,
            user_icons,
            is_custom,
            active_count,
            selected_user_idx,
            focus,
            session_label,
            password_len,
            message,
            LoginPointerVisual::default(),
            "",
            None,
        );
    }
}

#[cfg(feature = "framebuffer")]
pub unsafe fn render_login_dynamic(
    fb_addr: *mut u32,
    fb_width: u32,
    fb_height: u32,
    fb_pitch: u32,
    bg: Option<LoginBackground<'_>>,
    username: &[u8],
    password_len: usize,
    focused_password: bool,
    message: &str,
) {
    let mut fb = framebuffer::Framebuffer::from_limine(fb_addr, fb_width, fb_height, fb_pitch);
    let layout = layout::Layout::new(fb_width, fb_height);

    paint_login_background(&mut fb, &layout, bg, 100);

    font::draw_str(&mut fb, 16, 16, "*", layout::palette::ACCENT, 1);
    font::draw_str(&mut fb, 32, 16, "SunlightOS", layout::palette::TEXT, 1);
    let mode = "TTY Login";
    let mode_w = font::text_width(mode, 1);
    font::draw_str(
        &mut fb,
        fb_width.saturating_sub(mode_w + 16),
        16,
        mode,
        layout::palette::TEXT_DIM,
        1,
    );

    let main = &layout.main;
    let panel_w = 360u32.min(main.w.saturating_sub(32));
    let panel_h = 160u32;
    let panel_x = main.x + main.w.saturating_sub(panel_w) / 2;
    let panel_y = main.y + main.h.saturating_sub(panel_h) / 2;

    // Clear the panel area before redrawing
    fb.fill_rect(panel_x, panel_y, panel_w, panel_h, layout::palette::BG);
    draw::rect_outline(
        &mut fb,
        panel_x,
        panel_y,
        panel_w,
        panel_h,
        1,
        layout::palette::SEPARATOR,
    );

    let title = "Welcome to SunlightOS";
    let title_w = font::text_width(title, 2);
    font::draw_str(
        &mut fb,
        panel_x + panel_w.saturating_sub(title_w) / 2,
        panel_y + 24,
        title,
        layout::palette::ACCENT,
        2,
    );

    // Username row
    let user_label_x = panel_x + 32;
    let user_y = panel_y + 72;
    let pass_y = panel_y + 100;
    font::draw_str(
        &mut fb,
        user_label_x,
        user_y,
        "login:    ",
        layout::palette::TEXT_DIM,
        1,
    );
    let uval_x = user_label_x + font::text_width("login:    ", 1);
    tty_draw_line(&mut fb, uval_x, user_y, username, layout::palette::TEXT, 1);
    if !focused_password {
        // Cursor after username text
        let cx = uval_x + username.len() as u32 * 8;
        fb.fill_rect(cx, user_y, 8, 14, layout::palette::ACCENT);
    }

    // Password row
    font::draw_str(
        &mut fb,
        user_label_x,
        pass_y,
        "password: ",
        layout::palette::TEXT_DIM,
        1,
    );
    let pval_x = user_label_x + font::text_width("password: ", 1);
    // Show one '*' per typed character
    let dot_count = password_len.min(20) as u32;
    for i in 0..dot_count {
        font::draw_char(
            &mut fb,
            pval_x + i * 8,
            pass_y,
            b'*',
            layout::palette::TEXT,
            1,
        );
    }
    if focused_password {
        let cx = pval_x + dot_count * 8;
        fb.fill_rect(cx, pass_y, 8, 14, layout::palette::ACCENT);
    }

    // Status message
    if !message.is_empty() {
        let msg_y = panel_y + 130;
        let msg_w = font::text_width(message, 1);
        font::draw_str(
            &mut fb,
            panel_x + panel_w.saturating_sub(msg_w) / 2,
            msg_y,
            message,
            layout::palette::TEXT_DIM,
            1,
        );
    }

    let footer = "Type username, Tab, type password, Enter";
    let footer_w = font::text_width(footer, 1);
    font::draw_str(
        &mut fb,
        fb_width.saturating_sub(footer_w + 16),
        fb_height.saturating_sub(24),
        footer,
        layout::palette::TEXT_DIM,
        1,
    );
}

/// Login wallpaper source. Prefer [`LoginBackground::Argb`] for SIMG v2
/// (decoded by the caller — this crate stays heap-free).
#[derive(Clone, Copy)]
#[cfg(feature = "framebuffer")]
pub enum LoginBackground<'a> {
    /// Legacy TGA type-2 bytes (zero-alloc view).
    Tga(&'a [u8]),
    /// Pre-decoded ARGB8888 top-down buffer (SIMG v2 path).
    Argb {
        width: u32,
        height: u32,
        pixels: &'a [u32],
    },
}

#[cfg(feature = "framebuffer")]
fn paint_login_background(
    fb: &mut framebuffer::Framebuffer,
    layout: &layout::Layout,
    bg: Option<LoginBackground<'_>>,
    overlay_alpha: u8,
) {
    match bg {
        Some(LoginBackground::Tga(tga_data)) => {
            if let Some(img) = tga::TgaImage::parse(tga_data) {
                tga::draw_tga_background(fb, &img, overlay_alpha);
            } else {
                fb.fill_rect(0, 0, fb.width(), fb.height(), layout::palette::BG);
            }
            layout.draw_chrome_overlay(fb);
        }
        Some(LoginBackground::Argb {
            width,
            height,
            pixels,
        }) => {
            tga::draw_argb_background(fb, width, height, pixels, overlay_alpha);
            layout.draw_chrome_overlay(fb);
        }
        None => {
            layout.draw_chrome(fb);
        }
    }
}

/// Render the initial static login screen (before any input).
///
/// SAFETY: `fb_addr` must point to a valid writable framebuffer mapping with
/// the provided dimensions and pitch.
#[cfg(feature = "framebuffer")]
pub unsafe fn render_login_screen(
    fb_addr: *mut u32,
    fb_width: u32,
    fb_height: u32,
    fb_pitch: u32,
    bg: Option<LoginBackground<'_>>,
) {
    let mut users = [[0u8; 64]; 6];
    users[0][..4].copy_from_slice(b"root");
    users[1][..4].copy_from_slice(b"user");
    let user_lens = [4usize, 4, 0, 0, 0, 0];
    let user_labels = ["root", "Guest", "Other", "", "", ""];
    let user_icons = [
        LoginUserIcon::User,
        LoginUserIcon::Luggage,
        LoginUserIcon::User,
        LoginUserIcon::User,
        LoginUserIcon::User,
        LoginUserIcon::User,
    ];
    let is_custom = [false, false, true, false, false, false];
    render_login_grid(
        fb_addr,
        fb_width,
        fb_height,
        fb_pitch,
        bg,
        &users,
        &user_lens,
        &user_labels,
        &user_icons,
        &is_custom,
        3,
        0,
        LoginFocus::UserSlot(0),
        "Desktop",
        0,
        "Welcome. Please log in.",
    );
}

#[cfg(all(test, feature = "framebuffer"))]
mod login_interaction_tests {
    extern crate std;

    use super::*;
    use crate::interaction::{hit_test, Point};

    #[test]
    fn log_toggle_keeps_hidden_updates_and_restores_overlay() {
        let mut pixels = std::vec![0u32; 648 * 480];
        let mut splash = unsafe {
            SplashScreen::init(pixels.as_mut_ptr(), 640, 480, 648 * 4, BootMode::Silent, 0)
        };
        let original = pixels.clone();
        splash.log("[PMM] OK");
        splash.toggle_logs();
        splash.redraw();
        let first = pixels.clone();
        assert_ne!(first, original);
        splash.toggle_logs();
        splash.log("[IPC] OK");
        splash.redraw();
        assert_eq!(pixels, original);
        splash.toggle_logs();
        splash.redraw();
        assert_ne!(pixels, first);
        assert!(pixels
            .chunks(648)
            .all(|row| row[640..].iter().all(|pixel| *pixel == 0)));
    }

    #[test]
    fn compact_login_controls_do_not_overlap() {
        let layout = LoginLayout::new(640, 480, 6, true);
        assert!(layout.shutdown.y + layout.shutdown.h < 480 - layout::FOOTER_HEIGHT);
        assert!(layout.user_slot(5).unwrap().x < layout.panel.x + layout.panel.w);
        assert_eq!(
            hit_test(
                layout.widgets(),
                Point {
                    x: layout.eye.x + 10,
                    y: layout.eye.y + 10
                }
            ),
            Some(LOGIN_EYE_WIDGET)
        );
        assert_eq!(
            hit_test(
                LoginLayout::new(640, 480, 6, false).widgets(),
                Point {
                    x: layout.eye.x + 10,
                    y: layout.eye.y + 10
                }
            ),
            None
        );
    }

    #[test]
    fn login_hit_testing_uses_render_layout_bounds() {
        let layout = LoginLayout::new(1280, 720, 3, true);
        let password = layout.password;
        assert_eq!(
            hit_test(
                layout.widgets(),
                Point {
                    x: password.x + password.w / 2,
                    y: password.y + password.h / 2,
                },
            ),
            Some(LOGIN_PASSWORD_WIDGET)
        );
        let reboot = layout.reboot;
        assert_eq!(
            hit_test(
                layout.widgets(),
                Point {
                    x: reboot.x + 1,
                    y: reboot.y + 1,
                },
            ),
            Some(LOGIN_REBOOT_WIDGET)
        );
    }

    #[test]
    fn locked_login_controls_are_not_pointer_targets() {
        let layout = LoginLayout::new(1280, 720, 3, false);
        let password = layout.password;
        assert_eq!(
            hit_test(
                layout.widgets(),
                Point {
                    x: password.x,
                    y: password.y,
                },
            ),
            None
        );
    }

    #[test]
    fn terminal_tab_and_add_hit_targets_use_rendered_bounds() {
        let labels = [TabLabel::empty(), TabLabel::empty()];
        let layout = TerminalTabLayout::new(1280, 720, &labels, 0, true);
        let second = layout.tab(1).unwrap();
        assert_eq!(
            hit_test(
                layout.widgets(),
                Point {
                    x: second.x + second.w / 2,
                    y: second.y + second.h / 2,
                },
            ),
            Some(terminal_tab_widget(1))
        );
        assert_eq!(
            hit_test(
                layout.widgets(),
                Point {
                    x: layout.add_tab.x + layout.add_tab.w / 2,
                    y: layout.add_tab.y + layout.add_tab.h / 2,
                },
            ),
            Some(TERMINAL_ADD_TAB_WIDGET)
        );
    }

    #[test]
    fn terminal_add_target_is_disabled_at_capacity() {
        let labels = [TabLabel::empty(); MAX_TERMINAL_TABS];
        let layout = TerminalTabLayout::new(1280, 720, &labels, 0, false);
        assert_eq!(
            hit_test(
                layout.widgets(),
                Point {
                    x: layout.add_tab.x + 1,
                    y: layout.add_tab.y + 1,
                },
            ),
            None
        );
    }

    #[test]
    fn controlled_native_geometry_probe() {
        let (cols, rows) = terminal_dims(1280, 800);
        std::println!("rows={rows} cols={cols}");
        assert!(cols > 80);
        assert!(rows > 25);
    }
}
