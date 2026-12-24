use super::*;

#[cfg(feature = "monitor-icons")]
use sunlight_icons::monitor;

#[cfg(feature = "monitor-icons")]
const NAV: [sunlight_icons::Symbol; 7] = [
    monitor::Overview_18,
    monitor::Applications_18,
    monitor::Processes_18,
    monitor::Performance_18,
    monitor::Services_18,
    monitor::System_18,
    monitor::Settings_18,
];
#[cfg(all(test, feature = "monitor-icons"))]
#[test]
fn pilot_matches_dashboard_order_and_has_all_navigation_masks() {
    for (symbol, page) in NAV.iter().zip(PAGES) {
        assert!(symbol.mask(sunlight_icons::Provider::Tabler, 18).is_some());
        assert_eq!(symbol.entry().id, page);
        #[cfg(feature = "icon-viewer")]
        for provider in &sunlight_icons::PROVIDERS[..3] {
            assert!(symbol.mask(*provider, 18).is_some())
        }
    }
}

pub(super) fn symbol(canvas: &mut Canvas, left: i32, top: i32, id: usize, color: Color) {
    let stroke = |canvas: &mut Canvas, dx, dy, width, height| {
        canvas.stroke_rounded_rect(Rect::new(left + dx, top + dy, width, height), 2, 1, color)
    };
    match id {
        0 => {
            stroke(canvas, 0, 1, 18, 12);
            canvas.vline(left + 9, top + 13, 3, color);
            canvas.hline(left + 4, top + 16, 11, color);
        }
        1 => {
            for index in 0..4 {
                stroke(canvas, index % 2 * 10, index / 2 * 10, 7, 7);
            }
        }
        2 => {
            for index in 0..3 {
                canvas.hbar(left, top + 2 + index * 6, 3, 2, color);
                canvas.hbar(left + 6, top + 2 + index * 6, 12, 2, color);
            }
        }
        3 => {
            for (index, height) in [12, 12, 11, 10, 8, 5, 2, 5, 8, 11, 14, 11, 8, 6, 8, 9, 9, 9]
                .iter()
                .enumerate()
            {
                canvas.vline(left + index as i32, top + height, 3, color);
            }
        }
        4 => {
            for index in 0..2 {
                stroke(canvas, 0, 1 + index * 9, 18, 7);
                canvas.hbar(left + 3, top + 4 + index * 9, 3, 1, color);
            }
        }
        5 => {
            stroke(canvas, 3, 3, 12, 12);
            stroke(canvas, 6, 6, 6, 6);
            for offset in [5, 9, 13] {
                canvas.vline(left + offset, top, 3, color);
                canvas.vline(left + offset, top + 15, 3, color);
                canvas.hline(left, top + offset, 3, color);
                canvas.hline(left + 15, top + offset, 3, color);
            }
        }
        _ => {
            for index in 0..3 {
                let mark = if index == 1 { 11 } else { 4 };
                canvas.hline(left, top + 3 + index * 6, 18, color);
                canvas.fill_rounded_rect(
                    Rect::new(left + mark, top + 1 + index * 6, 5, 5),
                    2,
                    color,
                );
            }
        }
    }
}

impl Dashboard {
    fn chrome(&mut self, canvas: &mut Canvas, ink: Ink, rail: u32) {
        canvas.fill_rect(Rect::new(0, 0, rail, self.height), ink.side);
        canvas.vline(rail as i32 - 1, 0, self.height, ink.line);
        for (index, title) in PAGES.iter().enumerate() {
            let active = self.prefs.page == index;
            let top = if index == 6 {
                self.height as i32 - 54
            } else {
                15 + index as i32 * 44
            };
            let rect = Rect::new(8, top, rail - 16, 38);
            let action = Action::Page(index);
            self.hit(rect, action);
            if active || self.hover == Some(action) {
                canvas.fill_rounded_rect(rect, 7, if active { ink.gold } else { ink.line });
            }
            if self.focus == Some(index) {
                canvas.stroke_rounded_rect(
                    rect.inset(1),
                    6,
                    2,
                    if active { ink.black } else { ink.cpu },
                );
            }
            let color = if active { ink.black } else { ink.text };
            #[cfg(feature = "monitor-icons")]
            if let Some(provider) = self.provider {
                NAV[index].draw(
                    canvas,
                    provider,
                    Rect::new(if rail < 100 { 18 } else { 24 }, top + 10, 18, 18),
                    color,
                );
            } else {
                symbol(
                    canvas,
                    if rail < 100 { 18 } else { 24 },
                    top + 10,
                    index,
                    color,
                );
            }
            #[cfg(not(feature = "monitor-icons"))]
            symbol(
                canvas,
                if rail < 100 { 18 } else { 24 },
                top + 10,
                index,
                color,
            );
            if rail > 100 {
                text(
                    canvas,
                    if active { &BOLD } else { &F_MED },
                    Rect::new(57, top, rail - 67, 38),
                    title,
                    color,
                    false,
                );
            }
        }
        canvas.hline(12, self.height as i32 - 68, rail - 24, ink.line);
        let right = self.width as i32 - 16;
        canvas.fill_rect(Rect::new(rail as i32, 0, self.width - rail, 58), ink.bg);
        text(
            canvas,
            &TITLE,
            Rect::new(rail as i32 + 18, 9, 200, 40),
            PAGES[self.prefs.page],
            ink.text,
            false,
        );
        let state = if self.app.paused {
            "Paused"
        } else if self.app.samples.stale || self.prefs.page == 4 && self.services.stale {
            "Stale"
        } else {
            "Live"
        };
        let status = Rect::new(right - 199, 13, 107, 32);
        canvas.fill_rounded_rect(
            Rect::new(status.x, status.y + 11, 10, 10),
            5,
            if state == "Live" { ink.ok } else { ink.cpu },
        );
        text(
            canvas,
            &F_MED,
            status.translate(18, 0),
            &label!("{}  ·  {}", state, SPEED[self.prefs.speed]),
            ink.text,
            false,
        );
        self.hit(status, Action::Interval);
        self.button(
            canvas,
            Rect::new(right - 80, 12, 35, 34),
            if self.app.paused && !self.icon_pilot() {
                ">"
            } else {
                ""
            },
            Action::Pause,
            false,
            ink,
        );
        #[cfg(feature = "monitor-icons")]
        if let Some(provider) = self.provider {
            (if self.app.paused {
                monitor::Play_20
            } else {
                monitor::Pause_20
            })
            .draw(
                canvas,
                provider,
                Rect::new(right - 72, 19, 20, 20),
                ink.text,
            );
        }
        if !self.app.paused && !self.icon_pilot() {
            for offset in [68, 60] {
                canvas.fill_rect(Rect::new(right - offset, 22, 3, 14), ink.text);
            }
        }
        self.button(
            canvas,
            Rect::new(right - 35, 12, 35, 34),
            "",
            Action::Menu,
            false,
            ink,
        );
        #[cfg(feature = "monitor-icons")]
        if let Some(provider) = self.provider {
            monitor::Menu_20.draw(
                canvas,
                provider,
                Rect::new(right - 28, 19, 20, 20),
                ink.text,
            );
            return;
        }
        for offset in [22, 28, 34] {
            canvas.hbar(right - 26, offset, 17, 2, ink.text);
        }
    }

    pub(super) fn icon_pilot(&self) -> bool {
        #[cfg(feature = "monitor-icons")]
        return self.provider.is_some();
        #[cfg(not(feature = "monitor-icons"))]
        false
    }

    fn settings(&mut self, canvas: &mut Canvas, area: Rect, ink: Ink) {
        panel(canvas, area, ink);
        for (index, (title, value, action)) in [
            ("Update interval", SPEED[self.prefs.speed], Action::Interval),
            (
                "Navigation",
                if self.prefs.sidebar {
                    "Expanded"
                } else {
                    "Compact"
                },
                Action::Side,
            ),
            (
                "Sidebar width",
                if self.prefs.wide { "228 px" } else { "202 px" },
                Action::Width,
            ),
            (
                "Appearance",
                if self.prefs.light { "Light" } else { "Dark" },
                Action::Theme,
            ),
            ("Process columns", "Customize", Action::Columns),
            ("About System Monitor", "About", Action::About),
        ]
        .iter()
        .enumerate()
        {
            let top = 16 + index as i32 * 50;
            line(canvas, area, top + 5, &F_MED, title, ink.text);
            self.button(
                canvas,
                Rect::new(area.right() - 170, area.y + top, 150, 34),
                value,
                *action,
                false,
                ink,
            );
        }
        line(canvas,area,325,&F_UI,"Ctrl+1–7  Pages     Ctrl+B  Sidebar     Ctrl+P  Pause     F5  Refresh     F6  Diagnostics",ink.sub);
    }

    fn popup(&mut self, canvas: &mut Canvas, action: Action, ink: Ink) {
        self.hits.clear();
        let center = |width: u32, height: u32| {
            Rect::new(
                (canvas.width - width) as i32 / 2,
                (canvas.height - height) as i32 / 2,
                width,
                height,
            )
        };
        if matches!(action, Action::Menu | Action::Context) {
            let menu = [
                ("Refresh", Action::Refresh),
                (
                    if self.app.paused {
                        "Resume"
                    } else {
                        "Pause updates"
                    },
                    Action::Pause,
                ),
                ("Update interval", Action::Interval),
                ("Toggle sidebar", Action::Side),
                ("Preferences", Action::Page(6)),
                ("About System Monitor", Action::About),
            ];
            let context = [("Properties", Action::Props), ("End task…", Action::End)];
            let entries = if action == Action::Menu {
                &menu[..]
            } else {
                &context[..]
            };
            let rect = Rect::new(
                canvas.width as i32 - 237,
                52,
                220,
                entries.len() as u32 * 36 + 14,
            );
            panel(canvas, rect, ink);
            for (index, (title, item)) in entries.iter().enumerate() {
                self.button(
                    canvas,
                    Rect::new(rect.x + 7, rect.y + 7 + index as i32 * 36, 206, 32),
                    title,
                    *item,
                    false,
                    ink,
                );
            }
            return;
        }
        let rect = center(510, if action == Action::Columns { 318 } else { 260 });
        panel(canvas, rect, ink);
        self.button(
            canvas,
            Rect::new(rect.right() - 44, rect.y + 10, 32, 29),
            "×",
            Action::Close,
            false,
            ink,
        );
        match action {
            Action::Columns => {
                line(canvas, rect, 14, &TITLE, "Process columns", ink.text);
                for (index, title) in COLUMNS.iter().enumerate() {
                    self.button(
                        canvas,
                        Rect::new(
                            rect.x + 18 + 238 * (index / 6) as i32,
                            rect.y + 56 + index as i32 % 6 * 41,
                            226,
                            34,
                        ),
                        title,
                        Action::Column(index),
                        self.prefs.visible & (1 << index) != 0,
                        ink,
                    );
                }
            }
            Action::Props => {
                line(canvas, rect, 14, &TITLE, "Process properties", ink.text);
                if let Some(process) = self.app.snapshot.procs[..self.app.snapshot.proc_count]
                    .iter()
                    .find(|process| Some(process.pid) == self.app.selected_pid)
                {
                    let values = [
                        label!(
                            "{}    ·    PID {}    ·    Parent {}",
                            process.name_str(),
                            process.pid,
                            process.ppid
                        ),
                        label!(
                            "App ID    {}    ·    Generation {}",
                            core::str::from_utf8(trim_zeros(&process.metrics.app_id))
                                .unwrap_or("—"),
                            process.generation
                        ),
                        label!(
                            "{}    ·    {} threads    ·    Uptime {}",
                            state_text(process.state),
                            process.metrics.threads,
                            uptime(process.uptime_secs)
                        ),
                        label!("CPU time    {} ms", process.cpu_ticks / 1_000_000),
                        label!(
                            "Private    {}      Shared    {}",
                            bytes(Some(process.metrics.private_bytes)),
                            bytes(Some(process.metrics.shared_bytes))
                        ),
                        label!(
                            "Mapped    {}    (includes shared mappings)",
                            bytes(Some(process.metrics.mapped_bytes))
                        ),
                    ];
                    for (index, value) in values.iter().enumerate() {
                        line(canvas, rect, 52 + index as i32 * 31, &F_UI, value, ink.text);
                    }
                } else {
                    line(
                        canvas,
                        rect,
                        62,
                        &F_UI,
                        "Select a live process to view properties.",
                        ink.sub,
                    );
                }
            }
            _ => {
                line(
                    canvas,
                    rect,
                    20,
                    &TITLE,
                    "Sunlight System Monitor",
                    ink.text,
                );
                line(canvas, rect, 64, &LARGE, env!("CARGO_PKG_VERSION"), ink.cpu);
                line(
                    canvas,
                    rect,
                    106,
                    &F_UI,
                    "Physical memory counts shared pages once.",
                    ink.text,
                );
                line(
                    canvas,
                    rect,
                    137,
                    &F_UI,
                    "CPU history uses the last 60 seconds of system samples.",
                    ink.text,
                );
                line(
                    canvas,
                    rect,
                    168,
                    &F_UI,
                    "Service Manager information is read-only.",
                    ink.text,
                );
                self.button(
                    canvas,
                    Rect::new(rect.x + 14, rect.y + 205, 200, 34),
                    "Advanced diagnostics",
                    Action::Legacy,
                    false,
                    ink,
                );
            }
        }
    }
}

impl App for Dashboard {
    fn view(&mut self, canvas: &mut Canvas, _theme: &Theme) {
        self.width = canvas.width;
        self.height = canvas.height;
        self.hits.clear();
        let ink = Ink::new(self.prefs.light);
        canvas.fill_rect(Rect::new(0, 0, self.width, self.height), ink.bg);
        if self.width < 610 || self.height < 396 {
            line(
                canvas,
                Rect::new(0, 0, self.width, self.height),
                10,
                &F_UI,
                "Enlarge the window to continue",
                ink.text,
            );
            return;
        }
        if self.legacy {
            self.app.view(
                canvas,
                &if self.prefs.light {
                    Theme::sunlight_light()
                } else {
                    Theme::sunlight_dark()
                },
            );
            return;
        }
        let rail = sidebar(self.width, self.prefs);
        let area = Rect::new(
            rail as i32 + 16,
            60,
            self.width - rail - 32,
            self.height - 74,
        );
        self.limit = 0;
        match self.prefs.page {
            0 => self.overview(canvas, area, ink),
            1 => self.applications(canvas, area, false, ink),
            2 => self.processes(canvas, area, ink),
            3 => self.performance(canvas, area, ink),
            4 => self.service_table(canvas, area, ink),
            5 => self.system(canvas, area, ink),
            _ => self.settings(canvas, area, ink),
        }
        if self.limit > 0 {
            let offset = if self.prefs.page == 4 {
                self.services.offset
            } else {
                self.offset
            };
            let top =
                area.y + ((area.h - 32) as usize * offset.min(self.limit) / self.limit) as i32;
            canvas.fill_rounded_rect(Rect::new(self.width as i32 - 9, top, 4, 32), 2, ink.sub);
        }
        self.chrome(canvas, ink, rail);
        if let Some(action) = self.popup {
            self.popup(canvas, action, ink);
        }
    }
    fn poll_timeout_ms(&self) -> u64 {
        if self.app.paused || self.minimized {
            return 2000;
        }
        let elapsed = sunlight_ipc::monotonic_millis().saturating_sub(self.app.last_poll_ms);
        self.app.interval_ms.saturating_sub(elapsed).max(1)
    }
    fn on_ready(&mut self) -> bool {
        self.poll(true)
    }
    fn event_poll_counters(&mut self, counters: sunlight_ui::app::EventPollCounters) -> bool {
        if self.minimized == counters.minimized {
            return false;
        }
        self.minimized = counters.minimized;
        if self.minimized || self.app.paused {
            return false;
        }
        self.app.samples.gap();
        self.app.telemetry.rebase_cpu();
        self.poll(true)
    }
    fn window_event(&mut self, event: WindowEvent) -> bool {
        self.pressed = None;
        self.drag = None;
        self.app.window_event(event);
        true
    }
    fn close_requested(&mut self) -> bool {
        let current = self.prefs.encode(&self.app);
        if current != self.saved {
            preferences(Some(current));
        }
        sunlight_ui::app::request_close();
        false
    }
    fn update(&mut self, event: Event) -> bool {
        if self.minimized {
            return false;
        }
        let redraw = self.poll(false);
        self.input(event) || redraw
    }
}

impl Dashboard {
    fn poll(&mut self, force: bool) -> bool {
        if self.app.paused {
            return false;
        }
        let now = sunlight_ipc::monotonic_millis();
        let changed = self.app.refresh(force);
        if changed {
            self.index_apps();
        }
        if self.prefs.page == 4
            && (force || now.saturating_sub(self.last_services) >= self.app.interval_ms)
        {
            self.services.refresh(self.service_query.as_bytes());
            self.last_services = now;
            return true;
        }
        changed
    }
    fn navigate(&mut self, page: usize) {
        self.prefs.page = page;
        self.app.search_focus = false;
        self.app.confirm_pid = None;
        self.offset = 0;
        self.hover = None;
        if page == 4 && !self.app.paused {
            self.poll(true);
        }
    }
    fn select_row(&mut self, index: usize) {
        if index >= self.app.row_count {
            return;
        }
        let process = self.app.snapshot.procs[self.app.order[index]];
        self.app.confirm_pid = None;
        if self.app.row_group[index] {
            let key = process.metrics.app_id;
            if let Some(slot) = self.app.collapsed.iter_mut().find(|slot| **slot == key) {
                *slot = [0; 32];
            } else if let Some(slot) = self.app.collapsed.iter_mut().find(|slot| **slot == [0; 32])
            {
                *slot = key;
            }
            self.app.rebuild_rows();
        } else {
            self.app.selected_pid = Some(process.pid);
        }
    }
    fn arrange(&mut self) {
        if self.prefs.page == 4 {
            self.services.arrange(self.service_query.as_bytes());
        } else {
            self.app.rebuild_rows();
        }
    }
    fn perform(&mut self, action: Action) {
        self.focus = None;
        self.popup = None;
        self.app.search_focus = action == Action::Search;
        if action != Action::End {
            self.app.confirm_pid = None;
        }
        match action {
            Action::Page(page) => self.navigate(page),
            Action::Tab(tab) => {
                self.prefs.tab = tab;
                self.navigate(3);
            }
            Action::Side => self.prefs.sidebar = !self.prefs.sidebar,
            Action::Width => self.prefs.wide = !self.prefs.wide,
            Action::Theme => self.prefs.light = !self.prefs.light,
            Action::Interval => {
                self.prefs.speed = (self.prefs.speed + 1) % 4;
                self.app.interval_ms = INTERVALS[self.prefs.speed];
            }
            Action::Pause => {
                self.app.paused = !self.app.paused;
                if !self.app.paused {
                    self.app.samples.gap();
                    self.app.telemetry.rebase_cpu();
                    self.poll(true);
                }
            }
            Action::Refresh => {
                self.poll(true);
            }
            Action::Group => {
                self.app.grouping = (self.app.grouping + 1) % 3;
                self.offset = 0;
                self.arrange();
            }
            Action::Row(index) => self.select_row(index),
            Action::Application(position) => {
                self.navigate(2);
                self.app.query_len = 0;
                let group = self.apps[..self.count]
                    .iter()
                    .find(|group| group.leader == position);
                if group.is_some_and(|group| group.members > 1) {
                    let id = self.app.snapshot.procs[position].metrics.app_id;
                    let query = trim_zeros(&id);
                    self.app.query[..query.len()].copy_from_slice(query);
                    self.app.query_len = query.len();
                }
                self.app.grouping = 0;
                self.app.rebuild_rows();
                self.app.selected_pid = Some(self.app.snapshot.procs[position].pid);
                self.offset = self.app.order[..self.app.row_count]
                    .iter()
                    .position(|index| *index == position)
                    .unwrap_or(0);
                if self.app.query_len == 0 {
                    self.popup = Some(Action::Props);
                }
            }
            Action::Service(index) => {
                self.services.select(index);
                if self.services.dependencies && !self.app.paused {
                    self.services.load_dependencies();
                }
            }
            Action::Edges(show) => {
                self.services.dependencies = show;
                if show && !self.app.paused {
                    self.services.load_dependencies();
                }
            }
            Action::Collapse => self.services.collapsed = !self.services.collapsed,
            Action::Filter => {
                self.services.filter = (self.services.filter + 1) % 11;
                self.services.offset = 0;
                self.arrange();
            }
            Action::Sort(id) => {
                if self.prefs.page == 4 {
                    self.services.descending =
                        self.services.sort == id && !self.services.descending;
                    self.services.sort = id;
                } else {
                    self.app.descending = self.app.sort_col == id && !self.app.descending;
                    self.app.sort_col = id;
                }
                self.arrange();
            }
            Action::Column(id) => {
                if id != 1 {
                    self.prefs.visible ^= 1 << id;
                }
                self.popup = Some(Action::Columns);
            }
            Action::Shift(forward) => {
                self.horizontal = (self.horizontal + if forward { 92 } else { -92 }).max(0)
            }
            Action::Legacy => {
                self.legacy = !self.legacy;
                self.app.sort_col = self.app.sort_col.min(7);
            }
            Action::End => {
                if self.app.confirm_pid.is_none() {
                    self.app.end_task();
                }
            }
            Action::Context | Action::Props | Action::About | Action::Menu | Action::Columns => {
                self.popup = Some(action)
            }
            _ => {}
        }
    }
    fn scroll(&mut self, delta: isize) {
        let offset = if self.prefs.page == 4 {
            &mut self.services.offset
        } else {
            &mut self.offset
        };
        *offset = offset.saturating_add_signed(delta).min(self.limit);
    }
    fn step(&mut self, down: bool) {
        let page = self.prefs.page;
        let count = match page {
            4 => self.services.visible,
            2 => self.app.row_count,
            1 => self.count,
            _ => {
                self.scroll(if down { 1 } else { -1 });
                return;
            }
        };
        if count == 0 {
            return;
        }
        let locate = |index: usize| {
            if page == 4 {
                return self.services.row(index).name == self.services.selected;
            }
            let position = if page == 2 {
                self.app.order[index]
            } else {
                self.apps[index].leader
            };
            Some(self.app.snapshot.procs[position].pid) == self.app.selected_pid
                && (page != 2 || !self.app.row_group[index])
        };
        let mut index = (0..count).find(|index| locate(*index)).map_or(0, |index| {
            if down {
                (index + 1).min(count - 1)
            } else {
                index.saturating_sub(1)
            }
        });
        while page == 2 && self.app.row_group[index] {
            if down && index + 1 < count {
                index += 1;
            } else if !down && index > 0 {
                index -= 1;
            } else {
                return;
            }
        }
        if page == 4 {
            self.perform(Action::Service(index));
        } else {
            let position = if page == 2 {
                self.app.order[index]
            } else {
                self.apps[index].leader
            };
            self.app.selected_pid = Some(self.app.snapshot.procs[position].pid);
            self.app.confirm_pid = None;
        }
        let offset = if page == 4 {
            &mut self.services.offset
        } else {
            &mut self.offset
        };
        *offset = (*offset)
            .min(index)
            .max((index + 1).saturating_sub(self.rows));
    }
    fn input(&mut self, event: Event) -> bool {
        if matches!(
            event,
            Event::KeyPress {
                keycode: 0x40,
                pressed: true,
                ..
            }
        ) {
            self.perform(Action::Legacy);
            return true;
        }
        if self.legacy {
            return !matches!(event, Event::Tick) && self.app.update(event);
        }
        let target = event.pos().and_then(|point| {
            self.hits
                .iter()
                .rev()
                .find(|(rect, _)| rect.contains(point))
                .copied()
        });
        let action = target.map(|(_, action)| action);
        let page = self.prefs.page;
        match event {
            Event::Tick => return false,
            Event::MouseMove { x, .. } => {
                if let Some((id, origin, initial)) = self.drag {
                    let width = (initial as i32 + x - origin).clamp(45, 400) as u32;
                    if id < 8 {
                        self.app.widths[id] = width;
                    } else {
                        self.sort_extra[id - 8] = width;
                    }
                } else {
                    if self.hover == action {
                        return false;
                    }
                    self.hover = action;
                }
            }
            Event::FocusChanged { focused: false } => {
                self.drag = None;
                self.pressed = None;
                self.hover = None;
            }
            Event::MouseDown { x, button: 0, .. } => {
                self.pressed = Some(action.unwrap_or(Action::Close));
                if page != 2 {
                    return false;
                }
                if let Some((rect, Action::Sort(id))) = target {
                    if rect.right() - x <= 6 {
                        self.drag = Some((
                            id,
                            x,
                            if id < 8 {
                                self.app.widths[id]
                            } else {
                                self.sort_extra[id - 8]
                            },
                        ));
                    }
                }
                return false;
            }
            Event::Click { .. } if self.drag.is_some() => {
                self.app.save_columns();
                self.drag = None;
                self.pressed = None;
            }
            Event::MouseDown { button: 1, .. } => {
                if let Some(Action::Row(index)) = action {
                    if !self.app.row_group[index] {
                        self.select_row(index);
                        self.popup = Some(Action::Context);
                    }
                }
            }
            Event::Click { .. } => {
                let release = action.unwrap_or(Action::Close);
                if self.pressed.take() != Some(release) {
                    return false;
                }
                self.perform(release);
            }
            Event::MouseWheel { delta, y, .. } => {
                let direction = delta.signum() as isize;
                if page == 4 && self.services.dependencies && y > self.height as i32 - 180 {
                    self.services.edge_offset = self
                        .services
                        .edge_offset
                        .saturating_add_signed(direction)
                        .min(self.services.edge_count.saturating_sub(1));
                } else {
                    self.scroll(direction * if page == 0 { 80 } else { 2 });
                }
            }
            Event::Key(ch) if self.app.search_focus && ch.is_ascii() && !ch.is_control() => {
                if page == 4 {
                    let _ = self.service_query.push(ch);
                    self.services.offset = 0;
                } else if self.app.query_len < 64 {
                    self.app.query[self.app.query_len] = ch as u8;
                    self.app.query_len += 1;
                    self.offset = 0;
                }
                self.arrange();
            }
            Event::KeyPress {
                keycode,
                pressed: true,
                ctrl,
                shift,
                ..
            } => {
                if keycode == 1 {
                    if self.popup.take().is_none() {
                        self.app.search_focus = false;
                        self.focus = None;
                        self.app.confirm_pid = None;
                        self.app.set_status("Ready");
                        if page == 4 {
                            self.service_query.clear();
                        } else {
                            self.app.query_len = 0;
                        }
                        self.arrange();
                    }
                    return true;
                }
                if self.popup.is_some() {
                    return false;
                }
                match keycode {
                    2..=8 if ctrl => self.perform(Action::Page((keycode - 2) as usize)),
                    0x0f => {
                        self.focus = if self.focus.is_none() {
                            Some(page)
                        } else {
                            None
                        }
                    }
                    KEY_UP | KEY_DOWN if self.focus.is_some() => {
                        self.focus =
                            Some((self.focus.unwrap() + if keycode == KEY_UP { 6 } else { 1 }) % 7)
                    }
                    KEY_ENTER if self.focus.is_some() => {
                        self.perform(Action::Page(self.focus.unwrap()))
                    }
                    KEY_UP | KEY_DOWN => self.step(keycode == KEY_DOWN),
                    KEY_HOME => self.scroll(-10000),
                    KEY_END => self.scroll(10000),
                    KEY_PGUP | KEY_PGDN => self.scroll(
                        if keycode == KEY_PGUP { -1 } else { 1 }
                            * if page == 0 {
                                180
                            } else {
                                self.rows.max(1) as isize
                            },
                    ),
                    0x4b | 0x4d if page == 3 => self.perform(Action::Tab(
                        (self.prefs.tab + if keycode == 0x4b { 2 } else { 1 }) % 3,
                    )),
                    0x4b | 0x4d if page == 2 => self.perform(Action::Shift(keycode == 0x4d)),
                    0x4b | 0x4d | KEY_ENTER if page == 4 => {
                        self.perform(Action::Edges(!self.services.dependencies))
                    }
                    KEY_ENTER if page == 1 => {
                        if let Some(group) = self.apps[..self.count].iter().find(|group| {
                            Some(self.app.snapshot.procs[group.leader].pid) == self.app.selected_pid
                        }) {
                            self.perform(Action::Application(group.leader));
                        }
                    }
                    KEY_ENTER if page == 2 => self.perform(Action::Props),
                    0x53 if page == 2 && !self.app.search_focus => self.app.end_task(),
                    0x3f => self.perform(Action::Refresh),
                    0x19 if ctrl => self.perform(Action::Pause),
                    0x30 if ctrl => self.perform(Action::Side),
                    0x14 if ctrl => self.perform(Action::Theme),
                    0x21 if ctrl && matches!(page, 2 | 4) => self.perform(Action::Search),
                    0x22 if ctrl && page == 2 => self.perform(Action::Group),
                    0x0c | 0x0d if ctrl => {
                        self.prefs.speed = if keycode == 0x0c {
                            self.prefs.speed.saturating_sub(1)
                        } else {
                            (self.prefs.speed + 1).min(3)
                        };
                        self.app.interval_ms = INTERVALS[self.prefs.speed];
                    }
                    KEY_BACKSPACE if self.app.search_focus => {
                        if page == 4 {
                            self.service_query.pop();
                        } else {
                            self.app.query_len = self.app.query_len.saturating_sub(1);
                        }
                        self.arrange();
                    }
                    0x3b if shift => self.perform(Action::About),
                    _ => return false,
                }
            }
            _ => return false,
        }
        true
    }
}
