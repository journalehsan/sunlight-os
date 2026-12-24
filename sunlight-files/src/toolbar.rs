use super::*;
use sunlight_ui::Point;

#[test]
fn crumb_geometry_handles_spaces_unicode_and_home_prefixes() {
    let mut app = FilesApp::new();
    app.state.current_path = PathBuf::from_str("/home/test/A B/東京").unwrap();
    app.state.home_path = PathBuf::from_str("/home/test").unwrap();
    app.set_client_bounds(1200, 640);
    let mut targets = Vec::new();
    app.crumbs(|rect, name, path| {
        assert!(rect.right() <= app.layout.breadcrumb.right());
        targets.push((name.to_string(), path.to_string()));
    });
    assert_eq!(
        targets,
        [
            ("Home".into(), "/home/test".into()),
            ("A B".into(), "/home/test/A B".into()),
            ("東京".into(), "/home/test/A B/東京".into())
        ]
    );
    app.state.current_path = PathBuf::from_str("/home/testing").unwrap();
    app.crumbs(|_, label, _| assert_ne!(label, "Home"));
}

#[derive(Default)]
pub(super) struct Bar {
    location: Option<String>,
    replace: bool,
    filtering: bool,

    hover: Option<usize>,
    pub(super) paste: bool,
}

impl State {
    pub(super) fn push_history(&mut self, entry: (ViewMode, PathBuf)) {
        if self.history.len() == 64 {
            self.history.remove(0);
        }
        self.history.push(entry);
        self.future.clear();
    }
    pub(super) fn remember(&mut self) {
        self.push_history((self.view_mode, self.current_path));
    }
    fn travel(&mut self, forward: bool) {
        let mut past = core::mem::take(&mut self.history);
        let mut future = core::mem::take(&mut self.future);
        let (from, to) = if forward {
            (&mut future, &mut past)
        } else {
            (&mut past, &mut future)
        };
        let current = (self.view_mode, self.current_path);
        if let Some(&(mode, path)) = from.last() {
            let success = match mode {
                ViewMode::Home => self.show_home(),
                ViewMode::Volumes => self.show_volumes(),
                ViewMode::Network => self.show_network(),
                ViewMode::Directory => self.navigate_to(path),
            };
            if success {
                from.pop();
                to.push(current);
            }
        }
        self.history = past;
        self.future = future;
    }
    pub(super) fn clear_filter(&mut self) {
        self.filter.clear();
        if let Some(entries) = self.original.take() {
            self.entries = entries;
        }
    }
    fn project(&mut self) {
        let focused = self
            .selected_row
            .and_then(|index| self.entries.get(index))
            .copied();
        let selected: Vec<_> = self
            .entries
            .iter()
            .zip(&self.selected_rows)
            .filter_map(|(entry, selected)| selected.then_some(*entry))
            .collect();
        if self.filter.is_empty() {
            self.clear_filter();
        } else {
            let entries = self
                .original
                .get_or_insert_with(|| core::mem::take(&mut self.entries));
            self.entries.clear();
            self.entries.extend(
                entries
                    .iter()
                    .filter(|entry| {
                        entry
                            .name_bytes()
                            .windows(self.filter.len())
                            .any(|part| part.eq_ignore_ascii_case(self.filter.as_bytes()))
                    })
                    .copied(),
            );
        }
        self.entry_count = self.entries.len();
        self.folder_count = self
            .entries
            .iter()
            .filter(|entry| entry.file_type == FT_DIR)
            .count();
        self.file_count = self.entry_count - self.folder_count;
        self.selected_row = focused.and_then(|old| {
            self.entries
                .iter()
                .position(|entry| entry.name_bytes() == old.name_bytes())
        });
        self.selected_rows.clear();
        let mut selected = selected.iter().peekable();
        for entry in &self.entries {
            while let Some(old) = selected.peek() {
                let order = compare_entries(old, entry);
                if order == Ordering::Equal || (order == Ordering::Greater) != self.descending {
                    break;
                }
                selected.next();
            }
            let found = selected
                .peek()
                .is_some_and(|old| old.name_bytes() == entry.name_bytes());
            if found {
                selected.next();
            }
            self.selected_rows.push(found);
        }
    }
}

pub(super) fn center(area: Rect, size: u32) -> Rect {
    Rect::new(
        area.x + (area.w as i32 - size as i32) / 2,
        area.y + (area.h as i32 - size as i32) / 2,
        size,
        size,
    )
}
#[cfg(feature = "files-icons")]
pub(super) fn identity(canvas: &mut Canvas, area: Rect, category: &str, key: &str) -> bool {
    let size = if area.w.min(area.h) >= 48 { 48 } else { 24 };
    sunlight_icons::ColorIcon::lookup(category, key)
        .is_some_and(|icon| icon.draw(canvas, center(area, size)))
}
#[cfg(not(feature = "files-icons"))]
pub(super) fn identity(_: &mut Canvas, _: Rect, _: &str, _: &str) -> bool {
    false
}

pub(super) fn file_key(entry: &DirEntry, special: bool) -> (&'static str, &'static str) {
    if entry.file_type == FT_DIR {
        let key = if special {
            match entry.name_bytes() {
                b"Desktop" => "desktop",
                b"Documents" => "documents",
                b"Downloads" => "downloads",
                b"Pictures" => "pictures",
                b"Music" => "music",
                b"Videos" => "videos",
                b"Public" => "public",
                b"Templates" => "templates",
                b".Trash" => "trash",
                _ => "directory",
            }
        } else {
            "directory"
        };
        return ("Places", key);
    }
    let name = entry.name_bytes();
    let key = match sun_open::mime_from_path(name) {
        b"application/pdf" => "application/pdf",
        b"application/json" => "application/json",
        b"application/zip" => "application/zip",
        b"application/x-executable" => "executable",
        mime if mime.starts_with(b"image/") => "image",
        mime if mime.starts_with(b"audio/") => "audio",
        mime if mime.starts_with(b"video/") => "video",
        _ if [".rs", ".sh", ".c", ".py", ".js", ".cpp"]
            .iter()
            .any(|ext| ends_with_ignore_ascii_case(name, ext.as_bytes())) =>
        {
            "source"
        }
        mime if mime.starts_with(b"text/") => "text/plain",
        _ if ends_with_ignore_ascii_case(name, b".elf") => "executable",
        _ if ends_with_ignore_ascii_case(name, b".zip") => "application/zip",
        _ => "file",
    };
    ("MIME", key)
}

const LABELS: [&str; 10] = [
    "Sidebar  Ctrl+B",
    "Back",
    "Forward",
    "Up",
    "New folder  Ctrl+Shift+N",
    "Reverse name order",
    "Grid  F6",
    "Details  F6",
    "Preview",
    "Menu",
];
impl FilesApp {
    fn buttons(&self) -> [Rect; 10] {
        let layout = &self.layout;
        let width = layout.back.w;
        let at = |index: i32| {
            Rect::new(
                layout.view_toggle.x + index * width as i32,
                layout.back.y,
                width,
                layout.back.h,
            )
        };
        [
            layout.sidebar_toggle,
            layout.back,
            layout.forward,
            layout.up,
            at(-2),
            at(-1),
            self.view_toggle().item_rect(0),
            self.view_toggle().item_rect(1),
            at(2),
            at(3),
        ]
    }
    fn enabled(&self, index: usize) -> bool {
        let directory = self.state.view_mode == ViewMode::Directory;
        match index {
            1 => !self.state.history.is_empty(),
            2 => !self.state.future.is_empty(),
            3 => directory && self.state.current_path.as_str() != "/",
            4 => directory && !self.on_volume(),
            5..=7 => directory,
            _ => true,
        }
    }
    fn crumbs(&self, mut visit: impl FnMut(Rect, &str, &str)) {
        let path = self.state.current_path.as_str();
        let home = self.state.home_path.as_str();
        let area = self.layout.breadcrumb;
        let (base, title) = if let Some(volume) = self
            .media
            .containing(path)
            .filter(|drive| drive.path.is_some_and(|mount| mount.as_str() != "/"))
        {
            let mount = volume.path.unwrap();
            (&path[..mount.as_str().len()], volume.name.as_str())
        } else if path == home
            || path
                .strip_prefix(home)
                .is_some_and(|tail| tail.starts_with('/'))
        {
            (home, "Home")
        } else {
            ("/", "File System")
        };
        let mut end = path.len();
        let mut width = 0;
        let mut start = end;
        loop {
            let name = if end == base.len() {
                title
            } else {
                path[..end].rsplit('/').next().unwrap_or("")
            };
            let next = sun_font::measure_text(name, FontRole::UiRegular).w + 22;
            if width + next > area.w && width != 0 {
                break;
            }
            start = end;
            width += next;
            if end == base.len() {
                break;
            }
            end = path[..end].rfind('/').unwrap_or(0).max(base.len());
        }
        let mut cursor = area.x + 8;
        loop {
            let name = if start == base.len() {
                title
            } else {
                path[..start].rsplit('/').next().unwrap_or("")
            };
            let size = sun_font::measure_text(name, FontRole::UiRegular).w + 6;
            visit(
                Rect::new(cursor, area.y, size.min(area.w.saturating_sub(12)), area.h),
                name,
                &path[..start],
            );
            if start == path.len() {
                break;
            }
            cursor += size as i32 + 16;
            let remaining = path[start..].trim_start_matches('/');
            start = path.len() - remaining.len() + remaining.find('/').unwrap_or(remaining.len());
        }
    }
    fn edit_path(&mut self) {
        self.bar.filtering = false;
        self.bar.replace = true;
        self.bar.location = Some(self.state.current_path.as_str().into());
    }
    fn filtered(&mut self) {
        self.state.project();
        self.reset_row_click_state();
        self.main_scroll.scroll_to_y(0);
        self.update_preview_for_selection();
    }
    pub(super) fn toggle_preview(&mut self) -> bool {
        self.cancel_dock_drag();
        self.dock.hidden = !self.dock.hidden;
        self.reflow_dock();
        self.dock.save();
        true
    }
    pub(super) fn bar_event(&mut self, event: Event) -> Option<bool> {
        let directory = self.state.view_mode == ViewMode::Directory;
        let event = match event {
            Event::Key(ch @ ('\n' | '\r' | '\u{8}' | '\u{1b}'))
                if self.bar.location.is_some() || self.bar.filtering =>
            {
                Event::KeyPress {
                    keycode: match ch {
                        '\u{8}' => 14,
                        '\u{1b}' => 1,
                        _ => 28,
                    },
                    pressed: true,
                    ctrl: false,
                    shift: false,
                    alt: false,
                    extended: false,
                    super_key: false,
                }
            }
            other => other,
        };
        match event {
            Event::MouseMove { x, y } => {
                let hover = self
                    .buttons()
                    .iter()
                    .position(|rect| rect.contains(Point::new(x, y)));
                if hover != self.bar.hover {
                    self.bar.hover = hover;
                    return Some(true);
                }
            }
            Event::Click { x, y } => {
                let point = Point::new(x, y);
                self.bar.filtering = false;
                if self.layout.breadcrumb.contains(point) {
                    let mut target = None;
                    if directory && self.bar.location.is_none() {
                        self.crumbs(|rect, _, path| {
                            if rect.contains(point) {
                                target = PathBuf::from_str(path)
                            }
                        });
                    }
                    if let Some(path) = target {
                        self.state.navigate_to(path);
                    } else {
                        self.edit_path();
                    }
                    return Some(true);
                }
                self.bar.location = None;
                if directory && self.layout.search.contains(point) {
                    self.bar.filtering = true;
                    if x >= self.layout.search.right() - 24 {
                        self.state.filter.clear();
                        self.filtered();
                    }
                    return Some(true);
                }
                if let Some(index) = self.buttons().iter().position(|rect| rect.contains(point)) {
                    if !self.enabled(index) {
                        return Some(false);
                    }
                    return Some(match index {
                        0 => self.toggle_sidebar(),
                        1 | 2 => {
                            self.state.travel(index == 2);
                            true
                        }
                        3 => self.state.go_up(),
                        4 => self.create_item(true),
                        5 => {
                            self.state.descending = !self.state.descending;
                            self.state.entries.reverse();
                            self.state.selected_rows.reverse();
                            if let Some(all) = &mut self.state.original {
                                all.reverse();
                            }
                            self.state.selected_row = self
                                .state
                                .selected_row
                                .map(|index| self.state.entry_count - 1 - index);
                            self.reset_row_click_state();
                            self.ensure_selected_visible();
                            true
                        }
                        6 | 7 => self.set_grid_view(index == 6),
                        8 => self.toggle_preview(),
                        _ => self.open_context_menu(
                            self.layout.root.right() - MENU_W as i32 - 8,
                            self.layout.toolbar.bottom() - 4,
                            if directory {
                                ContextTarget::Menu
                            } else {
                                ContextTarget::HomeMenu
                            },
                        ),
                    });
                }
            }
            Event::KeyPress {
                pressed: true,
                keycode,
                ctrl,
                alt,
                ..
            } => {
                if ctrl && keycode == 0x26 {
                    self.edit_path();
                    return Some(true);
                }
                if ctrl && keycode == 0x21 && directory {
                    self.bar.location = None;
                    self.bar.filtering = true;
                    return Some(true);
                }
                if keycode == 1
                    && (self.bar.location.is_some()
                        || self.bar.filtering
                        || !self.state.filter.is_empty())
                {
                    if self.bar.location.take().is_none() {
                        self.state.filter.clear();
                        self.filtered();
                    }
                    self.bar.filtering = false;
                    return Some(true);
                }
                if self.bar.location.is_some() || self.bar.filtering {
                    if keycode == 0x1c {
                        if let Some(value) = self.bar.location.take() {
                            if let Some(path) =
                                PathBuf::from_str(&value).filter(|_| !value.is_empty())
                            {
                                if !self.state.navigate_to(path) {
                                    self.bar.location = Some(value);
                                }
                            } else {
                                self.state.set_error("Invalid location");
                            }
                        }
                        self.bar.filtering = false;
                    } else if keycode == 14 {
                        if let Some(value) = &mut self.bar.location {
                            if self.bar.replace {
                                value.clear();
                                self.bar.replace = false;
                            } else {
                                value.pop();
                            }
                        } else {
                            self.state.filter.pop();
                            self.filtered();
                        }
                    } else if ctrl && keycode == 0x2e {
                        let _ = clipboard::set_text(
                            self.bar.location.as_deref().unwrap_or(&self.state.filter),
                        );
                    } else if ctrl && keycode == 0x2f {
                        if let Ok(value) = clipboard::get_text() {
                            self.insert_text(&value);
                        }
                    } else if self.bar.filtering && matches!(keycode, 0x48 | 0x50) {
                        self.bar.filtering = false;
                        return None;
                    }
                    return Some(true);
                }
                if alt && matches!(keycode, 0x4b | 0x4d) {
                    self.state.travel(keycode == 0x4d);
                    return Some(true);
                }
                if keycode == 0x44 {
                    return Some(self.open_context_menu(
                        self.layout.root.right() - MENU_W as i32 - 8,
                        self.layout.toolbar.bottom() - 4,
                        if directory {
                            ContextTarget::Menu
                        } else {
                            ContextTarget::HomeMenu
                        },
                    ));
                }
            }
            Event::Key(ch)
                if !ch.is_control()
                    && !self.ctrl_down
                    && (self.bar.location.is_some() || self.bar.filtering) =>
            {
                self.insert_text(ch.encode_utf8(&mut [0; 4]));
                return Some(true);
            }
            _ => {}
        }
        None
    }
    fn insert_text(&mut self, text: &str) {
        if text.chars().any(char::is_control) {
            return;
        }
        if let Some(value) = &mut self.bar.location {
            if self.bar.replace {
                value.clear();
                self.bar.replace = false;
            }
            if value.len() + text.len() < PATH_LEN {
                value.push_str(text);
            }
        } else if self.state.filter.len() + text.len() <= 128 {
            self.state.filter.push_str(text);
            self.filtered();
        }
    }

    pub(super) fn draw_toolbar(&self, canvas: &mut Canvas, theme: &Theme, toolbar: Rect) {
        canvas.fill_rect(toolbar, theme.panel);
        #[cfg(feature = "files-icons")]
        use sunlight_icons::{files::*, Provider};
        #[cfg(feature = "files-icons")]
        let icons = [
            Sidebar_20,
            Back_20,
            Forward_20,
            Up_20,
            NewFolder_20,
            if self.state.descending {
                SortDescending_20
            } else {
                SortAscending_20
            },
            Grid_20,
            Details_20,
            Preview_20,
            Menu_20,
        ];
        for (index, area) in self.buttons().into_iter().enumerate() {
            let active = match index {
                0 => self.layout.sidebar.w != 0,
                6 | 7 => self.enabled(index) && self.grid_view == (index == 6),
                8 => self.layout.details.w != 0,
                _ => false,
            };
            let ink = if active {
                canvas.fill_rounded_rect(area.inset(1), 6, theme.accent);
                theme.text_on_accent
            } else if !self.enabled(index) {
                theme.icon_disabled
            } else {
                if self.bar.hover == Some(index) {
                    canvas.fill_rounded_rect(area.inset(1), 6, theme.panel_alt);
                }
                theme.icon_foreground
            };
            #[cfg(feature = "files-icons")]
            icons[index].draw(canvas, Provider::Tabler, center(area, 20), ink);
            #[cfg(not(feature = "files-icons"))]
            sf_centered(
                canvas,
                area,
                [
                    "Bar", "<", ">", "Up", "+", "A-Z", "Grid", "List", "Info", "...",
                ][index],
                &TextStyle::new(FontRole::UiSmall, ink),
            );
        }
        let narrow = self.layout.search.w == 0 && self.bar.filtering;
        let area = self.layout.breadcrumb;
        canvas.fill_rounded_rect_with_border(
            area,
            6,
            theme.bg,
            if self.bar.location.is_some() {
                theme.accent
            } else {
                theme.border
            },
            1,
        );
        if let Some(value) = &self.bar.location {
            let mut tail = value.as_str();
            while !tail.is_empty()
                && sun_font::measure_text(tail, FontRole::UiRegular).w > area.w.saturating_sub(22)
            {
                tail = &tail[tail.chars().next().unwrap().len_utf8()..];
            }
            if self.bar.replace {
                canvas.fill_rounded_rect(area.inset(3), 4, theme.accent);
            }
            sf_vcenter(
                canvas,
                tail,
                area.x + 8,
                area.y,
                area.h,
                &TextStyle::new(
                    FontRole::UiRegular,
                    if self.bar.replace {
                        theme.text_on_accent
                    } else {
                        theme.text
                    },
                ),
            );
            if !self.bar.replace {
                canvas.vline(
                    area.x + 9 + sun_font::measure_text(tail, FontRole::UiRegular).w as i32,
                    area.y + 5,
                    area.h - 10,
                    theme.accent,
                );
            }
        } else if self.state.view_mode == ViewMode::Directory {
            self.crumbs(|rect, name, path| {
                sidebar::draw_label(canvas, rect, name, FontRole::UiRegular, theme.text);
                if path != self.state.current_path.as_str() {
                    #[cfg(feature = "files-icons")]
                    Next_16.draw(
                        canvas,
                        Provider::Tabler,
                        Rect::new(rect.right(), rect.y + (rect.h as i32 - 16) / 2, 16, 16),
                        theme.text_dim,
                    );
                    #[cfg(not(feature = "files-icons"))]
                    sf_vcenter(
                        canvas,
                        "/",
                        rect.right(),
                        rect.y,
                        rect.h,
                        &TextStyle::new(FontRole::UiSmall, theme.text_dim),
                    );
                }
            });
        } else {
            sf_vcenter(
                canvas,
                match self.state.view_mode {
                    ViewMode::Volumes => "Drives",
                    ViewMode::Network => "Network",
                    _ => "Home",
                },
                area.x + 10,
                area.y,
                area.h,
                &TextStyle::new(FontRole::UiRegular, theme.text),
            );
        }
        let search = if narrow { area } else { self.layout.search };
        if search.w > 0 && self.state.view_mode == ViewMode::Directory {
            canvas.fill_rounded_rect_with_border(
                search,
                6,
                theme.bg,
                if self.bar.filtering {
                    theme.accent
                } else {
                    theme.border
                },
                1,
            );
            #[cfg(feature = "files-icons")]
            Filter_18.draw(
                canvas,
                Provider::Tabler,
                Rect::new(search.x + 6, search.y + (search.h as i32 - 18) / 2, 18, 18),
                theme.icon_foreground,
            );
            let empty = self.state.filter.is_empty();
            sidebar::draw_label(
                canvas,
                Rect::new(
                    search.x + 29,
                    search.y,
                    search.w.saturating_sub(if empty { 34 } else { 54 }),
                    search.h,
                ),
                if empty {
                    "Filter files..."
                } else {
                    &self.state.filter
                },
                FontRole::UiSmall,
                if empty { theme.text_dim } else { theme.text },
            );
            if !empty {
                #[cfg(feature = "files-icons")]
                Close_16.draw(
                    canvas,
                    Provider::Tabler,
                    Rect::new(
                        search.right() - 21,
                        search.y + (search.h as i32 - 16) / 2,
                        16,
                        16,
                    ),
                    theme.text,
                );
            }
        }
    }
    pub(super) fn bar_tip(&self, canvas: &mut Canvas, theme: &Theme) {
        if let Some(index) = self.bar.hover {
            let label = match index {
                8 if self.dock.hidden => "Show Preview",
                8 if self.layout.details.w == 0 => "Preview: widen window",
                8 => "Hide Preview",
                _ => LABELS[index],
            };
            let width = sun_font::measure_text(label, FontRole::UiSmall).w + 16;
            let area = Rect::new(
                self.buttons()[index]
                    .x
                    .min(self.client_bounds.right() - width as i32),
                self.layout.toolbar.bottom(),
                width,
                26,
            );
            canvas.fill_rounded_rect_with_border(area, 5, theme.panel_alt, theme.border, 1);
            sf_centered(
                canvas,
                area,
                label,
                &TextStyle::new(FontRole::UiSmall, theme.text),
            );
        }
    }
}
