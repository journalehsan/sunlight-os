use super::*;
use core::fmt::Write;
use sun_font::{FontRole, VecFont};
use sunlight_ui::{App, Event, Theme, VecText, WindowEvent};
type Label = heapless::String<128>;
macro_rules! label {($($arg:tt)*)=>{{let mut value=Label::new();let _=write!(&mut value,$($arg)*);value}}}
const GROUPS: [&str; 17] = [
    "All Icons",
    "Symbolic",
    "Color",
    "Applications",
    "Places",
    "Devices",
    "MIME",
    "Categories",
    "Actions",
    "Navigation",
    "System",
    "Status",
    "Media",
    "Editing",
    "Window",
    "Accessibility",
    "View",
];
const SAMPLE: &[Symbol] = &[
    Symbol::Home,
    Symbol::Search,
    Symbol::Settings,
    Symbol::Folder,
    Symbol::File,
    Symbol::Refresh,
    Symbol::Close,
    Symbol::Back,
    Symbol::Forward,
    Symbol::Menu,
    Symbol::Save,
    Symbol::Delete,
    Symbol::Applications,
    Symbol::Processes,
    Symbol::Performance,
    Symbol::Services,
    Symbol::Memory,
    Symbol::Network,
    Symbol::System,
    Symbol::Accessibility,
];
use crate::gallery::Preview as Item;
impl Item {
    fn usage(self) -> Label {
        let mut out = Label::new();
        self.example(&mut out).unwrap();
        out
    }
    fn draw(self, canvas: &mut Canvas, provider: Provider, rect: Rect, color: Color) -> bool {
        match self {
            Self::Glyph(icon) => icon.draw(canvas, provider, rect, color),
            Self::Color(icon) => icon.draw(canvas, rect),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Action {
    Group(usize),
    Select(usize),
    Sidebar,
    Search,
    Family,
    Size,
    List,
    Compare,
    Inspector,
    Menu,
    Theme,
    Copy(u8),
    Pack,
}
pub struct Viewer {
    group: usize,
    query: heapless::String<40>,
    search: bool,
    selected: usize,
    first: usize,
    columns: usize,
    rows: usize,
    items: heapless::Vec<Item, 256>,
    hits: heapless::Vec<(Rect, Action), 256>,
    hover: Option<Action>,
    family: usize,
    size: usize,
    compare: bool,
    list: bool,
    light: bool,
    menu: bool,
    inspector: bool,
    sidebar: bool,
    rail: u32,
    drag: bool,
    pack: bool,
    divider: Option<i32>,
    detail_width: u32,
    resizing: Option<i32>,
    notice: &'static str,
}
impl Default for Viewer {
    fn default() -> Self {
        let mut page = Self {
            group: 0,
            query: heapless::String::new(),
            search: false,
            selected: 0,
            first: 0,
            columns: 1,
            rows: 1,
            items: heapless::Vec::new(),
            hits: heapless::Vec::new(),
            hover: None,
            family: 0,
            size: 5,
            compare: false,
            list: false,
            light: false,
            menu: false,
            inspector: true,
            sidebar: true,
            rail: 166,
            drag: false,
            pack: false,
            divider: None,
            detail_width: 262,
            resizing: None,
            notice: "",
        };
        page.filter();
        page
    }
}
fn text(canvas: &mut Canvas, rect: Rect, mut value: &str, color: Color, center: bool) {
    let font = VecFont(FontRole::UiMedium);
    while !value.is_empty() && font.measure_w(value) > rect.w {
        value = &value[..value.char_indices().next_back().unwrap().0]
    }
    let offset = if center {
        rect.w.saturating_sub(font.measure_w(value)) / 2
    } else {
        0
    };
    font.draw_vcenter(canvas, value, rect.x + offset as i32, rect.y, rect.h, color);
}
fn centered(rect: Rect, size: u32) -> Rect {
    Rect::new(
        rect.x + (rect.w as i32 - size as i32) / 2,
        rect.y + (rect.h as i32 - size as i32) / 2,
        size,
        size,
    )
}
impl Viewer {
    fn filter(&mut self) {
        self.items.clear();
        let size = SIZES[self.size];
        let mut add = |item: Item| {
            if (!self.pack || item.monitor(size)) && item.matches(&self.query) {
                self.items.push(item).ok().unwrap()
            }
        };
        if self.compare {
            for &symbol in SAMPLE {
                add(Item::Glyph(symbol))
            }
            for entry in SYMBOLS {
                if !SAMPLE.contains(&entry.symbol) {
                    add(Item::Glyph(entry.symbol))
                }
            }
        } else {
            for entry in SYMBOLS {
                if self.group < 2 || entry.category == GROUPS[self.group] {
                    add(Item::Glyph(entry.symbol))
                }
            }
            for color in COLORS {
                if matches!(self.group, 0 | 2) || color.category == GROUPS[self.group] {
                    add(Item::Color(color))
                }
            }
        }
        self.first = 0;
        self.selected = 0;
    }
    fn activate(&mut self, action: Action) {
        self.search = action == Action::Search;
        self.menu = action == Action::Menu && !self.menu;
        self.notice = "";
        match action {
            Action::Group(index) => {
                self.pack = false;
                self.group = index;
                self.compare = false;
                self.query.clear();
                self.filter()
            }
            Action::Select(index) => self.selected = index,
            Action::Family => {
                self.pack = false;
                self.family = (self.family + 1) % 4;
                self.filter()
            }
            Action::Pack => {
                self.pack = !self.pack;
                self.group = 0;
                self.compare = false;
                self.family = 2;
                self.size = 2;
                self.query.clear();
                self.filter()
            }
            Action::Size => {
                self.size = if self.pack {
                    2 + (self.size - 2 + 1) % 4
                } else {
                    (self.size + 1) % SIZES.len()
                };
                if self.pack {
                    self.filter();
                }
            }
            Action::Theme => self.light = !self.light,
            Action::List => {
                self.list = !self.list;
                self.compare = false;
                self.filter()
            }
            Action::Compare => {
                self.pack = false;
                self.compare = !self.compare;
                self.group = 0;
                self.query.clear();
                self.filter()
            }
            Action::Inspector => self.inspector = !self.inspector,
            Action::Sidebar => self.sidebar = !self.sidebar,
            Action::Copy(usage) => {
                if let Some(item) = self.items.get(self.selected) {
                    let example = item.usage();
                    let value = match usage {
                        2 => example.as_str(),
                        1 => match item {
                            Item::Glyph(symbol) => symbol.entry().tabler,
                            Item::Color(icon) => icon.name,
                        },
                        _ => item.name(),
                    };
                    let mut check = [0; 256];
                    self.notice =
                        if sunlight_ui::clipboard::set_text_from(b"sunlight-icon-viewer", value)
                            .is_ok()
                            && sunlight_ui::clipboard::get_text_into(&mut check).ok() == Some(value)
                        {
                            "Copied"
                        } else {
                            "Clipboard unavailable"
                        };
                }
            }
            _ => {}
        }
    }
    fn button(
        &mut self,
        canvas: &mut Canvas,
        theme: &Theme,
        rect: Rect,
        action: Action,
        title: &str,
        active: bool,
    ) {
        let _ = self.hits.push((rect, action));
        let background = if active {
            theme.accent
        } else if self.hover == Some(action) {
            theme.border
        } else {
            theme.panel_alt
        };
        canvas.fill_rounded_rect(rect, 6, background);
        text(
            canvas,
            rect.inset(3),
            title,
            if active {
                theme.text_on_accent
            } else {
                theme.text
            },
            true,
        );
    }
    fn details(&self, canvas: &mut Canvas, theme: &Theme, left: i32, item: Item) {
        let provider = PROVIDERS[self.family];
        let dark = Theme::sunlight_dark();
        let light = Theme::sunlight_light();
        let mut available = true;
        for (index, (bg, fg)) in [
            (dark.bg, dark.text),
            (light.bg, light.text),
            (theme.accent, theme.text_on_accent),
            (theme.panel_alt, theme.icon_disabled),
        ]
        .into_iter()
        .enumerate()
        {
            let tile = Rect::new(left + 10 + index as i32 * 61, 68, 57, 62);
            canvas.fill_rounded_rect(tile, 6, bg);
            available = item.draw(canvas, provider, centered(tile, 48), fg);
        }
        let (family, source, license, backend) = match item {
            Item::Color(icon) => (
                "SunlightOS",
                label!("{}", icon.path),
                "GPL-3.0 · Modern Office Night",
                "SVG / RGBA",
            ),
            Item::Glyph(symbol) => match provider {
                Provider::Native => (
                    "UiSymbol",
                    label!("{:?}", symbol.native()),
                    "Sunlight UI",
                    "Fixed bitmap",
                ),
                Provider::Tabler => (
                    provider.name(),
                    if symbol == Symbol::SaveAs {
                        label!("extensions/save-as.svg")
                    } else {
                        label!("{}.svg", symbol.entry().tabler)
                    },
                    if symbol == Symbol::SaveAs {
                        "MIT · SunlightOS"
                    } else {
                        "MIT · Paweł Kuna"
                    },
                    "SVG / alpha",
                ),
                _ => (
                    provider.name(),
                    label!(
                        "{}  U+{:04X}",
                        symbol.entry().material,
                        symbol.code(provider).unwrap_or(0)
                    ),
                    if provider == Provider::Regular {
                        "Apache-2.0 · Google"
                    } else {
                        "Google · review provenance"
                    },
                    "TTF / alpha",
                ),
            },
        };
        let usage = match item {
            Item::Glyph(icon) => label!("Symbol::{icon:?}"),
            Item::Color(icon) => label!("{}", icon.alias),
        };
        let size = SIZES[self.size];
        let bytes = match item {
            Item::Glyph(icon) => icon.mask(provider, size),
            Item::Color(icon) => icon.rgba(size),
        };
        let diagnostic = bytes
            .map(|data| {
                label!(
                    "{size}×{size} · {} B · {}",
                    data.len(),
                    if item.monitor(size) {
                        "Monitor"
                    } else {
                        "Gallery"
                    }
                )
            })
            .unwrap_or_else(|| label!("Intrinsic or missing"));
        let mut top = 139;
        for (index, value) in [
            item.name(),
            item.category(),
            family,
            backend,
            &source,
            license,
            if available {
                "Direct mapping"
            } else {
                "Unavailable · fallback"
            },
            &usage,
            &diagnostic,
        ]
        .iter()
        .enumerate()
        {
            let mut rest = *value;
            while !rest.is_empty() {
                let mut part = rest;
                while VecFont(FontRole::UiMedium).measure_w(part) > 236 {
                    part = &part[..part.char_indices().next_back().unwrap().0];
                }
                text(
                    canvas,
                    Rect::new(left + 12, top, 236, 21),
                    part,
                    if index == 0 {
                        theme.text
                    } else {
                        theme.text_dim
                    },
                    false,
                );
                top += 21;
                rest = &rest[part.len()..];
            }
        }
        if provider != Provider::Native || matches!(item, Item::Color(_)) {
            for (index, size) in SIZES.into_iter().enumerate() {
                let tile = Rect::new(
                    left + 10 + (index % 4) as i32 * 61,
                    356 + (index / 4) as i32 * 73,
                    58,
                    50,
                );
                item.draw(canvas, provider, centered(tile, size), theme.text);
                text(
                    canvas,
                    Rect::new(tile.x, tile.bottom(), 58, 20),
                    &label!("{}", size),
                    theme.text_dim,
                    true,
                );
            }
        }
    }
}
impl App for Viewer {
    fn view(&mut self, canvas: &mut Canvas, _theme: &Theme) {
        let theme = if self.light {
            Theme::sunlight_light()
        } else {
            Theme::sunlight_dark()
        };
        let width = canvas.width;
        let height = canvas.height;
        canvas.fill_rect(Rect::new(0, 0, width, height), theme.bg);
        self.hits.clear();
        if width < 580 || height < 240 {
            text(
                canvas,
                Rect::new(0, 0, width, height),
                "Enlarge the window",
                theme.text,
                true,
            );
            return;
        }
        let provider = PROVIDERS[self.family];
        let size = SIZES[self.size];
        let rail = if self.sidebar && !self.compare {
            self.rail.min(width / 3)
        } else {
            0
        };
        let details = self.inspector && !self.compare && width >= rail + 510 && height >= 530;
        let right = width
            - if details {
                self.detail_width.min(width - rail - 240)
            } else {
                0
            };
        self.divider = details.then_some(right as i32);
        canvas.fill_rect(Rect::new(0, 0, width, 54), theme.panel);
        let mut left = 8;
        let filter = self.query.clone();
        let query = if filter.is_empty() {
            if self.search {
                "Type to filter…"
            } else {
                "Search   Ctrl+F"
            }
        } else {
            &filter
        };
        for (action, title, span, active) in [
            (Action::Sidebar, "", 48, rail != 0),
            (Action::Search, query, width - 503, self.search),
            (Action::Family, provider.name(), 136, false),
            (Action::Size, &*label!("{} px", size), 56, false),
            (
                Action::List,
                if self.list { "Grid" } else { "List" },
                48,
                self.list,
            ),
            (Action::Compare, "Compare", 80, self.compare),
            (Action::Inspector, "Info", 46, details),
            (Action::Menu, "", 38, self.menu),
        ] {
            let rect = Rect::new(left, 10, span, 34);
            self.button(canvas, &theme, rect, action, title, active);
            if matches!(action, Action::Sidebar | Action::Menu) {
                (if action == Action::Menu {
                    Symbol::Menu
                } else {
                    Symbol::Sidebar
                })
                .draw(
                    canvas,
                    Provider::Regular,
                    centered(rect, 20),
                    if active {
                        theme.text_on_accent
                    } else {
                        theme.text
                    },
                );
            }
            left += span as i32 + 5;
        }
        if rail != 0 {
            canvas.fill_rect(Rect::new(0, 54, rail, height - 54), theme.panel);
            let step = ((height - 92) / GROUPS.len() as u32).clamp(18, 34);
            for (index, title) in GROUPS.iter().enumerate() {
                let rect = Rect::new(8, 60 + (index as u32 * step) as i32, rail - 16, step - 2);
                if rect.bottom() > height as i32 - 28 {
                    break;
                }
                let action = Action::Group(index);
                let _ = self.hits.push((rect, action));
                if self.group == index || self.hover == Some(action) {
                    canvas.fill_rounded_rect(
                        rect,
                        5,
                        if self.group == index {
                            theme.accent
                        } else {
                            theme.panel_alt
                        },
                    )
                }
                text(
                    canvas,
                    Rect::new(20, rect.y, rail - 26, rect.h),
                    title,
                    if self.group == index {
                        theme.text_on_accent
                    } else {
                        theme.text
                    },
                    false,
                );
            }
            canvas.vline(rail as i32 - 1, 54, height - 54, theme.border);
        }
        if details {
            canvas.fill_rect(
                Rect::new(right as i32, 54, width - right, height - 54),
                theme.panel,
            );
            if let Some(item) = self.items.get(self.selected) {
                self.details(canvas, &theme, right as i32, *item)
            }
        }
        let area = right - rail - 20;
        let top = if self.compare { 91 } else { 64 };
        let line = if self.compare {
            (size + 6).max(27)
        } else if self.list {
            (size + 10).max(36)
        } else {
            (size + 42).max(78)
        };
        self.columns = if self.compare || self.list {
            1
        } else {
            (area / if self.group >= 2 { 160 } else { 108 }).max(1) as usize
        };
        self.rows = ((height - top - 28) / line).max(1) as usize;
        let span = area / self.columns as u32;
        let column = (area.saturating_sub(150)) / 4;
        if self.compare {
            text(
                canvas,
                Rect::new(20, 55, 135, 34),
                "Semantic ID",
                theme.text_dim,
                false,
            );
            for (index, family) in PROVIDERS.iter().enumerate() {
                text(
                    canvas,
                    Rect::new(160 + index as i32 * column as i32, 55, column, 34),
                    family.name(),
                    theme.text_dim,
                    true,
                )
            }
        }
        let row = self.selected / self.columns;
        self.first = self.first.min(row).max((row + 1).saturating_sub(self.rows));
        for (slot, item) in self
            .items
            .iter()
            .skip(self.first * self.columns)
            .take(self.rows * self.columns)
            .enumerate()
        {
            let index = self.first * self.columns + slot;
            let rect = Rect::new(
                (rail + 10 + span * (slot % self.columns) as u32) as i32,
                (top + line * (slot / self.columns) as u32) as i32,
                span,
                line,
            );
            let action = Action::Select(index);
            let _ = self.hits.push((rect, action));
            let selected = index == self.selected;
            if selected || self.hover == Some(action) {
                canvas.fill_rounded_rect(
                    rect.inset(2),
                    6,
                    if selected {
                        theme.accent
                    } else {
                        theme.panel_alt
                    },
                )
            }
            let ink = if selected {
                theme.text_on_accent
            } else {
                theme.text
            };
            if self.compare {
                text(
                    canvas,
                    Rect::new(20, rect.y, 136, line),
                    item.name(),
                    ink,
                    false,
                );
                for (position, family) in PROVIDERS.iter().enumerate() {
                    let cell =
                        Rect::new(160 + position as i32 * column as i32, rect.y, column, line);
                    if let Item::Glyph(symbol) = item {
                        if if *family == Provider::Native {
                            symbol.native().is_none()
                        } else {
                            symbol.mask(*family, size).is_none()
                        } {
                            text(canvas, cell, "Unavailable", theme.text_muted, true)
                        } else {
                            item.draw(canvas, *family, centered(cell, size), ink);
                        }
                    }
                }
            } else if self.list {
                item.draw(
                    canvas,
                    provider,
                    centered(Rect::new(rect.x, rect.y, 62, line), size),
                    ink,
                );
                text(
                    canvas,
                    Rect::new(rect.x + 65, rect.y, span - 70, line),
                    item.name(),
                    ink,
                    false,
                )
            } else {
                item.draw(
                    canvas,
                    provider,
                    centered(Rect::new(rect.x, rect.y + 3, span, line - 26), size),
                    ink,
                );
                text(
                    canvas,
                    Rect::new(rect.x + 4, rect.bottom() - 26, span - 8, 22),
                    item.name(),
                    ink,
                    true,
                )
            }
        }
        let status=label!("{} icons    ·    {} px    ·    {}    ·    F2 family   F3 compare   F4 theme   F5 size   F7 pack    {}",self.items.len(),size,if self.pack{"Monitor pack"}else if self.compare{"Comparison"}else{GROUPS[self.group]},self.notice);
        canvas.fill_rect(Rect::new(0, height as i32 - 27, width, 27), theme.panel_alt);
        text(
            canvas,
            Rect::new(14, height as i32 - 27, width - 26, 27),
            &status,
            theme.text_dim,
            false,
        );
        if self.menu {
            let popup = Rect::new(width as i32 - 200, 49, 188, 216);
            canvas.fill_rounded_rect(popup, 8, theme.border);
            for (index, (action, title)) in [
                (Action::Theme, "Light / Dark"),
                (Action::Copy(0), "Copy ID"),
                (Action::Copy(1), "Copy name"),
                (Action::Pack, "Monitor pack · F7"),
                (Action::Copy(2), "Copy Rust usage"),
            ]
            .into_iter()
            .enumerate()
            {
                self.button(
                    canvas,
                    &theme,
                    Rect::new(popup.x + 6, 55 + index as i32 * 41, 176, 37),
                    action,
                    title,
                    false,
                );
            }
        }
    }
    fn window_event(&mut self, _event: WindowEvent) -> bool {
        true
    }
    fn update(&mut self, event: Event) -> bool {
        let target = event.pos().and_then(|point| {
            self.hits
                .iter()
                .rev()
                .find(|(rect, _)| rect.contains(point))
                .map(|(_, action)| *action)
        });
        let step = self.columns as isize;
        let delta = match event {
            Event::MouseDown { x, button: 0, .. }
                if self.divider.is_some_and(|edge| (edge - x).abs() < 6) =>
            {
                self.resizing = Some(x + self.detail_width as i32);
                return false;
            }
            Event::MouseMove { x, .. } if self.resizing.is_some() => {
                self.detail_width = (self.resizing.unwrap() - x).clamp(262, 400) as u32;
                return true;
            }
            Event::MouseDown { x, button: 0, .. }
                if self.sidebar && !self.compare && (x - self.rail as i32).abs() < 6 =>
            {
                self.drag = true;
                return false;
            }
            Event::MouseMove { x, .. } if self.drag => {
                self.rail = x.clamp(140, 240) as u32;
                return true;
            }
            Event::MouseUp { .. } | Event::FocusChanged { focused: false } => {
                self.resizing = None;
                self.drag = false;
                return false;
            }
            Event::MouseMove { .. } => {
                if self.hover == target {
                    return false;
                }
                self.hover = target;
                return true;
            }
            Event::Click { .. } => {
                if let Some(action) = target {
                    self.activate(action)
                } else {
                    self.menu = false
                }
                return true;
            }
            Event::MouseWheel { delta, .. } => step * delta.signum() as isize * 2,
            Event::Key(key) if self.search && key.is_ascii_graphic() => {
                let _ = self.query.push(key);
                self.filter();
                return true;
            }
            Event::KeyPress {
                pressed: true,
                keycode,
                ctrl,
                ..
            } => {
                let action = match keycode {
                    0x21 if ctrl => Action::Search,
                    0x30 if ctrl => Action::Sidebar,
                    0x17 if ctrl => Action::Inspector,
                    0x02..=0x09 if ctrl => Action::Group((keycode - 2) as usize),
                    0x3c => Action::Family,
                    0x3d => Action::Compare,
                    0x3e => Action::Theme,
                    0x3f => Action::Size,
                    0x40 => Action::List,
                    0x41 => Action::Pack,
                    0x2e if ctrl => Action::Copy(0),
                    0x31 if ctrl => Action::Copy(1),
                    0x16 if ctrl => Action::Copy(2),
                    1 => {
                        self.menu = false;
                        self.search = false;
                        self.query.clear();
                        self.filter();
                        return true;
                    }
                    14 if self.search => {
                        self.query.pop();
                        self.filter();
                        return true;
                    }
                    0x48 | 0x50 | 0x4b | 0x4d | 0x49 | 0x51 | 0x47 | 0x4f => {
                        self.move_by(match keycode {
                            0x48 => -step,
                            0x50 => step,
                            0x4b => -1,
                            0x4d => 1,
                            0x49 => -step * self.rows as isize,
                            0x51 => step * self.rows as isize,
                            0x47 => -256,
                            _ => 256,
                        });
                        return true;
                    }
                    _ => return false,
                };
                self.activate(action);
                return true;
            }
            _ => return false,
        };
        self.move_by(delta);
        true
    }
}
impl Viewer {
    fn move_by(&mut self, delta: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.items.len().saturating_sub(1))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_selection_and_comparison() {
        let mut page = Viewer::default();
        page.activate(Action::Group(5));
        assert!(page.items.iter().all(|item| item.category() == "Devices"));
        page.activate(Action::Search);
        page.update(Event::Key('u'));
        page.update(Event::Key('s'));
        page.update(Event::Key('b'));
        assert_eq!(page.items.len(), 1);
        page.move_by(100);
        assert_eq!(page.selected, 0);
        page.activate(Action::Compare);
        assert_eq!(page.items.len(), SYMBOLS.len());
        page.move_by(1);
        assert_eq!(page.items[page.selected].name(), "Search");
        for size in SIZES {
            assert_eq!(
                centered(Rect::new(100, 20, 180, 60), size).x + size as i32 / 2,
                190
            )
        }
    }
}
