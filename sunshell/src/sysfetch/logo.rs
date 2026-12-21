use super::*;

const CLASSIC: [&str; 9] = [
    "      ;   :   ;",
    "   .   \\_,!,_/   ,",
    "    `.,'     `.,'",
    "     /         \\",
    "~ -- :         : -- ~",
    "     \\         /",
    "    ,'`._   _.'`.",
    "   '   / `!` \\   `",
    "      ;   :   ;",
];

const SUN: [u64; 36] = [
    0x0000080000,
    0x00001c0000,
    0x00001c0000,
    0x00381c0e00,
    0x00381c0e00,
    0x001c1c1c00,
    0x001c001c00,
    0x0004001000,
    0x00007f0000,
    0x0e03ffe038,
    0x0707fff070,
    0x0f8ffff8f8,
    0x039ffffce0,
    0x003ffffe00,
    0x003ffffe00,
    0x003ffffe00,
    0x007fffff00,
    0x007fffff00,
    0x3e7fffff3e,
    0x7e7fffff3f,
    0x3e7fffff3e,
    0x007fffff00,
    0x007fffff00,
    0x003ffffe00,
    0x3ffffffffe,
    0x003ffffe00,
    0x0000000000,
    0x007ffffff0,
    0x0000000000,
    0x007ffff0f0,
    0x0000000000,
    0x00e7fff000,
    0x0000000000,
    0x0000ff8000,
    0x0000000000,
    0x00003e0000,
];

#[derive(Clone, Copy)]
pub(super) enum Logo {
    Classic,
    Small,
    Large,
    None,
}
impl Logo {
    pub(super) fn width(self) -> usize {
        match self {
            Self::Classic | Self::Small => 21,
            Self::Large => 39,
            Self::None => 0,
        }
    }
    pub(super) fn height(self) -> usize {
        match self {
            Self::Classic => 9,
            Self::Small => 11,
            Self::Large => 21,
            Self::None => 0,
        }
    }
    pub(super) fn draw(self, out: &mut impl Write, row: usize, output: Output) -> fmt::Result {
        let width = self.width();
        if row >= self.height() {
            return write!(out, "{:width$}", "");
        }
        if matches!(self, Self::Classic) {
            return write!(
                out,
                "{}",
                output.style(Role::Accent, format_args!("{:<21}", CLASSIC[row]))
            );
        }
        if row + 1 == self.height() {
            let pad = (width - 11) / 2;
            return write!(
                out,
                "{:pad$}{} OS{:pad$}",
                "",
                output.style(Role::Accent, "SUNLIGHT"),
                ""
            );
        }
        let small = matches!(self, Self::Small);
        if !small && (row == 0 || row == 19) {
            return write!(out, "{:width$}", "");
        }
        let top = if small {
            [0, 3, 7, 10, 14, 18, 22, 24, 27, 31][row]
        } else {
            (row - 1) * 2
        };
        let bottom = if small {
            [1, 5, 8, 12, 16, 20, 23, 25, 29, 35][row]
        } else {
            top + 1
        };
        match output.depth {
            Depth::Rgb => write!(
                out,
                "\x1b[38;2;255;{};{}m",
                234 - top * 138 / 35,
                116 - top * 69 / 35
            )?,
            Depth::Indexed => write!(
                out,
                "\x1b[38;5;{}m",
                [228, 221, 215, 209, 208, 202][top / 6]
            )?,
            Depth::Ansi => out.write_str(if top < 16 {
                "\x1b[93m"
            } else if top < 26 {
                "\x1b[33m"
            } else {
                "\x1b[91m"
            })?,
            _ => (),
        }
        for col in 0..width {
            let bit = 1u64 << ((col * 38 + (width - 1) / 2) / (width - 1));
            out.write_char(match (SUN[top] & bit != 0, SUN[bottom] & bit != 0) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                _ => ' ',
            })?;
        }
        if colored(output) {
            out.write_str("\x1b[0m")?
        }
        Ok(())
    }
}
