use super::*;
use sunlight_icons::Symbol;
use sunlight_ui_chronos::{bundles, Scale, Session};

#[derive(Clone, Copy)]
pub enum Launch {
    Pty,
    Dos(fn() -> Option<Session>),
}

#[derive(Clone, Copy)]
pub struct Profile {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: Symbol,
    pub launch: Launch,
}
pub const PROFILES: [Profile; 3] = [
    Profile {
        id: "shell",
        name: "Sunlight Shell",
        icon: Symbol::Terminal,
        launch: Launch::Pty,
    },
    Profile {
        id: "chronos",
        name: "Chronos",
        icon: Symbol::System,
        launch: Launch::Dos(bundles::shell),
    },
    Profile {
        id: "navigator",
        name: "DOS Navigator",
        icon: Symbol::System,
        launch: Launch::Dos(bundles::navigator),
    },
];

pub struct Settings {
    pub default: Profile,
    pub light: Option<bool>,
    pub scale: Scale,
    pub history: usize,
    pub pixels: Option<u8>,
    pub symbols: bool,
    pub cwd: Option<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            default: PROFILES[0],
            light: None,
            scale: Scale::Fit,
            history: 64,
            pixels: cfg!(feature = "default-fira").then_some(14),
            symbols: cfg!(feature = "default-symbols"),
            cwd: None,
        }
    }
}
impl Settings {
    pub fn parse(&mut self, text: &str) {
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let v = value.trim().trim_matches('"');
            match key.trim() {
                "default_profile" => {
                    if let Some(p) = PROFILES.iter().find(|p| p.id == v) {
                        self.default = *p
                    }
                }
                "theme" => {
                    self.light = match v {
                        "light" => Some(true),
                        "dark" => Some(false),
                        _ => None,
                    }
                }
                "scale" => {
                    self.scale = match v {
                        "integer" => Scale::Integer,
                        "original" => Scale::Original,
                        _ => Scale::Fit,
                    }
                }
                "scrollback" => {
                    if let Ok(n) = v.parse::<usize>() {
                        self.history = n.min(64)
                    }
                }
                "font" if v == "MiniType" => self.pixels = None,
                "font_size" | "--symbols" | "--font-pilot" => {
                    if let Ok(n @ (12 | 14 | 16 | 18)) = v.parse() {
                        self.pixels = Some(n);
                        if key.starts_with("--") {
                            self.symbols = key == "--symbols"
                        }
                    }
                }
                "cwd"
                    if v.starts_with('/') && v.len() < 120 && !v.chars().any(char::is_control) =>
                {
                    self.cwd = Some(v.into())
                }
                _ => {}
            }
        }
    }
    pub fn load() -> Self {
        let mut settings = Self::default();
        #[cfg(target_os = "linux")]
        if let Some(home) = std::env::var_os("HOME") {
            use std::io::Read;
            if let Ok(file) = std::fs::File::open(
                std::path::Path::new(&home).join(".config/sunlight/terminal.toml"),
            ) {
                let mut text = String::new();
                if file.take(4096).read_to_string(&mut text).is_ok() {
                    settings.parse(&text)
                }
            }
        }
        #[cfg(target_os = "none")]
        if let Some(home) = sunlight_libc::env::getenv(b"HOME") {
            if let Ok(fd) =
                sunlight_libc::open(format!("{home}/.config/sunlight/terminal.toml").as_bytes())
            {
                let mut buf = [0; 4096];
                if let Ok(n) = sunlight_libc::read(fd, &mut buf) {
                    if let Ok(text) = core::str::from_utf8(&buf[..n]) {
                        settings.parse(text)
                    }
                }
                let _ = sunlight_libc::close(fd);
            }
        }
        settings
    }
}
