use super::Shell;
use alloc::{format, string::String};
use sunshell::prompt::{self, Config, Snapshot, Theme};

#[derive(Default)]
pub(super) struct Session {
    pub config: Config,
    started: Option<u64>,
    elapsed: Option<u64>,
    status: Option<i32>,
    host: Option<String>,
}

fn read(path: &str, buf: &mut [u8]) -> usize {
    let Ok(fd) = sunlight_libc::open(path.as_bytes()) else {
        return 0;
    };
    let count = sunlight_libc::read(fd, buf).unwrap_or(0);
    let _ = sunlight_libc::close(fd);
    count
}

impl Shell {
    pub(super) fn start_prompt_timer(&mut self) {
        if self.line[..self.line_len]
            .iter()
            .any(|byte| !byte.is_ascii_whitespace())
        {
            self.prompt.started = sunlight_ipc::monotonic_now_ns().ok();
        }
    }
    pub(super) fn finish_prompt_timer(&mut self) {
        if let Some(start) = self.prompt.started.take() {
            self.prompt.elapsed = sunlight_ipc::monotonic_now_ns()
                .ok()
                .map(|end| end.saturating_sub(start) / 1_000_000);
            self.prompt.status = self.env.get("?").and_then(|value| value.parse().ok());
        }
    }
    pub(super) fn prompt_frame(&mut self, config: Config, console: bool) -> String {
        if config.active("host") && self.prompt.host.is_none() {
            let mut buf = [0; 64];
            let count = read("/etc/hostname", &mut buf);
            self.prompt.host = Some(String::from(
                core::str::from_utf8(&buf[..count])
                    .unwrap_or("")
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim(),
            ));
        }
        let mut head = [0; 160];
        let git = if config.active("git") {
            let count = read(
                &format!("{}/.git/HEAD", self.cwd.trim_end_matches('/')),
                &mut head,
            );
            prompt::branch(&head[..count])
        } else {
            None
        };
        let time = if config.active("time") {
            sunlight_tz::TzClient::connect()
                .and_then(|client| client.get_local_time())
                .ok()
                .map(|local| (local.hour, local.minute))
        } else {
            None
        };
        let snapshot = Snapshot {
            user: core::str::from_utf8(&self.username[..self.username_len]).unwrap_or(""),
            host: self.prompt.host.as_deref().unwrap_or(""),
            cwd: &self.cwd,
            home: self.env.get("HOME").unwrap_or(""),
            status: self.prompt.status,
            elapsed_ms: self.prompt.elapsed,
            time,
            git,
            privileged: config.active("privilege") && self.uid == 0 && sunlight_libc::getuid() == 0,
        };
        let mono = console
            || self.env.get("TERM") == Some("dumb")
            || self
                .env
                .get("NO_COLOR")
                .is_some_and(|value| !value.is_empty());
        snapshot.render(config, if console { 12 } else { 28 }, mono)
    }
    pub(super) fn console_prompt(&mut self) -> sunlight_ipc::IpcMsg {
        let config = self.prompt.config;
        let raw = self.prompt_frame(config, true);
        let text = if config.theme == Theme::Classic {
            raw
        } else {
            prompt::plain(&raw)
        };
        let mut reply = sunlight_ipc::IpcMsg::with_label(sunlight_ipc::ShellMsg::PROMPT);
        for (index, byte) in text.bytes().take(55).enumerate() {
            reply.words[1 + index / 8] |= u64::from(if byte.is_ascii_graphic() || byte == b' ' {
                byte
            } else {
                b'?'
            }) << (index % 8 * 8);
            reply.words[0] += 1;
        }
        reply
    }
    pub(super) fn cmd_prompt(&mut self, args: &[&str], tty: bool) -> &'static [u8] {
        let output = if args == ["preview"] {
            use sunlight_tui::{
                output::{ColorMode, Depth, Output},
                theme::Role,
            };
            let depth = match (self.env.get("TERM"), self.env.get("COLORTERM")) {
                (Some("dumb"), _) => Depth::Plain,
                (_, Some("truecolor" | "24bit")) => Depth::Rgb,
                (Some(term), _) if term.ends_with("256color") => Depth::Indexed,
                _ => Depth::Ansi,
            };
            let style = Output::resolve(
                ColorMode::Auto,
                tty,
                80,
                depth,
                self.env
                    .get("NO_COLOR")
                    .is_some_and(|value| !value.is_empty()),
            );
            let mut output = String::new();
            for name in prompt::THEMES {
                let mut config = self.prompt.config;
                config.configure(&["set", name]);
                let frame = self.prompt_frame(config, false);
                let value = if config.theme == Theme::Classic {
                    frame
                } else {
                    prompt::plain(&frame)
                };
                let role = match config.theme {
                    Theme::Classic => Role::Primary,
                    Theme::Sunrise => Role::Accent,
                    Theme::Midnight => Role::Media,
                    Theme::Minimal => Role::Success,
                };
                output.push_str(&format!("{name}: {}\n", style.style(role, value)));
            }
            output
        } else if let Some(output) = self.prompt.config.configure(args) {
            output
        } else {
            return self.builtin_failure(
                b"usage: prompt [list|preview|set THEME|segment NAME on|off|threshold MS|reset]\n",
            );
        };
        if !output.is_empty() {
            super::long_out_replace(output.as_bytes());
        }
        b""
    }
}
