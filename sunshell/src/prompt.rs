use alloc::string::{String, ToString};
use core::fmt::Write;
use sunlight_tui::width::{cells, prefix};

pub const THEMES: [&str; 6] = [
    "classic", "sunrise", "midnight", "minimal", "compact", "plain",
];
pub const SEGMENTS: [&str; 10] = [
    "logo",
    "user",
    "host",
    "cwd",
    "status",
    "duration",
    "time",
    "git",
    "privilege",
    "input",
];

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Theme {
    #[default]
    Classic,
    Sunrise,
    Midnight,
    Minimal,
    Compact,
    Plain,
}

#[derive(Clone, Copy)]
pub struct Config {
    pub theme: Theme,
    pub threshold: u64,
    enabled: u16,
    disabled: u16,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: Theme::Classic,
            threshold: 1000,
            enabled: 0,
            disabled: 0,
        }
    }
}

impl Config {
    pub fn preference(self) -> String {
        alloc::format!(
            "{} {} {} {}\n",
            THEMES[self.theme as usize],
            self.threshold,
            self.enabled,
            self.disabled
        )
    }

    pub fn from_preference(text: &str) -> Option<Self> {
        let mut fields = text.split_whitespace();
        let mut config = Self::default();
        config.configure(&["set", fields.next()?])?;
        config.threshold = fields.next()?.parse().ok()?;
        config.enabled = fields.next()?.parse().ok()?;
        config.disabled = fields.next()?.parse().ok()?;
        (fields.next().is_none()
            && config.enabled & config.disabled == 0
            && (config.enabled | config.disabled) < (1 << SEGMENTS.len()))
        .then_some(config)
    }

    pub fn active(self, name: &str) -> bool {
        let Some(index) = SEGMENTS.iter().position(|segment| *segment == name) else {
            return false;
        };
        let default = match self.theme {
            Theme::Classic => false,
            Theme::Plain => matches!(name, "user" | "host" | "cwd" | "input"),
            Theme::Minimal => matches!(name, "cwd" | "status" | "input"),
            _ => !matches!(name, "git" | "privilege"),
        };
        self.theme != Theme::Classic
            && (default || self.enabled & (1 << index) != 0)
            && self.disabled & (1 << index) == 0
    }

    pub fn configure(&mut self, args: &[&str]) -> Option<String> {
        let mut output = String::new();
        match args {
            [] => {
                let _ = write!(
                    output,
                    "{} threshold={}ms",
                    THEMES[self.theme as usize], self.threshold
                );
                for segment in SEGMENTS {
                    if self.active(segment) {
                        let _ = write!(output, " {segment}");
                    }
                }
                output.push('\n');
            }
            ["list"] => {
                output = THEMES.join(" ");
                output.push('\n');
            }
            ["reset"] => *self = Self::default(),
            ["set", name] => {
                self.theme = match *name {
                    "classic" => Theme::Classic,
                    "sunrise" => Theme::Sunrise,
                    "midnight" => Theme::Midnight,
                    "minimal" => Theme::Minimal,
                    "compact" => Theme::Compact,
                    "plain" => Theme::Plain,
                    _ => return None,
                }
            }
            ["threshold", ms] => self.threshold = ms.parse().ok()?,
            ["segment", name, state] => {
                let mask = 1 << SEGMENTS.iter().position(|segment| segment == name)?;
                match *state {
                    "on" => {
                        self.enabled |= mask;
                        self.disabled &= !mask;
                    }
                    "off" => {
                        self.disabled |= mask;
                        self.enabled &= !mask;
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
        Some(output)
    }
}

fn clean(value: &str, limit: usize) -> String {
    value.chars().take(limit).map(|ch| if ch.is_control() || matches!(ch,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{061c}'|'\u{200e}'|'\u{200f}') {'?'} else {ch}).collect()
}

pub fn directory(cwd: &str, home: &str, width: usize) -> String {
    let home = home.trim_end_matches('/');
    let path = if !home.is_empty()
        && home.starts_with('/')
        && (cwd == home
            || cwd
                .strip_prefix(home)
                .is_some_and(|tail| tail.starts_with('/')))
    {
        alloc::format!("~{}", &cwd[home.len()..])
    } else {
        String::from(cwd)
    };
    let path = clean(&path, path.len());
    if cells(&path) <= width {
        return path;
    }
    let leaf = path.rsplit('/').next().unwrap_or("");
    let start = if path.starts_with('~') { "~/" } else { "/" };
    let first = path[start.len()..].split('/').next().unwrap_or("");
    let full = alloc::format!("{start}{first}/.../{leaf}");
    if cells(&full) <= width {
        return full;
    }
    let short = alloc::format!("{start}.../{leaf}");
    if cells(&short) <= width {
        return short;
    }
    if width <= 3 {
        return String::from(prefix(leaf, width));
    }
    alloc::format!("{}...", prefix(leaf, width - 3))
}

pub fn branch(head: &[u8]) -> Option<&str> {
    let name = core::str::from_utf8(head)
        .ok()?
        .strip_suffix('\n')?
        .strip_prefix("ref: refs/heads/")?;
    (!name.is_empty()
        && name.len() <= 128
        && !name.chars().any(|ch| ch.is_control() || ch.is_whitespace()))
    .then_some(name)
}

#[derive(Default)]
pub struct Snapshot<'a> {
    pub user: &'a str,
    pub host: &'a str,
    pub cwd: &'a str,
    pub home: &'a str,
    pub status: Option<i32>,
    pub elapsed_ms: Option<u64>,
    pub time: Option<(u8, u8)>,
    pub git: Option<&'a str>,
    pub privileged: bool,
}

impl Snapshot<'_> {
    pub fn render(&self, config: Config, width: usize, mono: bool) -> String {
        if config.theme == Theme::Classic {
            let path = if self.cwd == self.home && self.cwd != "/" {
                "~"
            } else {
                self.cwd
            };
            return alloc::format!("{}@sunlight:{}$ ", clean(self.user, 32), clean(path, 96));
        }
        let mut result = String::from(if mono || config.theme == Theme::Plain {
            "p"
        } else {
            match config.theme {
                Theme::Sunrise => "s",
                Theme::Compact => "c",
                Theme::Midnight => "m",
                _ => "l",
            }
        });
        let mut segment = |key: char, value: &str| {
            if !value.is_empty() {
                result.push('\t');
                result.push(key);
                result.push_str(value);
            }
        };
        if config.active("logo") {
            segment('a', "*")
        }
        let mut identity = String::new();
        if config.active("user") {
            identity = clean(self.user, 16)
        }
        if config.active("host") && !self.host.is_empty() {
            if !identity.is_empty() {
                identity.push('@')
            }
            identity.push_str(&clean(self.host, 20));
        }
        segment('u', &identity);
        if config.active("privilege") && self.privileged {
            segment('r', "#")
        }
        if config.active("cwd") {
            segment('d', &directory(self.cwd, self.home, width))
        }
        if config.active("git") {
            if let Some(name) = self.git {
                segment('g', &clean(name, 18))
            }
        }
        if config.active("status") {
            match self.status {
                Some(0) => segment('k', "+"),
                Some(code) => segment('e', &alloc::format!("!{code}")),
                None => {}
            }
        }
        if config.active("duration") {
            if let Some(ms) = self.elapsed_ms.filter(|ms| *ms > config.threshold) {
                segment('b', &alloc::format!("{ms}ms"));
            }
        }
        if config.active("time") {
            if let Some((hour, minute)) = self.time {
                segment('t', &alloc::format!("{hour:02}:{minute:02}"))
            }
        }
        if config.active("input") {
            segment('i', ">")
        }
        result
    }
}

pub fn plain(frame: &str) -> String {
    frame
        .split('\t')
        .skip(1)
        .filter_map(|field| field.get(1..))
        .collect::<alloc::vec::Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_boundaries() {
        assert_eq!(directory("/", "/", 12), "/");
        assert_eq!(directory("/home/me/a b", "/home/me", 10), "~/a b");
        assert_eq!(directory("/home/me2", "/home/me", 10), "/home/me2");
        assert_eq!(directory("/one/two/three/四", "", 12), "/one/.../四");
        for width in 0..30 {
            assert!(cells(&directory("/abc/世界/defghijklmnop", "", width)) <= width);
        }
    }
    #[test]
    fn data_cannot_end_frame() {
        let snapshot = Snapshot {
            cwd: "/a\x1b]9001;\x07\t\u{9c}",
            user: "\r",
            ..Default::default()
        };
        for theme in [Theme::Classic, Theme::Sunrise] {
            let frame = snapshot.render(
                Config {
                    theme,
                    ..Default::default()
                },
                30,
                false,
            );
            assert!(!frame.chars().any(|ch| ch.is_control() && ch != '\t'));
            assert!(!frame.contains(";\t"));
        }
    }
    #[test]
    fn thresholds_and_overrides() {
        let mut config = Config::default();
        config.configure(&["set", "sunrise"]).unwrap();
        let snapshot = Snapshot {
            status: Some(130),
            elapsed_ms: Some(1000),
            ..Default::default()
        };
        assert!(!snapshot.render(config, 10, false).contains("ms"));
        config.configure(&["threshold", "999"]).unwrap();
        assert!(snapshot.render(config, 10, false).contains("!130\tb1000ms"));
        config.configure(&["segment", "status", "off"]).unwrap();
        assert!(!snapshot.render(config, 10, false).contains("!130"));
        assert!(config.configure(&["set", "bad"]).is_none());
        assert_eq!(config.theme, Theme::Sunrise);
        let saved = config.preference();
        let restored = Config::from_preference(&saved).unwrap();
        assert_eq!(restored.preference(), saved);
        assert!(Config::from_preference("classic 1000 2 2").is_none());
    }
    #[test]
    fn ordinary_heads_only() {
        assert_eq!(branch(b"ref: refs/heads/topic/one\n"), Some("topic/one"));
        for head in [
            b"deadbeef\n".as_slice(),
            b"ref: refs/tags/test\n",
            b"ref: refs/heads/truncated",
            b"ref: refs/heads/a\nb\n",
        ] {
            assert_eq!(branch(head), None);
        }
    }
}

/// Convert the shell's segment frame to printable stream output.
pub fn stream(frame: &str) -> String {
    if !frame.contains('\t') {
        return frame.into();
    }
    if frame.starts_with("p\t") {
        return alloc::format!("{} ", plain(frame));
    }
    let mut output = String::new();
    for field in frame.split('\t').skip(1) {
        let Some(value) = field.get(1..) else {
            continue;
        };
        let color = match field.as_bytes()[0] {
            b'e' | b'r' => "31",
            b'k' => "32",
            b'u' => "36",
            b'a' | b'i' | b'd' => "1;33",
            _ => "0",
        };
        let _ = write!(output, "\x1b[{color}m{value}\x1b[0m ");
    }
    output
}

/// Format a stream prompt and report the editable row's column, excluding SGR.
pub fn layout(
    frame: &str,
    columns: usize,
    symbols: bool,
    rgb: bool,
    indexed: bool,
) -> (String, usize) {
    layout_with_palette(frame, columns, symbols, rgb, indexed, &Palette::default())
}

mod palette;
pub use palette::{Palette, TerminalPalette};

pub fn layout_with_palette(
    frame: &str,
    columns: usize,
    symbols: bool,
    rgb: bool,
    indexed: bool,
    palette: &Palette,
) -> (String, usize) {
    use sunlight_tui::icons::{Icon, MaterialV1, SymbolProfile};
    let budget = if columns == 0 {
        80
    } else {
        columns.saturating_sub(2)
    };
    let mark = |icon: Icon| {
        if symbols {
            MaterialV1.symbol(icon).unwrap().glyph
        } else {
            icon.ascii().chars().next().unwrap()
        }
    };
    let fallback = || {
        let v = if frame.contains('\t') {
            plain(frame)
        } else {
            frame.into()
        };
        let mut v = String::from(prefix(
            v.trim_end_matches([' ', '>']),
            budget.saturating_sub(3),
        ));
        if !v.is_empty() {
            v.push(' ')
        }
        v.push_str("> ");
        (v.clone(), cells(&v))
    };
    if !frame.starts_with("s\t") && !frame.starts_with("c\t") {
        let width = if frame.contains('\t') {
            cells(&plain(frame)) + 1
        } else {
            cells(frame)
        };
        return if width <= budget {
            (stream(frame), width)
        } else {
            fallback()
        };
    }
    let mut out = String::new();
    let mut used = 0;
    let mut last = None;
    let color = |index: usize, bg: bool| {
        let slot = if bg {
            palette.backgrounds[index]
        } else {
            palette.separators[index]
        };
        slot.sgr(bg, rgb, indexed)
    };
    let fg = palette.segment.sgr(false, rgb, indexed);
    let arrow = mark(Icon::PowerlineRight);
    let mut input = false;
    let sun = mark(Icon::Sunlight).to_string();
    for field in frame.split('\t').skip(1) {
        let Some(mut value) = field.get(1..) else {
            continue;
        };
        let key = field.as_bytes()[0];
        let index = match key {
            b'i' => {
                input = true;
                continue;
            }
            b'a' => {
                value = &sun;
                0
            }
            b'u' => 1,
            b'd' => 2,
            _ => {
                if let Some(prev) = last.take() {
                    let _ = write!(out, "\x1b[0;{}m{arrow}\x1b[0m", color(prev, false));
                }
                if used + cells(value) + 4 <= budget {
                    let style = match key {
                        b'e' | b'r' => palette.error,
                        b'k' => palette.success,
                        b't' => palette.clock,
                        _ => palette.dim,
                    }
                    .sgr(false, rgb, indexed);
                    let _ = write!(out, " \x1b[{style}m{value}\x1b[0m");
                    used += 1 + cells(value);
                }
                continue;
            }
        };
        let room = budget.saturating_sub(used + 6);
        if room == 0 {
            return fallback();
        }
        value = prefix(value, room);
        if let Some(prev) = last {
            let _ = write!(
                out,
                "\x1b[{};{}m{arrow}",
                color(prev, false),
                color(index, true)
            );
        }
        let _ = write!(out, "\x1b[{fg};{}m {value} ", color(index, true));
        used += cells(value) + 3;
        last = Some(index);
    }
    if let Some(prev) = last {
        let _ = write!(out, "\x1b[0;{}m{arrow}\x1b[0m", color(prev, false));
    }
    if frame.starts_with('s') {
        out.push_str("\r\n");
        used = 0
    }
    if input {
        if used > 0 {
            out.push(' ');
            used += 1
        }
        let _ = write!(
            out,
            "\x1b[1;{}m>\x1b[0m ",
            palette.cursor.sgr(false, rgb, indexed)
        );
        used += 2
    }
    (out, used)
}

#[test]
fn sunrise_columns() {
    let start = std::time::Instant::now();
    for _ in 0..100 {
        let mut config = Config::default();
        for theme in THEMES {
            config.configure(&["set", theme]).unwrap();
            let frame = Snapshot {
                user: "alice",
                host: "host",
                cwd: "/long/四/e\u{301}",
                status: Some(130),
                ..Default::default()
            }
            .render(config, 28, false);
            for cols in [6, 12, 24, 40, 80, 132] {
                let (s, n) = layout(&frame, cols, true, true, false);
                let mut visible = String::new();
                let mut escape = false;
                for c in s.rsplit('\n').next().unwrap().chars() {
                    if c == '\x1b' {
                        escape = true
                    }
                    if !escape {
                        visible.push(c)
                    }
                    if c == 'm' {
                        escape = false
                    }
                }
                assert_eq!(cells(&visible), n, "{s:?}");
                assert!(n < cols);
                if theme == "plain" {
                    assert!(!s.contains('\x1b'))
                }
                if theme == "sunrise" && cols >= 80 {
                    assert_eq!(n, 2);
                    assert!(s.contains("48;2;255"))
                }
                assert!(layout(&frame, cols, false, false, true)
                    .0
                    .chars()
                    .all(|c| !(0xe000..=0xf8ff).contains(&(c as u32))));
            }
        }
    }
    std::println!("100 style sweeps with width checks {:?}", start.elapsed());
}

#[test]
fn sunrise_generation() {
    let mut config = Config::default();
    config.configure(&["set", "sunrise"]).unwrap();
    let snapshot = Snapshot {
        user: "alice",
        host: "sunlight",
        cwd: "/home/alice/projects",
        home: "/home/alice",
        status: Some(0),
        time: Some((10, 20)),
        ..Default::default()
    };
    let start = std::time::Instant::now();
    for _ in 0..10000 {
        let frame = snapshot.render(config, 28, false);
        let (output, n) = layout(&frame, 100, true, true, false);
        assert_eq!(n, 2);
        core::hint::black_box(output);
    }
    std::println!(
        "10000 Sunrise generations, snapshot to stream {:?}",
        start.elapsed()
    );
}
