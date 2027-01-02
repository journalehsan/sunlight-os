use super::inventory::Inventory;
use super::*;
use core::fmt::Write;
use sunlight_telemetry::{MemoryView, ProcessSnapshot};
use sunlight_ui::{graph::Plot, Canvas};

macro_rules! label {
    ($($arg:tt)*)=>{{
        let mut result=heapless::String::<160>::new();
        let _=write!(&mut result,$($arg)*);
        result
    }}
}

mod controls;
mod pages;
mod tables;

const PAGES: [&str; 7] = [
    "Overview",
    "Applications",
    "Processes",
    "Performance",
    "Services",
    "System",
    "Settings",
];
const INTERVALS: [u64; 4] = [500, 1000, 2000, 5000];
const SPEED: [&str; 4] = ["500 ms", "1 s", "2 s", "5 s"];
const COLUMNS: [&str; 11] = [
    "PID", "Name", "State", "CPU", "Private", "Shared", "Mapped", "App ID", "Parent", "Threads",
    "CPU time",
];
const TITLE: VecFont = VecFont(FontRole::UiTitle);
const BOLD: VecFont = VecFont(FontRole::UiBold);
const LARGE: VecFont = VecFont(FontRole::UiLarge);
type Text = heapless::String<160>;

#[derive(Clone, Copy)]
struct Ink {
    bg: Color,
    side: Color,
    card: Color,
    raised: Color,
    line: Color,
    text: Color,
    sub: Color,
    gold: Color,
    cpu: Color,
    mem: Color,
    net: Color,
    blue: Color,
    ok: Color,
    bad: Color,
    black: Color,
}
impl Ink {
    fn new(light: bool) -> Self {
        let color = |dark, bright| Color(0xff000000u32 | if light { bright } else { dark });
        Self {
            bg: color(0x15161a, 0xf3f5f8),
            side: color(0x1d1e22, 0xe8ebf0),
            card: color(0x1d1f23, 0xffffff),
            raised: color(0x25272c, 0xeff2f6),
            line: color(0x393c43, 0xc9cfd8),
            text: color(0xf3f4f6, 0x191b20),
            sub: color(0xb8bbc4, 0x515968),
            gold: color(0xf5b532, 0xf5b532),
            cpu: color(0xf5b532, 0x9d5f00),
            mem: color(0xad87f5, 0x743ec3),
            net: color(0x41d6a0, 0x008466),
            blue: color(0x529cf5, 0x2264b1),
            ok: color(0x67d77c, 0x147338),
            bad: color(0xef6262, 0xbd3131),
            black: Color(0xff15161a),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Page(usize),
    Pause,
    Menu,
    Interval,
    Refresh,
    Side,
    Width,
    Theme,
    About,
    Tab(usize),
    Props,
    End,
    Search,
    Group,
    Filter,
    Collapse,
    Edges(bool),
    Service(usize),
    Sort(usize),
    Row(usize),
    Application(usize),
    Column(usize),
    Columns,
    Legacy,
    Shift(bool),
    Close,
    Context,
    Memory(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Prefs {
    page: usize,
    speed: usize,
    sidebar: bool,
    wide: bool,
    tab: usize,
    light: bool,
    visible: u16,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            page: 0,
            speed: 1,
            sidebar: true,
            wide: false,
            tab: 0,
            light: false,
            visible: 255,
        }
    }
}
impl Prefs {
    fn encode(self, app: &TasksApp) -> [u8; 12] {
        [
            1,
            self.page as u8,
            self.speed as u8,
            self.sidebar as u8,
            self.wide as u8,
            self.tab as u8,
            self.light as u8,
            self.visible as u8,
            (self.visible >> 8) as u8,
            app.sort_col as u8,
            app.descending as u8,
            app.grouping,
        ]
    }
    fn decode(bytes: [u8; 12]) -> Option<Self> {
        let [version, page, speed, sidebar, wide, tab, light, low, high, sort, descending, grouping] =
            bytes;
        if version != 1
            || page >= 7
            || speed > 3
            || tab > 2
            || sidebar > 1
            || wide > 1
            || light > 1
            || high > 7
            || low & 2 == 0
            || sort >= 11
            || descending > 1
            || grouping > 2
        {
            return None;
        }
        Some(Self {
            page: page.into(),
            speed: speed.into(),
            sidebar: sidebar != 0,
            wide: wide != 0,
            tab: tab.into(),
            light: light != 0,
            visible: u16::from_le_bytes([low, high]),
        })
    }
}

fn pack(data: [u8; 12]) -> [u8; 4] {
    let mut bits = 0u32;
    for (byte, shift) in data
        .into_iter()
        .zip([28, 0, 3, 5, 6, 7, 9, 10, 18, 21, 25, 26])
    {
        bits |= u32::from(byte) << shift;
    }
    bits.to_le_bytes()
}
fn unpack(data: [u8; 4]) -> [u8; 12] {
    let bits = u32::from_le_bytes(data);
    let mut result = [0; 12];
    for ((slot, shift), mask) in result
        .iter_mut()
        .zip([28, 0, 3, 5, 6, 7, 9, 10, 18, 21, 25, 26])
        .zip([15, 7, 3, 1, 1, 3, 1, 255, 7, 15, 1, 3])
    {
        *slot = (bits >> shift) as u8 & mask;
    }
    result
}

fn preferences(save: Option<[u8; 12]>) -> Option<[u8; 12]> {
    let account = label!("account:{}:M", sunlight_libc::getuid());
    let key = account.as_bytes();
    if key.len() + 4 > 24 {
        return None;
    }
    let cap = sunlight_ipc::nameserver_lookup_timeout("sunlight-kv", 60)?;
    let mut data = [0u8; 24];
    data[..key.len()].copy_from_slice(key);
    let mut request =
        sunlight_ipc::IpcMsg::with_label(if save.is_some() { 0x4b01 } else { 0x4b02 });
    request = request.word(
        0,
        key.len() as u64 | if save.is_some() { 4 << 16 } else { 0 },
    );
    if let Some(bytes) = save {
        data[key.len()..key.len() + 4].copy_from_slice(&pack(bytes));
    }
    for (index, chunk) in data.chunks_exact(8).enumerate() {
        request = request.word(index + 1, u64::from_le_bytes(chunk.try_into().ok()?));
    }
    let reply = sunlight_ipc::ipc_call_timeout(cap, request, 150).ok()?;
    if reply.label == 0x4b05 && reply.words[0] == 4 {
        return Some(unpack((reply.words[1] as u32).to_le_bytes()));
    }
    save.filter(|_| reply.label == 0x4bff && reply.words[0] == 0)
}

#[derive(Clone, Copy, Default)]
struct AppGroup {
    id: &'static str,
    leader: usize,
    members: usize,
    private: Option<u64>,
    cpu: Option<u64>,
}

impl AppGroup {
    fn add(&mut self, private: Option<u64>, cpu: Option<u16>) {
        self.members += 1;
        self.private = self
            .private
            .zip(private)
            .and_then(|(sum, amount)| sum.checked_add(amount));
        self.cpu = self
            .cpu
            .zip(cpu)
            .map(|(sum, amount)| sum + u64::from(amount));
    }
}

pub struct Dashboard {
    #[cfg(feature = "monitor-icons")]
    pub provider: Option<sunlight_icons::Provider>,
    app: TasksApp,
    prefs: Prefs,
    saved: [u8; 12],
    services: Inventory,
    pub width: u32,
    pub height: u32,
    screen: (u32, u32),
    brand: [u8; 48],
    brand_len: usize,
    hits: heapless::Vec<(Rect, Action), 192>,
    hover: Option<Action>,
    pressed: Option<Action>,
    popup: Option<Action>,
    focus: Option<usize>,
    offset: usize,
    limit: usize,
    rows: usize,
    horizontal: i32,
    drag: Option<(usize, i32, u32)>,
    legacy: bool,
    minimized: bool,
    sort_extra: [u32; 3],
    apps: [AppGroup; MAX_PROCESSES],
    count: usize,
    last_services: u64,
    service_query: heapless::String<64>,
}

fn text(canvas: &mut Canvas, font: &VecFont, rect: Rect, value: &str, color: Color, right: bool) {
    if rect.w < 3 || rect.y >= canvas.height as i32 || rect.bottom() <= 0 {
        return;
    }
    let mut value = value;
    let mut width = font.measure_w(value);
    while width > rect.w && !value.is_empty() {
        value = &value[..value.char_indices().next_back().unwrap().0];
        width = font.measure_w(value);
    }
    font.draw_vcenter(
        canvas,
        value,
        rect.x + if right { (rect.w - width) as i32 } else { 0 },
        rect.y,
        rect.h,
        color,
    );
}
fn line(canvas: &mut Canvas, area: Rect, top: i32, font: &VecFont, value: &str, color: Color) {
    text(
        canvas,
        font,
        Rect::new(area.x + 14, area.y + top, area.w.saturating_sub(28), 24),
        value,
        color,
        false,
    )
}
fn panel(canvas: &mut Canvas, rect: Rect, ink: Ink) {
    canvas.fill_rounded_rect(rect, 8, ink.card);
    canvas.stroke_rounded_rect(rect, 8, 1, ink.line);
}
fn percent(value: Option<u64>) -> Text {
    value.map_or_else(
        || label!("—"),
        |bp| label!("{}.{:01}%", bp / 100, bp % 100 / 10),
    )
}
fn bytes(value: Option<u64>) -> Text {
    let Some(value) = value else {
        return label!("—");
    };
    let mut buffer = [0; 32];
    let used = write_bytes_into(value, &mut buffer);
    label!("{}", core::str::from_utf8(&buffer[..used]).unwrap_or("—"))
}
fn uptime(seconds: u64) -> Text {
    label!(
        "{}h {:02}m {:02}s",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

// Telemetry keys are presentation hints, never authorization or PID ownership.
fn identity(process: &ProcessSnapshot) -> Option<(&'static str, &'static str)> {
    let id = trim_zeros(&process.metrics.app_id);
    if let Some(app) = sunlight_libc::desktop_apps::by_id(id) {
        return Some((app.canonical, app.name));
    }
    sunlight_libc::sunapp_presentation::resolve_registry_entry(
        id,
        sunlight_libc::sun_exec::application_registry(),
    )
    .map(|entry| (entry.canonical_id(), entry.display_name()))
}

fn sidebar(width: u32, prefs: Prefs) -> u32 {
    if !prefs.sidebar || width < 930 {
        54
    } else if prefs.wide {
        228
    } else {
        202
    }
}

impl Dashboard {
    pub fn new(mut app: TasksApp) -> Self {
        let mut prefs = Prefs::default();
        if let Some(data) = preferences(None).filter(|data| Prefs::decode(*data).is_some()) {
            prefs = Prefs::decode(data).unwrap();
            app.sort_col = data[9].into();
            app.descending = data[10] != 0;
            app.grouping = data[11];
            app.rebuild_rows();
        }
        app.interval_ms = INTERVALS[prefs.speed];
        let saved = prefs.encode(&app);
        let screen = sunlight_ipc::nameserver_lookup_timeout("display_server", 100)
            .and_then(sunlight_ipc::query_display_metrics)
            .map_or((1024, 768), |metrics| (metrics.width_px, metrics.height_px));
        let mut brand = [0; 48];
        let brand_len = sunlight_libc::system_profile::cpu_brand(&mut brand);
        let mut dashboard = Self {
            #[cfg(feature = "monitor-icons")]
            provider: Some(sunlight_icons::Provider::Tabler),
            app,
            prefs,
            saved,
            services: Inventory::new(),
            width: 1100.min(screen.0.saturating_sub(30)),
            height: 720.min(screen.1.saturating_sub(126)),
            screen,
            brand,
            brand_len,
            hits: heapless::Vec::new(),
            hover: None,
            pressed: None,
            popup: None,
            focus: None,
            offset: 0,
            limit: 0,
            rows: 0,
            horizontal: 0,
            drag: None,
            legacy: false,
            minimized: false,
            sort_extra: [76, 80, 112],
            apps: [AppGroup::default(); MAX_PROCESSES],
            count: 0,
            last_services: 0,
            service_query: heapless::String::new(),
        };
        dashboard.index_apps();
        dashboard
    }
    fn model(&self) -> &str {
        core::str::from_utf8(&self.brand[..self.brand_len])
            .ok()
            .filter(|text| !text.is_empty())
            .unwrap_or("x86-64")
    }
    fn index_apps(&mut self) {
        let snapshot = &self.app.snapshot;
        self.count = 0;
        for index in 0..snapshot.proc_count {
            let Some(entry) = identity(&snapshot.procs[index]) else {
                continue;
            };
            let id = entry.0;
            let slot = self.apps[..self.count]
                .iter()
                .position(|group| group.id == id)
                .unwrap_or_else(|| {
                    let slot = self.count;
                    self.apps[slot] = AppGroup {
                        id,
                        leader: index,
                        private: Some(0),
                        cpu: Some(0),
                        members: 0,
                    };
                    self.count += 1;
                    slot
                });
            self.apps[slot].add(
                self.app.telemetry.process_memory(index).private,
                self.app.telemetry.process_cpu(index),
            );
        }
        self.apps[..self.count].sort_unstable_by_key(|group| {
            (
                core::cmp::Reverse(group.cpu),
                core::cmp::Reverse(group.private),
                group.id,
            )
        });
    }
    fn hit(&mut self, rect: Rect, action: Action) {
        let _ = self.hits.push((rect, action));
    }
    fn button(
        &mut self,
        canvas: &mut Canvas,
        rect: Rect,
        value: &str,
        action: Action,
        active: bool,
        ink: Ink,
    ) {
        self.hit(rect, action);
        canvas.fill_rounded_rect(
            rect,
            6,
            if active {
                ink.gold
            } else if self.hover == Some(action) {
                ink.line
            } else {
                ink.raised
            },
        );
        canvas.stroke_rounded_rect(rect, 6, 1, if active { ink.gold } else { ink.line });
        #[cfg(feature = "monitor-icons")]
        if let Some(provider) = self.provider {
            use sunlight_icons::monitor;
            let glyph = match action {
                Action::Refresh => Some(monitor::Refresh_16),
                Action::Collapse => Some(if self.services.collapsed {
                    monitor::Expand_16
                } else {
                    monitor::Collapse_16
                }),
                _ => None,
            };
            if let Some(glyph) = glyph {
                glyph.draw(
                    canvas,
                    provider,
                    Rect::new(rect.x + 8, rect.y + (rect.h as i32 - 16) / 2, 16, 16),
                    ink.text,
                );
                if action == Action::Collapse {
                    return;
                }
            }
        }
        let pad = rect.w.saturating_sub(F_MED.measure_w(value)) / 2;
        text(
            canvas,
            &F_MED,
            Rect::new(rect.x + pad as i32, rect.y, rect.w - pad, rect.h),
            value,
            if active { ink.black } else { ink.text },
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_preserve_columns_and_reject_unreachable_views() {
        let data = [1, 6, 3, 1, 1, 2, 1, 255, 7, 10, 1, 2];
        assert_eq!(unpack(pack(data)), data);
        let prefs = Prefs::decode(data).unwrap();
        assert_eq!(sidebar(770, prefs), 54);
        assert_eq!(sidebar(1100, prefs), 228);
        for (index, value) in [(0, 0), (1, 7), (2, 4), (5, 3), (7, 0), (9, 11), (11, 3)] {
            let mut bad = data;
            bad[index] = value;
            assert!(Prefs::decode(bad).is_none());
        }
    }

    #[test]
    fn group_uses_private_only_and_propagates_missing_samples() {
        let mut group = AppGroup {
            private: Some(0),
            cpu: Some(0),
            ..AppGroup::default()
        };
        group.add(Some(1024), Some(17));
        group.add(Some(2048), Some(13));
        assert_eq!(
            (group.members, group.private, group.cpu),
            (2, Some(3072), Some(30))
        );
        group.add(None, None);
        assert_eq!((group.private, group.cpu), (None, None));
    }

    #[test]
    fn exact_registry_mapping_requires_an_identity() {
        let mut process = ProcessSnapshot::default();
        process.name = sunlight_ipc::telemetry::executable_name(b"sunlight-terminal");
        assert!(identity(&process).is_none());
        process.metrics.app_id = process.name;
        assert_eq!(identity(&process).unwrap().0, "terminal");
        process.metrics.app_id =
            sunlight_ipc::telemetry::executable_name(b"sunlight-terminal-worker");
        assert!(identity(&process).is_none());
    }
}
