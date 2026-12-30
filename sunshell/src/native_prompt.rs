use super::Shell;
use alloc::{format, string::String};
use sunshell::prompt::{self, Config, Snapshot, Theme};

#[derive(Default)]
pub(super) struct Session {
    pub config: Config,
    pub palette: prompt::Palette,
    started: Option<u64>,
    elapsed: Option<u64>,
    pub(super) status: Option<i32>,
    host: Option<String>,
    console_stream: String,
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
    pub(super) fn load_prompt(&mut self) {
        let Some(home) = self.env.get("HOME") else {
            return;
        };
        let path = format!("{home}/.config/sunlight/sunlight.json");
        if let Ok(fd) = sunlight_libc::open(path.as_bytes()) {
            self.prompt.palette = prompt::Palette::load(|buf| sunlight_libc::read(fd, buf).ok());
            let _ = sunlight_libc::close(fd);
        }
        let mut buf = [0; 64];
        let n = read(&format!("{home}/.config/sunlight/prompt"), &mut buf);
        if let Ok(theme) = core::str::from_utf8(&buf[..n]) {
            if let Some(config) = Config::from_preference(theme) {
                self.prompt.config = config;
            }
        }
    }

    fn save_prompt(&self) -> Option<()> {
        use sunlight_libc as fs;
        let home = self.env.get("HOME")?;
        if !home.starts_with('/') || home == "/" {
            return None;
        }
        let dir = format!("{home}/.config/sunlight");
        fs::mkdir_recursive(dir.as_bytes()).ok()?;
        let temp = format!("{dir}/prompt-{}", fs::getpid());
        let fd = fs::open_with_flags_mode(
            temp.as_bytes(),
            fs::O_CREAT | fs::O_EXCL | fs::O_WRONLY | fs::O_NOFOLLOW,
            0o600,
        )
        .ok()?;
        let write = fs::write_all(fd, self.prompt.config.preference().as_bytes());
        let close = fs::close(fd);
        if write
            .and(close)
            .and_then(|_| fs::rename(temp.as_bytes(), format!("{dir}/prompt").as_bytes()))
            .is_err()
        {
            let _ = fs::unlink(temp.as_bytes());
            return None;
        }
        Some(())
    }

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
    // A nonzero column budget negotiates the one-line framebuffer footer.
    // Keep the snapshot stable across inline IPC chunks, including split UTF-8.
    pub(super) fn console_chunk(&mut self, columns: usize, offset: usize) -> sunlight_ipc::IpcMsg {
        if offset == 0 {
            let mut config = self.prompt.config;
            if config.theme == Theme::Sunrise {
                config.theme = Theme::Compact;
            }
            let frame = self.prompt_frame(config, false);
            self.prompt.console_stream = prompt::layout_with_palette(
                &frame,
                columns.min(512),
                true,
                true,
                false,
                &self.prompt.palette,
            )
            .0;
        }
        let bytes = self.prompt.console_stream.as_bytes();
        if bytes.len() > 1024 || offset >= bytes.len() {
            return sunlight_ipc::IpcMsg::with_label(sunlight_ipc::ShellMsg::ERROR);
        }
        let mut reply = sunlight_ipc::IpcMsg::with_label(sunlight_ipc::ShellMsg::PROMPT)
            .word(0, bytes.len() as u64);
        for (index, &byte) in bytes[offset..].iter().take(24).enumerate() {
            reply.words[1 + index / 8] |= u64::from(byte) << (index % 8 * 8);
        }
        reply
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
        for (index, byte) in text.bytes().take(24).enumerate() {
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
                    Theme::Classic | Theme::Plain => Role::Primary,
                    Theme::Sunrise | Theme::Compact => Role::Accent,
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
        if matches!(
            args,
            ["set", _] | ["reset"] | ["threshold", _] | ["segment", _, _]
        ) && self.save_prompt().is_none()
        {
            return self.builtin_failure(
                b"prompt: selected for this session only, could not save preference\n",
            );
        }
        if !output.is_empty() {
            super::long_out_replace(output.as_bytes());
        }
        b""
    }
}
