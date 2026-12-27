use super::*;
use std::sync::mpsc::{Receiver, SyncSender};
use sun_font::{draw_text, FontRole::*, TextStyle};
use sunlight_ui::{
    App, Canvas, Color, Event, Point, Rect, UiSymbol as Icon, WindowAction, WindowConfig,
    WindowDecoration,
};
pub fn config() -> WindowConfig {
    WindowConfig {
        title: "Sunlight Downloads",
        width: 1180,
        height: 736,
        decoration: WindowDecoration::Client,
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Add,
    Settings,
    Search,
    Field(usize),
    Submit,
    Close,
    Remove,
    Confirm,
    Pause,
    Resume,
    PauseAll,
    ResumeAll,
    Theme,
    Limit,
    Connections,
    Select(u64),
    Filter(usize),
    Sort,
    Details,
    First,
    Folder,
}
use Hit::*;
pub struct Manager {
    tx: SyncSender<Action>,
    rx: Receiver<Snapshot>,
    q: Queue,
    selected: u64,
    category: usize,
    skip: usize,
    hits: Vec<(Rect, Hit)>,
    mode: Option<Hit>,
    inputs: [String; 5],
    field: usize,
    light: bool,
    expanded: bool,
    sorted: bool,
    action: Option<WindowAction>,
    status: String,
    width: i32,
    online: bool,
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect::new(x, y, w.max(0) as u32, h.max(0) as u32)
}
fn size(n: u64) -> String {
    let mut f = n as f64;
    for unit in ["B", "KiB", "MiB", "GiB", "TiB"] {
        if f < 1024. {
            return format!("{f:.1} {unit}");
        }
        f /= 1024.
    }
    format!("{n} B")
}
fn bar(c: &mut Canvas, r: Rect, n: u64, total: u64, bg: Color, fg: Color) {
    c.fill_rounded_rect(r, 4, bg);
    if total > 0 {
        let w = (r.w as f64 * n.min(total) as f64 / total as f64) as u32;
        if w > 0 {
            c.fill_rounded_rect(Rect::new(r.x, r.y, w, r.h), 4, fg)
        }
    }
}
fn fit(s: &str, w: i32) -> String {
    if w <= 12 {
        return String::new();
    }
    if sun_font::measure_text(s, UiRegular).w <= w as u32 {
        return s.into();
    }
    let mut t = String::new();
    for ch in s.chars() {
        t.push(ch);
        if sun_font::measure_text(&t, UiRegular).w + 12 > w as u32 {
            t.pop();
            break;
        }
    }
    t.push('…');
    t
}
impl Manager {
    pub fn new(tx: SyncSender<Action>, rx: Receiver<Snapshot>, url: String) -> Self {
        Self {
            tx,
            rx,
            q: Queue::default(),
            selected: 0,
            category: 0,
            skip: 0,
            hits: vec![],
            mode: (!url.is_empty()).then_some(Add),
            inputs: [
                url,
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ],
            field: 0,
            light: std::env::args().any(|a| a == "--light"),
            expanded: true,
            sorted: false,
            action: None,
            status: if cfg!(target_os = "linux") {
                "Connecting…"
            } else {
                "Coordinator unavailable"
            }
            .into(),
            width: 1180,
            online: false,
        }
    }
    fn visible(&self) -> Vec<&Job> {
        let filter = self.inputs[3].to_ascii_lowercase();
        let mut v: Vec<_> = self
            .q
            .jobs
            .iter()
            .filter(|j| j.category(self.category) && j.name.to_ascii_lowercase().contains(&filter))
            .collect();
        if self.sorted {
            v.sort_by_key(|j| j.name.to_ascii_lowercase())
        }
        v
    }
    fn send(&mut self, a: Action) {
        if self.tx.try_send(a).is_err() {
            self.status = "Coordinator unavailable or busy".into()
        }
    }
    fn hit(&mut self, h: Hit) {
        let id = self.selected;
        match h {
            Add => {
                self.mode = Some(Add);
                self.field = 0
            }
            Settings | Remove => self.mode = Some(h),
            Search => {
                self.mode = Some(Search);
                self.field = 3
            }
            Field(i) => self.field = i,
            Submit => self.send(Action::Add(
                self.inputs[0].clone(),
                self.inputs[2].clone(),
                self.inputs[1].clone(),
                self.inputs[4].clone(),
            )),
            Close => self.mode = None,
            Confirm => {
                self.send(Action::Remove(id));
                self.mode = None
            }
            Pause => self.send(Action::Pause(id)),
            Resume => self.send(Action::Resume(id)),
            First => self.send(Action::First(id)),
            PauseAll => self.send(Action::Pause(0)),
            ResumeAll => self.send(Action::Resume(0)),
            Limit => self.send(Action::Limit),
            Connections => self.send(Action::Connections),
            Theme => self.light = !self.light,
            Select(id) => {
                self.selected = id;
                self.mode = None
            }
            Filter(k) => {
                self.category = k;
                self.skip = 0;
                self.mode = None
            }
            Sort => self.sorted = !self.sorted,
            Details => self.expanded = !self.expanded,
            Folder =>
            {
                #[cfg(target_os = "linux")]
                if let Some(j) = self.q.jobs.iter().find(|j| j.id == id) {
                    let folder = j.folder.clone();
                    std::thread::spawn(move || {
                        if let Ok(root) = host::root() {
                            if host::directory(&root, &folder).is_ok() {
                                let _ = std::process::Command::new("xdg-open")
                                    .arg(root.parent().unwrap().join("Downloads").join(folder))
                                    .status();
                            }
                        }
                    });
                }
            }
        }
    }
}
impl App for Manager {
    fn take_window_action(&mut self) -> Option<WindowAction> {
        self.action.take()
    }
    fn update(&mut self, e: Event) -> bool {
        match e {
            Event::Tick => {
                let mut redraw = false;
                while let Ok((q, msg)) = self.rx.try_recv() {
                    let ok = msg != "Coordinator unavailable";
                    redraw |=
                        self.q != q || self.online != ok || (!msg.is_empty() && self.status != msg);
                    if msg == "Added" {
                        self.mode = None;
                        self.inputs = Default::default();
                        self.category = 0;
                        self.selected = q.next - 1;
                        self.skip = q.jobs.len().saturating_sub(1)
                    }
                    if !msg.is_empty() {
                        self.status = msg
                    } else if !self.online {
                        self.status = "Ready".into()
                    }
                    self.online = ok;
                    self.q = q;
                }
                return redraw;
            }
            Event::MouseDown { x, y, button: 0 } if y < 36 => {
                self.action = Some(match self.width - x {
                    0..=40 => WindowAction::Close,
                    41..=80 => WindowAction::MaximizeToggle,
                    81..=120 => WindowAction::Minimize,
                    _ => WindowAction::Drag,
                })
            }
            Event::Click { x, y } => {
                if let Some((_, h)) = self
                    .hits
                    .iter()
                    .rev()
                    .find(|(r, _)| r.contains(Point::new(x, y)))
                {
                    self.hit(*h)
                }
            }
            Event::MouseDown { x, y, button: 1 } => {
                if let Some((_, Select(id))) =
                    self.hits.iter().find(|(r, _)| r.contains(Point::new(x, y)))
                {
                    self.selected = *id;
                    self.mode = Some(Settings)
                }
            }
            Event::KeyPress {
                keycode: k,
                pressed: true,
                ctrl,
                ..
            } => {
                if k == 1 {
                    self.mode = None
                } else if k == 0x0f && self.mode == Some(Add) {
                    self.field = match self.field {
                        2 => 4,
                        4 => 0,
                        n => n + 1,
                    }
                } else if ctrl && k == 0x10 {
                    self.action = Some(WindowAction::Close)
                } else if ctrl && k == 0x2f && matches!(self.mode, Some(Add | Search)) {
                    #[cfg(target_os = "linux")]
                    {
                        use std::io::Read;
                        if let Ok(mut p) = std::process::Command::new("wl-paste")
                            .arg("-n")
                            .stdout(std::process::Stdio::piped())
                            .spawn()
                        {
                            let mut value = String::new();
                            let _ = p
                                .stdout
                                .take()
                                .unwrap()
                                .take(2049)
                                .read_to_string(&mut value);
                            let _ = p.wait();
                            if value.len() <= 2048 && !value.chars().any(char::is_control) {
                                self.inputs[self.field] = value
                            }
                        }
                    }
                } else if self.mode.is_none() {
                    match k {
                        0x21 if ctrl => self.hit(Search),
                        0x31 if ctrl => self.hit(Add),
                        0x53 if self.selected > 0 => self.hit(Remove),
                        0x4b | 0x4d => {
                            self.hit(Filter((self.category + if k == 0x4d { 1 } else { 5 }) % 6))
                        }
                        _ => return false,
                    }
                }
            }
            Event::Key(ch) if matches!(self.mode, Some(Add | Search)) => {
                if ch == '\n' {
                    self.hit(if self.mode == Some(Add) {
                        Submit
                    } else {
                        Close
                    })
                } else {
                    let v = &mut self.inputs[self.field];
                    if ch == '\x08' {
                        v.pop();
                    } else if ch.is_ascii() && !ch.is_control() && v.len() < 2048 {
                        v.push(ch)
                    }
                    self.skip = 0
                }
            }
            Event::Key('j' | 'k') if self.mode.is_none() => {
                let v = self.visible();
                let i = v.iter().position(|j| j.id == self.selected).unwrap_or(0);
                let n = if e == Event::Key('j') {
                    i + 1
                } else {
                    i.saturating_sub(1)
                };
                if let Some(j) = v.get(n) {
                    self.selected = j.id;
                    self.skip = n.saturating_sub(1)
                }
            }
            Event::Key('\n') if self.mode.is_none() => self.expanded = !self.expanded,
            Event::MouseWheel { delta, .. } => {
                self.skip = self.skip.saturating_add_signed(delta.signum() as isize)
            }
            _ => return false,
        }
        true
    }
    fn view(&mut self, c: &mut Canvas, _: &sunlight_ui::Theme) {
        let t = if self.light {
            sunlight_ui::Theme::sunlight_light()
        } else {
            sunlight_ui::Theme::sunlight_dark()
        };
        let (w, h) = (c.width as i32, c.height as i32);
        self.width = w;
        let bg = if self.light {
            t.bg
        } else {
            Color::rgb(19, 19, 24)
        };
        let panel = if self.light {
            t.panel
        } else {
            Color::rgb(31, 31, 37)
        };
        let line = if self.light {
            t.border
        } else {
            Color::rgb(62, 62, 70)
        };
        let amber = Color::rgb(255, 182, 32);
        let ink = Color::rgb(24, 18, 8);
        let fg = t.text;
        let dim = t.text_dim;
        let highlight = bg.mix(amber, 48);
        let mut hits = vec![];
        macro_rules! text {
            ($x:expr,$y:expr,$s:expr,$col:expr,$role:expr) => {{
                draw_text(c, $s, $x, $y, &TextStyle::new($role, $col));
            }};
            ($x:expr,$y:expr,$s:expr,$col:expr) => {
                text!($x, $y, $s, $col, UiRegular)
            };
        }
        macro_rules! button {
            ($x:expr,$y:expr,$w:expr,$label:expr,$hit:expr,$ok:expr,$icon:expr) => {{
                let r = rect($x, $y, $w, 32);
                let on = $ok;
                let primary = matches!($hit, Add | Submit) && on;
                let color = if primary {
                    ink
                } else if on {
                    fg
                } else {
                    t.text_muted
                };
                c.fill_rounded_rect(r, 6, if primary { amber } else { panel });
                c.stroke_rounded_rect(r, 6, 1, if primary { amber } else { line });
                let icon: Option<Icon> = $icon;
                if let Some(i) = icon {
                    c.draw_ui_symbol_centered(rect(r.x + 5, r.y, 22, 32), i, color)
                }
                text!(
                    r.x + if icon.is_some() { 30 } else { 10 },
                    r.y + 8,
                    $label,
                    color,
                    UiMedium
                );
                if on {
                    hits.push((r, $hit))
                }
            }};
        }
        c.fill_rect(rect(0, 0, w, h), bg);
        c.fill_rect(rect(0, 0, w, 36), panel);
        c.draw_ui_symbol_centered(rect(12, 0, 26, 36), Icon::Downloads, amber);
        text!(46, 7, "Sunlight Downloads", fg, UiTitle);
        for (i, s) in [Icon::Close, Icon::Maximize, Icon::Minimize]
            .into_iter()
            .enumerate()
        {
            c.draw_ui_symbol_centered(rect(w - 40 * (i as i32 + 1), 0, 40, 36), s, fg)
        }
        let ids: Vec<_> = self.visible().iter().map(|j| j.id).collect();
        if !ids.contains(&self.selected) && self.mode != Some(Remove) {
            self.selected = ids.first().copied().unwrap_or(0)
        }
        let sel = self.q.jobs.iter().find(|j| j.id == self.selected);
        let compact = w < 800;
        if w < 620 {
            let step = (w - 8) / 6;
            for (i, (hit, icon, ok)) in [
                (Add, Icon::Plus, self.online),
                (Pause, Icon::Pause, sel.is_some_and(Job::pause)),
                (Resume, Icon::Play, sel.is_some_and(Job::resume)),
                (Remove, Icon::Close, sel.is_some()),
                (Search, Icon::Search, true),
                (Settings, Icon::MoreHorizontal, true),
            ]
            .into_iter()
            .enumerate()
            {
                let r = rect(6 + step * i as i32, 48, step - 5, 32);
                c.fill_rounded_rect(r, 5, if hit == Add { amber } else { panel });
                c.draw_ui_symbol_centered(
                    r,
                    icon,
                    if !ok {
                        t.text_muted
                    } else if hit == Add {
                        ink
                    } else {
                        fg
                    },
                );
                if ok {
                    hits.push((r, hit))
                }
            }
        } else {
            let a = if compact { 80 } else { 148 };
            button!(
                14,
                48,
                a,
                if compact { "Add" } else { "Add download" },
                Add,
                self.online,
                Some(Icon::Plus)
            );
            button!(
                a + 24,
                48,
                88,
                "Pause",
                Pause,
                sel.is_some_and(Job::pause),
                Some(Icon::Pause)
            );
            button!(
                a + 122,
                48,
                98,
                "Resume",
                Resume,
                sel.is_some_and(Job::resume),
                Some(Icon::Play)
            );
            button!(
                a + 230,
                48,
                98,
                "Remove",
                Remove,
                sel.is_some_and(|j| !matches!(j.state, Finalizing | Cancelling)),
                Some(Icon::Close)
            );
            let sx = (w - 440).max(a + 340);
            let sw = w - 126 - sx;
            if sw > 30 {
                button!(
                    sx,
                    48,
                    sw,
                    &fit(
                        if self.inputs[3].is_empty() {
                            "Search downloads…"
                        } else {
                            &self.inputs[3]
                        },
                        sw - 36
                    ),
                    Search,
                    true,
                    Some(Icon::Search)
                );
                if self.mode == Some(Search) {
                    c.stroke_rounded_rect(rect(sx, 48, sw, 32), 6, 1, amber)
                }
            }
            button!(
                w - 112,
                48,
                98,
                "Settings",
                Settings,
                true,
                Some(Icon::MoreHorizontal)
            );
        }
        c.hline(0, 92, w as u32, line);
        let side = if compact { 56 } else { 194 };
        c.vline(side, 93, (h - 123).max(0) as u32, line);
        for (i, (name, icon)) in [
            ("All downloads", Icon::Documents),
            ("Active", Icon::Downloads),
            ("Queued", Icon::Pause),
            ("Completed", Icon::Folder),
            ("Failed", Icon::Close),
            ("Scheduled", Icon::MoreHorizontal),
        ]
        .iter()
        .enumerate()
        {
            let y = 106 + i as i32 * 41;
            let r = rect(7, y, side - 14, 36);
            let active = self.category == i;
            if active {
                c.fill_rounded_rect(r, 6, highlight);
                c.stroke_rounded_rect(r, 6, 1, amber)
            }
            c.draw_ui_symbol_centered(rect(12, y, 26, 36), *icon, if active { amber } else { fg });
            if !compact {
                text!(46, y + 10, name, fg)
            }
            let n = self.q.jobs.iter().filter(|j| j.category(i)).count();
            text!(
                side - if compact { 17 } else { 34 },
                y + 10,
                &n.to_string(),
                dim
            );
            hits.push((r, Filter(i)));
        }
        if !compact && h > 450 {
            text!(
                18,
                h - 70,
                if self.online {
                    "Sunlight Fetch  •  Ready"
                } else {
                    "Offline"
                },
                if self.online { t.ok } else { t.danger },
                UiMedium
            )
        }
        let x = side + 16;
        let width = w - x - 14;
        let speed = self.q.jobs.iter().map(|j| j.speed).sum::<u64>();
        text!(x, 105, "Downloads", fg, UiTitle);
        if w < 620 && self.mode == Some(Search) {
            text!(
                x + 124,
                109,
                &fit(&format!("Find: {}", self.inputs[3]), width - 130),
                fg
            )
        } else if speed > 0 {
            text!(x + 140, 109, &format!("{}/s", size(speed)), amber, UiBold)
        }
        let wide = width >= 710;
        let status = x + width * if wide { 29 } else { 36 } / 100;
        let progress = x + width * if wide { 46 } else { 61 } / 100;
        let rate = x + width * 66 / 100;
        let eta = x + width * 77 / 100;
        let bytes = x + width * 84 / 100;
        c.fill_rect(rect(side + 1, 140, w - side, 32), panel);
        text!(
            x,
            148,
            if self.sorted { "File   A–Z" } else { "File" },
            fg,
            UiMedium
        );
        hits.push((rect(x, 140, 110, 32), Sort));
        text!(status, 148, "Status", fg);
        text!(progress, 148, "Progress", fg);
        if wide {
            text!(rate, 148, "Speed", fg);
            text!(eta, 148, "Left", fg);
            text!(bytes, 148, "Size", fg)
        }
        let bottom = h - 38;
        let detail = if sel.is_some() && h > 360 {
            if self.expanded {
                (bottom - 320).max(222).max(h / 2)
            } else {
                bottom - 48
            }
        } else {
            bottom
        };
        let rows = ((detail - 177) / 38).max(1) as usize;
        self.skip = self.skip.min(ids.len().saturating_sub(rows));
        if ids.is_empty() {
            text!(
                x,
                198,
                if self.category == 5 {
                    "Scheduling is unavailable"
                } else {
                    "No downloads in this view"
                },
                dim
            )
        }
        for (i, j) in self.visible().iter().skip(self.skip).take(rows).enumerate() {
            let y = 172 + 38 * i as i32;
            let r = rect(side + 1, y, w - side, 38);
            hits.push((r, Select(j.id)));
            if j.id == self.selected {
                c.fill_rect(r, highlight)
            }
            c.hline(side + 1, y + 37, (w - side).max(0) as u32, line);
            c.draw_ui_symbol_centered(rect(x, y, 20, 38), Icon::File, fg);
            text!(x + 28, y + 11, &fit(&j.name, status - x - 34), fg, UiMedium);
            text!(
                status,
                y + 11,
                &format!("{:?}", j.state),
                match j.state {
                    Failed => t.danger,
                    Completed => t.ok,
                    Downloading => amber,
                    _ => fg,
                }
            );
            let bw = if wide { rate } else { w } - progress - 58;
            if let Some(n) = j.total {
                bar(c, rect(progress, y + 14, bw, 10), j.bytes(), n, line, amber);
                text!(
                    progress + bw + 7,
                    y + 11,
                    &format!(
                        "{:.0}%",
                        if n > 0 {
                            100. * j.bytes() as f64 / n as f64
                        } else {
                            100.
                        }
                    ),
                    fg
                )
            } else {
                text!(progress, y + 11, &format!("{} / ?", size(j.bytes())), dim)
            }
            if wide {
                text!(
                    rate,
                    y + 11,
                    &if j.speed > 0 {
                        format!("{}/s", size(j.speed))
                    } else {
                        "—".into()
                    },
                    fg
                );
                text!(
                    eta,
                    y + 11,
                    &if j.speed > 0 && j.total.is_some() {
                        format!(
                            "{}s",
                            j.total.unwrap().saturating_sub(j.bytes()).div_ceil(j.speed)
                        )
                    } else {
                        "—".into()
                    },
                    fg
                );
                text!(
                    bytes,
                    y + 11,
                    &format!(
                        "{} / {}",
                        size(j.bytes()),
                        j.total.map(size).unwrap_or("?".into())
                    ),
                    fg,
                    UiSmall
                )
            }
        }
        if let Some(j) = sel.filter(|_| detail < bottom) {
            let y = detail;
            let r = rect(x - 9, y, width + 16, bottom - y);
            c.fill_rounded_rect(r, 8, panel);
            c.stroke_rounded_rect(r, 8, 1, line);
            hits.push((rect(x, y, width, 46), Details));
            c.draw_ui_symbol_centered(rect(x, y, 28, 46), Icon::File, fg);
            text!(x + 34, y + 12, &fit(&j.name, width - 130), fg, UiTitle);
            text!(
                w - 80,
                y + 14,
                if self.expanded { "Collapse" } else { "Details" },
                dim
            );
            if self.expanded && bottom - y >= 120 {
                let host = j.url.split('/').nth(2).unwrap_or("");
                let ext = j.name.rsplit_once('.').map_or("File", |p| p.1);
                text!(x+10,y+44,&fit(&format!("{ext}   •   From {host}   •   ~/Downloads/{}   •   {} received   •   {} left",j.folder,size(j.bytes()),j.total.map(|n|size(n.saturating_sub(j.bytes()))).unwrap_or("?".into())),width-20),dim);
                c.hline(x, y + 72, width.max(0) as u32, line);
                text!(
                    x + 10,
                    y + 84,
                    &format!("Connection activity  ({})", j.active),
                    fg,
                    UiBold
                );
                let mid = x + width / 2;
                text!(mid + 14, y + 84, "Transfer speed", fg, UiBold);
                let floor = bottom - 48;
                let top = y + if bottom - y > 262 { 150 } else { 114 };
                if bottom - y > 262 {
                    if let Some(total) = j.total {
                        let lane = total / j.count as u64;
                        let map_width = width - 135;
                        text!(x + 10, y + 111, "Range map", dim, UiSmall);
                        for (i, done) in j.parts.iter().enumerate() {
                            let span = if i + 1 == j.count {
                                total - lane * i as u64
                            } else {
                                lane
                            };
                            let cell = map_width / j.count as i32;
                            bar(
                                c,
                                rect(x + 92 + i as i32 * cell, y + 113, cell - 4, 10),
                                *done,
                                span,
                                line,
                                amber,
                            );
                        }
                        text!(
                            w - 58,
                            y + 110,
                            &format!("{:.0}%", 100. * j.bytes() as f64 / total.max(1) as f64),
                            fg,
                            UiSmall
                        );
                    }
                }
                if floor > top {
                    let dy = (floor - top) / j.count as i32;
                    for (i, v) in j.parts.iter().enumerate() {
                        let row = top + i as i32 * dy;
                        let n = j.total.unwrap_or(0);
                        let step = n / j.count as u64;
                        let len = if i + 1 == j.count {
                            n - step * i as u64
                        } else {
                            step
                        };
                        if dy > 13 {
                            text!(x + 10, row, &format!("#{}", i + 1), dim, UiSmall);
                            text!(mid - 80, row, &size(*v), fg, UiSmall)
                        }
                        bar(
                            c,
                            rect(x + 44, row + 3, mid - x - 135, dy.clamp(2, 8)),
                            *v,
                            len,
                            line,
                            amber,
                        )
                    }
                    let gx = mid + 16;
                    let gw = w - gx - 22;
                    let gh = floor - top;
                    for k in 0..=4 {
                        c.hline(gx, top + k * gh / 4, gw.max(0) as u32, line)
                    }
                    for k in 0..=8 {
                        c.vline(gx + k * gw / 8, top, gh as u32, line)
                    }
                    let peak = *j.history.iter().max().unwrap_or(&0);
                    if peak > 0 && gw > 0 {
                        if width > 530 {
                            text!(
                                w - 135,
                                y + 85,
                                &format!("{}/s peak", size(peak)),
                                dim,
                                UiSmall
                            );
                        }
                        for dx in 0..gw {
                            let p = dx as f64 / gw as f64 * (j.history.len() - 1) as f64;
                            let i = p as usize;
                            let value = j.history[i] as f64 * (1. - p.fract())
                                + j.history[(i + 1).min(j.history.len() - 1)] as f64 * p.fract();
                            let ht = (value / peak as f64 * gh as f64) as i32;
                            c.vline(gx + dx, floor - ht, ht as u32, panel.mix(amber, 40));
                            c.vline(gx + dx, floor - ht, 2, amber);
                        }
                    } else {
                        text!(gx + 12, top + 8, "No speed samples", dim)
                    }
                }
                if bottom - y > 158 {
                    text!(
                        x + 10,
                        bottom - 30,
                        &fit(
                            if !j.error.is_empty() {
                                &j.error
                            } else if j.state == Completed {
                                "Published"
                            } else if j.tag.is_some() {
                                "Resume supported"
                            } else {
                                "No validated resume point"
                            },
                            width - 165
                        ),
                        if j.error.is_empty() { dim } else { t.danger }
                    );
                    button!(
                        w - 151,
                        bottom - 38,
                        128,
                        "Open folder",
                        Folder,
                        true,
                        Some(Icon::Folder)
                    );
                }
            }
        }
        c.hline(0, h - 30, w as u32, line);
        text!(
            14,
            h - 23,
            &format!(
                "{} downloads   •   {} active",
                self.q.jobs.len(),
                self.q.jobs.iter().filter(|j| j.busy()).count()
            ),
            fg
        );
        let sx = (side + 70).max(204);
        text!(sx, h - 23, &fit(&self.status, w - sx - 12), dim);
        if let Some(mode @ (Add | Settings | Remove)) = self.mode {
            hits.clear();
            let mw = (w - 24).clamp(280, 510);
            let mx = (w - mw) / 2;
            let mh = if mode == Add { 368 } else { 308 };
            let my = ((h - mh) / 2).max(36);
            let r = rect(mx, my, mw, mh);
            c.fill_rounded_rect(r, 10, panel);
            c.stroke_rounded_rect(r, 10, 1, line);
            let x = mx + 20;
            let y = my + 20;
            text!(
                x,
                y,
                match mode {
                    Add => "Add download",
                    Remove => "Remove transfer?",
                    _ => "Settings & queue",
                },
                fg,
                UiTitle
            );
            button!(mx + mw - 100, y - 4, 80, "Close", Close, true, None);
            match mode {
                Add => {
                    for (i, label) in [
                        "Public URL   •   no credentials or queries",
                        "Filename   •   blank uses URL name",
                        "Downloads subfolder   •   optional",
                        "Expected SHA-256   •   optional",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let top = y + 38 + i as i32 * 60;
                        let i = if i == 3 { 4 } else { i };
                        text!(x, top, label, dim, UiSmall);
                        let r = rect(x, top + 17, mw - 40, 32);
                        c.fill_rounded_rect(r, 5, bg);
                        c.stroke_rounded_rect(r, 5, 1, if self.field == i { amber } else { line });
                        text!(x + 9, top + 25, &fit(&self.inputs[i], mw - 60), fg);
                        hits.push((r, Field(i)));
                    }
                    button!(
                        x,
                        y + 292,
                        130,
                        "Start download",
                        Submit,
                        self.online && !self.inputs[0].is_empty(),
                        None
                    );
                }
                Remove => {
                    text!(
                        x,
                        y + 43,
                        &fit(sel.map_or("", |j| j.name.as_str()), mw - 40),
                        fg,
                        UiBold
                    );
                    text!(
                        x,
                        y + 69,
                        "Cancel transfer and delete its partial file?",
                        fg
                    );
                    text!(x, y + 96, "Completed files are kept.", dim);
                    button!(x, y + 152, 112, "Remove", Confirm, true, None);
                }
                _ => {
                    button!(
                        x,
                        y + 48,
                        200,
                        &format!("Simultaneous jobs: {}", self.q.limit),
                        Limit,
                        true,
                        None
                    );
                    button!(
                        x + 202,
                        y + 48,
                        190,
                        &format!("New connections: {}", self.q.connections),
                        Connections,
                        true,
                        None
                    );
                    button!(x, y + 94, 200, "Pause all eligible", PauseAll, true, None);
                    button!(x + 202, y + 94, 190, "Resume paused", ResumeAll, true, None);
                    button!(
                        x,
                        y + 140,
                        200,
                        "Move to front",
                        First,
                        sel.is_some_and(|j| j.state == Queued),
                        None
                    );
                    button!(
                        x + 202,
                        y + 140,
                        190,
                        if self.light {
                            "Dark theme"
                        } else {
                            "Light theme"
                        },
                        Theme,
                        true,
                        None
                    );
                    text!(
                        x,
                        y + 204,
                        "J / K   Select     •     Enter   Details     •     Ctrl+F   Search",
                        dim
                    );
                    text!(
                        x,
                        y + 233,
                        "Ctrl+N   Add     •     Ctrl+Q   Close     •     Esc   Dismiss",
                        dim
                    );
                }
            }
        }
        self.hits = hits;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn review_requires_explicit_submission() {
        let (tx, rx) = std::sync::mpsc::sync_channel(2);
        let (state, updates) = std::sync::mpsc::channel();
        let mut app = Manager::new(
            tx,
            updates,
            "http://127.0.0.1:18761/Ocean-survey.bin".into(),
        );
        state.send((Queue::default(), String::new())).unwrap();
        app.update(Event::Tick);
        for (w, h) in [(1180, 736), (800, 600), (478, 700)] {
            let mut pixels = vec![0; w * h];
            let mut canvas = Canvas::new(&mut pixels, w as u32, w as u32, h as u32);
            app.view(&mut canvas, &sunlight_ui::Theme::sunlight_dark());
            assert!(rx.try_recv().is_err());
            assert!(app.hits.iter().any(|(_, h)| *h == Submit));
            app.hit(Theme);
        }
        app.update(Event::Key('\n'));
        assert!(
            matches!(rx.try_recv(),Ok(Action::Add(_,folder,name,_)) if folder.is_empty()&&name.is_empty())
        );
    }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn review_to_background_worker() {
    use std::{
        fs,
        net::TcpListener,
        thread,
        time::{Duration, Instant},
    };
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("private");
    fs::create_dir(&root).unwrap();
    fs::create_dir_all(temp.path().join("Downloads/Reports")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/test.bin", listener.local_addr().unwrap());
    thread::spawn(move || host::fixture::serve(listener, 60));
    let state = root.clone();
    let worker = thread::spawn(move || host::serve(state).unwrap());
    let deadline = Instant::now() + Duration::from_secs(12);
    while !root.join("control").exists() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
    let (tx, rx) = host::client(root.clone());
    let mut app = Manager::new(tx, rx, url);
    let mut pixels = vec![0; 1180 * 736];
    let mut canvas = Canvas::new(&mut pixels, 1180, 1180, 736);
    let theme = sunlight_ui::Theme::sunlight_dark();
    let mut click = |app: &mut Manager, hit: Hit| {
        app.view(&mut canvas, &theme);
        let r = app.hits.iter().find(|(_, h)| *h == hit).unwrap().0;
        app.update(Event::click(r.x + 2, r.y + 2));
    };
    let poll = |app: &mut Manager, ready: fn(&Manager) -> bool| {
        while !ready(app) {
            assert!(Instant::now() < deadline, "{}", app.status);
            thread::sleep(Duration::from_millis(25));
            app.update(Event::Tick);
        }
    };
    poll(&mut app, |a| a.online);
    assert!(app.q.jobs.is_empty());
    click(&mut app, Field(2));
    for c in "Reports".chars() {
        app.update(Event::Key(c));
    }
    click(&mut app, Submit);
    poll(&mut app, |a| {
        a.q.jobs
            .first()
            .is_some_and(|j| j.state == Downloading && j.bytes() > 0)
    });
    click(&mut app, Filter(1));
    assert_eq!(app.visible().len(), 1);
    click(&mut app, Pause);
    poll(&mut app, |a| a.q.jobs[0].state == Paused);
    assert!(app.visible().is_empty());
    click(&mut app, Filter(0));
    click(&mut app, Resume);
    poll(&mut app, |a| a.q.jobs[0].state == Downloading);
    drop(app);
    let path = temp.path().join("Downloads/Reports/test.bin");
    while !path.exists() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(50));
    }
    let bytes = fs::read(path).unwrap();
    assert_eq!(bytes.len(), 524293);
    assert!(bytes
        .iter()
        .enumerate()
        .all(|(i, b)| *b == host::fixture::byte(i)));
    worker.join().unwrap();
}
