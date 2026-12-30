//! Bounded SunShell control messages shared with the graphical footer.
pub struct OscParser {
    pub(crate) foreground: bool,
    pub(crate) title: alloc::string::String,
    pub(crate) revision: u64,
    state: u8,
    body: [u8; 512],
    body_len: usize,
}

impl OscParser {
    pub const fn new() -> Self {
        Self {
            title: alloc::string::String::new(),
            revision: 0,
            state: 0,
            foreground: false,
            body: [0; 512],
            body_len: 0,
        }
    }

    pub fn feed<F: FnMut(&[u8], &[u8])>(
        &mut self,
        bytes: &[u8],
        console_out: &mut [u8],
        console_len: &mut usize,
        mut on_osc: F,
    ) {
        for &b in bytes {
            match self.state {
                0 => {
                    if b == 0x1B {
                        self.state = 1;
                    } else if *console_len < console_out.len() {
                        console_out[*console_len] = b;
                        *console_len += 1;
                    }
                }
                1 => {
                    if b == b']' {
                        self.state = 2;
                        self.body_len = 0;
                    } else {
                        push_console(console_out, console_len, 0x1B);
                        push_console(console_out, console_len, b);
                        self.state = 0;
                    }
                }
                2 => {
                    if b == 0x07 {
                        on_osc(&console_out[..*console_len], &self.body[..self.body_len]);
                        *console_len = 0;
                        self.body_len = 0;
                        self.state = 0;
                    } else if b == 0x1B {
                        self.state = 3;
                    } else if self.body_len < self.body.len() {
                        self.body[self.body_len] = b;
                        self.body_len += 1;
                    }
                }
                3 => {
                    if b == b'\\' {
                        on_osc(&console_out[..*console_len], &self.body[..self.body_len]);
                        *console_len = 0;
                        self.body_len = 0;
                        self.state = 0;
                    } else {
                        if self.body_len < self.body.len() {
                            self.body[self.body_len] = 0x1B;
                            self.body_len += 1;
                        }
                        if self.body_len < self.body.len() {
                            self.body[self.body_len] = b;
                            self.body_len += 1;
                        }
                        self.state = 2;
                    }
                }
                _ => self.state = 0,
            }
        }
    }
}

fn push_console(console_out: &mut [u8], console_len: &mut usize, byte: u8) {
    if *console_len < console_out.len() {
        console_out[*console_len] = byte;
        *console_len += 1;
    }
}

#[derive(Clone, Copy)]
pub enum OscCmd<'a> {
    Prompt(&'a [u8]),
    Styled(&'a [u8]),
    AppStart(&'a [u8]),
    AppDone,
    Completion(&'a [u8]),
    Unknown,
}

pub fn parse_osc(body: &[u8]) -> OscCmd<'_> {
    if !body.starts_with(b"9001;") {
        return OscCmd::Unknown;
    }
    let rest = &body[5..];
    if let Some(sep) = rest.iter().position(|&b| b == b';') {
        let op = &rest[..sep];
        let data = &rest[sep + 1..];
        if op == b"style" {
            return OscCmd::Styled(data);
        }
        if op == b"prompt" {
            return OscCmd::Prompt(data);
        }
        if op == b"app_start" {
            return OscCmd::AppStart(data);
        }
        if op == b"complete" {
            return OscCmd::Completion(data);
        }
    } else if rest == b"app_done" {
        return OscCmd::AppDone;
    }
    OscCmd::Unknown
}

fn update_title(body: &[u8], title: &mut alloc::string::String, revision: &mut u64) {
    if let Some(raw) = body
        .strip_prefix(b"0;")
        .or_else(|| body.strip_prefix(b"2;"))
    {
        if let Ok(value) = core::str::from_utf8(raw) {
            if !value.chars().any(|c| {
                c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            }) && value != *title
            {
                title.clear();
                title.push_str(value);
                *revision = revision.wrapping_add(1);
            }
        }
    }
}

impl OscParser {
    /// Metadata-only input cannot write grid bytes or run shell controls.
    pub fn feed_title(&mut self, bytes: &[u8]) {
        let mut title = core::mem::take(&mut self.title);
        let mut revision = self.revision;
        self.feed(bytes, &mut [], &mut 0, |_, body| {
            update_title(body, &mut title, &mut revision)
        });
        self.title = title;
        self.revision = revision;
    }

    pub fn title(&self) -> Option<&str> {
        (!self.title.is_empty()).then_some(self.title.as_str())
    }

    pub fn title_revision(&self) -> u64 {
        self.revision
    }

    /// An interrupted foreground program may leave the alternate buffer active.
    /// Restore the shell before processing the bytes after its completion marker.
    pub fn feed_stream(&mut self, grid: &mut crate::TerminalCore, bytes: &[u8]) {
        self.decode(grid, bytes, true)
    }

    pub(crate) fn decode(
        &mut self,
        grid: &mut crate::TerminalCore,
        bytes: &[u8],
        shell_controls: bool,
    ) {
        let mut title = core::mem::take(&mut self.title);
        let mut revision = self.revision;
        let mut scratch = [0; 514];
        let mut foreground = self.foreground;
        for chunk in bytes.chunks(512) {
            let mut used = 0;
            self.feed(chunk, &mut scratch, &mut used, |text, body| {
                grid.feed(text);
                update_title(body, &mut title, &mut revision);
                if !shell_controls {
                    return;
                }
                if matches!(parse_osc(body), OscCmd::AppStart(_)) {
                    foreground = true;
                }
                if matches!(parse_osc(body), OscCmd::AppDone) {
                    foreground = false;
                    grid.finish_foreground_app()
                }
            });
            grid.feed(&scratch[..used]);
            self.foreground = foreground;
        }
        self.title = title;
        self.revision = revision;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn interrupted_foreground_restores_shell_before_prompt() {
        let mut osc = super::OscParser::new();
        let mut grid = crate::TerminalCore::new(20, 4);
        for b in b"shell\x1b[?1049h\x1b[?25lTOP\x1b]9001;app_done\x07\n$ " {
            osc.feed_stream(&mut grid, &[*b]);
        }
        assert!(!grid.in_alt_screen());
        assert!(grid.cursor_visible());
        assert_eq!(grid.cell(0, 0).ch, 's');
        assert_eq!(grid.cell(1, 0).ch, '$');
    }
}
