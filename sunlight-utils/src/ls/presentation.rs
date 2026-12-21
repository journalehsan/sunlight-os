use super::{DirectoryRecord, Errno, Error, FT_DIR};
use core::fmt::{self, Write};
use sunlight_tui::{
    file_style::{Kind, Marks},
    formatting::{Bytes, Text},
    icons::IconMode,
    output::{Buffered, ColorMode, Depth, Output},
    theme::Role,
    width::cells,
};

#[derive(Clone, Copy, PartialEq)]
enum Layout {
    Auto,
    One,
    Columns,
    Long,
}

#[derive(Clone, Copy)]
pub struct Options {
    layout: Layout,
    hidden: u8,
    human: bool,
    pub(super) classify: bool,
    pub icons: IconMode,
    pub plain: bool,
    pub color: ColorMode,
}

impl Options {
    pub fn parse<'a>(args: &[&'a str]) -> (Self, &'a str) {
        let mut options = Self {
            layout: Layout::Auto,
            hidden: 0,
            human: false,
            classify: false,
            icons: if cfg!(feature = "auto-icons") {
                IconMode::Auto
            } else {
                IconMode::Never
            },
            plain: false,
            color: ColorMode::Auto,
        };
        let mut path = "/";
        for &arg in args {
            if let Some(mode) = ColorMode::parse(arg) {
                options.color = mode;
            } else if let Some(mode) = IconMode::parse(arg) {
                options.icons = mode;
            } else if arg == "--plain" {
                options.plain = true;
                options.color = ColorMode::Never;
                if !options.long() {
                    options.layout = Layout::One;
                }
            } else if arg.starts_with("--") {
                continue;
            } else if arg.starts_with('-') && arg.len() > 1 {
                for flag in arg.bytes().skip(1) {
                    match flag {
                        b'a' => options.hidden = 2,
                        b'A' => options.hidden = options.hidden.max(1),
                        b'F' => options.classify = true,
                        b'h' => options.human = true,
                        b'l' => options.layout = Layout::Long,
                        b'1' => options.layout = Layout::One,
                        b'C' => options.layout = Layout::Columns,
                        _ => {}
                    }
                }
            } else {
                path = arg;
            }
        }
        if options.plain {
            options.color = ColorMode::Never;
            options.icons = IconMode::Never;
        }
        (options, path)
    }

    pub fn marks(self, output: Output) -> Marks {
        use sunlight_libc::env::getenv;
        Marks::resolve(
            self.icons,
            output.terminal,
            getenv(b"TERM"),
            getenv(b"SUNLIGHT_SYMBOLS"),
        )
    }
    pub(super) fn visible(self, name: &[u8]) -> bool {
        !name.starts_with(b".")
            || self.hidden == 2
            || (self.hidden == 1 && !matches!(name, b"." | b".."))
    }

    pub(super) fn long(self) -> bool {
        self.layout == Layout::Long
    }

    pub(super) fn compatible(self, output: Output) -> bool {
        !output.terminal
            && output.depth == Depth::Plain
            && self.layout != Layout::Columns
            && !(self.human && self.long())
    }
}

pub fn safe_name(text: &str) -> impl fmt::Display + '_ {
    struct Name<'a>(&'a str);
    impl fmt::Display for Name<'_> {
        fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
            for ch in self.0.chars() {
                if ch.is_control()
                    || matches!(ch, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                {
                    write!(out, "{}", ch.escape_default())?;
                } else if ch == '\\' {
                    out.write_str("\\\\")?;
                } else {
                    out.write_char(ch)?;
                }
            }
            Ok(())
        }
    }
    Name(text)
}

fn layout(widths: &[usize], available: usize) -> (usize, [usize; 32]) {
    let mut columns = [0; 32];
    for count in (2..=widths.len().min(columns.len()).min((available + 2) / 3)).rev() {
        columns.fill(0);
        for (index, &width) in widths.iter().enumerate() {
            columns[index % count] = columns[index % count].max(width);
        }
        if columns[..count].iter().sum::<usize>() + 2 * (count - 1) <= available {
            return (count, columns);
        }
    }
    (1, columns)
}

pub(super) fn render(
    rows: &[DirectoryRecord<'_>],
    options: Options,
    output: Output,
    marks: Marks,
    sink: &mut impl FnMut(&[u8]) -> Result<(), Errno>,
) -> Result<(), Error> {
    let mut failure = Errno::Failed;
    let mut writer = Buffered::<_, 1024>::new(|bytes: &[u8]| {
        sink(bytes).map_err(|err| {
            failure = err;
            fmt::Error
        })?;
        Ok(bytes.len())
    });
    let result = (|| -> fmt::Result {
        let mut scratch = Text::<{ sunlight_libc::NATIVE_NAME_MAX * 8 }>::new();
        let mut widths = [0; sunlight_libc::DIRECTORY_PAGE_BYTES / 24];
        let mut size_width = 0;
        let columns = options.layout == Layout::Columns
            || (options.layout == Layout::Auto && output.terminal);
        let name = |entry: DirectoryRecord<'_>,
                    buf: &mut Text<{ sunlight_libc::NATIVE_NAME_MAX * 8 }>|
         -> fmt::Result {
            buf.clear();
            let text = core::str::from_utf8(entry.name).map_err(|_| fmt::Error)?;
            if output.terminal {
                write!(buf, "{}", safe_name(text))?;
            } else {
                buf.write_str(text)?;
            }
            if (options.classify || !options.long()) && entry.kind == FT_DIR {
                buf.write_char('/')?;
            }
            Ok(())
        };
        let size = |bytes, buf: &mut Text<32>| {
            buf.clear();
            if options.human {
                write!(buf, "{}", Bytes(Some(bytes)))
            } else {
                write!(buf, "{bytes}")
            }
        };
        let mut digits = Text::<32>::new();
        for (index, &entry) in rows.iter().enumerate() {
            if columns {
                name(entry, &mut scratch)?;
                widths[index] = marks.width() + cells(scratch.as_str());
            } else if options.long() {
                size(entry.size, &mut digits)?;
                size_width = size_width.max(digits.as_str().len());
            }
        }
        let (count, stops) = if columns {
            layout(
                &widths[..rows.len()],
                usize::from(output.columns.saturating_sub(1)),
            )
        } else {
            (1, [0; 32])
        };
        for (index, &entry) in rows.iter().enumerate() {
            let directory = entry.kind == FT_DIR;
            let kind = if directory {
                Kind::Directory
            } else {
                Kind::File
            };
            let raw = core::str::from_utf8(entry.name).map_err(|_| fmt::Error)?;
            if options.long() {
                size(entry.size, &mut digits)?;
                write!(
                    writer,
                    "{}  {}  ",
                    output.style(
                        if directory {
                            Role::Directory
                        } else {
                            Role::Muted
                        },
                        if directory { "d" } else { "-" }
                    ),
                    output.style(
                        Role::Muted,
                        format_args!("{:>size_width$}", digits.as_str())
                    )
                )?;
            }
            name(entry, &mut scratch)?;
            marks.label(output, kind, raw, scratch.as_str(), &mut writer)?;
            let col = index % count;
            if col + 1 == count || index + 1 == rows.len() {
                writer.write_char('\n')?;
            } else {
                write!(
                    writer,
                    "{:padding$}",
                    "",
                    padding = stops[col] - widths[index] + 2
                )?;
            }
        }
        writer.flush()
    })();
    result.map_err(|_| Error::Write(failure))
}
