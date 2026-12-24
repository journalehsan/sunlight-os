use super::*;

fn logo(canvas: &mut Canvas, left: i32, top: i32, ink: Ink) {
    for (row, bits) in sunlight_libc::system_profile::SUN.iter().enumerate() {
        let color = ink
            .gold
            .lighten(65)
            .mix(Color::rgb(246, 101, 28), (row * 7) as u8);
        for column in 0..38 {
            if bits & (1 << (37 - column)) != 0 {
                canvas.fill_rect(
                    Rect::new(left + column * 3 / 2, top + row as i32 * 3 / 2, 2, 2),
                    color,
                );
            }
        }
    }
}

fn columns(count: usize, width: u32) -> usize {
    let target = match count {
        0 | 1 => 1,
        2..=4 => 2,
        _ => 4,
    };
    target.min((width / 177).max(1) as usize)
}

impl Dashboard {
    fn graph(&self, canvas: &mut Canvas, rect: Rect, metric: usize, large: bool, ink: Ink) {
        if rect.w < 80 || rect.h < 24 {
            return;
        }
        let end = self.app.snapshot.sample_time_ns;
        let history = &self.app.samples.history;
        let network = metric == 2;
        let maximum = if network {
            Plot::adaptive(
                history
                    .iter()
                    .filter(|(stamp, _)| end.saturating_sub(*stamp) <= samples::WINDOW)
                    .filter_map(|(_, point)| point.rates)
                    .flatten()
                    .max()
                    .unwrap_or(0),
            )
        } else {
            10000
        };
        let gutter = if network {
            83
        } else if rect.w < 200 {
            30
        } else {
            40
        };
        let bounds = Rect::new(
            rect.x + gutter,
            rect.y + 6,
            rect.w - gutter as u32,
            rect.h - 14,
        );
        let plot = Plot {
            bounds,
            end_ns: end,
            duration_ns: samples::WINDOW,
            maximum,
        };
        let rows = if bounds.h >= 170 {
            10
        } else if bounds.h >= 74 {
            4
        } else {
            2
        };
        plot.grid(canvas, (bounds.w / 30).clamp(4, 40), rows, ink.line);
        for index in 0..=rows {
            let value = maximum / rows as u64 * (rows - index) as u64;
            let title = if network {
                label!("{}/s", bytes(Some(value)))
            } else {
                label!("{}%", value / 100)
            };
            text(
                canvas,
                &F_SMALL,
                Rect::new(
                    rect.x,
                    bounds.y - 8 + ((bounds.h - 1) * index / rows) as i32,
                    gutter as u32 - 5,
                    16,
                ),
                &title,
                ink.sub,
                true,
            );
        }
        let color = match metric {
            1 => ink.mem,
            2 => ink.net,
            _ => ink.cpu,
        };
        plot.series(
            canvas,
            history
                .iter()
                .map(|(stamp, point)| (stamp, point.value(metric))),
            color,
            72,
        );
        if network {
            plot.series(
                canvas,
                history.iter().map(|(stamp, point)| (stamp, point.value(3))),
                ink.blue,
                26,
            );
        }
        if large {
            let captions = Rect::new(bounds.x, rect.bottom() - 2, bounds.w, 18);
            text(canvas, &F_SMALL, captions, "60 seconds", ink.sub, false);
            text(
                canvas,
                &F_SMALL,
                captions,
                if self.app.paused { "Paused" } else { "Now" },
                ink.sub,
                true,
            );
        }
    }

    fn identity_card(&self, canvas: &mut Canvas, rect: Rect, ink: Ink) {
        panel(canvas, rect, ink);
        logo(canvas, rect.x + 18, rect.y + 12, ink);
        canvas.vline(rect.x + 92, rect.y + 14, 50, ink.line);
        let details = Rect::new(rect.x + 98, rect.y, rect.w.saturating_sub(246), rect.h);
        line(
            canvas,
            details,
            12,
            &TITLE,
            concat!("SunlightOS ", env!("CARGO_PKG_VERSION")),
            ink.text,
        );
        line(
            canvas,
            details,
            40,
            &F_UI,
            &label!(
                "{}   ·   {} logical processors",
                self.model(),
                self.app.snapshot.cpu_count
            ),
            ink.sub,
        );
        let clock = Rect::new(rect.right() - 145, rect.y, 144, rect.h);
        canvas.vline(clock.x, rect.y + 14, 50, ink.line);
        line(canvas, clock, 12, &F_UI, "Uptime", ink.sub);
        line(
            canvas,
            clock,
            38,
            &LARGE,
            &uptime(self.app.snapshot.uptime_secs),
            ink.text,
        );
    }

    pub(super) fn overview(&mut self, canvas: &mut Canvas, area: Rect, ink: Ink) {
        let single = area.w < 710;
        let height = if single {
            145
        } else {
            ((area.h.saturating_sub(300)) / 2).clamp(124, 190)
        };
        let graph_rows = if single { 4 } else { 2 };
        let bottom = 90 + (height + 12) * graph_rows;
        self.limit = (bottom + 184).saturating_sub(area.h) as usize;
        self.offset = self.offset.min(self.limit);
        let top = area.y - self.offset as i32;
        self.identity_card(canvas, Rect::new(area.x, top, area.w, 78), ink);
        let width = if single { area.w } else { (area.w - 12) / 2 };
        for index in 0..4 {
            let col = if single { 0 } else { index % 2 };
            let row = if single { index } else { index / 2 };
            let rect = Rect::new(
                area.x + (col * (width + 12)) as i32,
                top + 90 + (row * (height + 12)) as i32,
                width,
                height,
            );
            if rect.bottom() < area.y || rect.y >= area.bottom() {
                continue;
            }
            panel(canvas, rect, ink);
            line(
                canvas,
                rect,
                9,
                &BOLD,
                ["CPU", "Memory", "Disk", "Network"][index as usize],
                ink.text,
            );
            let value = Rect::new(rect.x + 85, rect.y + 8, rect.w - 100, 25);
            let sample = self.app.samples.latest;
            match index {
                0 => {
                    self.hit(rect, Action::Tab(0));
                    text(
                        canvas,
                        &TITLE,
                        value,
                        &percent(sample.value(0)),
                        ink.cpu,
                        false,
                    );
                    text(
                        canvas,
                        &F_UI,
                        value,
                        &label!("{} logical processors", self.app.snapshot.cpu_count),
                        ink.sub,
                        true,
                    );
                }
                1 => {
                    self.hit(rect, Action::Tab(1));
                    let memory = MemoryView::from_snapshot(&self.app.snapshot);
                    text(
                        canvas,
                        &LARGE,
                        value,
                        &label!("{} / {}", bytes(memory.resident), bytes(memory.tracked)),
                        ink.mem,
                        false,
                    );
                    text(
                        canvas,
                        &F_UI,
                        value,
                        &percent(sample.value(1)),
                        ink.sub,
                        true,
                    );
                }
                2 => {
                    line(
                        canvas,
                        rect,
                        48,
                        &LARGE,
                        "Physical I/O unavailable",
                        ink.blue,
                    );
                    line(
                        canvas,
                        rect,
                        76,
                        &F_UI,
                        "No device throughput counters published",
                        ink.sub,
                    );
                    continue;
                }
                _ => {
                    self.hit(rect, Action::Tab(2));
                    if sample.rates.is_none() {
                        line(
                            canvas,
                            rect,
                            48,
                            &LARGE,
                            if self.app.samples.interface.is_some() {
                                "Waiting for link or samples"
                            } else {
                                "No active adapter"
                            },
                            ink.net,
                        );
                        line(
                            canvas,
                            rect,
                            76,
                            &F_UI,
                            "Receive and transmit rates unavailable",
                            ink.sub,
                        );
                        continue;
                    }
                    text(
                        canvas,
                        &F_MED,
                        value,
                        &label!("Down {}/s", bytes(sample.value(2))),
                        ink.net,
                        false,
                    );
                    text(
                        canvas,
                        &F_MED,
                        value,
                        &label!("Up {}/s", bytes(sample.value(3))),
                        ink.blue,
                        true,
                    );
                }
            }
            self.graph(
                canvas,
                Rect::new(rect.x + 10, rect.y + 41, rect.w - 24, rect.h - 50),
                index.min(2) as usize,
                false,
                ink,
            );
        }
        let table = Rect::new(
            area.x,
            top + bottom as i32,
            area.w,
            area.h.saturating_sub(bottom).max(184),
        );
        self.applications(canvas, table, true, ink);
    }

    pub(super) fn performance(&mut self, canvas: &mut Canvas, area: Rect, ink: Ink) {
        for (index, title) in ["CPU", "Memory", "Network"].iter().enumerate() {
            let tab = Rect::new(area.x + index as i32 * 104, area.y, 100, 32);
            self.hit(tab, Action::Tab(index));
            text(
                canvas,
                &BOLD,
                tab.inset(4),
                title,
                if self.prefs.tab == index {
                    ink.text
                } else {
                    ink.sub
                },
                false,
            );
            if self.prefs.tab == index {
                canvas.hbar(tab.x, tab.bottom() - 2, 84, 2, ink.gold);
            }
        }
        canvas.hline(area.x, area.y + 32, area.w, ink.line);
        let tab = self.prefs.tab;
        let height = if tab == 0 {
            (area.h * 38 / 100).clamp(150, 310)
        } else {
            (area.h * 44 / 100).clamp(164, 352)
        };
        let card = Rect::new(area.x, area.y + 44, area.w, height);
        panel(canvas, card, ink);
        let sample = self.app.samples.latest;
        let memory = MemoryView::from_snapshot(&self.app.snapshot);
        let subtitle = match tab {
            0 => label!("{}", self.model()),
            1 => label!(
                "{} used   /   {} total     ·     {} free",
                bytes(memory.resident),
                bytes(memory.tracked),
                bytes(memory.free)
            ),
            _ => label!(
                "Receive {}/s    ·    Transmit {}/s",
                bytes(sample.value(2)),
                bytes(sample.value(3))
            ),
        };
        line(
            canvas,
            card,
            7,
            &BOLD,
            ["Processor", "Physical memory", "Network"][tab],
            ink.text,
        );
        line(canvas, card, 28, &F_UI, &subtitle, ink.sub);
        if tab < 2 {
            text(
                canvas,
                &TITLE,
                Rect::new(card.x, card.y + 10, card.w - 17, 32),
                &percent(sample.value(tab)),
                if tab == 0 { ink.cpu } else { ink.mem },
                true,
            );
        }
        self.graph(
            canvas,
            Rect::new(card.x + 10, card.y + 56, card.w - 24, card.h - 79),
            tab,
            true,
            ink,
        );
        let rest = Rect::new(
            area.x,
            card.bottom() + 10,
            area.w,
            area.h.saturating_sub(54 + height),
        );
        match tab {
            0 => self.cores(canvas, rest, ink),
            1 => self.memory(canvas, rest, memory, ink),
            _ => self.network(canvas, rest, ink),
        }
    }

    fn cores(&mut self, canvas: &mut Canvas, area: Rect, ink: Ink) {
        let snapshot = &self.app.snapshot;
        let count = snapshot.cpu_telemetry.count;
        text(
            canvas,
            &BOLD,
            Rect::new(area.x, area.y, area.w, 26),
            "Logical processors",
            ink.text,
            false,
        );
        let cols = columns(count, area.w);
        let rows = count.div_ceil(cols).max(1);
        let available = area.h.saturating_sub(82) as usize;
        let visible = (available / 74).max(1).min(rows);
        self.limit = rows - visible;
        self.offset = self.offset.min(self.limit);
        let height = (available / visible).max(65) as u32;
        let width = (area.w + 10) / cols as u32;
        for index in self.offset * cols..((self.offset + visible) * cols).min(count) {
            let rect = Rect::new(
                area.x + (index % cols) as i32 * width as i32,
                area.y + 32 + (index / cols - self.offset) as i32 * height as i32,
                width - 10,
                height - 8,
            );
            panel(canvas, rect, ink);
            let header = Rect::new(rect.x + 10, rect.y + 3, rect.w - 20, 21);
            text(
                canvas,
                &BOLD,
                header,
                &label!("CPU {}", snapshot.cpu_telemetry.cores[index].core_id),
                ink.text,
                false,
            );
            text(
                canvas,
                &F_MED,
                header,
                &percent(self.app.samples.latest.value(index + 4)),
                ink.text,
                true,
            );
            self.graph(
                canvas,
                Rect::new(rect.x + 5, rect.y + 25, rect.w - 15, rect.h - 29),
                index + 4,
                false,
                ink,
            );
        }
        let stats = snapshot.task_stats;
        let footer = Rect::new(area.x, area.bottom() - 44, area.w, 44);
        panel(canvas, footer, ink);
        let values = [
            label!(
                "{} CPU{}",
                snapshot.cpu_count,
                if snapshot.cpu_count == 1 { "" } else { "s" }
            ),
            label!("{} tasks", stats.total),
            label!("{} running", stats.running),
            label!("{} ready", stats.ready),
            label!("{} blocked", stats.blocked),
            uptime(snapshot.uptime_secs),
        ];
        for (index, value) in values.iter().enumerate() {
            let width = area.w / 6;
            let left = area.x + (index as u32 * width) as i32;
            if index > 0 {
                canvas.vline(left, footer.y + 10, 24, ink.line);
            }
            text(
                canvas,
                &F_MED,
                Rect::new(left + 10, footer.y, width - 13, 44),
                value,
                ink.text,
                false,
            );
        }
    }
}

impl Dashboard {
    fn memory(&mut self, canvas: &mut Canvas, area: Rect, memory: MemoryView, ink: Ink) {
        panel(canvas, area, ink);
        let ledger = self.app.snapshot.mem_acct;
        let parts = memory.breakdown(&ledger);
        line(
            canvas,
            area,
            6,
            &BOLD,
            if parts.is_some() {
                "Memory composition"
            } else {
                "Physical memory · detailed split unavailable"
            },
            ink.text,
        );
        let bar = Rect::new(area.x + 14, area.y + 36, area.w - 28, 12);
        canvas.fill_rect(bar, ink.line);
        let colors = [ink.mem, ink.net, ink.blue, ink.gold, ink.sub, ink.line];
        if let Some(total) = memory.tracked.filter(|total| *total > 0) {
            let split = parts.unwrap_or([
                memory.resident.unwrap_or(0),
                0,
                0,
                0,
                0,
                memory.free.unwrap_or(0),
            ]);
            let mut left = bar.x;
            let mut sum = 0;
            for (index, amount) in split.iter().enumerate() {
                sum += *amount;
                let right =
                    bar.x + (u128::from(sum) * u128::from(bar.w) / u128::from(total)) as i32;
                canvas.fill_rect(
                    Rect::new(left, bar.y, (right - left) as u32, bar.h),
                    colors[index],
                );
                left = right;
            }
        }
        let items = [
            (
                "Private",
                memory.private,
                "Physical pages used by just one address space.",
            ),
            (
                "Shared",
                memory.shared,
                "Shared physical pages are counted once across all processes.",
            ),
            (
                "Kernel",
                memory.kernel,
                "Physical allocations owned by the kernel.",
            ),
            (
                "RAMFS data",
                memory.ramfs_data,
                "Memory used by files in RAM. Metadata may be unmeasured.",
            ),
            (
                "Other",
                parts.map(|split| split[4]),
                "Includes tables, measured boot, cache, device and compressed storage.",
            ),
            (
                "Free",
                memory.free,
                "Managed memory available for new allocations.",
            ),
            (
                "Page tables",
                memory.page_tables,
                "Memory used to translate virtual addresses.",
            ),
            (
                "Pinned boot",
                memory.pinned_boot,
                "Measured retained boot image, already included in tracked memory.",
            ),
            (
                "Cache",
                memory.cache,
                "Only cache with distinct physical ownership is included.",
            ),
            (
                "Swap logical",
                memory.swap_logical,
                "Original size before compression. Not additional physical memory.",
            ),
            (
                "Swap physical",
                memory.swap_physical,
                "Compressed pages kept in RAM.",
            ),
            (
                "Graphics / DMA",
                memory.tracked.map(|_| ledger.graphics_and_device_bytes()),
                "Device allocations; coverage may be partial.",
            ),
        ];
        let row_height = ((area.h.saturating_sub(92)) / 4).clamp(16, 40);
        let mut help =
            "Point to a category for details. The lower rows include overlapping totals.";
        for (index, (key, value, hint)) in items.iter().enumerate() {
            let width = (area.w - 28) / 3;
            let rect = Rect::new(
                area.x + 14 + (index % 3) as i32 * width as i32,
                area.y + 54 + (index / 3) as i32 * row_height as i32,
                width - 12,
                row_height,
            );
            self.hit(rect, Action::Memory(index));
            if self.hover == Some(Action::Memory(index)) {
                help = hint;
                canvas.fill_rounded_rect(rect, 4, ink.raised);
            }
            if index < 6 && parts.is_some() {
                canvas.fill_rounded_rect(
                    Rect::new(rect.x, rect.y + (row_height / 2) as i32 - 4, 8, 8),
                    4,
                    colors[index],
                );
            }
            text(
                canvas,
                &F_UI,
                Rect::new(rect.x + 12, rect.y, rect.w - 86, rect.h),
                key,
                ink.sub,
                false,
            );
            text(canvas, &F_MED, rect, &bytes(*value), ink.text, true);
        }
        line(canvas, area, area.h as i32 - 29, &F_SMALL, help, ink.sub);
    }
    fn network(&self, canvas: &mut Canvas, area: Rect, ink: Ink) {
        panel(canvas, area, ink);
        let Some(info) = self.app.samples.interface else {
            line(
                canvas,
                area,
                12,
                &LARGE,
                "Network adapter unavailable",
                ink.sub,
            );
            return;
        };
        let address = |octets: [u8; 4]| {
            if octets == [0; 4] {
                label!("—")
            } else {
                label!("{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3])
            }
        };
        let name = info.name.to_le_bytes();
        line(
            canvas,
            area,
            12,
            &TITLE,
            &label!(
                "{}   ·   {}   ·   {:?}",
                core::str::from_utf8(trim_zeros(&name)).unwrap_or(""),
                info.kind.label(),
                info.link
            ),
            ink.text,
        );
        line(
            canvas,
            area,
            52,
            &F_MED,
            &label!(
                "IPv4   {}      Gateway   {}      DNS   {}",
                address(info.addr),
                address(info.gw),
                address(info.dns)
            ),
            ink.sub,
        );
        line(
            canvas,
            area,
            90,
            &F_MED,
            &label!(
                "Received since boot   {}       Sent   {}",
                bytes(Some(self.app.snapshot.net_rx_bytes)),
                bytes(Some(self.app.snapshot.net_tx_bytes))
            ),
            ink.text,
        );
        line(
            canvas,
            area,
            126,
            &F_UI,
            "All network frames through the kernel. Rates require consecutive connected samples.",
            ink.sub,
        );
    }

    pub(super) fn system(&self, canvas: &mut Canvas, area: Rect, ink: Ink) {
        self.identity_card(canvas, Rect::new(area.x, area.y, area.w, 78), ink);
        let snapshot = &self.app.snapshot;
        let memory = MemoryView::from_snapshot(snapshot);
        let entries = [
            (
                "Kernel",
                label!("SunlightX   ·   {}   ·   x86-64", env!("CARGO_PKG_VERSION")),
            ),
            ("Processor", label!("{}", self.model())),
            ("Logical processors", label!("{}", snapshot.cpu_count)),
            ("Tracked physical memory", bytes(memory.tracked)),
            ("Swap in RAM", bytes(memory.swap_physical)),
            (
                "Display",
                label!(
                    "{} × {}     ·     {} display adapters",
                    self.screen.0,
                    self.screen.1,
                    snapshot.gpu_count
                ),
            ),
            (
                "Session user",
                label!(
                    "{}",
                    core::str::from_utf8(
                        sunlight_libc::env::getenv_bytes(b"USER").unwrap_or(b"Unavailable")
                    )
                    .unwrap_or("Unavailable")
                ),
            ),
            ("Monotonic uptime", uptime(snapshot.uptime_secs)),
        ];
        let rect = Rect::new(area.x, area.y + 92, area.w, area.h.saturating_sub(92));
        panel(canvas, rect, ink);
        for (index, (name, value)) in entries.iter().enumerate() {
            let top = 10 + index as i32 * ((rect.h.saturating_sub(14) / 8).min(55) as i32);
            line(canvas, rect, top, &F_UI, name, ink.sub);
            line(
                canvas,
                Rect::new(rect.x + 214, rect.y, rect.w - 214, rect.h),
                top,
                &F_MED,
                value,
                ink.text,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grid_handles_sparse_and_dense_topologies() {
        assert_eq!(
            [1, 2, 4, 8, 12, 16, 64].map(|count| columns(count, 850)),
            [1, 2, 2, 4, 4, 4, 4]
        );
        assert_eq!(columns(12, 500), 2);
        assert_eq!(columns(64, 0), 1);
    }
}
