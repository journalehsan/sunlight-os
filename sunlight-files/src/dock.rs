use super::*;

pub(super) struct Dock {
    pub hidden: bool,
    ratio: u32,
    key: String,
    hover: bool,
    drag: Option<(i32, u32, u32)>,
    suppress_click: bool,
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            hidden: false,
            ratio: 300,
            key: String::new(),
            hover: false,
            drag: None,
            suppress_click: false,
        }
    }
}

impl Dock {
    pub fn load(&mut self, uid: u64) {
        self.key = format!("account:{uid}:P");
        if let Some(bytes) = sidebar::files_kv(&self.key, None) {
            self.restore(bytes);
        }
    }

    fn restore(&mut self, bytes: [u8; 4]) {
        let ratio = u16::from_le_bytes([bytes[0], bytes[1]]) as u32;
        if bytes[3] == 1 && bytes[2] <= 1 && (1..=400).contains(&ratio) {
            self.ratio = ratio;
            self.hidden = bytes[2] != 0;
        }
    }

    fn encode(&self) -> [u8; 4] {
        let [lo, hi] = (self.ratio as u16).to_le_bytes();
        [lo, hi, self.hidden as u8, 1]
    }

    pub fn save(&self) {
        if !self.key.is_empty() && sidebar::files_kv(&self.key, Some(self.encode())).is_none() {
            debug_log("[FILES] preview preference save unconfirmed\n");
        }
    }

    fn limits(width: u32) -> (u32, u32) {
        let max = (width * 2 / 5).min(width.saturating_sub(300 + GAP));
        (240.min(max), max)
    }

    pub fn split(&self, content: Rect) -> (Rect, Rect) {
        let (min, max) = Self::limits(content.w);
        if self.hidden || max < 180 || content.h < 220 {
            return (content, Rect::default());
        }
        let width = ((content.w * self.ratio + 500) / 1000).clamp(min, max);
        (
            Rect::new(content.x, content.y, content.w - width - GAP, content.h),
            Rect::new(content.right() - width as i32, content.y, width, content.h),
        )
    }
}

#[test]
fn preferences_restore_only_valid_versions_and_widths() {
    let mut dock = Dock::default();
    dock.restore([134, 1, 1, 1]);
    assert!(dock.hidden);
    assert_eq!(dock.ratio, 390);
    for invalid in [[0, 0, 0, 1], [145, 1, 0, 1], [100, 0, 2, 1], [100, 0, 0, 2]] {
        dock.restore(invalid);
        assert_eq!(dock.encode(), [134, 1, 1, 1]);
    }
}

impl FilesApp {
    pub(super) fn draw_divider(&self, canvas: &mut Canvas, theme: &Theme) {
        let area = self.layout.details;
        let x = area.x - GAP as i32 / 2;
        let active = self.dock.hover || self.dock.drag.is_some();
        canvas.fill_rect(
            Rect::new(x, area.y, 1, area.h),
            if active { theme.accent } else { theme.border },
        );
        canvas.fill_rounded_rect(
            Rect::new(x - 2, area.y + area.h as i32 / 2 - 20, 5, 40),
            2,
            if active { theme.accent } else { theme.text_dim },
        );
    }

    pub(super) fn cancel_dock_drag(&mut self) -> bool {
        let hover = core::mem::take(&mut self.dock.hover);
        if let Some((_, _, ratio)) = self.dock.drag.take() {
            self.dock.ratio = ratio;
            self.reflow_dock();
            return true;
        }
        hover
    }

    pub(super) fn reflow_dock(&mut self) {
        self.layout_invalidation.invalidate();
        self.ensure_layout();
        self.sync_main_scroll();
        self.ensure_selected_visible();
    }

    pub(super) fn dock_pointer(&mut self, event: Event) -> Option<bool> {
        let area = self.layout.details;
        let hit = |x, y| {
            area.w != 0
                && x >= area.x - GAP as i32
                && x < area.x
                && y >= area.y
                && y < area.bottom()
        };
        match event {
            Event::MouseDown { x, y, button: 0 } => {
                self.dock.suppress_click = false;
                if hit(x, y) {
                    self.dock.drag = Some((x, area.w, self.dock.ratio));
                    return Some(true);
                }
            }
            Event::MouseMove { x, .. } if self.dock.drag.is_some() => {
                let (start, width, _) = self.dock.drag.unwrap();
                let available = (area.right() - self.layout.main.x) as u32;
                let (min, max) = Dock::limits(available);
                let next = (width as i32 + start - x).clamp(min as i32, max as i32) as u32;
                if next == area.w {
                    return Some(false);
                }
                self.dock.ratio = (next * 1000 + available / 2) / available;
                self.reflow_dock();
                return Some(true);
            }
            Event::MouseMove { x, y }
                if self.pressed_scrollbar.is_none() && !self.sidebar.dragging() =>
            {
                let hover = hit(x, y);
                if hover || self.dock.hover {
                    let changed = hover != self.dock.hover;
                    self.dock.hover = hover;
                    sunlight_ui::set_client_cursor(if hover {
                        sunlight_ui::CursorShape::ResizeHorizontal
                    } else {
                        sunlight_ui::CursorShape::Pointer
                    });
                    if hover {
                        self.filename_tooltip = None;
                    }
                    return Some(changed);
                }
            }
            Event::Click { x, y } | Event::MouseUp { button: 0, x, y }
                if self.dock.drag.is_some() =>
            {
                let (_, width, ratio) = self.dock.drag.take().unwrap();
                self.dock.suppress_click = matches!(event, Event::MouseUp { .. });
                sunlight_ui::set_client_cursor(if hit(x, y) {
                    sunlight_ui::CursorShape::ResizeHorizontal
                } else {
                    sunlight_ui::CursorShape::Pointer
                });
                self.dock.hover = hit(x, y);
                if area.w != width {
                    self.dock.save();
                } else {
                    self.dock.ratio = ratio;
                }
                return Some(true);
            }
            Event::Click { .. } if core::mem::take(&mut self.dock.suppress_click) => {
                return Some(false)
            }
            Event::PointerOwnership { owned: false, .. } => {
                self.cancel_dock_drag();
            }
            _ => {}
        }
        None
    }
}
