use super::*;
use sunlight_icons::{ColorIcon, Provider, Symbol};
use sunlight_ui::{horizon::HorizonLayout, widgets::Button, UiSymbol};

pub const HEIGHT: i32 = 38;
pub fn text(c: &mut Canvas, label: &str, x: i32, y: i32, color: Color) {
    sun_font::draw_text(c, label, x, y, &TextStyle::new(FontRole::UiSmall, color));
}
fn icon(c: &mut Canvas, s: Symbol, x: i32, y: i32, color: Color) {
    s.draw(c, Provider::Tabler, Rect::new(x, y, 16, 16), color);
}
struct Strip {
    controls: HorizonLayout,
    first: usize,
    count: usize,
    width: u32,
    add: Rect,
    menu: Rect,
    popup: Rect,
}
impl Strip {
    fn new(w: u32, n: usize, active: usize) -> Self {
        let controls = HorizonLayout::client(Rect::new(0, 0, w, HEIGHT as u32), false);
        let room = (controls.minimize.x - 116).max(0) as u32;
        let count = n.min((room / 84).max(1) as usize);
        let width = (room / count.max(1) as u32).min(188);
        let first = (active + 1).saturating_sub(count);
        let x = 38 + (width * count as u32) as i32;
        let add = Rect::new(x, 4, 30, 30);
        let menu = Rect::new(x + 30, 4, 26, 30);
        let popup = Rect::new(
            (menu.right() - 292).max(0),
            HEIGHT,
            292.min(w),
            8 + (MENU.len() + 1) as u32 * 32,
        );
        Self {
            controls,
            first,
            count,
            width,
            add,
            menu,
            popup,
        }
    }
    fn tabs(&self) -> impl Iterator<Item = (usize, Rect, Rect)> + '_ {
        (0..self.count).map(|i| {
            let r = Rect::new(
                38 + (i as u32 * self.width) as i32,
                4,
                self.width.saturating_sub(3),
                32,
            );
            (i + self.first, r, Rect::new(r.right() - 25, 8, 24, 24))
        })
    }
    fn row(&self, i: usize) -> Rect {
        Rect::new(
            self.popup.x + 4,
            HEIGHT + 4 + 32 * i as i32,
            self.popup.w.saturating_sub(8),
            32,
        )
    }
}
fn clipped_title(title: &str, ordinal: usize, width: u32) -> String {
    use sunlight_tui::width::{cells, prefix};
    let measure = |s: &str| sun_font::measure_text(s, FontRole::UiSmall).w;
    let suffix = if ordinal > 1 {
        format!(" {ordinal}")
    } else {
        String::new()
    };
    if measure(&suffix) > width {
        return String::new();
    }
    let room = width - measure(&suffix);
    let mut name = prefix(title, (room / measure("0").max(1)) as usize);
    while !name.is_empty() && measure(name) > room {
        let Some(next) = cells(name).checked_sub(1) else {
            name = "";
            break;
        };
        name = prefix(name, next);
    }
    format!("{name}{suffix}")
}
impl Host {
    fn tab_label(&self, i: usize, width: u32) -> String {
        let title = self.tabs[i].title();
        let ordinal = 1 + self.tabs[..i]
            .iter()
            .filter(|tab| tab.title() == title)
            .count();
        clipped_title(title, ordinal, width)
    }
    pub fn dialog(&self) -> (Rect, Button<'static>, Button<'static>) {
        let w = self.area.w.min(336);
        let r = Rect::new(
            ((self.area.w - w) / 2) as i32,
            HEIGHT + (self.area.h.saturating_sub(108) / 2) as i32,
            w,
            108,
        );
        let (yes, no) = sunlight_dialogs::confirm_labels(sunlight_dialogs::ConfirmStyle::YesNo);
        (
            r,
            Button::secondary(Rect::new(r.right() - 186, r.y + 58, 80, 32), yes),
            Button::new(Rect::new(r.right() - 96, r.y + 58, 80, 32), no),
        )
    }
    fn choose(&mut self, i: usize) {
        if let Some(p) = MENU.get(i) {
            self.open(*p)
        } else {
            self.settings = Settings::load();
            self.menu = None;
            self.focus();
            self.notice = Some("Reloaded terminal.toml for new tabs");
        }
    }
    pub fn chrome_input(&mut self, event: Event) -> Option<bool> {
        let strip = Strip::new(self.area.w, self.tabs.len(), self.active);
        if let Some(selected) = self.menu {
            match event {
                Event::Key('\r' | '\n') => self.choose(selected),
                Event::Key('\x1b') => {
                    self.menu = None;
                    self.focus()
                }
                Event::KeyPress {
                    keycode,
                    pressed: true,
                    ..
                } => match keycode {
                    1 => {
                        self.menu = None;
                        self.focus()
                    }
                    28 => self.choose(selected),
                    72 => self.menu = Some((selected + MENU.len()) % (MENU.len() + 1)),
                    80 => self.menu = Some((selected + 1) % (MENU.len() + 1)),
                    _ => return Some(false),
                },
                Event::MouseDown { x, y, button: 0 } => {
                    self.menu = None;
                    if let Some(i) =
                        (0..(MENU.len() + 1)).find(|&i| strip.row(i).contains(Point::new(x, y)))
                    {
                        self.choose(i)
                    }
                    self.focus();
                }
                Event::MouseMove { x, y } => {
                    let i =
                        (0..(MENU.len() + 1)).find(|&i| strip.row(i).contains(Point::new(x, y)));
                    if i == self.menu || i.is_none() {
                        return Some(false);
                    }
                    self.menu = i
                }
                _ => return Some(false),
            }
            return Some(true);
        }
        match event {
            Event::MouseWheel { y, delta, .. } if y < HEIGHT => self.step(delta < 0),
            Event::MouseDown { x, y, button: 0 } if y < HEIGHT => {
                let p = Point::new(x, y);
                self.notice = None;
                if let Some(action) = strip.controls.client_hit(p) {
                    self.action = Some(action)
                } else if strip.add.contains(p) {
                    self.open(self.settings.default)
                } else if strip.menu.contains(p) {
                    self.menu = Some(0);
                    self.focus()
                } else {
                    for (i, r, close) in strip.tabs() {
                        if r.contains(p) {
                            if close.contains(p) {
                                self.request(Close::Tab(i))
                            } else {
                                self.select(i);
                                self.drag = true
                            }
                            return Some(true);
                        }
                    }
                    self.action = Some(WindowAction::Drag)
                }
            }
            Event::MouseMove { x, y } if self.drag => {
                for (i, r, _) in strip.tabs() {
                    if i != self.active && r.contains(Point::new(x, y)) {
                        let tab = self.tabs.remove(self.active);
                        self.tabs.insert(i, tab);
                        self.active = i;
                        return Some(true);
                    }
                }
                return Some(false);
            }
            Event::Click { .. }
            | Event::MouseUp { button: 0, .. }
            | Event::PointerOwnership { owned: false, .. }
                if self.drag =>
            {
                self.drag = false
            }
            Event::MouseMove { x, y } => {
                let old = self.hover.take();
                self.hover = (y < HEIGHT).then_some(Point::new(x, y));
                if old.is_some() || self.hover.is_some() {
                    return Some(true);
                }
                return None;
            }
            _ => return None,
        }
        Some(true)
    }
    pub fn chrome(&self, c: &mut Canvas, t: &Theme) {
        let s = Strip::new(c.width, self.tabs.len(), self.active);
        c.fill_rect(Rect::new(0, 0, c.width, HEIGHT as u32), t.panel);
        if let Some(icon) = ColorIcon::lookup("Applications", "terminal") {
            icon.draw(c, Rect::new(8, 7, 24, 24));
        }
        let hovered = |r: Rect| self.hover.is_some_and(|p| r.contains(p));
        for (i, r, close) in s.tabs() {
            if r.w < 48 {
                continue;
            }
            let active = i == self.active;
            let color = if active { t.text } else { t.text_muted };
            c.fill_rounded_rect(
                r,
                7,
                if active {
                    t.bg
                } else if hovered(r) {
                    t.panel_alt
                } else {
                    t.panel
                },
            );
            if active {
                c.fill_rounded_rect(Rect::new(r.x + 7, r.bottom() - 3, r.w - 14, 3), 1, t.accent)
            }
            let p = self.tabs[i].profile;
            if let Some(app) = &self.tabs[i].console {
                if let Some(image) = &app.icon {
                    c.draw_rgba_image(image, Rect::new(r.x + 8, 11, 16, 16));
                } else {
                    icon(c, p.icon, r.x + 8, 12, color)
                }
            } else {
                icon(
                    c,
                    p.icon,
                    r.x + 8,
                    12,
                    if active { t.accent } else { color },
                );
            }
            if r.w >= 72 {
                let x = r.x + 30;
                let width = (close.x - x - 3) as u32;
                let label = self.tab_label(i, width);
                text(
                    &mut c.sub_canvas(Rect::new(x, r.y, width, r.h)),
                    &label,
                    0,
                    12 - r.y,
                    color,
                );
            }
            icon(
                c,
                Symbol::Close,
                close.x + 4,
                12,
                if hovered(close) { t.danger } else { color },
            )
        }
        for r in [s.add, s.menu] {
            if hovered(r) {
                c.fill_rounded_rect(r, 6, t.panel_alt)
            }
        }
        c.draw_ui_symbol_centered(s.add, UiSymbol::Plus, t.text);
        icon(c, Symbol::Expand, s.menu.x + 5, 11, t.text);
        s.controls.draw_client(
            c,
            t,
            self.focused,
            self.hover.and_then(|p| s.controls.client_hit(p)),
            None,
        );
        if let Some(selected) = self.menu {
            c.fill_rounded_rect(s.popup, 8, t.panel);
            c.stroke_rounded_rect(s.popup, 8, 1, t.border);
            for i in 0..=MENU.len() {
                let r = s.row(i);
                if selected == i {
                    c.fill_rounded_rect(r, 6, t.panel_alt)
                }
                let Some(p) = MENU.get(i) else {
                    text(c, "Settings", r.x + 32, r.y + 8, t.text);
                    continue;
                };
                icon(c, p.icon, r.x + 8, r.y + 8, t.accent);
                text(c, p.label, r.x + 32, r.y + 8, t.text);
                text(
                    c,
                    &format!("Ctrl+Shift+{}", i + 1),
                    r.right() - 92,
                    r.y + 8,
                    t.text_muted,
                );
            }
        }
        if let Some(msg) = self.notice {
            c.fill_rect(Rect::new(0, HEIGHT, c.width, 28), t.panel_alt);
            text(c, msg, 10, HEIGHT + 6, t.text)
        }
        if let Some(target) = self.confirm {
            let (r, yes, no) = self.dialog();
            c.fill_rounded_rect(r, 10, t.panel);
            c.stroke_rounded_rect(r, 10, 1, t.border);
            let question = match target {
                Close::Tab(_) => "End this session and close its tab?",
                Close::Window => "End all sessions and close Terminal?",
            };
            text(c, question, r.x + 16, r.y + 21, t.text);
            yes.draw(c, t);
            no.draw(c, t)
        }
    }
}
#[cfg(all(test, target_os = "linux"))]
mod tests;
