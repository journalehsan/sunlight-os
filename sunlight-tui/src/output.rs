use crate::theme::Role;
use core::fmt::{self, Write};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorMode {
    Auto,
    Always,
    Never,
}
impl ColorMode {
    pub fn parse(arg: &str) -> Option<Self> {
        match arg {
            "--color=auto" => Some(Self::Auto),
            "--color=always" => Some(Self::Always),
            "--color=never" => Some(Self::Never),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    Rgb,
    Indexed,
    Ansi,
    Mono,
    Plain,
}
#[derive(Clone, Copy)]
pub struct Output {
    pub terminal: bool,
    pub columns: u16,
    pub depth: Depth,
}
impl Output {
    pub fn resolve(
        mode: ColorMode,
        terminal: bool,
        columns: u16,
        depth: Depth,
        no_color: bool,
    ) -> Self {
        let depth = match mode {
            ColorMode::Never => Depth::Plain,
            ColorMode::Auto if no_color || !terminal => Depth::Plain,
            ColorMode::Always if matches!(depth, Depth::Plain | Depth::Mono) => Depth::Ansi,
            _ => depth,
        };
        Self {
            terminal,
            columns: if terminal && columns > 0 { columns } else { 80 },
            depth,
        }
    }
    #[cfg(feature = "native")]
    pub fn detect(fd: u32, mode: ColorMode) -> Self {
        use sunlight_libc::env::{getenv, getenv_bytes};
        let terminal = crate::is_terminal(fd as i32);
        let geometry = terminal.then(sunlight_libc::terminal_winsize).flatten();
        let term = getenv(b"TERM").unwrap_or("");
        let depth = if term == "dumb" {
            Depth::Plain
        } else if geometry.is_some_and(|size| size.pixel_width > 0 && size.pixel_height > 0)
            || matches!(getenv(b"COLORTERM"), Some("truecolor" | "24bit"))
        {
            Depth::Rgb
        } else if term.ends_with("256color") {
            Depth::Indexed
        } else {
            Depth::Ansi
        };
        Self::resolve(
            mode,
            terminal,
            geometry.map_or(0, |size| size.columns),
            depth,
            getenv_bytes(b"NO_COLOR").is_some_and(|value| !value.is_empty()),
        )
    }
    pub fn style(self, role: Role, value: impl fmt::Display) -> impl fmt::Display {
        Styled(self.depth, role, value)
    }
}
struct Styled<Value>(Depth, Role, Value);
impl<Value: fmt::Display> fmt::Display for Styled<Value> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ((red, green, blue), index, basic) = self.1.colors();
        match self.0 {
            Depth::Plain => return self.2.fmt(out),
            Depth::Mono => out.write_str(if self.1 == Role::Selection {
                "\x1b[7m"
            } else {
                "\x1b[1m"
            })?,
            Depth::Rgb => write!(out, "\x1b[38;2;{red};{green};{blue}m")?,
            Depth::Indexed => write!(out, "\x1b[38;5;{index}m")?,
            Depth::Ansi => write!(
                out,
                "\x1b[{}m",
                if basic < 8 {
                    30 + basic
                } else {
                    90 + basic - 8
                }
            )?,
        }
        write!(out, "{}\x1b[0m", self.2)
    }
}

pub struct Buffered<Sink, const N: usize> {
    sink: Sink,
    bytes: [u8; N],
    used: usize,
    pub writes: usize,
    pub sent: usize,
}
impl<Sink: FnMut(&[u8]) -> Result<usize, fmt::Error>, const N: usize> Buffered<Sink, N> {
    pub fn new(sink: Sink) -> Self {
        Self {
            sink,
            bytes: [0; N],
            used: 0,
            writes: 0,
            sent: 0,
        }
    }
    pub fn flush(&mut self) -> fmt::Result {
        let mut offset = 0;
        while offset < self.used {
            self.writes += 1;
            match (self.sink)(&self.bytes[offset..self.used]) {
                Ok(count) if count > 0 && count <= self.used - offset => {
                    offset += count;
                    self.sent += count;
                }
                _ => {
                    self.bytes.copy_within(offset..self.used, 0);
                    self.used -= offset;
                    return Err(fmt::Error);
                }
            }
        }
        self.used = 0;
        Ok(())
    }
}
impl<Sink: FnMut(&[u8]) -> Result<usize, fmt::Error>, const N: usize> Write for Buffered<Sink, N> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        if N == 0 {
            return Err(fmt::Error);
        }
        let mut bytes = text.as_bytes();
        while !bytes.is_empty() {
            if self.used == N {
                self.flush()?
            }
            let count = bytes.len().min(N - self.used);
            self.bytes[self.used..self.used + count].copy_from_slice(&bytes[..count]);
            self.used += count;
            bytes = &bytes[count..];
        }
        Ok(())
    }
}
#[cfg(feature = "native")]
pub fn writer<const N: usize>(
    fd: u32,
) -> Buffered<impl FnMut(&[u8]) -> Result<usize, fmt::Error>, N> {
    Buffered::new(move |bytes| {
        sunlight_libc::write(sunlight_libc::Fd(fd), bytes).map_err(|_| fmt::Error)
    })
}
