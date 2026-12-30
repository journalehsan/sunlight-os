//! Prism Shell client. Console operations and process services are injected.
#![forbid(unsafe_code)]
mod object;
mod format;
use alloc::{collections::BTreeMap, format, string::String, vec::Vec};
use sunshell::{
    parser::{parse_line, AstNode},
    prompt::{Config, Palette, Snapshot, Theme},
};

pub type Environment = BTreeMap<String, String>;
pub enum Input {
    Line(String),
    Resized,
    Closed,
}
pub trait ConsoleApi {
    fn write_console_w(&mut self, text: &str);
    fn set_console_text_attribute(&mut self, attr: u8);
    fn read_console_w(&mut self) -> Input;
    fn begin_prompt(&mut self);
    fn prompt_ready(&mut self);
    fn columns(&self) -> usize;
    fn launch(&mut self, argv: &[String], cwd: &str, env: &Environment) -> u8;
}
fn prompt(api: &mut impl ConsoleApi, colors: &Palette, cwd: &str, status: u8) {
    #[cfg(target_os = "linux")]
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    #[cfg(target_os = "none")]
    let secs = sunlight_ipc::get_time_utc();
    let user = variable("USER", "user");
    let host = variable("HOSTNAME", "sunlight");
    let mut config = Config::default();
    config.theme = Theme::Sunrise;
    let snapshot = Snapshot {
        user: &user,
        host: &host,
        cwd,
        home: "/",
        status: Some(status.into()),
        time: Some(((secs / 3600 % 24) as u8, (secs / 60 % 60) as u8)),
        ..Default::default()
    };
    let frame = snapshot.render(config, api.columns(), false);
    for segment in frame.split('\t').skip(1) {
        let mut chars = segment.chars();
        if let Some(key) = chars.next() {
            let (fg, bg) = colors.segment_colors(key);
            api.set_console_text_attribute(crate::conhost::swap_rb(fg | (bg << 4)));
            api.write_console_w(chars.as_str());
            api.write_console_w(" ");
        }
    }
    api.set_console_text_attribute(7);
}
fn variable(key: &str, fallback: &str) -> String {
    #[cfg(target_os = "linux")]
    let value = std::env::var(key).ok();
    #[cfg(target_os = "none")]
    let value = sunlight_libc::env::getenv(key.as_bytes()).map(String::from);
    value.unwrap_or_else(|| fallback.into())
}
fn directory(cwd: &str, path: &str) -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        let p = std::path::Path::new(cwd).join(path).canonicalize().ok()?;
        if !p.is_dir() {
            return None;
        }
        Some(p.to_str()?.into())
    }
    #[cfg(target_os = "none")]
    {
        let _ = cwd;
        if !path.is_empty() {
            sunlight_libc::chdir(path.as_bytes()).ok()?
        }
        let mut buf = [0; sunlight_libc::MAX_PATH];
        let n = sunlight_libc::getcwd(&mut buf).ok()?;
        Some(core::str::from_utf8(&buf[..n]).ok()?.into())
    }
}
pub fn run(api: &mut impl ConsoleApi, colors: &Palette) -> u8 {
    let mut status = 0;
    let mut env = Environment::new();
    let mut cwd = directory(".", "").unwrap_or_else(|| "/".into());
    loop {
        api.begin_prompt();
        prompt(api, colors, &cwd, status);
        api.prompt_ready();
        let line = match api.read_console_w() {
            Input::Closed => return status,
            Input::Resized => continue,
            Input::Line(s) => s,
        };
        if line.trim().is_empty() {
            continue;
        }
        let Some(AstNode::Command(cmd)) = parse_line(&line) else {
            api.write_console_w("Invalid command\r\n");
            status = 2;
            continue;
        };
        if !cmd.redirections.is_empty()
            || cmd
                .argv
                .iter()
                .flat_map(|w| &w.parts)
                .any(|p| p.substitution.is_some() || p.arithmetic.is_some())
        {
            api.write_console_w("Unsupported syntax\r\n");
            status = 2;
            continue;
        }
        let args: Vec<String> = cmd
            .argv
            .into_iter()
            .map(|w| w.parts.into_iter().map(|p| p.text).collect())
            .collect();
        let Some(name) = args.first() else { continue };
        let rest = args[1..].join(" ");
        let previous = status;
        status = 0;
        match name.to_ascii_lowercase().as_str() {
            "echo" => api.write_console_w(&format!("{rest}\r\n")),
            "pwd" => api.write_console_w(&format!("{cwd}\r\n")),
            "cd" => {
                let path = if rest.is_empty() {
                    variable("HOME", "/")
                } else {
                    rest
                };
                if let Some(dir) = directory(&cwd, &path) {
                    cwd = dir
                } else {
                    api.write_console_w("Directory unavailable\r\n");
                    status = 1
                }
            }
            "set" => {
                if let Some((key, value)) = rest.split_once('=').filter(|(k, _)| !k.is_empty()) {
                    env.insert(key.into(), value.into());
                } else {
                    for (k, v) in &env {
                        if k.starts_with(&rest) {
                            api.write_console_w(&format!("{k}={v}\r\n"))
                        }
                    }
                }
            }
            "help" => api.write_console_w(
                "Prism Shell   cd  pwd  echo  set NAME=value  help  exit [0-255]\r\n",
            ),
            "exit" => {
                if rest.is_empty() {
                    return previous;
                } else if let Ok(code) = rest.parse::<u8>() {
                    return code;
                } else {
                    api.write_console_w("Expected exit status 0-255\r\n");
                    status = 2
                }
            }
            _ => {
                status = api.launch(&args, &cwd, &env);
                if status == 127 {
                    api.write_console_w("Program unavailable\r\n")
                }
            }
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
