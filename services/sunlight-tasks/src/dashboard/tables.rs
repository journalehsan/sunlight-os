use super::*;

#[cfg(feature = "monitor-icons")]
fn service_symbol(id: &str) -> sunlight_icons::Symbol {
    use sunlight_icons::monitor::*;
    match id.strip_suffix(".service").unwrap_or(id) {
        "vfs_server" => Storage_16,
        "networkd" | "net_server" => Network_16,
        "audiod" => Volume_16,
        "sunlight-display" | "sunlight-gpu-comp" => Display_16,
        "ssh-dev-worker" | "sshl" => Terminal_16,
        "timezone_service" | "timezone" | "timed" => Clock_16,
        "powerd" => Power_16,
        "sunlight-clipd" => Copy_16,
        "sunlight-sm" | "sunlight-kv" => Storage_16,
        "sunlight-sessiond" | "sunlight-account-broker" => Users_16,
        "uac_service" => Security_16,
        "deviced" => Processor_16,
        _ => Services_16,
    }
}

#[cfg(all(test, feature = "monitor-icons"))]
#[test]
fn exact_service_identity() {
    use sunlight_icons::Symbol;
    for (unit, icon) in [
        ("sunlight-clipd", Symbol::Copy),
        ("timezone_service", Symbol::Clock),
        ("sunlight-sessiond", Symbol::Users),
        ("ssh-dev-worker", Symbol::Terminal),
        ("vfs_server", Symbol::Storage),
        ("uac_service", Symbol::Security),
        ("sunlight-gpu-comp", Symbol::Display),
        ("sunlight-sm.service", Symbol::Storage),
        ("sunlight-kv", Symbol::Storage),
    ] {
        assert_eq!(service_symbol(unit), icon);
    }
    assert_eq!(service_symbol("networkd"), Symbol::Network);
    assert_eq!(service_symbol("Other networkd"), Symbol::Services);
}

#[cfg(any(not(feature = "monitor-icons"), feature = "icon-viewer"))]
fn icon(id: &str) -> &'static [u8] {
    macro_rules! asset {
        ($name:literal) => {
            include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".tga"))
        };
    }
    match id {
        "terminal" => asset!("terminal"),
        "files" | "sunlight-files" => asset!("files"),
        "tasks" => asset!("tasks"),
        "calculator" => asset!("calculator"),
        "settings" => asset!("settings"),
        "melody-mina" => asset!("melody-mina"),
        "wiseowl" => asset!("wiseowl"),
        "sunlight-edit" => asset!("sunlight-edit"),
        _ => asset!("generic"),
    }
}
fn row(canvas: &mut Canvas, rect: Rect, index: usize, selected: bool, ink: Ink) {
    if selected {
        canvas.fill_rect(rect, ink.card.mix(ink.gold, 43));
        canvas.fill_rect(Rect::new(rect.x, rect.y, 3, rect.h), ink.gold);
    } else if index % 2 == 1 {
        canvas.fill_rect(rect, ink.raised);
    }
}
impl Dashboard {
    pub(super) fn applications(
        &mut self,
        canvas: &mut Canvas,
        area: Rect,
        compact: bool,
        ink: Ink,
    ) {
        panel(canvas, area, ink);
        line(
            canvas,
            area,
            7,
            &BOLD,
            if compact {
                "Top applications"
            } else {
                "Desktop applications"
            },
            ink.text,
        );
        let width = area.w as i32;
        let columns = [
            0,
            width * 44 / 100,
            width * 64 / 100,
            width * 80 / 100,
            width,
        ];
        let cell = |index: usize, top, height| {
            Rect::new(
                area.x + columns[index] + 16,
                top,
                (columns[index + 1] - columns[index] - 32) as u32,
                height,
            )
        };
        for (index, title) in ["Application", "State", "CPU", "Private"]
            .iter()
            .enumerate()
        {
            text(
                canvas,
                &F_MED,
                cell(index, area.y + 34, 23),
                title,
                ink.sub,
                index >= 2,
            );
        }
        canvas.hline(area.x + 12, area.y + 58, area.w - 24, ink.line);
        let height = if compact { 29 } else { 40 };
        let visible = (area.h.saturating_sub(62) / height) as usize;
        if !compact {
            self.limit = self.count.saturating_sub(visible);
            self.offset = self.offset.min(self.limit);
            self.rows = visible;
        }
        let first = if compact { 0 } else { self.offset };
        if self.count == 0 {
            line(
                canvas,
                area,
                70,
                &F_UI,
                "No registered desktop processes in this sample",
                ink.sub,
            );
        }
        for index in first..(first + visible).min(self.count) {
            let group = self.apps[index];
            let position = group.leader;
            let process = self.app.snapshot.procs[position];
            let Some(entry) = identity(&process) else {
                continue;
            };
            let top = area.y + 61 + (index - first) as i32 * height as i32;
            let rect = Rect::new(area.x + 5, top, area.w - 10, height);
            row(
                canvas,
                rect,
                index,
                !compact && self.app.selected_pid == Some(process.pid),
                ink,
            );
            self.hit(rect, Action::Application(position));
            #[cfg(all(feature = "monitor-icons", not(feature = "icon-viewer")))]
            {
                let id = entry.canonical_id();
                sunlight_icons::ColorIcon::lookup(
                    "Applications",
                    if id == "sunlight-files" { "files" } else { id },
                )
                .unwrap_or_else(|| {
                    sunlight_icons::ColorIcon::lookup("Applications", "generic").unwrap()
                })
                .draw(
                    canvas,
                    Rect::new(area.x + 15, top + (height as i32 - 24) / 2, 24, 24),
                );
            }
            #[cfg(any(not(feature = "monitor-icons"), feature = "icon-viewer"))]
            {
                #[cfg(not(feature = "monitor-icons"))]
                let drawn = false;
                #[cfg(feature = "monitor-icons")]
                let mut drawn = false;
                #[cfg(feature = "monitor-icons")]
                if self.icon_pilot() {
                    if let Some(asset) =
                        sunlight_icons::ColorIcon::lookup("Applications", entry.canonical_id())
                    {
                        drawn = asset.draw(
                            canvas,
                            Rect::new(area.x + 15, top + (height as i32 - 24) / 2, 24, 24),
                        );
                    }
                }
                if let Some(image) = (!drawn)
                    .then(|| sunlight_ui::image::IconImage::parse(icon(entry.canonical_id())).ok())
                    .flatten()
                {
                    canvas.draw_icon(
                        &image,
                        Rect::new(area.x + 16, top + (height as i32 - 22) / 2, 22, 22),
                    );
                }
            }
            let mut name = cell(0, top, height);
            name.x += 32;
            name.w -= 32;
            let title = if group.members > 1 {
                label!("{} ({})", entry.display_name(), group.members)
            } else {
                label!("{}", entry.display_name())
            };
            text(canvas, &F_MED, name, &title, ink.text, false);
            text(
                canvas,
                &F_UI,
                cell(1, top, height),
                if group.members > 1 {
                    "Multiple"
                } else {
                    state_text(process.state)
                },
                ink.sub,
                false,
            );
            text(
                canvas,
                &F_UI,
                cell(2, top, height),
                &percent(group.cpu),
                ink.text,
                true,
            );
            text(
                canvas,
                &F_UI,
                cell(3, top, height),
                &bytes(group.private),
                ink.text,
                true,
            );
        }
    }

    fn search(&mut self, canvas: &mut Canvas, rect: Rect, service: bool, ink: Ink) {
        self.hit(rect, Action::Search);
        panel(canvas, rect, ink);
        #[cfg(feature = "monitor-icons")]
        if let Some(provider) = self.provider {
            sunlight_icons::monitor::Search_18.draw(
                canvas,
                provider,
                Rect::new(rect.x + 8, rect.y + 8, 18, 18),
                ink.sub,
            );
        }
        let inset = if self.icon_pilot() { 32 } else { 12 };
        let query = if service {
            self.service_query.as_str()
        } else {
            core::str::from_utf8(&self.app.query[..self.app.query_len]).unwrap_or("")
        };
        let hint = if service {
            "Search services…"
        } else {
            "Search name, PID or app ID…"
        };
        if self.app.search_focus {
            canvas.stroke_rounded_rect(rect, 7, 1, ink.gold);
        }
        text(
            canvas,
            &F_UI,
            Rect::new(
                rect.x + inset,
                rect.y,
                rect.w.saturating_sub(inset as u32 + 12),
                rect.h,
            ),
            if query.is_empty() { hint } else { query },
            if query.is_empty() { ink.sub } else { ink.text },
            false,
        );
    }

    pub(super) fn processes(&mut self, canvas: &mut Canvas, area: Rect, ink: Ink) {
        let search = Rect::new(area.x, area.y, area.w - 404, 34);
        self.search(canvas, search, false, ink);
        let mut left = search.right() + 8;
        for (title, action, width) in [
            (
                ["Flat", "Tree", "Groups"][self.app.grouping as usize],
                Action::Group,
                75,
            ),
            ("Columns", Action::Columns, 83),
            ("Properties", Action::Props, 90),
            ("End task", Action::End, 80),
            ("‹", Action::Shift(false), 22),
            ("›", Action::Shift(true), 22),
        ] {
            self.button(
                canvas,
                Rect::new(left, area.y, width, 34),
                title,
                action,
                false,
                ink,
            );
            left += width as i32 + 4;
        }
        let table = Rect::new(area.x, area.y + 45, area.w, area.h.saturating_sub(75));
        panel(canvas, table, ink);
        self.rows = table.h.saturating_sub(36) as usize / 28;
        self.limit = self.app.row_count.saturating_sub(self.rows);
        self.offset = self.offset.min(self.limit);
        let mut widths = [0; 11];
        widths[..8].copy_from_slice(&self.app.widths);
        widths[8..].copy_from_slice(&self.sort_extra);
        for (index, width) in widths.iter_mut().enumerate() {
            if self.prefs.visible & (1 << index) == 0 {
                *width = 0;
            }
        }
        self.horizontal = self.horizontal.clamp(
            0,
            (widths.iter().sum::<u32>() as i32 - table.w as i32 + 12).max(0),
        );
        let mut left = table.x + 4 - self.horizontal;
        let mut cells = [Rect::default(); 11];
        for id in self.app.col_order.into_iter().chain(8..11) {
            let width = widths[id];
            if width == 0 {
                continue;
            }
            let rect = Rect::new(left, table.y + 1, width, 32);
            left += width as i32;
            let Some(visible) = rect.intersect(table.inset(1)) else {
                continue;
            };
            self.hit(visible, Action::Sort(id));
            #[cfg(feature = "monitor-icons")]
            if let Some(provider) = self
                .provider
                .filter(|_| self.app.sort_col == id && visible.w > 40)
            {
                use sunlight_icons::monitor;
                (if self.app.descending {
                    monitor::SortDescending_16
                } else {
                    monitor::SortAscending_16
                })
                .draw(
                    canvas,
                    provider,
                    Rect::new(visible.right() - 20, visible.y + 8, 16, 16),
                    ink.cpu,
                );
                text(
                    canvas,
                    &BOLD,
                    Rect::new(visible.x + 5, visible.y, visible.w - 26, visible.h),
                    COLUMNS[id],
                    ink.cpu,
                    false,
                );
                cells[id] = visible;
                continue;
            }
            let marker = if self.app.sort_col != id {
                ""
            } else if self.app.descending {
                " ↓"
            } else {
                " ↑"
            };
            text(
                canvas,
                &BOLD,
                visible.inset(5),
                &label!("{}{}", COLUMNS[id], marker),
                if marker.is_empty() { ink.sub } else { ink.cpu },
                false,
            );
            canvas.vline(visible.right() - 1, visible.y + 9, 14, ink.line);
            cells[id] = visible;
        }
        if self.app.row_count == 0 {
            line(canvas, table, 45, &F_UI, "No matching processes", ink.sub);
        }
        for index in self.offset..(self.offset + self.rows).min(self.app.row_count) {
            let position = self.app.order[index];
            let process = self.app.snapshot.procs[position];
            let group = self.app.row_group[index];
            let top = table.y + 34 + (index - self.offset) as i32 * 28;
            let rect = Rect::new(table.x + 1, top, table.w - 2, 28);
            row(
                canvas,
                rect,
                index,
                !group && self.app.selected_pid == Some(process.pid),
                ink,
            );
            self.hit(rect, Action::Row(index));
            for (id, header) in cells.iter().enumerate() {
                if header.w < 12 {
                    continue;
                }
                let cell = Rect::new(header.x + 5, top, header.w - 10, 28);
                let value = match id {
                    8..=10 if group => label!(""),
                    8 => label!("{}", process.ppid),
                    9 => label!("{}", process.metrics.threads),
                    10 => label!(
                        "{}.{:02} s",
                        process.cpu_ticks / 1_000_000_000,
                        process.cpu_ticks / 10_000_000 % 100
                    ),
                    3 if !group => percent(self.app.telemetry.process_cpu(position).map(u64::from)),
                    _ => label!(
                        "{}",
                        core::str::from_utf8(
                            &self.app.row_bufs[index][id][..self.app.row_lens[index][id]]
                        )
                        .unwrap_or("")
                    ),
                };
                if !group && matches!(id, 3 | 4) {
                    let bp = if id == 3 {
                        process.cpu_bp
                    } else {
                        ram_usage_bp(
                            process.metrics.private_bytes,
                            self.app.snapshot.mem_acct.managed_bytes,
                        )
                    };
                    let amount = cell.w * u32::from(bp.min(10000)) / 10000;
                    if amount > 1 {
                        canvas.fill_rect(
                            Rect::new(cell.x, top + 24, amount, 2),
                            if id == 3 { ink.cpu } else { ink.mem },
                        );
                    }
                }
                text(
                    canvas,
                    if group { &BOLD } else { &F_UI },
                    cell,
                    &value,
                    ink.text,
                    !matches!(id, 1 | 2 | 7),
                );
            }
        }
        text(
            canvas,
            &F_SMALL,
            Rect::new(area.x, area.bottom() - 24, area.w, 24),
            &label!(
                "{} rows    ·    {}     ·     F6  Advanced diagnostics",
                self.app.row_count,
                self.app.status_str()
            ),
            ink.sub,
            false,
        );
    }
}

impl Dashboard {
    pub(super) fn service_table(&mut self, canvas: &mut Canvas, area: Rect, ink: Ink) {
        self.search(
            canvas,
            Rect::new(area.x, area.y, area.w - 236, 34),
            true,
            ink,
        );
        let filter = self.services.filter;
        let title = if filter == 0 {
            "All statuses"
        } else {
            sunlight_ipc::service_lifecycle::State::label((filter - 1) as u8)
        };
        self.button(
            canvas,
            Rect::new(area.right() - 224, area.y, 224, 34),
            &label!("{}    ↓", title),
            Action::Filter,
            false,
            ink,
        );
        #[cfg(feature = "monitor-icons")]
        if let Some(provider) = self.provider {
            sunlight_icons::monitor::Filter_18.draw(
                canvas,
                provider,
                Rect::new(area.right() - 214, area.y + 8, 18, 18),
                ink.text,
            );
        }
        let lower = if self.services.collapsed {
            48
        } else {
            (area.h / 3).clamp(154, 236)
        };
        let table = Rect::new(
            area.x,
            area.y + 46,
            area.w,
            area.h.saturating_sub(lower + 58),
        );
        panel(canvas, table, ink);
        self.rows = table.h.saturating_sub(35) as usize / 28;
        self.limit = self.services.visible.saturating_sub(self.rows);
        self.services.offset = self.services.offset.min(self.limit);
        let columns = [0, 33, 59, 80, 88, 100];
        let cell = |index: usize, top| {
            let left = table.w * columns[index] / 100;
            let end = table.w * columns[index + 1] / 100;
            Rect::new(table.x + left as i32 + 9, top, end - left - 13, 28)
        };
        for (index, title) in ["Name", "Status", "Startup", "PID", "Restarts"]
            .iter()
            .enumerate()
        {
            let rect = cell(index, table.y + 2);
            self.hit(rect, Action::Sort(index));
            #[cfg(feature = "monitor-icons")]
            if let Some(provider) = self
                .provider
                .filter(|_| self.services.sort == index && rect.w > 24)
            {
                use sunlight_icons::monitor;
                (if self.services.descending {
                    monitor::SortDescending_16
                } else {
                    monitor::SortAscending_16
                })
                .draw(
                    canvas,
                    provider,
                    Rect::new(rect.right() - 19, rect.y + 6, 16, 16),
                    ink.cpu,
                );
                text(
                    canvas,
                    &BOLD,
                    Rect::new(rect.x, rect.y, rect.w - 22, rect.h),
                    title,
                    ink.text,
                    false,
                );
                continue;
            }
            let marker = if self.services.sort != index {
                ""
            } else if self.services.descending {
                " ↓"
            } else {
                " ↑"
            };
            text(
                canvas,
                &BOLD,
                rect,
                &label!("{}{}", title, marker),
                ink.text,
                false,
            );
        }
        if self.services.visible == 0 {
            line(
                canvas,
                table,
                39,
                &F_UI,
                if self.services.stale {
                    "Service Manager unavailable"
                } else {
                    "No matching services"
                },
                ink.sub,
            );
        }
        let first = self.services.offset;
        for index in first..(first + self.rows).min(self.services.visible) {
            let unit = self.services.row(index);
            let top = table.y + 32 + (index - first) as i32 * 28;
            let rect = Rect::new(area.x + 1, top, area.w - 2, 28);
            self.hit(rect, Action::Service(index));
            row(
                canvas,
                rect,
                index,
                unit.name == self.services.selected,
                ink,
            );
            canvas.hline(rect.x, rect.y, rect.w, ink.line);
            let mut name = cell(0, top);
            #[cfg(feature = "monitor-icons")]
            if let Some(provider) = self.provider {
                service_symbol(unit.text()).draw(
                    canvas,
                    provider,
                    Rect::new(name.x, name.y + 6, 16, 16),
                    ink.sub,
                );
            }
            if !self.icon_pilot() {
                super::controls::symbol(canvas, name.x, name.y + 6, 4, ink.sub);
            }
            name.x += 26;
            name.w -= 26;
            let friendly = display_name(unit.text());
            text(canvas, &F_MED, name, &friendly, ink.text, false);
            let mut status = cell(1, top);
            let color = match unit.flags as u8 {
                3 => ink.ok,
                6 | 8 => ink.bad,
                0 | 5 => ink.sub,
                _ => ink.cpu,
            };
            canvas.fill_rounded_rect(Rect::new(status.x, top + 10, 9, 9), 5, color);
            status.x += 16;
            status.w -= 16;
            text(canvas, &F_UI, status, unit.state(), ink.text, false);
            text(canvas, &F_UI, cell(2, top), unit.startup(), ink.text, false);
            text(
                canvas,
                &F_UI,
                cell(3, top),
                &if unit.pid == 0 {
                    label!("—")
                } else {
                    label!("{}", unit.pid)
                },
                ink.text,
                false,
            );
            text(
                canvas,
                &F_UI,
                cell(4, top),
                &label!("{}", unit.restarts),
                ink.text,
                false,
            );
        }
        let details = Rect::new(area.x, area.bottom() - lower as i32, area.w, lower);
        panel(canvas, details, ink);
        self.button(
            canvas,
            Rect::new(details.right() - 42, details.y + 9, 31, 28),
            if self.services.collapsed { "+" } else { "-" },
            Action::Collapse,
            false,
            ink,
        );
        let Some(unit) = self.services.current() else {
            return;
        };
        line(
            canvas,
            details,
            10,
            &TITLE,
            &display_name(unit.text()),
            ink.text,
        );
        text(
            canvas,
            &F_UI,
            Rect::new(details.x, details.y + 10, details.w - 55, 24),
            if self.services.stale {
                "Stale • retrying"
            } else {
                unit.state()
            },
            ink.sub,
            true,
        );
        if self.services.collapsed {
            return;
        }
        self.button(
            canvas,
            Rect::new(details.x + 14, details.y + 44, 86, 28),
            "Details",
            Action::Edges(false),
            !self.services.dependencies,
            ink,
        );
        self.button(
            canvas,
            Rect::new(details.x + 108, details.y + 44, 128, 28),
            "Dependencies",
            Action::Edges(true),
            self.services.dependencies,
            ink,
        );
        canvas.hline(details.x + 14, details.y + 80, details.w - 28, ink.line);
        if self.services.dependencies {
            if self.services.edge_count == 0 {
                line(
                    canvas,
                    details,
                    90,
                    &F_UI,
                    if self.services.edge_error {
                        "Dependencies unavailable"
                    } else {
                        "No declared dependencies"
                    },
                    ink.sub,
                );
            }
            let start = self.services.edge_offset;
            for index in start
                ..(start + lower.saturating_sub(88) as usize / 22).min(self.services.edge_count)
            {
                let edge = self.services.edges[index];
                let top = 86 + (index - start) as i32 * 22;
                line(canvas, details, top, &F_MED, edge.kind(), ink.sub);
                line(
                    canvas,
                    details.translate(114, 0),
                    top,
                    &F_UI,
                    edge.unit.text(),
                    ink.text,
                );
                text(
                    canvas,
                    &F_UI,
                    Rect::new(details.x, details.y + top, details.w - 20, 22),
                    edge.state(),
                    ink.sub,
                    true,
                );
            }
        } else {
            line(
                canvas,
                details,
                86,
                &F_MED,
                &label!(
                    "Unit    {}      ·      {}      ·      Generation {}",
                    unit.text(),
                    unit.startup(),
                    unit.generation
                ),
                ink.text,
            );
            line(canvas,details,113,&F_UI,&label!("Owner    sunlightd       Readiness    {}       Restarts    {}       Failure code    {}",unit.readiness(),unit.restarts,(unit.flags>>32) as u8),ink.sub);
            if lower >= 176 {
                line(
                    canvas,
                    details,
                    140,
                    &F_UI,
                    "Read-only service inventory",
                    ink.sub,
                );
            }
        }
    }
}

fn display_name(name: &str) -> Text {
    let mut output = Text::new();
    for part in name
        .trim_start_matches("sunlight-")
        .split(['_', '-'])
        .filter(|part| !part.is_empty())
    {
        if !output.is_empty() {
            let _ = output.push(' ');
        }
        let mut letters = part.chars();
        if let Some(first) = letters.next() {
            let _ = output.push(first.to_ascii_uppercase());
            let _ = output.push_str(letters.as_str());
        }
    }
    output
}
