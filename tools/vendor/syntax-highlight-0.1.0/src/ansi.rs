use alloc::vec::Vec;

use crate::token::{StyledSpan, TokenKind};

/// ANSI SGR color representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnsiColor {
    /// Standard 8-color palette index (`0..=7`: black..white).
    Standard(u8),
    /// Bright 8-color palette index (`0..=7`: bright black..bright white).
    Bright(u8),
    /// 256-color palette index (`0..=255`).
    Indexed(u8),
    /// 24-bit truecolor RGB value.
    Rgb(u8, u8, u8),
}

/// Active ANSI SGR graphic attributes for a text span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct AnsiStyle {
    pub fg: Option<AnsiColor>,
    pub bg: Option<AnsiColor>,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
}

impl AnsiStyle {
    /// Default unstyled ANSI state.
    pub const EMPTY: Self = Self {
        fg: None,
        bg: None,
        bold: false,
        dim: false,
        italic: false,
        underline: false,
    };

    /// Returns `true` when no colors or text decorations are active.
    pub const fn is_empty(&self) -> bool {
        self.fg.is_none()
            && self.bg.is_none()
            && !self.bold
            && !self.dim
            && !self.italic
            && !self.underline
    }

    /// Resets all style fields to [`Self::EMPTY`].
    pub fn reset(&mut self) {
        *self = Self::EMPTY;
    }
}

/// Stateless per-line ANSI SGR parser.
///
/// Each call to [`AnsiParser::parse_line`] starts from [`AnsiStyle::EMPTY`] and
/// resets automatically at line boundaries, matching streaming terminal block
/// behavior. Malformed or non-SGR escape sequences are stripped safely without
/// ever splitting UTF-8 code points.
#[derive(Debug, Default, Clone, Copy)]
pub struct AnsiParser;

impl AnsiParser {
    /// Parses a single line containing ANSI escape sequences into [`StyledSpan`]s.
    pub fn parse_line(line: &str) -> Vec<StyledSpan<'_>> {
        let bytes = line.as_bytes();
        let len = bytes.len();
        let mut spans = Vec::new();
        let mut style = AnsiStyle::EMPTY;
        let mut text_start = 0usize;
        let mut i = 0usize;

        while i < len {
            if bytes[i] != 0x1b {
                i += 1;
                continue;
            }

            if text_start < i {
                let kind = if style.is_empty() {
                    TokenKind::Plain
                } else {
                    TokenKind::Ansi(style)
                };
                spans.push(StyledSpan::new(&line[text_start..i], kind));
            }

            i = consume_escape_sequence(bytes, i, &mut style);
            text_start = i;
        }

        if text_start < len {
            let kind = if style.is_empty() {
                TokenKind::Plain
            } else {
                TokenKind::Ansi(style)
            };
            spans.push(StyledSpan::new(&line[text_start..len], kind));
        }

        spans
    }
}

/// Consumes an escape sequence starting at `esc_pos` (`bytes[esc_pos] == 0x1b`),
/// updates `style` when a valid SGR sequence is encountered, and returns the
/// next byte index (guaranteed to lie on a UTF-8 character boundary).
fn consume_escape_sequence(bytes: &[u8], esc_pos: usize, style: &mut AnsiStyle) -> usize {
    let len = bytes.len();
    let next = esc_pos + 1;
    if next >= len {
        return len;
    }

    match bytes[next] {
        // CSI sequence: ESC '[' <params 0x30..=0x3f>* <intermediates 0x20..=0x2f>* <final 0x40..=0x7e>
        b'[' => {
            let param_start = next + 1;
            let mut j = param_start;
            while j < len && (0x30..=0x3f).contains(&bytes[j]) {
                j += 1;
            }
            let param_end = j;
            while j < len && (0x20..=0x2f).contains(&bytes[j]) {
                j += 1;
            }
            if j < len && (0x40..=0x7e).contains(&bytes[j]) {
                let final_byte = bytes[j];
                if final_byte == b'm' && param_end == j {
                    apply_sgr_params(&bytes[param_start..param_end], style);
                }
                // Consume through valid ASCII final byte.
                j + 1
            } else {
                // Malformed or truncated CSI: strip ESC '[' + ASCII param/intermediate bytes only,
                // stopping before any non-ASCII lead byte so UTF-8 boundaries remain intact.
                j
            }
        }
        // OSC sequence: ESC ']' ... (BEL | ESC '\')
        b']' => {
            let mut j = next + 1;
            while j < len {
                if bytes[j] == 0x07 {
                    return j + 1;
                }
                if bytes[j] == 0x1b && j + 1 < len && bytes[j + 1] == b'\\' {
                    return j + 2;
                }
                j += 1;
            }
            len
        }
        // Character set designation: ESC '(' <ascii> or ESC ')' <ascii>
        b'(' | b')' => {
            if next + 1 < len && bytes[next + 1].is_ascii() {
                next + 2
            } else {
                next + 1
            }
        }
        // Single-byte ASCII escape command (e.g. ESC 'c', ESC '7', ESC '8')
        b if (0x40..=0x7e).contains(&b) => next + 1,
        // Bare ESC before control/UTF-8 lead byte: strip only ESC itself.
        _ => next,
    }
}

/// Applies semicolon-delimited SGR parameters (`bytes` contains only `0x30..=0x3f`).
fn apply_sgr_params(params_bytes: &[u8], style: &mut AnsiStyle) {
    if params_bytes.is_empty() {
        style.reset();
        return;
    }

    // Reject sequences containing private/invalid parameter characters other than digits and ';' / ':'.
    let mut nums = [0u16; 32];
    let mut count = 0usize;
    let mut current: u16 = 0;
    let mut saw_digit = false;

    for &b in params_bytes {
        match b {
            b'0'..=b'9' => {
                current = current.saturating_mul(10).saturating_add(u16::from(b - b'0'));
                saw_digit = true;
            }
            b';' | b':' => {
                if count < nums.len() {
                    nums[count] = if saw_digit { current } else { 0 };
                    count += 1;
                }
                current = 0;
                saw_digit = false;
            }
            _ => return,
        }
    }
    if count < nums.len() {
        nums[count] = if saw_digit { current } else { 0 };
        count += 1;
    }

    let mut idx = 0usize;
    while idx < count {
        match nums[idx] {
            0 => style.reset(),
            1 => style.bold = true,
            2 => style.dim = true,
            3 => style.italic = true,
            4 => style.underline = true,
            22 => {
                style.bold = false;
                style.dim = false;
            }
            23 => style.italic = false,
            24 => style.underline = false,
            30..=37 => style.fg = Some(AnsiColor::Standard((nums[idx] - 30) as u8)),
            38 => {
                if let Some((color, consumed)) = parse_extended_color(&nums[idx + 1..count]) {
                    style.fg = Some(color);
                    idx += consumed;
                } else {
                    break;
                }
            }
            39 => style.fg = None,
            40..=47 => style.bg = Some(AnsiColor::Standard((nums[idx] - 40) as u8)),
            48 => {
                if let Some((color, consumed)) = parse_extended_color(&nums[idx + 1..count]) {
                    style.bg = Some(color);
                    idx += consumed;
                } else {
                    break;
                }
            }
            49 => style.bg = None,
            90..=97 => style.fg = Some(AnsiColor::Bright((nums[idx] - 90) as u8)),
            100..=107 => style.bg = Some(AnsiColor::Bright((nums[idx] - 100) as u8)),
            _ => {}
        }
        idx += 1;
    }
}

/// Parses `5;n` (256-color) or `2;r;g;b` (truecolor) following a `38` or `48` code.
fn parse_extended_color(rest: &[u16]) -> Option<(AnsiColor, usize)> {
    match *rest.first()? {
        5 => {
            let n = *rest.get(1)?;
            if n <= 255 {
                Some((AnsiColor::Indexed(n as u8), 2))
            } else {
                None
            }
        }
        2 => {
            let r = *rest.get(1)?;
            let g = *rest.get(2)?;
            let b = *rest.get(3)?;
            if r <= 255 && g <= 255 && b <= 255 {
                Some((AnsiColor::Rgb(r as u8, g as u8, b as u8), 4))
            } else {
                None
            }
        }
        _ => None,
    }
}
