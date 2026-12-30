use super::*;
use sunlight_tty::panels::{Axis, Panels};
use sunlight_tui::layout::palette::*;

pub(super) struct Sessions {
    slots: [ShellTab; MAX_TABS],
    pub layout: Panels,
    pub notice: Option<&'static str>,
    dragging: bool,
    down: bool,
}

impl core::ops::Deref for Sessions {
    type Target = [ShellTab; MAX_TABS];
    fn deref(&self) -> &Self::Target {
        &self.slots
    }
}
impl core::ops::DerefMut for Sessions {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.slots
    }
}

impl Sessions {
    pub fn new() -> Self {
        Self {
            slots: core::array::from_fn(|_| ShellTab::empty()),
            layout: Panels::default(),
            notice: None,
            dragging: false,
            down: false,
        }
    }

    pub fn shortcut(
        &mut self,
        key: u8,
        size: (usize, usize),
        count: &mut usize,
        active: &mut usize,
        next: &mut u64,
        phase: &mut bool,
    ) -> bool {
        let current = *active;
        let mut t = self.layout.tab(current);
        match key {
            0x2f | 0x23 => {
                // V / H
                t.axis = if key == 0x2f {
                    Axis::Columns
                } else {
                    Axis::Rows
                };
                t.maximized = false;
                if t.divider(size).is_none() {
                    self.notice = Some("Panel too small to split");
                } else if t.second.is_some() {
                    *self.layout.edit(current) = t;
                } else if !sunlight_tty::panels::can_spawn(*count, *next) {
                    self.notice = Some("Cannot split: console session limit reached");
                } else {
                    // Plan the peer without changing the active layout. Reserve
                    // the expensive buffers before asking for a shell.
                    t.second = Some(*count);
                    let Some((_, _, _, cols, rows)) = t.views(size)[1] else {
                        return true;
                    };
                    let Some(output) = Console::try_new(cols, rows) else {
                        self.notice = Some("Insufficient terminal buffer memory");
                        return true;
                    };
                    if spawn_tab_from_active_shell(self, count, active, next, phase) {
                        *self.slots[*active].output.get_mut() = Some(output);
                        self.layout.join(current, t.axis);
                    } else {
                        self.notice = Some("Cannot split: shell unavailable");
                    }
                }
            }
            0x31 | 0x19 => {
                // N / P
                if let Some(peer) = t.other() {
                    *active = peer;
                    self.layout.edit(current).focus = peer;
                }
            }
            0x32 if t.second.is_some() => self.layout.edit(current).maximized = !t.maximized,
            0x0c | 0x0d if t.second.is_some() && !t.maximized => {
                if let Some(pos) = t.divider(size) {
                    self.layout
                        .edit(current)
                        .resize(size, if key == 0x0c { pos - 1 } else { pos + 1 });
                }
            }
            0x2d if t.second.is_some() => close_panel(self, count, active, current, false),
            _ => return false,
        }
        self.dragging = false;
        true
    }

    pub fn pointer(
        &mut self,
        mouse: &PointerSurface,
        buttons: u8,
        w: u32,
        h: u32,
        active: &mut usize,
    ) -> bool {
        let was_down = self.down;
        self.down = buttons & 1 != 0;
        if !self.down {
            self.dragging = false;
            return false;
        }
        let size = sunlight_tui::terminal_dims(w, h);
        let t = self.layout.edit(*active);
        let (Some(second), Some(d), false) = (t.second, t.divider(size), t.maximized) else {
            return false;
        };
        let p = mouse.position();
        let (left, top) = sunlight_tui::terminal_origin(h);
        let (cw, ch) = sunlight_tui::terminal_cell_metrics();
        let x = (p.x.saturating_sub(left) / cw) as usize;
        let y = (p.y.saturating_sub(top) / ch) as usize;
        let pos = t.span((x, y));
        if !was_down && p.x >= left && p.y >= top && x < size.0 && y < size.1 {
            self.dragging = pos == d;
            if !self.dragging {
                t.focus = if pos < d { t.first } else { second };
                *active = t.focus;
                return true;
            }
        }
        if self.dragging && pos != d {
            t.resize(size, pos);
            return true;
        }
        false
    }

    pub fn paint(
        &mut self,
        fb: &mut sunlight_tui::framebuffer::Framebuffer,
        w: u32,
        h: u32,
        active: usize,
        full: bool,
    ) {
        let size = sunlight_tui::terminal_dims(w, h);
        let (cw, ch) = sunlight_tui::terminal_cell_metrics();
        let (left, top) = sunlight_tui::terminal_origin(h);
        let t = self.layout.tab(active);
        let views = t.views(size);
        if full && views[1].is_some() {
            let d = t.divider(size).unwrap() as u32;
            match t.axis {
                Axis::Columns => {
                    fb.vline(left + d * cw + cw / 2, top, size.1 as u32 * ch, ACCENT_DIM)
                }
                Axis::Rows => fb.hline(left, top + d * ch + ch / 2, size.0 as u32 * cw, ACCENT_DIM),
            }
        }
        for (slot, x, y, cols, rows) in views.into_iter().flatten() {
            if cols == 0 || rows == 0 {
                continue;
            }
            let tab = &mut self.slots[slot];
            let grid = tab
                .output
                .get_mut()
                .get_or_insert_with(|| Console::new(cols, rows));
            if !full && !grid.dirty {
                continue;
            }
            if !grid.resize_panel(cols, rows, tab.fg_pid.is_none()) {
                self.notice = Some("Insufficient terminal buffer memory");
                continue;
            }
            let offset = unsafe {
                let s = &mut SCROLLBACK_STATE[slot];
                s.viewport_offset = s.viewport_offset.min(grid.scrollback_len());
                s.viewport_offset
            };
            grid.set_scroll_offset(offset);
            if unsafe { TERMINAL_GEOMETRY[slot].update(cols as u32, rows as u32, offset) } {
                let size = TerminalWinsize::new(
                    cols as u16,
                    rows as u16,
                    (cols as u32 * cw) as u16,
                    (rows as u32 * ch) as u16,
                );
                if !size.is_valid() || !tty_publish_winsize(tab.shell_id, 0, Some(size)) {
                    unsafe { TERMINAL_GEOMETRY[slot].authoritative = false }
                } else {
                    if let Some(pid) = tab.fg_pid {
                        let _ = kill(pid, 28);
                    }
                    debug_log(&alloc::format!(
                        "[TTY-GEOMETRY] rows={} cols={} shell={}\n",
                        rows,
                        cols,
                        tab.shell_id
                    ));
                }
            }
            let cursor = if slot == active && tab.fg_pid.is_some() && grid.cursor_visible() {
                grid.cursor()
            } else {
                (rows, cols)
            };
            let px = left + x as u32 * cw;
            let py = top + y as u32 * ch;
            sunlight_tui::paint_grid(
                fb,
                px,
                py,
                cols,
                rows,
                rows,
                grid.to_term_cells_with_offset(&ANSI_COLORS, offset),
                cursor,
                tab.fg_pid.is_none(),
            );
            grid.clear_dirty();
            if full && views[1].is_some() && slot == active {
                fb.hline(px, py - 2, cols as u32 * cw, ACCENT);
            }
            let budget = cols.saturating_sub(4).clamp(4, 512);
            if tab.columns != budget {
                tab.columns = budget;
                if let Some(cap) = tab.cap.filter(|_| tab.fg_pid.is_none()) {
                    refresh_prompt(tab, cap);
                }
            }
        }
        if !full {
            return;
        }
        let tab = &self.slots[active];
        if let Some(text) = self.notice {
            sunlight_tui::fontatlas::draw_text(
                fb,
                text,
                16,
                h.saturating_sub(29),
                WARNING,
                sunlight_tui::fontatlas::FontSize::MonoBold,
            );
        } else if tab.fg_pid.is_none() {
            let mut cells =
                alloc::vec::Vec::with_capacity(tab.prompt_cells.len() + tab.input_line_len + 1);
            cells.extend_from_slice(&tab.prompt_cells);
            let input = core::str::from_utf8(&tab.input_line[..tab.input_line_len]).unwrap_or("");
            let cursor = cells.len()
                + input
                    .get(..tab.input_cursor)
                    .unwrap_or(input)
                    .chars()
                    .count();
            cells.extend(input.chars().chain(core::iter::once(' ')).map(|ch| {
                sunlight_tui::TermCell {
                    ch,
                    fg: TEXT,
                    bg: SURFACE,
                }
            }));
            cells[cursor].bg = ACCENT;
            cells[cursor].fg = BG;
            sunlight_tui::paint_footer(fb, w, h, &cells, cursor, tab.shortcut_menu);
        }
    }
}
