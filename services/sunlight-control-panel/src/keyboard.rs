//! Keyboard preferences backed by the same compiled XKB-derived registry used
//! by the authenticated Display input owner.
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use sun_font::{FontRole, TextStyle};
use sunlight_kbd::{layout, Keyboard, SwitchShortcut};
use sunlight_ui::{Canvas, Event, Rect, Theme};

pub struct KeyboardPage {
    desktop: sunlight_kbd::live::Desktop,
    fonts: sun_font::advanced::InputFonts,
    keyboard: Keyboard,
    uid: u32,
    dialog: Option<Dialog>,
    query: String,
    search_focus: bool,
    pending_add: Option<&'static str>,
    status: String,
}

#[derive(Clone, Copy)]
enum Dialog {
    Add,
    Preview(usize),
    Options(usize),
}

impl KeyboardPage {
    pub fn new(uid: u32) -> Self {
        Self {
            desktop: Default::default(),
            fonts: Default::default(),
            keyboard: Keyboard::load(uid),
            uid,
            dialog: None,
            query: String::new(),
            search_focus: false,
            pending_add: None,
            status: String::new(),
        }
    }
    pub fn deactivate(&mut self) {
        self.desktop.disconnect();
        self.dialog = None;
        self.query.clear();
        self.pending_add = None;
    }
    pub fn activate(&mut self) {
        self.keyboard = Keyboard::load(self.uid);
        self.refresh();
    }
    pub fn refresh(&mut self) -> bool {
        self.desktop.refresh(&mut self.keyboard)
    }
    fn save(&mut self) {
        if !self.desktop.configure(&mut self.keyboard) {
            self.status = "Keyboard changed or unavailable. Please retry.".to_string();
            return;
        }
        self.desktop.notify_display();
        self.status = if self.keyboard.save(self.uid) {
            "Keyboard preferences saved".to_string()
        } else {
            "Could not save keyboard preferences".to_string()
        };
    }
    fn text(&self, canvas: &mut Canvas, rect: Rect, value: &str, theme: &Theme, role: FontRole) {
        if !value.is_ascii() && rect.w > 0 {
            use sunlight_ui::VecText;
            self.fonts
                .sized(if matches!(role, FontRole::UiSmall) {
                    14
                } else {
                    16
                })
                .draw_vcenter(
                    &mut canvas.sub_canvas(rect),
                    value,
                    0,
                    0,
                    rect.h,
                    theme.text,
                );
            return;
        }
        sun_font::draw_text_vcenter(
            canvas,
            value,
            rect.x,
            rect.y,
            rect.h,
            &TextStyle::new(role, theme.text),
        );
    }
    fn button(&self, canvas: &mut Canvas, rect: Rect, value: &str, theme: &Theme) {
        canvas.fill_rounded_rect(rect, 7, theme.panel);
        canvas.stroke_rounded_rect(rect, 7, 1, theme.border);
        self.text(canvas, rect, value, theme, FontRole::UiSmall);
    }
    pub fn draw(&self, canvas: &mut Canvas, theme: &Theme, width: u32, height: u32) {
        canvas.fill_rect(Rect::new(0, 0, width, height), theme.bg);
        self.text(
            canvas,
            Rect::new(24, 16, 500, 32),
            "Keyboard",
            theme,
            FontRole::UiTitle,
        );
        self.text(
            canvas,
            Rect::new(24, 50, 700, 24),
            "Input languages are separate from display language",
            theme,
            FontRole::UiSmall,
        );
        let mut y = 88;
        self.text(
            canvas,
            Rect::new(24, y, 250, 26),
            "Keyboard model",
            theme,
            FontRole::UiMedium,
        );
        let labels = ["Generic", "ANSI", "ISO", "JIS"];
        for (i, model) in layout::MODELS.iter().enumerate() {
            let x = 245 + i as i32 * 112;
            let active = self.keyboard.model == *model;
            let rect = Rect::new(x, y, 102, 30);
            canvas.fill_rounded_rect(rect, 8, if active { theme.accent } else { theme.panel });
            self.text(canvas, rect, labels[i], theme, FontRole::UiSmall);
        }
        y += 52;
        self.text(
            canvas,
            Rect::new(24, y, 400, 26),
            "Input languages and layouts",
            theme,
            FontRole::UiMedium,
        );
        self.button(
            canvas,
            Rect::new(width as i32 - 150, y - 2, 124, 32),
            "+ Add language",
            theme,
        );
        y += 36;
        for (index, id) in self.keyboard.layouts().enumerate() {
            let Some(info) = layout::language(id) else {
                continue;
            };
            let rect = Rect::new(24, y, width.saturating_sub(48), 32);
            canvas.fill_rounded_rect(rect, 8, theme.panel);
            if self.keyboard.active() == id {
                canvas.fill_rounded_rect(Rect::new(rect.x + 3, y + 4, 4, 24), 2, theme.accent);
            }
            let default = self.keyboard.default_index() == index;
            let name = alloc::format!(
                "{}   {}   {}{}",
                info.native_name,
                info.english_name,
                info.variant,
                if default { "  • Default" } else { "" },
            );
            self.text(
                canvas,
                Rect::new(rect.x + 12, y, rect.w.saturating_sub(340), rect.h),
                &name,
                theme,
                FontRole::UiSmall,
            );
            let bx = rect.right() - 320;
            for (offset, action) in ["Options", "Preview", "↑", "↓", "Default", "Remove"]
                .iter()
                .enumerate()
            {
                self.button(
                    canvas,
                    Rect::new(bx + offset as i32 * 54, y + 3, 52, 26),
                    action,
                    theme,
                );
            }
            y += 34;
        }
        y += 4;
        self.text(
            canvas,
            Rect::new(24, y, 250, 26),
            "Layout switching",
            theme,
            FontRole::UiMedium,
        );
        let shortcut = match self.keyboard.shortcut() {
            SwitchShortcut::AltShift => "Left Alt + Shift",
            SwitchShortcut::SuperSpace => "Super + Space",
        };
        self.button(canvas, Rect::new(245, y - 2, 180, 32), shortcut, theme);
        y += 46;
        self.text(
            canvas,
            Rect::new(24, y, 250, 26),
            "Key repeat",
            theme,
            FontRole::UiMedium,
        );
        let repeat = if self.keyboard.repeat_enabled {
            "Enabled"
        } else {
            "Disabled"
        };
        let rate = if self.keyboard.repeat_interval_ms == 0 {
            "Hardware rate".to_string()
        } else {
            alloc::format!("{} ms", self.keyboard.repeat_interval_ms)
        };
        self.button(canvas, Rect::new(245, y - 2, 116, 32), repeat, theme);
        self.button(canvas, Rect::new(370, y - 2, 116, 32), &rate, theme);
        if !self.status.is_empty() {
            self.text(
                canvas,
                Rect::new(24, height as i32 - 32, width.saturating_sub(48), 22),
                &self.status,
                theme,
                FontRole::UiSmall,
            );
        }
        if let Some(dialog) = self.dialog {
            let rect = Rect::new(
                (width as i32 - 500) / 2,
                (height as i32 - 380) / 2,
                500,
                380,
            );
            canvas.fill_rounded_rect(rect, 12, theme.panel);
            canvas.stroke_rounded_rect(rect, 12, 2, theme.accent);
            match dialog {
                Dialog::Add => {
                    self.text(
                        canvas,
                        Rect::new(rect.x + 20, rect.y + 14, 460, 30),
                        "Add an input language",
                        theme,
                        FontRole::UiMedium,
                    );
                    let search = Rect::new(rect.x + 20, rect.y + 44, 460, 30);
                    canvas.fill_rounded_rect(search, 7, theme.bg);
                    canvas.stroke_rounded_rect(
                        search,
                        7,
                        1,
                        if self.search_focus {
                            theme.accent
                        } else {
                            theme.border
                        },
                    );
                    self.text(
                        canvas,
                        Rect::new(search.x + 10, search.y, search.w - 20, search.h),
                        if self.query.is_empty() {
                            "Search English or native language name"
                        } else {
                            &self.query
                        },
                        theme,
                        FontRole::UiSmall,
                    );
                    for (i, info) in layout::LANGUAGES
                        .iter()
                        .filter(|info| {
                            self.query.is_empty()
                                || info
                                    .native_name
                                    .to_lowercase()
                                    .contains(&self.query.to_lowercase())
                                || info
                                    .english_name
                                    .to_lowercase()
                                    .contains(&self.query.to_lowercase())
                                || info
                                    .variant
                                    .to_lowercase()
                                    .contains(&self.query.to_lowercase())
                        })
                        .enumerate()
                    {
                        let yy = rect.y + 82 + i as i32 * 30;
                        if yy + 28 > rect.bottom() - 36 {
                            break;
                        }
                        let enabled = self.keyboard.layouts().any(|id| id == info.id);
                        let label = alloc::format!(
                            "{}   {}   {}{}{}",
                            info.native_name,
                            info.english_name,
                            info.variant,
                            if enabled { "  (Added)" } else { "" },
                            if self.pending_add == Some(info.id) {
                                "  ✓"
                            } else {
                                ""
                            }
                        );
                        self.text(
                            canvas,
                            Rect::new(rect.x + 22, yy, 456, 28),
                            &label,
                            theme,
                            FontRole::UiSmall,
                        );
                    }
                    self.button(
                        canvas,
                        Rect::new(rect.x + 20, rect.bottom() - 40, 100, 28),
                        "Cancel",
                        theme,
                    );
                    self.button(
                        canvas,
                        Rect::new(rect.right() - 120, rect.bottom() - 40, 100, 28),
                        "Add",
                        theme,
                    );
                }
                Dialog::Preview(index) => {
                    self.text(
                        canvas,
                        Rect::new(rect.x + 20, rect.y + 16, 460, 30),
                        "Keyboard layout preview",
                        theme,
                        FontRole::UiMedium,
                    );
                    if let Some(id) = self.keyboard.layouts().nth(index) {
                        if let Some(info) = layout::language(id) {
                            self.text(
                                canvas,
                                Rect::new(rect.x + 20, rect.y + 52, 460, 25),
                                &alloc::format!("{} · {}", info.english_name, info.variant),
                                theme,
                                FontRole::UiSmall,
                            );
                        }
                    }
                    let preview_id = self.keyboard.layouts().nth(index).unwrap_or("us");
                    let rows: [(&str, &[u8]); 3] = [
                        (
                            "Q W E R T Y U I O P",
                            &[0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19],
                        ),
                        (
                            "A S D F G H J K L",
                            &[0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26],
                        ),
                        ("Z X C V B N M", &[0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x32]),
                    ];
                    for (row, (keys, scans)) in rows.iter().enumerate() {
                        let yy = rect.y + 112 + row as i32 * 52;
                        let mut x = rect.x + 32 + row as i32 * 14;
                        for (column, _key_name) in keys.split(' ').enumerate() {
                            let key = Rect::new(x, yy, 40, 40);
                            canvas.fill_rounded_rect(key, 5, theme.bg);
                            canvas.stroke_rounded_rect(key, 5, 1, theme.border);
                            let label = self
                                .keyboard
                                .preview_character(preview_id, scans[column], false)
                                .unwrap_or('?');
                            self.text(canvas, key, &label.to_string(), theme, FontRole::UiSmall);
                            x += 44;
                        }
                    }
                    self.text(
                        canvas,
                        Rect::new(rect.x + 20, rect.bottom() - 54, 460, 26),
                        "Mapping preview uses the selected compiled layout.",
                        theme,
                        FontRole::UiSmall,
                    );
                }
                Dialog::Options(index) => {
                    self.text(
                        canvas,
                        Rect::new(rect.x + 20, rect.y + 16, 460, 30),
                        "Layout options",
                        theme,
                        FontRole::UiMedium,
                    );
                    if let Some(id) = self.keyboard.layouts().nth(index) {
                        if let Some(info) = layout::language(id) {
                            self.text(
                                canvas,
                                Rect::new(rect.x + 20, rect.y + 64, 460, 28),
                                &alloc::format!("{} · {}", info.english_name, info.variant),
                                theme,
                                FontRole::UiSmall,
                            );
                            self.text(
                                canvas,
                                Rect::new(rect.x + 20, rect.y + 98, 460, 48),
                                &alloc::format!(
                                    "Native name: {}\nCompiled layout ID: {}",
                                    info.native_name,
                                    info.id
                                ),
                                theme,
                                FontRole::UiSmall,
                            );
                        }
                    }
                    self.button(
                        canvas,
                        Rect::new(rect.right() - 120, rect.bottom() - 40, 100, 28),
                        "Done",
                        theme,
                    );
                }
            }
        }
    }
    pub fn update(&mut self, event: Event, width: u32, height: u32) -> bool {
        if matches!(self.dialog, Some(Dialog::Add)) && self.search_focus {
            match event {
                Event::Key(ch) if !ch.is_control() => {
                    self.query.push(ch);
                    return true;
                }
                Event::KeyPress {
                    keycode: 0x0e,
                    pressed: true,
                    ..
                } => {
                    self.query.pop();
                    return true;
                }
                Event::KeyPress {
                    keycode: 0x01,
                    pressed: true,
                    ..
                } => {
                    self.query.clear();
                    return true;
                }
                _ => {}
            }
        }
        let Event::Click { x, y } = event else {
            return false;
        };
        if self.dialog.is_some() {
            if let Some(Dialog::Add) = self.dialog {
                let left = (width as i32 - 500) / 2;
                let top = (height as i32 - 380) / 2;
                if x < left || x > left + 500 || y < top || y > top + 380 {
                    self.dialog = None;
                    return true;
                }
                if y >= top + 44 && y < top + 74 {
                    self.search_focus = true;
                    return true;
                }
                if y >= top + 340 {
                    if x >= left + 380 {
                        if let Some(id) = self.pending_add.take() {
                            if self.keyboard.add_layout(id) {
                                self.save();
                            }
                        }
                    }
                    self.dialog = None;
                    self.search_focus = false;
                    self.query.clear();
                    self.pending_add = None;
                    return true;
                }
                let index = ((y - top - 82) / 30).max(0) as usize;
                let filtered: Vec<_> = layout::LANGUAGES
                    .iter()
                    .filter(|info| {
                        self.query.is_empty()
                            || info
                                .native_name
                                .to_lowercase()
                                .contains(&self.query.to_lowercase())
                            || info
                                .english_name
                                .to_lowercase()
                                .contains(&self.query.to_lowercase())
                            || info
                                .variant
                                .to_lowercase()
                                .contains(&self.query.to_lowercase())
                    })
                    .collect();
                if let Some(info) = filtered.get(index) {
                    self.pending_add = Some(info.id);
                }
                return true;
            }
            self.dialog = None;
            return true;
        }
        let mut yrow = 140;
        if y >= 88 && y < 118 {
            let index = ((x - 245) / 112).max(0) as usize;
            if let Some(model) = layout::MODELS.get(index) {
                self.keyboard.model = *model;
                self.save();
            }
            return true;
        }
        if yrow <= y && y < yrow + 32 && x as u32 > width.saturating_sub(160) {
            self.query.clear();
            self.pending_add = None;
            self.search_focus = true;
            self.dialog = Some(Dialog::Add);
            return true;
        }
        yrow += 36;
        for index in 0..self.keyboard.layouts().count() {
            let top = yrow + index as i32 * 34;
            if y >= top && y < top + 32 {
                let offset = x - (width as i32 - 24 - 320);
                if offset < 0 {
                    if self.desktop.select(&mut self.keyboard, index) {
                        self.desktop.notify_display();
                    }
                    return true;
                }
                let action = offset / 54;
                match action {
                    0 => self.dialog = Some(Dialog::Options(index)),
                    1 => self.dialog = Some(Dialog::Preview(index)),
                    2 => {
                        self.keyboard.move_layout(index, -1);
                        self.save();
                    }
                    3 => {
                        self.keyboard.move_layout(index, 1);
                        self.save();
                    }
                    4 => {
                        self.keyboard.set_default(index);
                        self.save();
                    }
                    5 => {
                        self.keyboard.remove_layout(index);
                        self.save();
                    }
                    _ => {}
                }
                return true;
            }
        }
        yrow += (self.keyboard.layouts().count() as i32 * 34) + 4;
        if y >= yrow && y < yrow + 36 {
            self.keyboard.set_shortcut(match self.keyboard.shortcut() {
                SwitchShortcut::AltShift => SwitchShortcut::SuperSpace,
                _ => SwitchShortcut::AltShift,
            });
            self.save();
            return true;
        }
        yrow += 46;
        if y >= yrow && y < yrow + 36 {
            if x < 365 {
                self.keyboard.repeat_enabled = !self.keyboard.repeat_enabled;
            } else {
                self.keyboard.repeat_interval_ms = match self.keyboard.repeat_interval_ms {
                    0 => 100,
                    100 => 50,
                    _ => 0,
                };
            }
            self.save();
            return true;
        }
        false
    }
}
