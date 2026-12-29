use super::*;
use sunlight_icons::{Provider, Symbol};
use sunlight_ui::horizon::HorizonLayout;

const TITLE: &str = "Sunlight Text Editor";
const GROUPS: [&str; 4] = ["File", "Edit", "View", "Help"];
const ROW: u32 = 28;
const ALL: usize = 4;
pub(super) const SCHEMES_MENU: usize = 5;
pub(super) const LANG_MENU: usize = 6;
use EditorAction::*;
const COMMANDS: &[(usize, EditorAction, &str, Symbol)] = &[
    (0, New, "New tab\tCtrl+T", Symbol::NewFile),
    (0, Open, "Open\tCtrl+O", Symbol::Open),
    (0, Save, "Save\tCtrl+S", Symbol::Save),
    (0, SaveAs, "Save As\tCtrl+Shift+S", Symbol::SaveAs),
    (0, CloseTab, "Close tab\tCtrl+W", Symbol::Close),
    (1, Undo, "Undo\tCtrl+Z", Symbol::Undo),
    (1, Redo, "Redo\tCtrl+Y", Symbol::Redo),
    (1, Cut, "Cut\tCtrl+X", Symbol::Cut),
    (1, Copy, "Copy\tCtrl+C", Symbol::Copy),
    (1, Paste, "Paste\tCtrl+V", Symbol::Paste),
    (1, SelectAll, "Select all\tCtrl+A", Symbol::SelectAll),
    (1, Find, "Find\tCtrl+F", Symbol::Find),
    (1, Replace, "Replace\tCtrl+H", Symbol::Replace),
    (2, Sidebar, "Open Documents", Symbol::Sidebar),
    (2, Appearance, "Switch light / dark", Symbol::Sun),
    (2, Schemes, "Editor color scheme...", Symbol::Sun),
    (2, Highlight, "Syntax highlighting", Symbol::File),
    (2, Languages, "Language...", Symbol::File),
    (2, Defaults, "Reset editor defaults", Symbol::Undo),
    (3, About, "Editor Info", Symbol::Information),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Target {
    Window(WindowAction),
    Menu(usize),
    Tab(usize),
    Close(usize),
    Add,
    Toggle,
    Language,
    Row(usize),
}
impl Target {
    fn window(self) -> Option<WindowAction> {
        if let Self::Window(a) = self {
            Some(a)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct PopupMenu {
    group: usize,
    first: usize,
    index: usize,
}

pub(super) fn icon(c: &mut Canvas, r: Rect, s: Symbol, color: Color) {
    if r.w >= 16 && r.h >= 16 {
        s.draw(
            c,
            Provider::Tabler,
            Rect::new(
                r.x + (r.w as i32 - 16) / 2,
                r.y + (r.h as i32 - 16) / 2,
                16,
                16,
            ),
            color,
        );
    }
}

pub(super) fn label(c: &mut Canvas, r: Rect, text: &str, color: Color, role: FontRole) {
    if r.w == 0 || r.h == 0 || r.x < 0 || r.y < 0 || r.x >= c.width as i32 || r.y >= c.height as i32
    {
        return;
    }
    let mut surface = c.sub_canvas(r);
    draw_text_vcenter(&mut surface, text, 0, 0, r.h, &TextStyle::new(role, color));
}

impl EditApp<'_> {
    pub(super) fn document_label(
        &self,
        c: &mut Canvas,
        r: Rect,
        text: &str,
        color: Color,
        role: FontRole,
    ) {
        if let Some(font) = self.font.shaped(text) {
            if r.x >= 0 && r.y >= 0 && r.x < c.width as i32 && r.y < c.height as i32 {
                font.draw_vcenter(&mut c.sub_canvas(r), text, 0, 0, r.h, color);
            }
        } else {
            label(c, r, text, color, role)
        }
    }

    pub(super) fn language_rect(&self) -> Rect {
        let r = self.layout.status;
        let width = r.w.min(114);
        Rect::new(r.right() - width as i32, r.y, width, r.h)
    }
    pub(super) fn preview(&self) -> Option<usize> {
        self.menu
            .filter(|m| m.group == SCHEMES_MENU)
            .map(|m| m.index)
    }
    fn compact(&self) -> bool {
        self.layout.root.w < 640
    }
    fn menu_rect(&self, g: usize) -> Rect {
        Rect::new(
            40 + if g == ALL { 0 } else { g as i32 * 48 },
            3,
            46,
            HEADER_H - 6,
        )
    }
    fn controls(&self) -> HorizonLayout {
        HorizonLayout::client(self.layout.header, self.maximized)
    }

    // Both painting and hit testing enumerate these same visible targets.
    fn regions(&self, mut visit: impl FnMut(Target, Rect)) {
        let w = self.layout.root.w;
        if self.compact() {
            visit(Target::Menu(ALL), self.menu_rect(ALL))
        } else {
            for i in 0..4 {
                visit(Target::Menu(i), self.menu_rect(i))
            }
        }
        let rail = self.layout.sidebar;
        let strip = self.layout.toolbar;
        if self.layout.root.w >= 360 {
            visit(Target::Toggle, Rect::new(2, strip.y, 36, strip.h));
        }
        let start = rail.w.max(40);
        let space = w.saturating_sub(start + 36);
        let count = self.count().min((space / 100).max(1) as usize);
        let first = (self.active + 1).saturating_sub(count);
        let width = (space / count as u32).min(146);
        let mut x = start as i32;
        for i in first..first + count {
            let r = Rect::new(x, strip.y, width, strip.h);
            visit(Target::Tab(i), r);
            if width >= 28 {
                visit(Target::Close(i), Rect::new(r.right() - 27, r.y, 26, r.h))
            }
            x = r.right();
        }
        visit(Target::Add, Rect::new(x, strip.y, 36, strip.h));
        if rail.w > 0 {
            visit(Target::Toggle, Rect::new(0, rail.y, rail.w, 36));
            let rows = (rail.h.saturating_sub(36) / ROW) as usize;
            let first = (self.active + 1).saturating_sub(rows);
            for (row, i) in (first..self.count()).take(rows).enumerate() {
                visit(
                    Target::Row(i),
                    Rect::new(0, rail.y + 36 + (row as u32 * ROW) as i32, rail.w - 1, ROW),
                );
            }
        }
    }

    pub(super) fn hit(&self, p: Point) -> Option<Target> {
        if let Some(action) = self.controls().client_hit(p) {
            return Some(Target::Window(action));
        }
        if self.language_rect().contains(p) {
            return Some(Target::Language);
        }
        let mut hit = None;
        self.regions(|t, r| {
            if r.contains(p) {
                hit = Some(t)
            }
        });
        hit.or_else(|| {
            self.layout
                .header
                .contains(p)
                .then_some(Target::Window(WindowAction::Drag))
        })
    }

    pub(super) fn press(&mut self, p: Point, now: u64) -> bool {
        self.pressed = self.hit(p);
        if self.pressed == Some(Target::Window(WindowAction::Drag)) {
            let double = self.last_drag.take().is_some_and(|(time, pos)| {
                now.saturating_sub(time) <= 400
                    && pos.x.abs_diff(p.x) <= 4
                    && pos.y.abs_diff(p.y) <= 4
            });
            self.window_action = Some(if double {
                WindowAction::MaximizeToggle
            } else {
                self.last_drag = Some((now, p));
                WindowAction::Drag
            });
        } else {
            self.last_drag = None
        }
        self.pressed.is_some()
    }

    pub(super) fn activate(&mut self, target: Target) {
        match target {
            Target::Window(WindowAction::Drag) => {}
            Target::Window(action) => self.window_action = Some(action),
            Target::Menu(g) => self.open_menu(g),
            Target::Language => self.open_menu(LANG_MENU),
            Target::Tab(i) | Target::Row(i) => self.select(i),
            Target::Close(i) => self.close_tab(i),
            Target::Add => {
                self.dispatch_action(New);
            }
            Target::Toggle => {
                self.dispatch_action(Sidebar);
            }
        }
    }

    pub(super) fn draw_chrome(&self, c: &mut Canvas, t: &Theme) {
        let header = self.layout.header;
        let strip = self.layout.toolbar;
        let rail = self.layout.sidebar;
        let fg = if self.focused { t.text } else { t.text_dim };
        c.fill_rect(
            header,
            if self.focused {
                t.chrome.titlebar_active
            } else {
                t.chrome.titlebar_inactive
            },
        );
        c.fill_rect(strip, t.panel);
        c.fill_rect(rail, t.panel);
        if rail.w > 0 {
            c.vline(rail.right() - 1, strip.y, strip.h + rail.h, t.border);
        }
        icon(c, Rect::new(4, 0, 34, header.h), Symbol::File, t.accent);
        let title_width = measure_text(TITLE, FontRole::UiMedium).w;
        let x = (header.w as i32 - title_width as i32) / 2;
        if x >= if self.compact() { 90 } else { 240 }
            && x + (title_width as i32) < self.controls().minimize.x
        {
            label(
                c,
                Rect::new(x, 0, title_width + 2, header.h),
                TITLE,
                fg,
                FontRole::UiMedium,
            );
        }
        self.controls().draw_client(
            c,
            t,
            self.focused,
            self.hover.and_then(Target::window),
            self.pressed.and_then(Target::window),
        );
        self.regions(|target, r| {
            if self.hover == Some(target)
                || matches!(target,Target::Menu(g) if self.menu.is_some_and(|m|m.group==g))
            {
                c.fill_rounded_rect(r, 4, t.chrome.control_hover);
            }
            match target {
                Target::Menu(ALL) => icon(c, r, Symbol::Menu, fg),
                Target::Menu(i) => label(
                    c,
                    Rect::new(r.x + 8, r.y, r.w - 8, r.h),
                    GROUPS[i],
                    fg,
                    FontRole::UiRegular,
                ),
                Target::Toggle if r.w > 40 => {
                    label(
                        c,
                        Rect::new(12, r.y, r.w - 36, r.h),
                        "Open Documents",
                        fg,
                        FontRole::UiMedium,
                    );
                    icon(
                        c,
                        Rect::new(r.right() - 28, r.y, 24, r.h),
                        Symbol::Expand,
                        fg,
                    );
                }
                Target::Toggle => icon(c, r, Symbol::Sidebar, fg),
                Target::Add => label(
                    c,
                    Rect::new(r.x + 12, r.y, 24, r.h),
                    "+",
                    fg,
                    FontRole::UiTitle,
                ),
                Target::Close(_) => icon(c, r, Symbol::Close, fg),
                Target::Tab(i) | Target::Row(i) => {
                    let row = matches!(target, Target::Row(_));
                    let doc = self.at(i);
                    let active = i == self.active;
                    let pad = if row { 40 } else { 12 };
                    if row {
                        if active {
                            c.fill_rect(r, t.panel.mix(t.text, 30))
                        }
                        icon(
                            c,
                            Rect::new(10, r.y, 22, r.h),
                            Symbol::File,
                            if active { t.accent } else { fg },
                        );
                    } else if r.w > 0 {
                        c.vline(r.right() - 1, r.y + 7, r.h.saturating_sub(14), t.border);
                        if active {
                            c.hbar(r.x + 4, r.bottom() - 4, r.w.saturating_sub(8), 3, t.accent)
                        }
                    }
                    let right = if row { 6 } else { 28 };
                    if doc.editor.dirty() {
                        c.fill_rounded_rect(
                            Rect::new(r.right() - right - 8, r.y + 12, 6, 6),
                            3,
                            t.accent,
                        )
                    }
                    self.document_label(
                        c,
                        Rect::new(
                            r.x + pad,
                            r.y,
                            r.w.saturating_sub((pad + right + 10) as u32),
                            r.h,
                        ),
                        doc.label(),
                        fg,
                        if active {
                            FontRole::UiMedium
                        } else {
                            FontRole::UiRegular
                        },
                    );
                }
                _ => {}
            }
        });
        for r in [header, strip] {
            c.hbar(r.x, r.bottom() - 1, r.w, 1, t.border)
        }
    }

    pub(super) fn open_menu(&mut self, group: usize) {
        self.doc.editor.selection.close_context_menu();
        let index = match group {
            SCHEMES_MENU => self.prefs.scheme,
            LANG_MENU => self.doc.language_index(),
            _ => 0,
        };
        let mut m = PopupMenu {
            group,
            index,
            first: 0,
        };
        m.first = (index + 1).saturating_sub(self.popup(m).2);
        self.menu = Some(m);
    }
    pub(super) fn close_menu(&mut self) {
        self.menu = None
    }
    fn commands(
        m: PopupMenu,
    ) -> impl Iterator<Item = &'static (usize, EditorAction, &'static str, Symbol)> {
        COMMANDS
            .iter()
            .filter(move |item| m.group == ALL || item.0 == m.group)
    }
    fn menu_len(m: PopupMenu) -> usize {
        match m.group {
            SCHEMES_MENU => SCHEMES.len() + 1,
            LANG_MENU => LANGUAGES.len() + 1,
            _ => Self::commands(m).count(),
        }
    }
    fn popup(&self, m: PopupMenu) -> (Rect, usize, usize) {
        let rows = Self::menu_len(m)
            .min((self.layout.root.h.saturating_sub(HEADER_H + 8) / MENU_ITEM_H).max(1) as usize);
        let first = m.first.clamp(
            (m.index + 1).saturating_sub(rows),
            Self::menu_len(m).saturating_sub(rows),
        );
        if m.group == LANG_MENU {
            let h = rows as u32 * MENU_ITEM_H + 8;
            return (
                Rect::new(
                    self.layout.root.w.saturating_sub(MENU_W) as i32,
                    (self.layout.status.y - h as i32).max(0),
                    MENU_W,
                    h,
                ),
                first,
                rows,
            );
        }
        let x = self
            .menu_rect(if m.group == SCHEMES_MENU { 2 } else { m.group })
            .x
            .min(self.layout.root.w.saturating_sub(MENU_W) as i32);
        (
            Rect::new(x, HEADER_H as i32, MENU_W, rows as u32 * MENU_ITEM_H + 8),
            first,
            rows,
        )
    }
    pub(super) fn menu_move(&mut self, p: Point, click: bool) -> bool {
        let Some(mut m) = self.menu else { return false };
        let (r, first, rows) = self.popup(m);
        if r.contains(p) && p.y >= r.y + 4 && p.y < r.bottom() - 4 {
            let i = first + (p.y - r.y - 4) as usize * rows / (r.h - 8) as usize;
            if click {
                self.choose(m, i)
            } else if m.index != i {
                m.index = i;
                self.menu = Some(m)
            } else {
                return false;
            }
        } else if click {
            self.close_menu();
            if let Some(Target::Menu(g)) = self.hit(p) {
                if g != m.group {
                    self.open_menu(g)
                }
            }
        } else {
            return false;
        }
        true
    }
    fn choose(&mut self, m: PopupMenu, i: usize) {
        if m.group == SCHEMES_MENU {
            self.close_menu();
            self.prefs.scheme = i;
            self.save_preferences();
            return;
        }
        if m.group == LANG_MENU {
            self.close_menu();
            self.choose_language(i);
            return;
        }
        if let Some(&(_, action, _, _)) = Self::commands(m).nth(i) {
            if self.action_enabled(action) {
                self.close_menu();
                self.dispatch_action(action);
            }
        }
    }
    pub(super) fn menu_key(&mut self, key: u8) -> bool {
        let Some(mut m) = self.menu else { return false };
        let n = Self::menu_len(m);
        match key {
            KEY_ESC | 0x44 => self.close_menu(),
            KEY_ENTER => self.choose(m, m.index),
            KEY_LEFT | KEY_RIGHT if m.group != ALL => {
                self.open_menu((m.group + if key == KEY_LEFT { 3 } else { 1 }) % 4)
            }
            KEY_UP | KEY_DOWN => {
                m.index = (m.index + if key == KEY_UP { n - 1 } else { 1 }) % n;
                let (_, _, rows) = self.popup(m);
                m.first = m.first.clamp((m.index + 1).saturating_sub(rows), m.index);
                self.menu = Some(m)
            }
            _ => {}
        }
        true
    }
    pub(super) fn first_menu(&mut self) {
        self.open_menu(if self.compact() { ALL } else { 0 })
    }
    pub(super) fn draw_popup_menu(&self, c: &mut Canvas, t: &Theme) {
        let Some(m) = self.menu else { return };
        let (r, first, rows) = self.popup(m);
        c.fill_rounded_rect_with_border(r, 6, t.panel, t.border, 1);
        for i in first..first + rows {
            let (action, name, selected) = match m.group {
                SCHEMES_MENU => (
                    None,
                    if i == 0 {
                        "Follow system"
                    } else {
                        SCHEMES[i - 1].name
                    },
                    self.prefs.scheme == i,
                ),
                LANG_MENU => (
                    None,
                    if i == 0 {
                        "Automatic"
                    } else {
                        LANGUAGES[i - 1].1
                    },
                    self.doc.language_index() == i,
                ),
                _ => {
                    let &(_, a, name, s) = Self::commands(m).nth(i).unwrap();
                    (Some((a, s)), name, a == Highlight && !self.prefs.disabled)
                }
            };
            let row = Rect::new(
                r.x + 4,
                r.y + 4 + ((i - first) as u32 * MENU_ITEM_H) as i32,
                r.w - 8,
                MENU_ITEM_H,
            );
            if i == m.index {
                c.fill_rounded_rect(row, 4, t.chrome.selection);
                c.vline(row.x, row.y, row.h, t.accent)
            }
            let fg = if action.is_none_or(|(a, _)| self.action_enabled(a)) {
                t.text
            } else {
                t.text_muted
            };
            if selected {
                c.fill_rounded_rect(Rect::new(row.x + 11, row.y + 9, 6, 6), 3, t.accent);
            } else if let Some((a, s)) = action {
                if a != Highlight {
                    icon(c, Rect::new(row.x, row.y, 28, row.h), s, fg);
                }
            }
            let (name, shortcut) = name.split_once('\t').unwrap_or((name, ""));
            if !shortcut.is_empty() {
                let width = measure_text(shortcut, FontRole::UiSmall).w + 8;
                label(
                    c,
                    Rect::new(row.right() - width as i32, row.y, width, row.h),
                    shortcut,
                    t.text_dim,
                    FontRole::UiSmall,
                );
            }
            label(
                c,
                Rect::new(row.x + 30, row.y, row.w - 30, row.h),
                name,
                fg,
                FontRole::UiRegular,
            );
        }
    }
}
