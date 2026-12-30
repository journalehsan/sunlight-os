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

pub struct Console {
    #[cfg(target_os = "none")]
    pub started: Option<u64>,
    pub name: String,
    pub icon: Option<sunlight_ui::image::RgbaImage>,
}

#[cfg(target_os = "none")]
impl Console {
    pub fn load(bundle: &[u8]) -> Option<Self> {
        let started = Some(now());
        use sunlight_libc as fs;
        let mut buf = [0; 8192];
        let request = fs::sun_exec::console::inspect(bundle, &mut buf).ok()?;
        let icon = request.metadata.icon.and_then(|relative| {
            if !relative.starts_with("Resources/") || !relative.ends_with(".tga") {
                return None;
            }
            let path = format!("{}/{relative}", core::str::from_utf8(bundle).ok()?);
            let fd = fs::open_with_flags(path.as_bytes(), fs::O_NOFOLLOW).ok()?;
            let result = (|| {
                let mut bytes = Vec::new();
                let mut block = [0; 4096];
                loop {
                    let n = fs::read(fd, &mut block).ok()?;
                    if n == 0 {
                        break;
                    }
                    if bytes.len() + n > 65536 {
                        return None;
                    }
                    bytes.extend_from_slice(&block[..n]);
                }
                if bytes.get(2) != Some(&2) {
                    return None;
                }
                let image = sunlight_ui::image::decode_simg(&bytes).ok()?;
                Some(sunlight_ui::image::scale_fit(&image, 16, 16))
            })();
            let _ = fs::close(fd);
            result
        });
        Some(Self {
            started,
            name: request.metadata.name.chars().take(12).collect(),
            icon,
        })
    }
}
