use core::fmt::{self, Write};
use ratatui_core::{buffer::Buffer, style::Style, terminal::Frame};
use sunlight_telemetry::{MemoryView, Monitor, ProcessIdentity, ProcessState, MAX_PROCESSES};

use crate::input::Key;

pub use sunlight_tui::formatting::Text;
use sunlight_tui::{
    columns::Layout,
    formatting::{ratio, Bytes, Duration, Percent},
    widgets::{Screen, PALETTES},
};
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

mod panels;
mod table;

pub struct View {
    mode: Mode,
    sort: Sort,
    reverse: bool,
    tree: bool,
    columns: usize,
    core_page: usize,
    detailed: bool,
    memory: bool,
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
            detailed: true,
            memory: false,
            history_on: false,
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
    pub fn for_terminal(graphical: bool) -> Self {
        Self {
            colors: if graphical { 0 } else { 2 },
            unicode: graphical,
            ..Self::default()
        }
    }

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
            if self.query.as_str().is_empty() || matches(monitor, index, self.query.as_str()) {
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
        if self.tree && snapshot.accounting_version >= 6 && self.query.as_str().is_empty() {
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
                    Key::Backspace => self.edit.pop(),
                    Key::Char(value) => {
                        let _ = self.edit.write_char(char::from(value));
                    }
                    Key::Enter => {
                        if self.mode == Mode::Filter {
                            self.query.clear();
                            let _ = self.query.write_str(self.edit.as_str());
                            self.rebuild(monitor);
                        } else if !self.edit.as_str().is_empty() {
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
            Key::Char(b'c') => self.detailed = !self.detailed,
            Key::Char(b'm') => self.memory = !self.memory,
            Key::Escape if self.memory => self.memory = false,
            Key::Char(b'C' | b'p') => self.colors = (self.colors + 1) % PALETTES.len(),
            Key::Char(b'a') => self.unicode = !self.unicode,
            Key::Char(b'h') => self.history_on = !self.history_on,
            Key::Char(b'1') => self.core_page = self.core_page.wrapping_add(1),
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

        if self.unicode && width >= 52 {
            screen.text(0, 0, 1, "*", screen.colors.gold);
        }
        screen.text(
            if width >= 52 { 2 } else { 1 },
            0,
            12,
            "SUNLIGHT TOP",
            screen.colors.gold,
        );
        if width < 52 || height < 16 {
            screen.text(
                1,
                2,
                width,
                "Enlarge Terminal (52x16 minimum)",
                screen.colors.muted,
            );
            screen.text(1, 3, width, "q Quit", screen.colors.gold);
            return;
        }
        let layout = Layout::new(width, height);
        self.header(&mut screen, monitor, width);
        if self.mode == Mode::Help {
            self.help(&mut screen, 2, width);
        } else {
            let start = self.panels(&mut screen, monitor, layout);
            self.table(&mut screen, monitor, start, width, height);
        }
        self.footer(&mut screen, width, height - 1);
    }
    fn footer(&self, screen: &mut Screen<'_>, width: u16, row: u16) {
        screen.fill(row, screen.colors.panel);
        let mut text = Text::<128>::new();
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
                let _ = write!(text, "1 CPU 2 Priv 3 PID 4 Name 5 Shr 6 Map 7 Up d Reverse");
            }
            Mode::Help => {
                let _ = write!(text, " ? / Esc / Enter  Close help");
            }

            Mode::Main => {
                let keys = [
                    ("?", "Help"),
                    ("/", "Search"),
                    ("f", "Filter"),
                    ("t", "Tree"),
                    ("s", "Sort"),
                    ("c", "CPU"),
                    ("m", "Memory"),
                    ("Space", if self.paused { "Resume" } else { "Pause" }),
                    ("q", "Quit"),
                ];
                let compact = width < 79;
                let keys = keys.map(|(key, label)| {
                    (
                        key,
                        if compact && !matches!(key, "?" | "Space" | "q") {
                            ""
                        } else {
                            label
                        },
                    )
                });
                screen.shortcuts(row, &keys, if compact { 2 } else { (width - 68) / 8 });
                return;
            }
        }
        screen.text(0, row, width, text.as_str(), screen.colors.gold);
    }
    fn help(&self, screen: &mut Screen<'_>, y: u16, width: u16) {
        screen.heading(0, y, width, " CONTROLS    F1 or ? Help");
        for (row, line) in [
            " Arrows or j/k Select   Home/End or g/G Jump",
            " PgUp/PgDn or K/J Page   Left/Right or [/] Columns",
            " F3 or / Find    F4 or f Filter (blank clears)",
            " F5 or t Tree    F6 or s Sort    Space Pause",
            " R Refresh    Q Exit    1 Next logical CPU page",
            " c Cores  m Memory  p Palette  a ASCII  h History",
            " N/A: unavailable or awaiting a valid interval",
            " MEM% = private / tracked. RAM Shared is unique.",
            " TIME+ = CPU time of observed group members.",
            " R running  + ready  B blocked  Z finished.",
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
