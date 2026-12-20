use super::*;
#[derive(Clone, Copy, PartialEq)]
enum Column {
    Pid,
    State,
    Cpu,
    Mem,
    Private,
    Shared,
    Mapped,
    Time,
    Name,
    Parent,
    Threads,
    App,
    Uptime,
}
impl Column {
    fn spec(self) -> (&'static str, u16, Option<Sort>) {
        use Column::*;
        match self {
            Pid => ("PID", 6, Some(Sort::Pid)),
            State => ("S", 2, None),
            Cpu => ("CPU%", 6, Some(Sort::Cpu)),
            Mem => ("MEM%", 5, None),
            Private => ("PRIVATE", 8, Some(Sort::Private)),
            Shared => ("SHARED", 8, Some(Sort::Shared)),
            Mapped => ("MAPPED", 8, Some(Sort::Mapped)),
            Time => ("TIME+", 10, None),
            Name => ("COMMAND", 12, Some(Sort::Name)),
            Parent => ("PPID", 6, None),
            Threads => ("THR", 4, None),
            App => ("APP ID", 18, None),
            Uptime => ("UPTIME", 12, Some(Sort::Uptime)),
        }
    }
}
impl View {
    pub(super) fn table(
        &mut self,
        screen: &mut Screen<'_>,
        monitor: &Monitor,
        start: u16,
        width: u16,
        height: u16,
    ) {
        use Column::*;
        let colors = screen.colors;
        let snap = monitor.snapshot();
        screen.rule(start);
        let mut text = Text::<128>::new();
        let ascending = self.reverse ^ matches!(self.sort, Sort::Pid | Sort::Name);
        let direction = if ascending { "^" } else { "v" };
        if self.tree {
            let _ = text.write_str(if snap.accounting_version < 6 {
                " Tree N/A "
            } else if !self.query.as_str().is_empty() {
                " Flat "
            } else {
                " Tree "
            });
        }
        if !self.query.as_str().is_empty() {
            let _ = write!(text, " Filter: {} ({}) ", self.query.as_str(), self.count);
        }
        let columns: &[Column] = match self.columns {
            0 => &[Pid, State, Cpu, Mem, Private, Shared, Mapped, Time],
            1 => &[Pid, Private, Shared, Mapped, Time, Mem],
            _ => &[Pid, Parent, Threads, Uptime, App],
        };
        let (count, gap) =
            sunlight_tui::columns::columns(width, 2, 12, columns.iter().map(|col| col.spec().1));
        if !columns[..count]
            .iter()
            .chain([&Name])
            .any(|col| col.spec().2 == Some(self.sort))
        {
            let _ = write!(text, " {} {} ", self.sort.label(), direction);
        }
        screen.text(1, start, width - 2, text.as_str(), colors.gold);
        let tracked = MemoryView::from_snapshot(snap).tracked;
        self.visible = usize::from(height.saturating_sub(start + 3));
        if self.visible == 0 {
            return;
        }
        self.offset = self
            .offset
            .min(self.position)
            .max((self.position + 1).saturating_sub(self.visible))
            .min(self.count.saturating_sub(self.visible));
        for line in 0..=self.visible.min(self.count) {
            let row = start + 1 + line as u16;
            let pos = self.offset + line.saturating_sub(1);
            let index = self.order[pos];
            let entry = &snap.procs[index];
            let selected =
                line != 0 && pos == self.position && self.selected == monitor.identity(index);
            let mut line_view = screen.table_row(row, selected, gap);
            let memory = monitor.process_memory(index);
            for &col in columns[..count].iter().chain([&Name]) {
                let (label, size, sort) = col.spec();
                let cells = if col == Name {
                    line_view.remaining()
                } else {
                    size
                };
                text.clear();
                let mut color = colors.white;
                if line == 0 {
                    color = colors.muted;
                    let _ = text.write_str(label);
                    if sort == Some(self.sort) {
                        color = colors.gold;
                        let _ = text.write_str(direction);
                    }
                } else {
                    let _ = match col {
                        Pid => write!(text, "{}", entry.pid),
                        State => {
                            let (symbol, tint) = match entry.state {
                                ProcessState::Running => ("R", colors.activity[0]),
                                ProcessState::Ready => ("+", colors.blue),
                                ProcessState::Blocked => ("B", colors.muted),
                                ProcessState::Finished => ("Z", colors.activity[2]),
                            };
                            color = tint;
                            text.write_str(symbol)
                        }
                        Cpu | Mem => {
                            let value = if col == Cpu {
                                monitor.process_cpu(index)
                            } else {
                                ratio(memory.private, tracked)
                            };
                            if let Some(bp) = value {
                                if col == Cpu {
                                    color = line_view.activity(bp);
                                }
                                if (1..10).contains(&bp) {
                                    text.write_str("<0.1")
                                } else {
                                    write!(text, "{}.{}", bp / 100, bp % 100 / 10)
                                }
                            } else {
                                text.write_str("N/A")
                            }
                        }
                        Private | Shared | Mapped => {
                            if col != Private {
                                color = colors.muted;
                            }
                            let value = match col {
                                Private => memory.private,
                                Shared => memory.shared,
                                _ => memory.mapped,
                            };
                            match value {
                                None => text.write_str("N/A"),
                                Some(0) => text.write_str("0"),
                                Some(bytes) => {
                                    let (scale, suffix) = if bytes >= 1 << 30 {
                                        (1 << 30, "G")
                                    } else if bytes >= 1 << 20 {
                                        (1 << 20, "M")
                                    } else {
                                        (1024, "K")
                                    };
                                    write!(
                                        text,
                                        "{}.{}{}",
                                        bytes / scale,
                                        (bytes % scale) * 10 / scale,
                                        suffix
                                    )
                                }
                            }
                        }
                        Time if snap.accounting_version >= 4 => {
                            color = colors.muted;
                            let centis = entry.cpu_ticks / 10_000_000;
                            write!(
                                text,
                                "{}:{:02}.{:02}",
                                centis / 6000,
                                centis / 100 % 60,
                                centis % 100
                            )
                        }
                        Parent => match monitor.parent_pid(index) {
                            Some(pid) => write!(text, "{pid}"),
                            None => text.write_str("N/A"),
                        },
                        Threads if entry.metrics.threads != 0 => {
                            write!(text, "{}", entry.metrics.threads)
                        }
                        Uptime => write!(text, "{}", Duration(uptime_value(monitor, index))),
                        App => ascii_name(&mut text, &entry.metrics.app_id),
                        Name => {
                            for _ in 0..self.depths[pos].min(4) {
                                let _ = text.write_str("  ");
                            }
                            if self.depths[pos] > 0 {
                                let _ = text.write_str(if self.unicode { "└─" } else { "|-" });
                            }
                            ascii_name(&mut text, &entry.name)
                        }
                        _ => text.write_str("N/A"),
                    };
                }
                line_view.cell(cells, text.as_str(), color, !matches!(col, Name | App));
            }
        }
        if self.count == 0 {
            screen.text(
                1,
                start + 2,
                width - 2,
                if snap.accounting_version == 0 {
                    "Waiting for telemetry"
                } else {
                    "No matching processes"
                },
                colors.muted,
            );
        }
    }
}
