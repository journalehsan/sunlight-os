use super::*;
use sunlight_kbd::{layout, live::Desktop, Keyboard};

#[derive(Default)]
pub(super) struct Selector {
    pub open: bool,
    focus: usize,
    client: Desktop,
    rows: Keyboard,
}
impl Selector {
    pub fn refresh(&mut self) {
        self.client.refresh(&mut self.rows);
        self.focus = self
            .rows
            .layouts()
            .position(|id| id == self.rows.active())
            .unwrap_or(0);
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.refresh()
        }
    }
}
impl VortexShell {
    pub(super) fn language_rect(&self) -> Rect {
        let anchor = self.top_panel_item_zones[TOP_ITEM_LANGUAGE];
        let w = 320.min(self.screen_w.saturating_sub(16));
        Rect::new(
            (anchor.right() - w as i32).max(8),
            anchor.bottom() + 5,
            w,
            12 + 32 * (1 + self.language.rows.layouts().count() as u32),
        )
    }
    pub(super) fn draw_languages(&self, canvas: &mut Canvas, theme: &Theme) {
        let r = self.language_rect();
        canvas.fill_rounded_rect(r, 10, theme.panel);
        canvas.stroke_rounded_rect(r, 10, 1, theme.border);
        let names = self.language.rows.layouts();
        for (i, id) in names.chain(core::iter::once("")).enumerate() {
            let y = r.y + 6 + i as i32 * 32;
            let focused = i == self.language.focus;
            if focused {
                canvas.fill_rounded_rect(Rect::new(r.x + 5, y, r.w - 10, 32), 6, theme.accent);
            }
            let ink = if focused {
                theme.text_on_accent
            } else {
                theme.text
            };
            if id == self.language.rows.active() {
                canvas.fill_rounded_rect(Rect::new(r.x + 10, y + 12, 8, 8), 4, ink);
            }
            let label = match layout::language(id) {
                Some(info) => alloc::format!("{}  {}", info.english_name, info.variant),
                None if id.is_empty() => String::from("Keyboard Settings"),
                _ => String::from("Custom"),
            };
            draw_text_vcenter(
                canvas,
                &label,
                r.x + 25,
                y,
                32,
                &TextStyle::new(FontRole::UiSmall, ink),
            );
        }
    }
    pub(super) fn language_event(&mut self, event: Event) -> bool {
        let count = self.language.rows.layouts().count();
        let index = match event {
            Event::Click { x, y } => {
                let r = self.language_rect();
                let point = Point::new(x, y);
                self.language.open = false;
                if !r.contains(point) {
                    return true;
                }
                if y < r.y + 6 {
                    return true;
                }
                ((y - r.y - 6) / 32) as usize
            }
            Event::KeyPress {
                keycode,
                pressed: true,
                ..
            } => match keycode {
                1 => {
                    self.language.open = false;
                    return true;
                }
                0x48 | 0x50 => {
                    self.language.focus = (self.language.focus
                        + if keycode == 0x48 { count } else { 1 })
                        % (count + 1);
                    return true;
                }
                0x1c => self.language.focus,
                _ => return false,
            },
            Event::FocusChanged { focused: false } | Event::Key('\x1b') => {
                self.language.open = false;
                return true;
            }
            _ => return false,
        };
        self.language.open = false;
        if index == count {
            self.launch_control_panel_page(b"keyboard", LaunchSource::Shell);
        } else if index < count && self.language.client.select(&mut self.language.rows, index) {
            self.language.client.notify_display();
        }
        true
    }
}
