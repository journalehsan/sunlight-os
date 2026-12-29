use crate::ansi::AnsiColor;
use crate::token::TokenKind;

/// Maps a [`TokenKind`] to an sRGB `[r, g, b, a]` tuple matching the Light and Dark
/// `--hl-*` and `.hl-diff-*` palette tokens in `site/assets/input.css`.
pub const fn token_rgba(kind: TokenKind, dark: bool) -> [u8; 4] {
    match kind {
        TokenKind::Keyword => {
            if dark {
                [0xc6, 0x78, 0xdd, 0xff] // #c678dd
            } else {
                [0xa6, 0x26, 0xa4, 0xff] // #a626a4
            }
        }
        TokenKind::Type => {
            if dark {
                [0xe5, 0xc0, 0x7b, 0xff] // #e5c07b
            } else {
                [0x98, 0x68, 0x01, 0xff] // #986801
            }
        }
        TokenKind::String => {
            if dark {
                [0x98, 0xc3, 0x79, 0xff] // #98c379
            } else {
                [0x50, 0xa1, 0x4f, 0xff] // #50a14f
            }
        }
        TokenKind::Comment => {
            if dark {
                [0x7f, 0x84, 0x8e, 0xff] // #7f848e
            } else {
                [0x71, 0x71, 0x7a, 0xff] // #71717a
            }
        }
        TokenKind::Function => {
            if dark {
                [0x61, 0xaf, 0xef, 0xff] // #61afef
            } else {
                [0x40, 0x78, 0xf2, 0xff] // #4078f2
            }
        }
        TokenKind::Macro => {
            if dark {
                [0x56, 0xb6, 0xc2, 0xff] // #56b6c2
            } else {
                [0x01, 0x84, 0xbc, 0xff] // #0184bc
            }
        }
        TokenKind::Number => {
            if dark {
                [0xd1, 0x9a, 0x66, 0xff] // #d19a66
            } else {
                [0xb7, 0x6b, 0x01, 0xff] // #b76b01
            }
        }
        TokenKind::Attribute => {
            if dark {
                [0xe0, 0x6c, 0x75, 0xff] // #e06c75
            } else {
                [0xe4, 0x56, 0x49, 0xff] // #e45649
            }
        }
        TokenKind::DiffAdd => {
            if dark {
                [0x7a, 0xcf, 0x7e, 0xff] // oklch(0.78 0.14 145)
            } else {
                [0x03, 0x68, 0x19, 0xff] // oklch(0.45 0.14 145)
            }
        }
        TokenKind::DiffDel => {
            if dark {
                [0xff, 0x81, 0x79, 0xff] // oklch(0.75 0.16 25)
            } else {
                [0xb3, 0x22, 0x28, 0xff] // oklch(0.5 0.18 25)
            }
        }
        TokenKind::Plain | TokenKind::Operator | TokenKind::Punctuation => foreground_rgba(dark),
        TokenKind::Ansi(style) => {
            let mut rgba = match style.fg {
                Some(color) => ansi_color_rgba(color, dark),
                None => foreground_rgba(dark),
            };
            if style.dim {
                rgba[3] = 178;
            }
            rgba
        }
    }
}

/// Resolves an [`AnsiColor`] into an sRGB `[r, g, b, a]` tuple.
pub const fn ansi_color_rgba(color: AnsiColor, dark: bool) -> [u8; 4] {
    match color {
        AnsiColor::Standard(idx) => standard_ansi_rgba(idx, dark),
        AnsiColor::Bright(idx) => bright_ansi_rgba(idx, dark),
        AnsiColor::Indexed(idx) => indexed_ansi_rgba(idx, dark),
        AnsiColor::Rgb(r, g, b) => [r, g, b, 0xff],
    }
}

const fn foreground_rgba(dark: bool) -> [u8; 4] {
    if dark {
        [0xfa, 0xfa, 0xfa, 0xff] // oklch(0.985 0 0)
    } else {
        [0x0a, 0x0a, 0x0a, 0xff] // oklch(0.145 0 0)
    }
}

const fn standard_ansi_rgba(idx: u8, dark: bool) -> [u8; 4] {
    if dark {
        match idx {
            0 => [0x28, 0x2c, 0x34, 0xff], // black
            1 => [0xe0, 0x6c, 0x75, 0xff], // red
            2 => [0x98, 0xc3, 0x79, 0xff], // green
            3 => [0xe5, 0xc0, 0x7b, 0xff], // yellow
            4 => [0x61, 0xaf, 0xef, 0xff], // blue
            5 => [0xc6, 0x78, 0xdd, 0xff], // magenta
            6 => [0x56, 0xb6, 0xc2, 0xff], // cyan
            _ => [0xdc, 0xdf, 0xe4, 0xff], // white
        }
    } else {
        match idx {
            0 => [0x24, 0x29, 0x2e, 0xff], // black
            1 => [0xe4, 0x56, 0x49, 0xff], // red
            2 => [0x50, 0xa1, 0x4f, 0xff], // green
            3 => [0xc1, 0x84, 0x01, 0xff], // yellow
            4 => [0x40, 0x78, 0xf2, 0xff], // blue
            5 => [0xa6, 0x26, 0xa4, 0xff], // magenta
            6 => [0x01, 0x84, 0xbc, 0xff], // cyan
            _ => [0x6a, 0x73, 0x7d, 0xff], // white
        }
    }
}

const fn bright_ansi_rgba(idx: u8, dark: bool) -> [u8; 4] {
    if dark {
        match idx {
            0 => [0x5c, 0x63, 0x70, 0xff], // bright black
            1 => [0xf4, 0x87, 0x8f, 0xff], // bright red
            2 => [0xb5, 0xe8, 0x90, 0xff], // bright green
            3 => [0xf2, 0xd4, 0x98, 0xff], // bright yellow
            4 => [0x7e, 0xc4, 0xff, 0xff], // bright blue
            5 => [0xda, 0x95, 0xee, 0xff], // bright magenta
            6 => [0x76, 0xd1, 0xdc, 0xff], // bright cyan
            _ => [0xff, 0xff, 0xff, 0xff], // bright white
        }
    } else {
        match idx {
            0 => [0x71, 0x71, 0x7a, 0xff], // bright black
            1 => [0xf0, 0x44, 0x38, 0xff], // bright red
            2 => [0x3b, 0x8a, 0x3a, 0xff], // bright green
            3 => [0x98, 0x68, 0x01, 0xff], // bright yellow
            4 => [0x25, 0x63, 0xeb, 0xff], // bright blue
            5 => [0xc0, 0x26, 0xd3, 0xff], // bright magenta
            6 => [0x08, 0x91, 0xb2, 0xff], // bright cyan
            _ => [0x9c, 0xa3, 0xaf, 0xff], // bright white
        }
    }
}

const fn indexed_ansi_rgba(idx: u8, dark: bool) -> [u8; 4] {
    if idx < 8 {
        standard_ansi_rgba(idx, dark)
    } else if idx < 16 {
        bright_ansi_rgba(idx - 8, dark)
    } else if idx < 232 {
        let cube = idx - 16;
        let r = cube_component(cube / 36);
        let g = cube_component((cube / 6) % 6);
        let b = cube_component(cube % 6);
        [r, g, b, 0xff]
    } else {
        let level = 8 + (idx - 232) * 10;
        [level, level, level, 0xff]
    }
}

const fn cube_component(step: u8) -> u8 {
    if step == 0 {
        0
    } else {
        55 + step * 40
    }
}
