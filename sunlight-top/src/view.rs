use core::fmt::{self, Write};
use ratatui_core::{
    buffer::Buffer,
    style::{Color, Style},
    terminal::Frame,
};
use sunlight_telemetry::{MemoryView, Monitor, ProcessIdentity, ProcessState, MAX_PROCESSES};

use crate::input::Key;

pub struct Text<const N: usize> {
    bytes: [u8; N],
    len: usize,
}
impl<const N: usize> Default for Text<N> {
    fn default() -> Self {
        Self::new()
    }
}
impl<const N: usize> Text<N> {
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
    fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }
    fn clear(&mut self) {
        self.len = 0;
    }
}
impl<const N: usize> Write for Text<N> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len + text.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Cpu,
    Private,
    Pid,
    Name,
    Shared,
    Mapped,
    Uptime,
}
impl Sort {
    const ALL: [Self; 7] = [
        Self::Cpu,
        Self::Private,
        Self::Pid,
        Self::Name,
        Self::Shared,
        Self::Mapped,
        Self::Uptime,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Private => "Private",
            Self::Pid => "PID",
            Self::Name => "Name",
            Self::Shared => "Shared",
            Self::Mapped => "Mapped",
            Self::Uptime => "Uptime",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Main,
    Help,
    Search,
    Filter,
    Sort,
}

pub enum Action {
    None,
    Redraw,
    Refresh,
    Resume,
    Quit,
}

#[derive(Clone, Copy)]
struct Palette {
    bg: Color,
    panel: Color,
    gold: Color,
    orange: Color,
    white: Color,
    muted: Color,
    selection: Color,
    activity: [Color; 3],
}

const PALETTES: [Palette; 3] = [
    Palette {
        bg: Color::Rgb(28, 28, 31),
        panel: Color::Rgb(34, 34, 38),
        gold: Color::Rgb(255, 191, 64),
        orange: Color::Rgb(255, 165, 0),
        white: Color::Rgb(240, 240, 240),
        muted: Color::Rgb(200, 200, 210),
        selection: Color::Rgb(81, 53, 31),
        activity: [
            Color::Rgb(76, 175, 80),
            Color::Rgb(255, 193, 7),
            Color::Rgb(255, 138, 128),
        ],
    },
    Palette {
        bg: Color::Indexed(234),
        panel: Color::Indexed(235),
        gold: Color::Indexed(221),
        orange: Color::Indexed(208),
        white: Color::Indexed(255),
        muted: Color::Indexed(249),
        selection: Color::Indexed(58),
        activity: [
            Color::Indexed(113),
            Color::Indexed(221),
            Color::Indexed(210),
        ],
    },
    Palette {
        bg: Color::Black,
        panel: Color::Black,
        gold: Color::LightYellow,
        orange: Color::Yellow,
        white: Color::White,
        muted: Color::Gray,
        selection: Color::DarkGray,
        activity: [Color::LightGreen, Color::LightYellow, Color::LightRed],
    },
];

pub struct View {
    mode: Mode,
    sort: Sort,
    reverse: bool,
    tree: bool,
    columns: usize,
    core_page: usize,
    history_on: bool,
    history: [u16; 32],
    history_len: usize,
    order: [usize; MAX_PROCESSES],
    depths: [u8; MAX_PROCESSES],
    count: usize,
    position: usize,
    offset: usize,
    visible: usize,
    selected: Option<ProcessIdentity>,
    query: Text<32>,
    edit: Text<32>,
    colors: usize,
    unicode: bool,
    pub paused: bool,
    pub stale: bool,
    pub clock: Option<(u8, u8, u8)>,
}

impl Default for View {
    fn default() -> Self {
        Self {
            mode: Mode::Main,
            sort: Sort::Cpu,
            reverse: false,
            tree: false,
            columns: 0,
            core_page: 0,
            history_on: true,
            history: [0; 32],
            history_len: 0,
            order: [0; MAX_PROCESSES],
            depths: [0; MAX_PROCESSES],
            count: 0,
            position: 0,
            offset: 0,
            visible: 1,
            selected: None,
            query: Text::new(),
            edit: Text::new(),
            colors: 0,
            unicode: true,
            paused: false,
            stale: false,
            clock: None,
        }
    }
}

impl View {
    pub fn sample(&mut self, monitor: &Monitor) {
        if let Some(bp) = monitor.total_cpu() {
            self.history.rotate_left(1);
            self.history[31] = bp;
            self.history_len = (self.history_len + 1).min(32);
        }
        self.rebuild(monitor);
    }

    fn select(&mut self, monitor: &Monitor, position: usize) {
        self.position = position.min(self.count.saturating_sub(1));
        self.selected = if self.count == 0 {
            None
        } else {
            monitor.identity(self.order[self.position])
        };
    }

    fn rebuild(&mut self, monitor: &Monitor) {
        let snapshot = monitor.snapshot();
        let mut sorted = [0; MAX_PROCESSES];
        let mut count = 0;
        for index in 0..snapshot.proc_count {
            if self.query.len == 0 || matches(monitor, index, self.query.as_str()) {
                sorted[count] = index;
                count += 1;
            }
        }
        sorted[..count].sort_unstable_by(|&left, &right| {
            let a = &snapshot.procs[left];
            let b = &snapshot.procs[right];
            let order = match self.sort {
                Sort::Cpu => compare_metric(
                    monitor.process_cpu(left),
                    monitor.process_cpu(right),
                    self.reverse,
                ),
                Sort::Private => compare_metric(
                    memory_value(monitor, left, Sort::Private),
                    memory_value(monitor, right, Sort::Private),
                    self.reverse,
                ),
                Sort::Shared => compare_metric(
                    memory_value(monitor, left, Sort::Shared),
                    memory_value(monitor, right, Sort::Shared),
                    self.reverse,
                ),
                Sort::Mapped => compare_metric(
                    memory_value(monitor, left, Sort::Mapped),
                    memory_value(monitor, right, Sort::Mapped),
                    self.reverse,
                ),
                Sort::Uptime => compare_metric(
                    uptime_value(monitor, left),
                    uptime_value(monitor, right),
                    self.reverse,
                ),
                Sort::Pid => {
                    if self.reverse {
                        b.pid.cmp(&a.pid)
                    } else {
                        a.pid.cmp(&b.pid)
                    }
                }
                Sort::Name => {
                    if self.reverse {
                        b.name.cmp(&a.name)
                    } else {
                        a.name.cmp(&b.name)
                    }
                }
            };
            order.then_with(|| a.pid.cmp(&b.pid))
        });
        self.count = 0;
        if self.tree && snapshot.accounting_version >= 6 && self.query.len == 0 {
            let mut parents = [None; MAX_PROCESSES];
            for (index, parent) in parents[..snapshot.proc_count].iter_mut().enumerate() {
                *parent = monitor.parent(index);
            }
            self.add_children(&sorted[..count], &parents, None, 0);
        } else {
            self.order[..count].copy_from_slice(&sorted[..count]);
            self.depths[..count].fill(0);
            self.count = count;
        }
        let position = match self.selected {
            Some(selected) => self.order[..self.count]
                .iter()
                .position(|&index| monitor.identity(index) == Some(selected))
                .or_else(|| {
                    self.order[..self.count]
                        .iter()
                        .enumerate()
                        .filter(|(_, index)| snapshot.procs[**index].pid != selected.pid)
                        .min_by_key(|(position, _)| position.abs_diff(self.position))
                        .map(|(position, _)| position)
                }),
            None => Some(self.position),
        };
        if let Some(position) = position {
            self.select(monitor, position);
        } else {
            self.position = 0;
        }
    }

    fn add_children(
        &mut self,
        sorted: &[usize],
        parents: &[Option<usize>],
        parent: Option<usize>,
        depth: u8,
    ) {
        for &index in sorted {
            if parents[index] == parent {
                self.order[self.count] = index;
                self.depths[self.count] = depth;
                self.count += 1;
                self.add_children(sorted, parents, Some(index), depth + 1);
            }
        }
    }

    pub fn key(&mut self, key: Key, monitor: &Monitor) -> Action {
        if key == Key::Char(3) {
            return Action::Quit;
        }
        match self.mode {
            Mode::Search | Mode::Filter => {
                match key {
                    Key::Escape => self.mode = Mode::Main,
                    Key::Backspace => self.edit.len = self.edit.len.saturating_sub(1),
                    Key::Char(value) if self.edit.len < self.edit.bytes.len() => {
                        self.edit.bytes[self.edit.len] = value;
                        self.edit.len += 1;
                    }
                    Key::Enter => {
                        if self.mode == Mode::Filter {
                            self.query.clear();
                            let _ = self.query.write_str(self.edit.as_str());
                            self.rebuild(monitor);
                        } else if self.edit.len != 0 {
                            if let Some(found) = (1..=self.count)
                                .map(|step| (self.position + step) % self.count)
                                .find(|&pos| matches(monitor, self.order[pos], self.edit.as_str()))
                            {
                                self.select(monitor, found);
                            } else {
                                return Action::Redraw;
                            }
                        }
                        self.mode = Mode::Main;
                    }
                    _ => return Action::None,
                }
                return Action::Redraw;
            }
            Mode::Help => {
                if matches!(
                    key,
                    Key::Escape | Key::Enter | Key::Char(b'?' | b'q' | b'Q') | Key::Function(1)
                ) {
                    self.mode = Mode::Main;
                    return Action::Redraw;
                }
                return Action::None;
            }
            Mode::Sort => {
                match key {
                    Key::Char(b'1'..=b'7') => {
                        let Key::Char(value) = key else {
                            unreachable!()
                        };
                        self.sort = Sort::ALL[usize::from(value - b'1')];
                        self.reverse = false;
                    }
                    Key::Char(b'd') => self.reverse = !self.reverse,
                    Key::Escape | Key::Enter | Key::Char(b'q' | b'Q') => {}
                    _ => return Action::None,
                }
                self.mode = Mode::Main;
                self.rebuild(monitor);
                return Action::Redraw;
            }
            Mode::Main => {}
        }
        match key {
            Key::Char(b'q' | b'Q') => return Action::Quit,
            Key::Char(b'r' | b'R') => return Action::Refresh,
            Key::Char(b' ') => {
                self.paused = !self.paused;
                if !self.paused {
                    return Action::Resume;
                }
            }
            Key::Up | Key::Char(b'k') => self.select(monitor, self.position.saturating_sub(1)),
            Key::Down | Key::Char(b'j') => self.select(monitor, self.position + 1),
            Key::Home | Key::Char(b'g') => self.select(monitor, 0),
            Key::End | Key::Char(b'G') => self.select(monitor, self.count.saturating_sub(1)),
            Key::PageUp | Key::Char(b'K') => {
                self.select(monitor, self.position.saturating_sub(self.visible))
            }
            Key::PageDown | Key::Char(b'J') => self.select(monitor, self.position + self.visible),
            Key::Left | Key::Char(b'[') => self.columns = self.columns.saturating_sub(1),
            Key::Right | Key::Char(b']') => self.columns = (self.columns + 1).min(2),
            Key::Function(1) | Key::Char(b'?') => self.mode = Mode::Help,
            Key::Function(3) | Key::Char(b'/') => {
                self.edit.clear();
                self.mode = Mode::Search;
            }
            Key::Function(4) | Key::Char(b'f') => {
                self.edit.clear();
                let _ = self.edit.write_str(self.query.as_str());
                self.mode = Mode::Filter;
            }
            Key::Function(5) | Key::Char(b't') => {
                self.tree = !self.tree;
                self.rebuild(monitor);
            }
            Key::Function(6) | Key::Char(b's') => self.mode = Mode::Sort,
            Key::Char(b'c') => self.colors = (self.colors + 1) % PALETTES.len(),
            Key::Char(b'a') => self.unicode = !self.unicode,
            Key::Char(b'h') => self.history_on = !self.history_on,
            Key::Char(b'1') => self.core_page = (self.core_page + 1) % 16,
            _ => return Action::None,
        }
        Action::Redraw
    }

    pub fn render(&mut self, frame: &mut Frame<'_>, monitor: &Monitor) {
        self.paint(frame.buffer_mut(), monitor)
    }

    fn paint(&mut self, buffer: &mut Buffer, monitor: &Monitor) {
        let mut screen = Screen {
            buffer,
            colors: PALETTES[self.colors],
            unicode: self.unicode,
        };
        let width = screen.buffer.area.width;
        let height = screen.buffer.area.height;
        for cell in &mut screen.buffer.content {
            cell.set_style(Style::new().fg(screen.colors.white).bg(screen.colors.bg));
        }
        screen.heading(0, 0, width, " SUNLIGHT / SYSTEM MONITOR ");
        if width < 52 || height < 16 {
            screen.text(
                1,
                2,
                width.saturating_sub(1),
                "Enlarge Terminal (52x16 minimum)",
                screen.colors.muted,
            );
            screen.text(
                1,
                3,
                width.saturating_sub(1),
                "Q Exit  C Colors  A ASCII",
                screen.colors.gold,
            );
            return;
        }
        let snapshot = monitor.snapshot();
        let fresh = snapshot.accounting_version != 0;
        let mut text = Text::<192>::new();
        let up = Duration(fresh.then_some(snapshot.uptime_secs));
        let cpu = if fresh {
            Number(Some(u64::from(snapshot.cpu_count)))
        } else {
            Number(None)
        };
        let procs = Number(fresh.then_some(snapshot.proc_count as u64));
        let _ = write!(text, " Up {up}  ");
        if let Some((hour, minute, second)) = self.clock {
            let _ = write!(text, "Local {hour:02}:{minute:02}:{second:02}");
        } else {
            let _ = write!(text, "Local N/A");
        }
        let _ = write!(
            text,
            "  CPU {cpu}  Procs {procs}{}  1s",
            if snapshot.task_stats.total as usize >= MAX_PROCESSES
                || snapshot.mem_acct.active_task_count as usize > MAX_PROCESSES
            {
                "+"
            } else {
                ""
            }
        );
        if self.paused {
            let _ = write!(text, "  PAUSED");
        } else if self.stale {
            let _ = write!(text, "  STALE");
        }
        screen.text(0, 1, width, text.as_str(), screen.colors.muted);
        let wide = width >= 116 && height >= 26;
        let cpu_width = if wide { width / 2 - 1 } else { width };
        let cpu_rows = self.cpu_panel(&mut screen, monitor, cpu_width, height);
        let memory_y = if wide { 2 } else { 2 + cpu_rows };
        let memory_x = if wide { cpu_width + 2 } else { 0 };
        self.memory_panel(&mut screen, memory_x, memory_y, width - memory_x, monitor);
        let table_y = if wide {
            (2 + cpu_rows).max(memory_y + 7)
        } else {
            memory_y + 7
        };
        if self.mode == Mode::Help {
            self.help(&mut screen, table_y.min(height.saturating_sub(10)), width);
        } else {
            self.table(&mut screen, monitor, table_y, width, height);
        }
        text.clear();
        match self.mode {
            Mode::Search => {
                let _ = write!(
                    text,
                    " Find next: {}_  Enter Find  Esc Cancel",
                    self.edit.as_str()
                );
            }
            Mode::Filter => {
                let _ = write!(
                    text,
                    " Filter: {}_  Enter Apply  Esc Cancel",
                    self.edit.as_str()
                );
            }
            Mode::Sort => {
                let _ = write!(text, " Sort  1 CPU  2 Private  3 PID  4 Name  5 Shared  6 Mapped  7 Uptime  d Reverse");
            }
            Mode::Help => {
                let _ = write!(text, " ? / Esc / Enter  Close help");
            }
            Mode::Main => {
                let _ = write!(
                    text,
                    " ? Help  / Find  F Filter  S Sort  T Tree  Space Pause  R Refresh  Q Exit"
                );
            }
        }
        if self.mode == Mode::Sort && width < 85 {
            screen.heading(0, height - 2, width, " 1 CPU  2 Private  3 PID  4 Name");
            screen.heading(
                0,
                height - 1,
                width,
                " 5 Shared  6 Mapped  7 Uptime  d Reverse",
            );
        } else {
            screen.heading(0, height - 1, width, text.as_str());
        }
    }

    fn cpu_panel(
        &self,
        screen: &mut Screen<'_>,
        monitor: &Monitor,
        width: u16,
        height: u16,
    ) -> u16 {
        let mut text = Text::<96>::new();
        let bp = monitor.total_cpu();
        let _ = write!(
            text,
            " CPU  Active {}   Idle {} ",
            Percent(bp),
            Percent(bp.map(|value| 10_000 - value))
        );
        screen.heading(0, 2, width, text.as_str());
        let meter_x = text.len as u16 + 1;
        screen.meter(meter_x, 2, width.saturating_sub(meter_x + 1).min(22), bp);
        let snapshot = monitor.snapshot();
        let columns = (width / 19).max(1);
        let rows = if height >= 38 && snapshot.cpu_telemetry.count > usize::from(columns) {
            2
        } else {
            1
        };
        let page_size = usize::from(columns * rows);
        let page_count = snapshot.cpu_telemetry.count.div_ceil(page_size).max(1);
        let page = self.core_page % page_count;
        for slot in 0..page_size {
            let index = page * page_size + slot;
            if index >= snapshot.cpu_telemetry.count {
                break;
            }
            let x = (slot as u16 % columns) * 19 + 1;
            let y = 3 + slot as u16 / columns;
            let bp = monitor.core_cpu(index);
            text.clear();
            let _ = write!(text, "{index:02} {:>6}", Percent(bp));
            screen.text(x, y, 11, text.as_str(), screen.colors.white);
            screen.meter(x + 11, y, 6, bp);
        }
        let mut used = 1 + rows;
        if self.history_on && height >= 22 {
            let y = 2 + used;
            screen.text(1, y, 10, "History", screen.colors.muted);
            if self.history_len == 0 {
                screen.text(11, y, 3, "N/A", screen.colors.muted);
            }
            for (index, bp) in self.history[32 - self.history_len..].iter().enumerate() {
                if 11 + index as u16 >= width {
                    break;
                }
                let steps = if screen.unicode {
                    ["─", "─", "▄", "▄", "█"]
                } else {
                    ["-", ".", ":", "+", "#"]
                };
                screen.text(
                    11 + index as u16,
                    y,
                    1,
                    steps[usize::from(*bp / 2000).min(4)],
                    screen.activity(*bp),
                );
            }
            used += 1;
        }
        if page_count > 1 {
            text.clear();
            let _ = write!(text, " 1 Cores {}/{}", page + 1, page_count);
            screen.text(0, 2 + used, width, text.as_str(), screen.colors.muted);
            used += 1;
        }
        used
    }

    fn memory_panel(&self, screen: &mut Screen<'_>, x: u16, y: u16, width: u16, monitor: &Monitor) {
        let memory = MemoryView::from_snapshot(monitor.snapshot());
        let mut text = Text::<96>::new();
        let _ = write!(
            text,
            " RAM  {} / {} tracked",
            Bytes(memory.resident),
            Bytes(memory.tracked)
        );
        screen.heading(x, y, width, text.as_str());
        let meter_x = text.len as u16 + 1;
        let bp = memory
            .resident
            .zip(memory.tracked)
            .filter(|&(_, capacity)| capacity != 0)
            .map(|(used, capacity)| {
                ((u128::from(used) * 10_000 / u128::from(capacity)).min(10_000)) as u16
            });
        screen.meter(
            x + meter_x,
            y,
            width.saturating_sub(meter_x + 1).min(20),
            bp,
        );
        for (row, pair) in [
            (("Free", memory.free), ("Private", memory.private)),
            (("Shared unique", memory.shared), ("Kernel", memory.kernel)),
            (
                ("Page tables", memory.page_tables),
                ("Boot pinned", memory.pinned_boot),
            ),
            (
                ("RAMFS data", memory.ramfs_data),
                ("Metadata", memory.ramfs_metadata),
            ),
            (("Cache", memory.cache), ("Swap used", memory.swap_logical)),
            (("Swap backing", memory.swap_physical), ("", None)),
        ]
        .into_iter()
        .enumerate()
        {
            for (column, (label, value)) in [pair.0, pair.1].into_iter().enumerate() {
                if label.is_empty() {
                    continue;
                }
                text.clear();
                let _ = write!(text, "{label}: {}", Bytes(value));
                screen.text(
                    x + 1 + column as u16 * (width / 2),
                    y + 1 + row as u16,
                    width / 2 - 1,
                    text.as_str(),
                    screen.colors.white,
                );
            }
        }
    }

    fn table(
        &mut self,
        screen: &mut Screen<'_>,
        monitor: &Monitor,
        y: u16,
        width: u16,
        height: u16,
    ) {
        if y + 2 >= height {
            return;
        }
        let snapshot = monitor.snapshot();
        self.visible = usize::from(height - y - 3).max(1);
        self.offset = self.offset.min(self.position);
        if self.position >= self.offset + self.visible {
            self.offset = self.position + 1 - self.visible;
        }
        self.offset = self.offset.min(self.count.saturating_sub(self.visible));
        let mut text = Text::<192>::new();
        let _ = write!(
            text,
            " PROCESSES {:02}/{:02}  Sort: {} {}",
            self.count,
            snapshot.proc_count,
            self.sort.label(),
            if self.reverse { "(reverse)" } else { "" }
        );
        if self.tree {
            let _ = write!(
                text,
                "  Tree {}",
                if snapshot.accounting_version < 6 {
                    "N/A"
                } else if self.query.len > 0 {
                    "(filtered flat)"
                } else {
                    "(observed links)"
                }
            );
        }
        if self.query.len != 0 {
            let _ = write!(text, "  Filter: {}", self.query.as_str());
        }
        screen.heading(0, y, width, text.as_str());

        let primary = [
            Column::Pid,
            Column::Name,
            Column::State,
            Column::Cpu,
            Column::Private,
            Column::Shared,
            Column::Mapped,
            Column::Nice,
            Column::Uptime,
            Column::App,
        ];
        let mut shown = [Column::Pid; 10];
        shown[..2].copy_from_slice(&primary[..2]);
        let mut count = 2;
        let mut remaining = width.saturating_sub(1 + 11 + 13);
        let start = if width >= 144 {
            2
        } else {
            [2, 5, 7][self.columns]
        };
        for &column in &primary[start..] {
            if column.width() <= remaining {
                remaining -= column.width();
                shown[count] = column;
                count += 1;
            } else {
                break;
            }
        }
        let name_width = 13 + remaining;
        let mut x = 1;
        for &column in &shown[..count] {
            let cells = if column == Column::Name {
                name_width
            } else {
                column.width()
            };
            screen.text(x, y + 1, cells - 1, column.label(), screen.colors.gold);
            x += cells;
        }
        for row in 0..self.visible.min(self.count.saturating_sub(self.offset)) {
            let pos = row + self.offset;
            let index = self.order[pos];
            let selected = pos == self.position && self.selected == monitor.identity(index);
            let row_y = y + 2 + row as u16;
            if selected {
                screen.fill(row_y, screen.colors.selection);
                screen.text(0, row_y, 1, ">", screen.colors.gold);
            }
            let entry = &snapshot.procs[index];
            let mut x = 1;
            for &column in &shown[..count] {
                text.clear();
                let cells = if column == Column::Name {
                    name_width
                } else {
                    column.width()
                };
                let _ = match column {
                    Column::Pid => write!(text, "{}", entry.pid),
                    Column::Name => {
                        for _ in 0..self.depths[pos].min(4) {
                            let _ = text.write_str("  ");
                        }
                        if self.depths[pos] > 0 {
                            let _ = text.write_str(if self.unicode { "└─" } else { "|-" });
                        }
                        ascii_name(&mut text, &entry.name)
                    }
                    Column::State => text.write_str(match entry.state {
                        ProcessState::Running => "Run",
                        ProcessState::Ready => "Ready",
                        ProcessState::Blocked => "Wait",
                        ProcessState::Finished => "Done",
                    }),
                    Column::Cpu => write!(text, "{}", Percent(monitor.process_cpu(index))),
                    Column::Private => write!(
                        text,
                        "{}",
                        Bytes(memory_value(monitor, index, Sort::Private))
                    ),
                    Column::Shared => write!(
                        text,
                        "{}",
                        Bytes(memory_value(monitor, index, Sort::Shared))
                    ),
                    Column::Mapped => write!(
                        text,
                        "{}",
                        Bytes(memory_value(monitor, index, Sort::Mapped))
                    ),
                    Column::Nice => text.write_str("N/A"),
                    Column::Uptime => write!(text, "{}", Duration(uptime_value(monitor, index))),
                    Column::App => ascii_name(&mut text, &entry.metrics.app_id),
                };
                screen.text(x, row_y, cells - 1, text.as_str(), screen.colors.white);
                x += cells;
            }
        }
        if self.count == 0 {
            screen.text(
                1,
                y + 2,
                width - 1,
                if snapshot.accounting_version == 0 {
                    "Waiting for telemetry"
                } else {
                    "No matching processes"
                },
                screen.colors.muted,
            );
        }
    }

    fn help(&self, screen: &mut Screen<'_>, y: u16, width: u16) {
        screen.heading(0, y, width, " CONTROLS");
        for (row, line) in [
            " Arrows or j/k Select   Home/End or g/G Jump",
            " PgUp/PgDn or K/J Page   Left/Right or [/] Columns",
            " F3 or / Find    F4 or f Filter (blank clears)",
            " F5 or t Tree    F6 or s Sort    Space Pause",
            " R Refresh    Q Exit    1 Next logical CPU page",
            " C RGB / 256 / 16    A ASCII    H CPU history",
            " N/A: unavailable or awaiting a valid interval",
            " Row Shared can overlap; RAM Shared is unique.",
        ]
        .into_iter()
        .enumerate()
        {
            screen.text(0, y + 1 + row as u16, width, line, screen.colors.white);
        }
    }
}

fn compare_metric<T: Ord + Copy>(
    left: Option<T>,
    right: Option<T>,
    ascending: bool,
) -> core::cmp::Ordering {
    match (left, right) {
        (Some(a), Some(b)) => {
            if ascending {
                a.cmp(&b)
            } else {
                b.cmp(&a)
            }
        }
        _ => right.is_some().cmp(&left.is_some()),
    }
}

fn matches(monitor: &Monitor, index: usize, query: &str) -> bool {
    let entry = &monitor.snapshot().procs[index];
    let mut pid = Text::<16>::new();
    let _ = write!(pid, "{}", entry.pid);
    let fields = [pid.as_str().as_bytes(), &entry.name, &entry.metrics.app_id];
    fields.iter().any(|bytes| {
        bytes.split(|&byte| byte == 0).next().is_some_and(|name| {
            name.windows(query.len())
                .any(|part| part.eq_ignore_ascii_case(query.as_bytes()))
        })
    })
}

fn memory_value(monitor: &Monitor, index: usize, metric: Sort) -> Option<u64> {
    let memory = monitor.process_memory(index);
    match metric {
        Sort::Private => memory.private,
        Sort::Shared => memory.shared,
        _ => memory.mapped,
    }
}

fn uptime_value(monitor: &Monitor, index: usize) -> Option<u64> {
    let snapshot = monitor.snapshot();
    (snapshot.accounting_version >= 5 && monitor.identity(index).is_some())
        .then_some(snapshot.procs[index].uptime_secs)
}

fn ascii_name(out: &mut impl Write, bytes: &[u8]) -> fmt::Result {
    if bytes.first() == Some(&0) {
        return out.write_str("N/A");
    }
    for &byte in bytes.iter().take_while(|&&byte| byte != 0) {
        out.write_char(if byte.is_ascii_graphic() || byte == b' ' {
            char::from(byte)
        } else {
            '?'
        })?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Column {
    Pid,
    Name,
    State,
    Cpu,
    Private,
    Shared,
    Mapped,
    Nice,
    Uptime,
    App,
}
impl Column {
    fn width(self) -> u16 {
        match self {
            Self::Pid => 11,
            Self::Name => 13,
            Self::State | Self::Nice => 7,
            Self::Cpu => 9,
            Self::Private | Self::Shared | Self::Mapped => 12,
            Self::Uptime => 16,
            Self::App => 28,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Pid => "PID",
            Self::Name => "PROCESS",
            Self::State => "STATE",
            Self::Cpu => "CPU",
            Self::Private => "PRIVATE",
            Self::Shared => "SHARED",
            Self::Mapped => "MAPPED",
            Self::Nice => "NICE",
            Self::Uptime => "UPTIME",
            Self::App => "APP ID",
        }
    }
}

struct Screen<'a> {
    buffer: &'a mut Buffer,
    colors: Palette,
    unicode: bool,
}
impl Screen<'_> {
    fn fill(&mut self, row: u16, background: Color) {
        for col in 0..self.buffer.area.width {
            if let Some(cell) = self.buffer.cell_mut((col, row)) {
                cell.set_bg(background);
            }
        }
    }
    fn heading(&mut self, x: u16, y: u16, width: u16, label: &str) {
        for col in x..x + width {
            if let Some(cell) = self.buffer.cell_mut((col, y)) {
                cell.set_bg(self.colors.panel);
            }
        }
        self.text(x, y, width, label, self.colors.gold);
    }
    fn text(&mut self, x: u16, y: u16, width: u16, text: &str, color: Color) {
        for (offset, glyph) in text.chars().take(usize::from(width)).enumerate() {
            if let Some(cell) = self.buffer.cell_mut((x + offset as u16, y)) {
                cell.set_char(glyph).set_fg(color);
            }
        }
    }
    fn activity(&self, bp: u16) -> Color {
        self.colors.activity[if bp >= 8500 {
            2
        } else if bp >= 6000 {
            1
        } else {
            0
        }]
    }
    fn meter(&mut self, x: u16, y: u16, width: u16, bp: Option<u16>) {
        let Some(bp) = bp else { return };
        let active = (u32::from(width) * u32::from(bp)).div_ceil(10_000) as u16;
        for slot in 0..width {
            let on = slot < active;
            let glyph = match (self.unicode, on) {
                (true, true) => "█",
                (true, false) => "─",
                (false, true) => "#",
                _ => "-",
            };
            self.text(
                x + slot,
                y,
                1,
                glyph,
                if on {
                    self.activity(bp)
                } else {
                    self.colors.orange
                },
            );
        }
    }
}

struct Percent(Option<u16>);
impl fmt::Display for Percent {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(bp) => write!(out, "{}.{:02}%", bp / 100, bp % 100),
            None => out.write_str("N/A"),
        }
    }
}
struct Bytes(Option<u64>);
impl fmt::Display for Bytes {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(bytes) = self.0 else {
            return out.write_str("N/A");
        };
        let (unit, scale) = if bytes >= 1 << 30 {
            ("GiB", 1 << 30)
        } else if bytes >= 1 << 20 {
            ("MiB", 1 << 20)
        } else {
            ("KiB", 1 << 10)
        };
        if unit == "KiB" {
            write!(out, "{} {unit}", bytes / scale)
        } else {
            write!(
                out,
                "{}.{} {unit}",
                bytes / scale,
                (bytes % scale) * 10 / scale
            )
        }
    }
}
struct Duration(Option<u64>);
impl fmt::Display for Duration {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(secs) = self.0 else {
            return out.write_str("N/A");
        };
        if secs >= 86_400 {
            write!(
                out,
                "{}d {:02}:{:02}",
                secs / 86_400,
                secs / 3600 % 24,
                secs / 60 % 60
            )
        } else {
            write!(
                out,
                "{:02}:{:02}:{:02}",
                secs / 3600,
                secs / 60 % 60,
                secs % 60
            )
        }
    }
}
struct Number(Option<u64>);
impl fmt::Display for Number {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(value) => write!(out, "{value}"),
            None => out.write_str("N/A"),
        }
    }
}
