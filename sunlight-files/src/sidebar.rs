use super::*;

pub(super) fn files_kv(key: &str, value: Option<[u8; 4]>) -> Option<[u8; 4]> {
    let mut payload = [0u8; 24];
    let key_len = key.len();
    let value_len = value.as_ref().map_or(0, |bytes| bytes.len());
    if key_len + value_len > payload.len() {
        return None;
    }
    payload[..key_len].copy_from_slice(key.as_bytes());
    if let Some(bytes) = value {
        payload[key_len..key_len + value_len].copy_from_slice(&bytes);
    }
    let cap = sunlight_ipc::nameserver_lookup_timeout("sunlight-kv", 100)?;
    let mut msg = sunlight_ipc::IpcMsg::with_label(if value.is_some() { 0x4b01 } else { 0x4b02 })
        .word(0, key_len as u64 | ((value_len as u64) << 16));
    for (index, word) in payload.chunks_exact(8).enumerate() {
        msg = msg.word(index + 1, u64::from_le_bytes(word.try_into().unwrap()));
    }
    let reply = sunlight_ipc::ipc_call_timeout(cap, msg, 250).ok()?;
    match (value, reply.label, reply.words[0]) {
        (Some(bytes), 0x4bff, 0) => Some(bytes),
        (None, 0x4b05, 4) => Some((reply.words[1] as u32).to_le_bytes()),
        _ => None,
    }
}

pub(super) const ROW: u32 = 37;
const DRIVE_ROW: u32 = 44;
const HEADER: u32 = 26;
const MIN_WIDTH: u32 = 148;
const MAX_WIDTH: u32 = 340;
const MAIN_RESERVE: u32 = 300;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Item {
    Header(u8),
    Place(usize),
    Source(u64),
    Mount(u64),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Prefs {
    width: u32,
    visible: bool,
    collapsed: u8,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            width: SIDEBAR_W,
            visible: true,
            collapsed: 0,
        }
    }
}

impl Prefs {
    fn decode(bytes: [u8; 4]) -> Option<Self> {
        let width = u16::from_le_bytes([bytes[0], bytes[1]]) as u32;
        (bytes[2] <= 1 && bytes[3] & !7 == 0 && (MIN_WIDTH..=MAX_WIDTH).contains(&width)).then_some(
            Self {
                width,
                visible: bytes[2] == 1,
                collapsed: bytes[3],
            },
        )
    }

    fn encode(self) -> [u8; 4] {
        let [low, high] = (self.width as u16).to_le_bytes();
        [low, high, u8::from(self.visible), self.collapsed]
    }
}

#[derive(Default)]
pub(super) struct Sidebar {
    prefs: Prefs,
    key: String,
    places: u16,
    rows: Vec<(Item, i32, u32)>,
    hover: Option<(Item, bool)>,
    keyboard: Option<Item>,
    drag: Option<(i32, u32)>,
    suppress_click: bool,
    active: Option<Item>,
    dirty: bool,
}

impl Sidebar {
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn width(&self, client_width: u32) -> u32 {
        if self.prefs.visible {
            bounded_width(self.prefs.width, client_width)
        } else {
            0
        }
    }
}

fn bounded_width(requested: u32, client_width: u32) -> u32 {
    let limit = client_width
        .saturating_sub(MAIN_RESERVE + GAP)
        .min(MAX_WIDTH);
    if limit < MIN_WIDTH {
        0
    } else {
        requested.clamp(MIN_WIDTH, limit)
    }
}

fn drive_key(drive: &removable::Drive) -> Item {
    if drive.source != 0 {
        Item::Source(drive.source)
    } else {
        Item::Mount(drive.mount.unwrap_or(0))
    }
}

fn place_icon(place: usize) -> UiSymbol {
    match place {
        0 => UiSymbol::Home,
        1 => UiSymbol::Desktop,
        2 => UiSymbol::Documents,
        3 => UiSymbol::Downloads,
        4 => UiSymbol::Pictures,
        5 => UiSymbol::Music,
        6 => UiSymbol::Videos,
        7 => UiSymbol::RootFs,
        8 => UiSymbol::Volume,
        9 => UiSymbol::Network,
        _ => UiSymbol::Folder,
    }
}

pub(super) fn readable_bytes(bytes: u64) -> String {
    for (unit, divisor) in [
        ("TiB", 1u64 << 40),
        ("GiB", 1 << 30),
        ("MiB", 1 << 20),
        ("KiB", 1 << 10),
    ] {
        if bytes >= divisor {
            return format!(
                "{}.{:01} {unit}",
                bytes / divisor,
                bytes % divisor * 10 / divisor
            );
        }
    }
    format!("{bytes} B")
}

fn ellipsis(text: &str, width: u32, role: FontRole) -> (&str, bool) {
    if sun_font::measure_text(text, role).w <= width {
        return (text, false);
    }
    let suffix = sun_font::measure_text("…", role).w;
    if suffix > width {
        return ("", false);
    }
    let width = width - suffix;
    (
        text.char_indices()
            .rev()
            .map(|(index, _)| &text[..index])
            .find(|part| sun_font::measure_text(part, role).w <= width)
            .unwrap_or(""),
        true,
    )
}

pub(super) fn draw_label(
    canvas: &mut Canvas,
    area: Rect,
    label: &str,
    role: FontRole,
    color: sunlight_ui::Color,
) {
    let (prefix, truncated) = ellipsis(label, area.w, role);
    let style = TextStyle::new(role, color);
    sf_vcenter(canvas, prefix, area.x, area.y, area.h, &style);
    if truncated {
        let width = sun_font::measure_text(prefix, role).w;
        sf_vcenter(canvas, "…", area.x + width as i32, area.y, area.h, &style);
    }
}

impl FilesApp {
    pub(super) fn init_sidebar(&mut self) {
        let uid = libc::getuid();
        self.media.admin = uid == 0;
        self.dock.load(uid);
        self.sidebar.key = format!("account:{uid}:F");
        if let Some(prefs) = files_kv(&self.sidebar.key, None).and_then(Prefs::decode) {
            self.sidebar.prefs = prefs;
            debug_log("[FILES] sidebar preferences restored\n");
        }
        files_launch_phase("sidebar_preferences_loaded");
        self.layout_invalidation.invalidate();
        self.ensure_layout();
        files_launch_phase("initial_layout_done");
        self.refresh_sidebar_places();
        self.sync_mounted_cards();
        self.rebuild_sidebar();
        files_launch_phase("sidebar_initialized");
    }

    pub(super) fn refresh_sidebar_places(&mut self) -> bool {
        let mut mask = 0u16;
        let mut verify = 0u16;
        let mut count = 0;
        let mut page = [0; libc::DIRECTORY_PAGE_BYTES];
        let listed = libc::visit_directory_v1(
            self.state.home_path.as_str().as_bytes(),
            &mut page,
            |entry| {
                count += 1;
                if count > 64 {
                    return false;
                }
                if let Some((place, name)) = SIDEBAR_DIRECTORIES
                    .iter()
                    .find(|(_, name)| name.as_bytes().eq_ignore_ascii_case(entry.name))
                {
                    if entry.kind == FT_DIR && name.as_bytes() == entry.name {
                        mask |= 1 << place;
                    } else {
                        verify |= 1 << place;
                    }
                }
                true
            },
        );
        if listed.is_err() || count > 64 {
            mask = 0;
            verify = u16::MAX;
        }
        for (place, name) in SIDEBAR_DIRECTORIES {
            if verify & (1 << place) != 0 {
                let Some(path) = self.state.home_path.join(name) else {
                    continue;
                };
                if libc::stat(path.as_str().as_bytes()).is_ok_and(|stat| stat.file_type == FT_DIR) {
                    mask |= 1 << place;
                }
            }
        }
        if self.sidebar.places == mask {
            return false;
        }
        self.sidebar.places = mask;
        self.rebuild_sidebar();
        true
    }

    fn save_sidebar(&mut self) {
        if self.sidebar.dirty && !self.sidebar.key.is_empty() {
            self.sidebar.dirty =
                files_kv(&self.sidebar.key, Some(self.sidebar.prefs.encode())).is_none();
            if self.sidebar.dirty {
                debug_log("[FILES] sidebar preference save unconfirmed\n");
            }
        }
    }

    pub(super) fn rebuild_sidebar(&mut self) {
        let mut top = 0;
        self.sidebar.rows.clear();
        let mut push = |item, height| {
            self.sidebar.rows.push((item, top, height));
            top += height as i32;
        };
        let closed = self.sidebar.prefs.collapsed;
        push(Item::Header(0), HEADER);
        if closed & 1 == 0 {
            push(Item::Place(0), ROW);
            for place in [1, 2, 3, 4, 5, 6, 11, 12, 10] {
                if self.sidebar.places & (1 << place) != 0 {
                    push(Item::Place(place), ROW);
                }
            }
        }
        push(Item::Header(1), HEADER);
        if closed & 2 == 0 {
            push(Item::Place(7), DRIVE_ROW);
            if !self.media.unavailable {
                for drive in self
                    .media
                    .drives
                    .iter()
                    .filter(|drive| drive.path != Some(PathBuf::root()))
                {
                    push(drive_key(drive), DRIVE_ROW);
                }
            }
        }
        self.sidebar_scroll.content_h = top as u32;
        self.sidebar_scroll.clamp();
        self.sidebar.hover = None;
        if self
            .sidebar
            .keyboard
            .is_some_and(|key| !self.sidebar.rows.iter().any(|row| row.0 == key))
        {
            self.sidebar.keyboard = None;
        }
        self.sidebar.active = None;
    }

    pub(super) fn sync_mounted_cards(&mut self) {
        self.state.volume_count = 1;
        self.state.volume_entries[0] = make_volume("File System", PathBuf::root());
        if !self.media.unavailable {
            for drive in &self.media.drives {
                if let Some(path) = drive.path.filter(|path| *path != PathBuf::root()) {
                    if self.state.volume_count == self.state.volume_entries.len() {
                        break;
                    }
                    self.state.volume_entries[self.state.volume_count] =
                        make_volume(&drive.name, path);
                    self.state.volume_count += 1;
                }
            }
        }
    }

    fn drive(&self, key: Item) -> Option<(usize, &removable::Drive)> {
        match key {
            Item::Source(_) | Item::Mount(_) => self
                .media
                .drives
                .iter()
                .enumerate()
                .find(|(_, drive)| drive_key(drive) == key),
            Item::Place(7) => self
                .media
                .drives
                .iter()
                .enumerate()
                .find(|(_, drive)| drive.path == Some(PathBuf::root())),
            _ => None,
        }
    }

    pub(super) fn active_sidebar_item(&self) -> Item {
        if self.state.view_mode != ViewMode::Directory {
            return Item::Place(0);
        }
        let current = self.state.current_path.as_str();
        for place in [1, 2, 3, 4, 5, 6, 11, 12, 10] {
            if self.sidebar.places & (1 << place) == 0 {
                continue;
            }
            if let Some(SidebarTarget::Path(path)) = self.state.sidebar_target(place) {
                if path_matches(current, path.as_str()) {
                    return Item::Place(place);
                }
            }
        }
        if let Some(drive) = self.media.containing(current) {
            if drive.path != Some(PathBuf::root()) {
                return drive_key(drive);
            }
        }
        if path_matches(current, self.state.home_path.as_str()) {
            Item::Place(0)
        } else {
            Item::Place(7)
        }
    }

    pub(super) fn reveal_sidebar(&mut self, item: Item) {
        if let Some(&(_, top, height)) = self.sidebar.rows.iter().find(|row| row.0 == item) {
            let current = self.sidebar_scroll.offset_y;
            let viewport = self.sidebar_scroll.viewport_h as i32;
            if top < current {
                self.sidebar_scroll.scroll_to_y(top);
            } else if top + height as i32 > current + viewport {
                self.sidebar_scroll
                    .scroll_to_y(top + height as i32 - viewport);
            }
        }
    }

    pub(super) fn sync_sidebar_scroll(&mut self) {
        let area = Self::sidebar_scroll_region(self.layout.sidebar);
        self.sidebar_scroll.set_viewport(area.w, area.h);
        let current = self.active_sidebar_item();
        if self.sidebar.active != Some(current) {
            self.sidebar.active = Some(current);
            self.reveal_sidebar(current);
        }
    }

    fn allows_unmount(&self, item: Item) -> bool {
        self.media.admin
            && !self.media.unavailable
            && self
                .drive(item)
                .is_some_and(|(_, drive)| drive.mount.is_some() && !drive.protected)
    }

    fn control_rect(row: Rect) -> Rect {
        Rect::new(row.right() - 34, row.y, 32, row.h)
    }

    fn sidebar_row_at(&self, x: i32, y: i32) -> Option<(Item, bool)> {
        let area = Self::sidebar_scroll_region(self.layout.sidebar);
        if !area.contains(sunlight_ui::Point::new(x, y)) || x >= area.right() - 9 {
            return None;
        }
        let local = y - area.y + self.sidebar_scroll.offset_y;
        let &(item, top, height) = self
            .sidebar
            .rows
            .iter()
            .find(|(_, top, height)| (*top..*top + *height as i32).contains(&local))?;
        let row = Rect::new(
            area.x + 1,
            area.y + top - self.sidebar_scroll.offset_y,
            area.w.saturating_sub(12),
            height - 2,
        );
        Some((
            item,
            self.allows_unmount(item)
                && Self::control_rect(row).contains(sunlight_ui::Point::new(x, y)),
        ))
    }

    pub(super) fn sidebar_hover(&mut self, x: i32, y: i32) -> bool {
        let hover = self.sidebar_row_at(x, y);
        let changed = self.sidebar.hover != hover;
        self.sidebar.hover = hover;
        changed
    }

    fn activate_sidebar(&mut self, item: Item, unmount: bool) -> bool {
        match item {
            Item::Header(section) => {
                self.sidebar.prefs.collapsed ^= 1 << section;
                self.sidebar.dirty = true;
                self.rebuild_sidebar();
                self.reveal_sidebar(item);
                self.save_sidebar();
                true
            }
            Item::Place(place) => self.state.update(Message::SelectSidebar(place)),
            _ => {
                let Some((index, drive)) = self.drive(item) else {
                    return false;
                };
                if unmount || drive.path.is_none() {
                    return self.start_storage(index, unmount);
                }
                self.state.navigate_to(drive.path.unwrap());
                true
            }
        }
    }

    pub(super) fn toggle_sidebar(&mut self) -> bool {
        self.sidebar.prefs.visible = !self.sidebar.prefs.visible;
        self.sidebar.hover = None;
        self.sidebar.dirty = true;
        self.layout_invalidation.invalidate();
        self.ensure_layout();
        if self.layout.sidebar.w == 0 {
            self.set_scroll_focus(ScrollFocus::Main);
        }
        self.sidebar.active = None;
        self.save_sidebar();
        true
    }

    pub(super) fn sidebar_pointer(&mut self, event: Event) -> Option<bool> {
        let sidebar = self.layout.sidebar;
        let divider = |x, y| {
            sidebar.w > 0
                && y >= sidebar.y
                && y < sidebar.bottom()
                && (sidebar.right() - 3..sidebar.right() + GAP as i32).contains(&x)
        };
        match event {
            Event::MouseDown { x, y, button: 0 } => {
                self.sidebar.suppress_click = false;
                if divider(x, y) {
                    self.sidebar.drag = Some((x, sidebar.w));
                    Some(true)
                } else {
                    None
                }
            }
            Event::MouseMove { x, .. } if self.sidebar.drag.is_some() => {
                let (start_x, width) = self.sidebar.drag.unwrap();
                let requested = (width as i32 + x - start_x).max(MIN_WIDTH as i32) as u32;
                let next = bounded_width(requested, self.client_bounds.w);
                let changed = next != 0 && self.sidebar.prefs.width != next;
                if changed {
                    self.sidebar.prefs.width = next;
                    self.sidebar.dirty = true;
                    self.layout_invalidation.invalidate();
                    self.ensure_layout();
                    self.sync_main_scroll();
                }
                Some(changed)
            }
            Event::MouseMove { x, y } => {
                sunlight_ui::set_client_cursor(if divider(x, y) {
                    sunlight_ui::CursorShape::ResizeHorizontal
                } else {
                    sunlight_ui::CursorShape::Pointer
                });
                None
            }
            Event::MouseUp { button: 0, .. } if self.sidebar.drag.take().is_some() => {
                self.sidebar.suppress_click = true;
                self.save_sidebar();
                Some(true)
            }
            Event::Click { x, y } => {
                let point = sunlight_ui::Point::new(x, y);
                if core::mem::take(&mut self.sidebar.suppress_click) {
                    return Some(false);
                }
                if self.layout.sidebar_toggle.contains(point) {
                    return Some(self.toggle_sidebar());
                }
                if sidebar.w == 0 || !sidebar.contains(point) {
                    return None;
                }
                let changed = self.set_scroll_focus(ScrollFocus::Sidebar);
                if let Some((item, control)) = self.sidebar_row_at(x, y) {
                    self.sidebar.keyboard = Some(item);
                    self.activate_sidebar(item, control);
                    return Some(true);
                }
                Some(changed)
            }
            _ => None,
        }
    }

    pub(super) fn sidebar_blur(&mut self) -> bool {
        let changed = self.sidebar.hover.take().is_some() | self.sidebar.drag.take().is_some();
        self.save_sidebar();
        changed
    }

    pub(super) fn sidebar_key(&mut self, event: Event) -> Option<bool> {
        if let Event::KeyPress {
            keycode: 0x30,
            ctrl: true,
            pressed: true,
            ..
        } = event
        {
            return Some(self.toggle_sidebar());
        }
        if self.layout.sidebar.w == 0 {
            return None;
        }
        if let Event::KeyPress {
            keycode: 0x0f,
            ctrl: false,
            alt: false,
            pressed: true,
            ..
        } = event
        {
            let focus = if self.scroll_focus == ScrollFocus::Sidebar {
                ScrollFocus::Main
            } else {
                ScrollFocus::Sidebar
            };
            if focus == ScrollFocus::Sidebar {
                let item = self.active_sidebar_item();
                self.sidebar.keyboard = self
                    .sidebar
                    .rows
                    .iter()
                    .find(|row| row.0 == item)
                    .or_else(|| self.sidebar.rows.first())
                    .map(|row| row.0);
                if let Some(item) = self.sidebar.keyboard {
                    self.reveal_sidebar(item);
                }
            }
            return Some(self.set_scroll_focus(focus));
        }
        if self.scroll_focus != ScrollFocus::Sidebar {
            return None;
        }
        if matches!(
            event,
            Event::Key('\n')
                | Event::KeyPress {
                    keycode: 0x1c,
                    pressed: true,
                    ..
                }
        ) {
            return Some(
                self.sidebar
                    .keyboard
                    .is_some_and(|item| self.activate_sidebar(item, false)),
            );
        }
        let Event::KeyPress {
            keycode,
            ctrl: false,
            alt: false,
            pressed: true,
            ..
        } = event
        else {
            return None;
        };
        let current = self
            .sidebar
            .rows
            .iter()
            .position(|row| Some(row.0) == self.sidebar.keyboard);
        let last = self.sidebar.rows.len().saturating_sub(1);
        let next = match keycode {
            0x48 => current.unwrap_or(0).saturating_sub(1),
            0x50 => current.map_or(0, |index| (index + 1).min(last)),
            0x47 => 0,
            0x4f => last,
            _ => return None,
        };
        let item = self.sidebar.rows.get(next).map(|row| row.0);
        self.sidebar.keyboard = item;
        if let Some(item) = item {
            self.reveal_sidebar(item);
        }
        Some(item.is_some())
    }

    pub(super) fn draw_sidebar(&self, canvas: &mut Canvas, theme: &Theme, sidebar: Rect) {
        if sidebar.w == 0 || sidebar.h == 0 {
            return;
        }
        canvas.fill_rounded_rect(sidebar, 8, theme.chrome.window_bg.mix(theme.panel_alt, 84));
        canvas.vline(
            sidebar.right() + 3,
            sidebar.y + 4,
            sidebar.h.saturating_sub(8),
            if self.sidebar.drag.is_some() {
                theme.accent
            } else {
                theme.border
            },
        );
        let area = Self::sidebar_scroll_region(sidebar);
        if area.w == 0 || area.h == 0 {
            return;
        }
        let mut view = canvas.sub_canvas(area);
        let active = self.sidebar.active;
        let offset = self.sidebar_scroll.offset_y;
        for &(item, top, height) in &self.sidebar.rows {
            let y = top - offset;
            if y + height as i32 <= 0 {
                continue;
            }
            if y >= area.h as i32 {
                break;
            }
            let row = Rect::new(1, y, area.w.saturating_sub(12), height - 2);
            let hovered = self.sidebar.hover.is_some_and(|(key, _)| key == item);
            let keyboard = self.window_focused
                && self.scroll_focus == ScrollFocus::Sidebar
                && self.sidebar.keyboard == Some(item);
            if active == Some(item) {
                view.fill_rounded_rect(row, 6, theme.accent);
                view.fill_rounded_rect(
                    Rect::new(row.x + 1, row.y + 7, 3, row.h - 14),
                    2,
                    theme.accent,
                );
            } else if hovered {
                view.fill_rounded_rect(row, 6, theme.panel_alt);
            }
            if keyboard {
                view.stroke_rounded_rect(row.inset(1), 6, 1, theme.accent);
            }
            let drive = self.drive(item).map(|(_, drive)| drive);
            let (label, icon) = match item {
                Item::Header(section) => {
                    if section != 0 {
                        view.hline(row.x + 6, y, row.w - 12, theme.border);
                    }
                    let label = ["Places", "Drives", "Remote"][section as usize];
                    draw_label(
                        &mut view,
                        Rect::new(row.x + 9, row.y, row.w - 36, row.h),
                        label,
                        FontRole::UiSmall,
                        theme.text_dim,
                    );
                    let center_x = row.right() - 14;
                    let center_y = row.y + row.h as i32 / 2;
                    let collapsed = self.sidebar.prefs.collapsed & (1 << section) != 0;
                    #[cfg(feature = "files-icons")]
                    {
                        use sunlight_icons::files::*;
                        (if collapsed { Next_16 } else { Expand_16 }).draw(
                            &mut view,
                            sunlight_icons::Provider::Tabler,
                            Rect::new(center_x - 8, center_y - 8, 16, 16),
                            theme.text_dim,
                        );
                    }
                    #[cfg(not(feature = "files-icons"))]
                    for offset in -4i32..=4 {
                        let inward = 2 - offset.abs();
                        let (dx, dy) = if collapsed {
                            (inward, offset)
                        } else {
                            (offset, inward)
                        };
                        view.fill_rect(
                            Rect::new(center_x + dx, center_y + dy, 2, 2),
                            theme.text_dim,
                        );
                    }
                    continue;
                }
                Item::Place(index) => (State::sidebar_label(index), place_icon(index)),
                _ => match drive {
                    Some(drive) => (drive.name.as_str(), UiSymbol::Volume),
                    None => continue,
                },
            };
            let shows_control = self.allows_unmount(item);
            let available = row.w.saturating_sub(if shows_control { 71 } else { 42 });
            let pending = drive.is_some_and(|drive| self.media.pending_source(drive.source));
            let capacity = drive.and_then(|drive| drive.info?.capacity);
            let band = if capacity.is_some() { 28 } else { row.h };
            let color = if pending {
                theme.text_dim
            } else if active == Some(item) {
                theme.text_on_accent
            } else {
                theme.text
            };
            #[cfg(feature = "files-icons")]
            {
                use sunlight_icons::files::*;
                let symbol = match icon {
                    UiSymbol::Home => Home_18,
                    UiSymbol::Desktop => Desktop_18,
                    UiSymbol::Documents => Documents_18,
                    UiSymbol::Downloads => Downloads_18,
                    UiSymbol::Pictures => Pictures_18,
                    UiSymbol::Music => Music_18,
                    UiSymbol::Videos => Videos_18,
                    UiSymbol::RootFs => FileSystem_18,
                    UiSymbol::Network => Network_18,
                    _ => Storage_18,
                };
                symbol.draw(
                    &mut view,
                    sunlight_icons::Provider::Tabler,
                    center(Rect::new(row.x + 7, row.y, 22, band), 18),
                    color,
                );
            }
            #[cfg(not(feature = "files-icons"))]
            view.draw_ui_symbol_centered(Rect::new(row.x + 7, row.y, 22, band), icon, color);
            draw_label(
                &mut view,
                Rect::new(row.x + 35, row.y, available, band),
                label,
                FontRole::UiRegular,
                color,
            );
            if let Some(capacity) = capacity {
                let bar = Rect::new(row.x + 35, row.y + 31, available, 4);
                let used = capacity
                    .proportion(available)
                    .max(u32::from(capacity.used() > 0));
                let ratio = capacity.proportion(100);
                let fill = if ratio >= 95 {
                    theme.danger
                } else if ratio >= 80 {
                    theme.accent.mix(theme.danger, 110)
                } else {
                    theme.accent
                };
                view.fill_rounded_rect(bar, 2, theme.border);
                if used > 0 {
                    view.fill_rounded_rect(Rect::new(bar.x, bar.y, used, bar.h), 2, fill);
                }
            }
            if shows_control {
                let control = Self::control_rect(row);
                if self.sidebar.hover == Some((item, true)) {
                    view.fill_rounded_rect(control.inset(5), 5, theme.panel);
                }
                #[cfg(feature = "files-icons")]
                {
                    use sunlight_icons::files::*;
                    (if pending { Busy_16 } else { Unmount_16 }).draw(
                        &mut view,
                        sunlight_icons::Provider::Tabler,
                        center(control, 16),
                        color,
                    );
                }
                #[cfg(not(feature = "files-icons"))]
                let glyph = if pending { "…" } else { "⏏" };
                #[cfg(not(feature = "files-icons"))]
                sf_centered(
                    &mut view,
                    control,
                    glyph,
                    &TextStyle::new(FontRole::UiRegular, theme.text_dim),
                );
            }
        }
    }

    pub(super) fn draw_sidebar_tooltip(&self, canvas: &mut Canvas, theme: &Theme) {
        let Some((item, control)) = self.sidebar.hover else {
            return;
        };
        let area = Self::sidebar_scroll_region(self.layout.sidebar);
        let Some((_, top, height)) = self.sidebar.rows.iter().find(|row| row.0 == item) else {
            return;
        };
        let y = area.y + top - self.sidebar_scroll.offset_y;
        if y + *height as i32 <= area.y || y >= area.bottom() {
            return;
        }
        let mut details = Vec::new();
        if let Some((_, drive)) = self.drive(item) {
            if control {
                details.push(String::from("Unmount filesystem"));
            }
            details.push(drive.name.clone());
            if let Some(path) = drive.path {
                details.push(String::from(path.as_str()));
                if let Some(info) = drive.info {
                    details.push(String::from(info.filesystem));
                }
                if let Some(capacity) = drive.info.and_then(|info| info.capacity) {
                    details.push(format!("{} used", readable_bytes(capacity.used())));
                    details.push(format!(
                        "{} available / {} total",
                        readable_bytes(capacity.available),
                        readable_bytes(capacity.total)
                    ));
                } else {
                    details.push(String::from("Capacity unavailable"));
                }
                if drive.protected
                    || drive.removable
                    || drive.info.is_some_and(|info| info.read_only)
                {
                    details.push(String::from(drive.permission(removable::tr)));
                }
            } else {
                details.push(String::from(if self.media.admin {
                    "Not mounted · Activate to mount"
                } else {
                    "Not mounted · Administrator required"
                }));
            }
        } else if let Item::Place(place) = item {
            details.push(String::from(State::sidebar_label(place)));
            match self.state.sidebar_target(place) {
                Some(SidebarTarget::Path(path)) => details.push(String::from(path.as_str())),
                Some(SidebarTarget::Home) => {
                    details.push(String::from(self.state.home_path.as_str()))
                }
                _ => {}
            }
        } else {
            return;
        }
        let width = details
            .iter()
            .map(|line| sun_font::measure_text(line, FontRole::UiSmall).w)
            .max()
            .unwrap_or(0)
            .saturating_add(20)
            .min(self.client_bounds.w.saturating_sub(20));
        let height = details.len() as u32 * 18 + 12;
        let x = (area.right() + 7)
            .min(self.client_bounds.right() - width as i32 - 5)
            .max(5);
        let y = y
            .max(area.y)
            .min(self.client_bounds.bottom() - height as i32 - 5);
        let rect = Rect::new(x, y, width, height);
        canvas.fill_rounded_rect_with_border(rect, 6, theme.panel, theme.border, 1);
        for (index, line) in details.iter().enumerate() {
            draw_label(
                canvas,
                Rect::new(
                    x + 10,
                    y + 6 + index as i32 * 18,
                    width.saturating_sub(20),
                    18,
                ),
                line,
                FontRole::UiSmall,
                if index == 0 {
                    theme.text
                } else {
                    theme.text_dim
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_encoding_rejects_unbounded_or_invalid_values() {
        let prefs = Prefs {
            width: 299,
            visible: false,
            collapsed: 5,
        };
        assert!(Prefs::decode(prefs.encode()) == Some(prefs));
        assert!(Prefs::decode([255, 255, 1, 0]).is_none());
        assert!(Prefs::decode([224, 0, 1, 8]).is_none());
        assert_eq!(bounded_width(340, 480), 170);
        assert_eq!(bounded_width(224, 430), 0);
        assert_eq!(bounded_width(340, 1920), 340);
    }
}
