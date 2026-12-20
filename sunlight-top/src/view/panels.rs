use super::*;
impl View {
    pub(super) fn header(&self, screen: &mut Screen<'_>, monitor: &Monitor, width: u16) {
        let colors = screen.colors;
        let snap = monitor.snapshot();
        let mut text = Text::<96>::new();
        if let Some((hour, minute, second)) = self.clock {
            let _ = write!(text, "{hour:02}:{minute:02}:{second:02}");
        } else {
            let _ = text.write_str("--:--:--");
        }
        let _ = write!(
            text,
            "  up {}",
            Duration((snap.accounting_version != 0).then_some(snap.uptime_secs))
        );
        screen.text(15, 0, 24, text.as_str(), colors.muted);
        let state = if self.paused {
            "PAUSED 1s"
        } else if self.stale {
            "STALE 1s"
        } else {
            "1s"
        };
        screen.right(width - 10, 0, 9, state, colors.activity[0]);
        let stats = &snap.task_stats;
        text.clear();
        if snap.accounting_version == 0 {
            let _ = text.write_str("Waiting for telemetry");
        } else {
            let cap = if usize::from(stats.total + stats.zombie) >= MAX_PROCESSES
                || snap.mem_acct.active_task_count as usize > MAX_PROCESSES
            {
                "+"
            } else {
                ""
            };
            if width >= 100 {
                let _ = write!(
                    text,
                    "{}{} tasks   {} running   {} ready   {} blocked",
                    stats.total, cap, stats.running, stats.ready, stats.blocked
                );
            } else {
                let _ = write!(
                    text,
                    "{}{} tasks  {} run {} rdy {} blk",
                    stats.total, cap, stats.running, stats.ready, stats.blocked
                );
            }
        }
        if width < 84 {
            screen.text(1, 1, width - 2, text.as_str(), colors.white);
        } else {
            screen.right(39, 0, width - 50, text.as_str(), colors.white);
            screen.rule(1);
        }
    }
    pub(super) fn panels(&self, screen: &mut Screen<'_>, monitor: &Monitor, layout: Layout) -> u16 {
        let Layout {
            width,
            height,
            split,
        } = layout;
        let wide = split != 0;
        let cpu_width = if wide { split - 2 } else { width - 2 };
        let cpu_end = self.cpu(
            screen,
            monitor,
            cpu_width,
            if height < 21 {
                1
            } else if wide {
                (height / 6).min(8)
            } else {
                2
            },
        );
        let left = if wide { split + 2 } else { 1 };
        let top = if wide { 2 } else { cpu_end };
        let end = self
            .ram(screen, monitor, left, top, width - left - 1)
            .max(cpu_end);
        if wide {
            for row in 2..end {
                screen.text(
                    split,
                    row,
                    1,
                    if self.unicode { "│" } else { "|" },
                    screen.colors.line,
                );
            }
        }
        if !self.memory {
            return end;
        }
        let snap = monitor.snapshot();
        let ledger = &snap.mem_acct;
        let memory = MemoryView::from_snapshot(snap);
        let known = |bytes| memory.tracked.map(|_| bytes);
        let details = [
            ("Managed", known(ledger.managed_bytes)),
            ("Reserved", known(ledger.reserved_bytes)),
            ("Core+image", known(ledger.kernel_core_bytes)),
            ("Heap", known(ledger.kernel_heap_bytes)),
            ("Stacks", known(ledger.kernel_stack_bytes)),
            ("Page tables", memory.page_tables),
            ("RAMFS data", memory.ramfs_data),
            ("Metadata", memory.ramfs_metadata),
            ("Cache", memory.cache),
            ("Graphics*", known(ledger.graphics_buffer_bytes)),
            ("Device DMA*", known(ledger.device_dma_bytes)),
            ("Pinned boot", memory.pinned_boot),
            ("Other alloc", known(ledger.other_accounted_bytes)),
            ("Unclassified", known(ledger.unclassified_bytes)),
            ("Swap logical", memory.swap_logical),
            ("zRAM phys", memory.swap_physical),
        ];
        let cols = (width / 26).clamp(2, 4);
        let stride = width / cols;
        let start = if end + 16u16.div_ceil(cols) + 4 >= height {
            2
        } else {
            end
        };
        if start == 2 {
            for row in start..end {
                for col in 0..width {
                    screen.text(col, row, 1, " ", screen.colors.bg);
                }
            }
        }
        for (index, (label, value)) in details.into_iter().enumerate() {
            let left = index as u16 % cols * stride + 1;
            let row = start + index as u16 / cols;
            let mut text = Text::<32>::new();
            let _ = write!(text, "{}", Bytes(value));
            screen.text(left, row, 12, label, screen.colors.muted);
            screen.right(
                left + 12,
                row,
                stride - 14,
                text.as_str(),
                screen.colors.white,
            );
        }
        let row = start + 16u16.div_ceil(cols);
        screen.text(
            1,
            row,
            width - 2,
            if memory.breakdown(ledger).is_some() {
                "Reconciled  * class only; reserved outside bar"
            } else {
                "Not reconciled  * class only; reserved outside bar"
            },
            screen.colors.gold,
        );
        row + 1
    }
    fn cpu(&self, screen: &mut Screen<'_>, monitor: &Monitor, width: u16, limit: u16) -> u16 {
        let colors = screen.colors;
        let snap = monitor.snapshot();
        let count = snap.cpu_telemetry.count as u16;
        let mut text = Text::<64>::new();
        screen.text(1, 2, 3, "CPU", colors.gold);
        let _ = write!(
            text,
            "{}   {} cores",
            Percent(monitor.total_cpu()),
            snap.cpu_count
        );
        screen.text(6, 2, 20, text.as_str(), colors.white);
        let mut next = 3;
        if self.detailed && count > 0 {
            let cols = count.div_ceil(limit).min(width / 18).max(1);
            let rows = count.div_ceil(cols).min(limit);
            let slots = rows * cols;
            let pages = count.div_ceil(slots);
            let page = (self.core_page % usize::from(pages)) as u16;
            if pages > 1 {
                text.clear();
                let _ = write!(text, "1:{}/{}", page + 1, pages);
                screen.right(width - 10, 2, 10, text.as_str(), colors.muted);
            }
            let stride = width / cols;
            for slot in 0..slots {
                let index = page * slots + slot;
                if index >= count {
                    break;
                }
                let left = 1 + slot / rows * stride;
                let row = 3 + slot % rows;
                let bp = monitor.core_cpu(index.into());
                text.clear();
                let _ = write!(
                    text,
                    "CPU{}",
                    snap.cpu_telemetry.cores[usize::from(index)].core_id
                );
                screen.text(left, row, 5, text.as_str(), colors.muted);
                screen.meter(left + 6, row, stride - 14, bp);
                text.clear();
                let _ = write!(text, "{}", Percent(bp));
                screen.right(left + stride - 7, row, 6, text.as_str(), colors.white);
            }
            next += rows;
        } else {
            screen.meter(26, 2, width - 26, monitor.total_cpu());
        }
        if self.history_on {
            screen.text(1, next, 7, "History", colors.muted);
            for (slot, &bp) in self.history[32 - self.history_len..]
                .iter()
                .take(usize::from(width - 9))
                .enumerate()
            {
                screen.text(
                    9 + slot as u16,
                    next,
                    1,
                    [".", ":", "+", "*", "#"][usize::from(bp / 2001)],
                    screen.activity(bp),
                );
            }
            next += 1;
        }
        next
    }
    fn ram(
        &self,
        screen: &mut Screen<'_>,
        monitor: &Monitor,
        left: u16,
        top: u16,
        width: u16,
    ) -> u16 {
        let colors = screen.colors;
        let snap = monitor.snapshot();
        let memory = MemoryView::from_snapshot(snap);
        let parts = memory.breakdown(&snap.mem_acct);
        let mut text = Text::<96>::new();
        screen.text(left, top, 3, "RAM", colors.gold);
        let _ = write!(
            text,
            "{} / {}",
            Bytes(memory.resident),
            Bytes(memory.tracked)
        );
        screen.text(left + 5, top, width - 22, text.as_str(), colors.white);
        text.clear();
        let _ = write!(
            text,
            "{} tracked",
            Percent(ratio(memory.resident, memory.tracked))
        );
        screen.right(left + width - 16, top, 16, text.as_str(), colors.muted);
        let shades = [
            colors.activity[0],
            colors.blue,
            colors.purple,
            colors.gold,
            colors.activity[2],
            colors.line,
        ];
        if let Some(parts) = parts {
            screen.segments(
                left,
                top + 1,
                width,
                memory.tracked.unwrap_or(0),
                &core::array::from_fn::<_, 6, _>(|index| (parts[index], shades[index])),
            );
        } else if let (Some(total), Some(used), Some(free)) =
            (memory.tracked, memory.resident, memory.free)
        {
            screen.segments(
                left,
                top + 1,
                width,
                total,
                &[(used, colors.muted), (free, colors.line)],
            );
        }
        let cols = if width >= 60 { 3 } else { 2 };
        let stride = width / cols;
        for (index, (label, value)) in [
            ("Private", memory.private),
            ("Shared", memory.shared),
            ("Kernel", memory.kernel),
            ("RAMFS", parts.map(|values| values[3]).or(memory.ramfs_data)),
            ("Other", parts.map(|values| values[4])),
            ("Free", memory.free),
        ]
        .into_iter()
        .enumerate()
        {
            let start = left + index as u16 % cols * stride;
            let row = top + 2 + index as u16 / cols;
            screen.text(
                start,
                row,
                1,
                if self.unicode { "▄" } else { "#" },
                if index == 5 {
                    colors.muted
                } else {
                    shades[index]
                },
            );
            screen.text(start + 2, row, 7, label, colors.muted);
            text.clear();
            let _ = write!(text, "{}", Bytes(value));
            screen.right(start + 9, row, stride - 10, text.as_str(), colors.white);
        }
        let row = top + 2 + 6 / cols;
        text.clear();
        let _ = write!(
            text,
            "Swap {}   Pinned boot {}   {}",
            Bytes(memory.swap_logical),
            Bytes(memory.pinned_boot),
            if parts.is_some() {
                "exact"
            } else {
                "unverified"
            }
        );
        screen.text(left, row, width, text.as_str(), colors.muted);
        row + 1
    }
}
