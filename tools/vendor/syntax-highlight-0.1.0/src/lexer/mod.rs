mod c_like;
pub use c_like::highlight_c_line;
mod data;
mod markup;
mod python;
mod rust;
mod shell;

use alloc::vec::Vec;

use crate::ansi::AnsiParser;
use crate::language::Language;
use crate::token::{LineState, StyledSpan, TokenKind};

pub(crate) const MODE_NORMAL: u8 = 0;
pub(crate) const MODE_BLOCK_COMMENT: u8 = 1;
pub(crate) const MODE_RUST_RAW_STR: u8 = 2;
pub(crate) const MODE_JS_TEMPLATE: u8 = 3;
pub(crate) const MODE_PY_TRIPLE_DOUBLE: u8 = 4;
pub(crate) const MODE_PY_TRIPLE_SINGLE: u8 = 5;
pub(crate) const MODE_HTML_COMMENT: u8 = 6;
pub(crate) const MODE_MD_FENCE_BACKTICK: u8 = 7;
pub(crate) const MODE_MD_FENCE_TILDE: u8 = 8;
pub(crate) const MODE_RUST_ATTR: u8 = 9;

/// Encodes a lexer mode and 8-bit parameter (depth, hash count, or fence length).
pub(crate) const fn encode_state(mode: u8, param: u8) -> LineState {
    LineState(((mode & 0x0f) as u32) | ((param as u32) << 8))
}

/// Encodes a Markdown fenced-block state carrying fence length, embedded language,
/// and compact inner multi-line state.
pub(crate) const fn encode_md_fence(
    mode: u8,
    fence_len: u8,
    lang: Language,
    inner: LineState,
) -> LineState {
    let inner_packed = pack_inner_state(inner);
    LineState(
        ((mode & 0x0f) as u32)
            | ((fence_len as u32) << 8)
            | ((lang.to_tag() as u32) << 16)
            | ((inner_packed as u32) << 24),
    )
}

pub(crate) const fn state_mode(state: LineState) -> u8 {
    (state.0 & 0x0f) as u8
}

pub(crate) const fn state_param(state: LineState) -> u8 {
    ((state.0 >> 8) & 0xff) as u8
}

pub(crate) const fn md_fence_lang(state: LineState) -> Language {
    Language::from_tag(((state.0 >> 16) & 0xff) as u8)
}

pub(crate) const fn md_fence_inner(state: LineState) -> LineState {
    unpack_inner_state(((state.0 >> 24) & 0xff) as u8)
}

const fn pack_inner_state(inner: LineState) -> u8 {
    let mode = state_mode(inner) & 0x0f;
    let param = state_param(inner);
    let clamped_param = if param > 15 { 15 } else { param };
    mode | (clamped_param << 4)
}

const fn unpack_inner_state(packed: u8) -> LineState {
    let mode = packed & 0x0f;
    let param = (packed >> 4) & 0x0f;
    encode_state(mode, param)
}

/// Highlights a single `line` in `lang` starting from `state`.
pub(crate) fn highlight_line<'a>(
    lang: Language,
    line: &'a str,
    state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    match lang {
        Language::Rust => rust::highlight_rust_line(line, state),
        Language::JavaScript => c_like::highlight_js_ts_line(line, state, false, false),
        Language::TypeScript => c_like::highlight_js_ts_line(line, state, true, false),
        Language::Jsx => c_like::highlight_js_ts_line(line, state, false, true),
        Language::Tsx => c_like::highlight_js_ts_line(line, state, true, true),
        Language::Python => python::highlight_python_line(line, state),
        Language::Bash => shell::highlight_bash_line(line, state),
        Language::Html => markup::highlight_html_line(line, state),
        Language::Css => markup::highlight_css_line(line, state),
        Language::Markdown => markup::highlight_markdown_line(line, state),
        Language::Json => data::highlight_json_line(line, state),
        Language::Toml => data::highlight_toml_line(line, state),
        Language::Yaml => data::highlight_yaml_line(line, state),
        Language::Sql => data::highlight_sql_line(line, state),
        Language::Diff => data::highlight_diff_line(line),
        Language::Ansi => (AnsiParser::parse_line(line), LineState::INITIAL),
        Language::Plain => {
            if line.is_empty() {
                (Vec::new(), LineState::INITIAL)
            } else {
                (
                    alloc::vec![StyledSpan::new(line, TokenKind::Plain)],
                    LineState::INITIAL,
                )
            }
        }
    }
}

/// Compact span accumulator that coalesces contiguous spans sharing a [`TokenKind`].
pub(crate) struct SpanBuilder<'a> {
    line: &'a str,
    ranges: Vec<(usize, usize, TokenKind)>,
}

impl<'a> SpanBuilder<'a> {
    pub(crate) fn new(line: &'a str) -> Self {
        Self {
            line,
            ranges: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, start: usize, end: usize, kind: TokenKind) {
        if start >= end {
            return;
        }
        if let Some(last) = self.ranges.last_mut()
            && last.1 == start
            && last.2 == kind
        {
            last.1 = end;
            return;
        }
        self.ranges.push((start, end, kind));
    }

    pub(crate) fn finish(self) -> Vec<StyledSpan<'a>> {
        self.ranges
            .into_iter()
            .map(|(start, end, kind)| StyledSpan::new(&self.line[start..end], kind))
            .collect()
    }
}

/// Returns the UTF-8 byte length of the character starting at `index`.
#[inline]
pub(crate) fn char_len_at(s: &str, index: usize) -> usize {
    s[index..].chars().next().map_or(0, char::len_utf8)
}

/// Scans a single-line quoted string starting at `start` (`bytes[start] == quote`),
/// handling backslash escapes safely across UTF-8 character boundaries.
pub(crate) fn scan_quoted_string(line: &str, start: usize, quote: u8) -> usize {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    while i < len {
        if bytes[i] == b'\\' {
            i += 1;
            if i < len {
                i += char_len_at(line, i);
            }
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += char_len_at(line, i);
    }
    len
}

/// Scans a non-nested `/* ... */` block comment body starting at `start`.
/// Returns `(end_index, closed)`.
pub(crate) fn scan_block_comment_body(bytes: &[u8], start: usize) -> (usize, bool) {
    let len = bytes.len();
    let mut i = start;
    while i + 1 < len {
        if bytes[i] == b'*' && bytes[i + 1] == b'/' {
            return (i + 2, true);
        }
        i += 1;
    }
    (len, false)
}

/// Scans an ASCII numeric literal starting at `start` (stops before `..` ranges).
pub(crate) fn scan_number(bytes: &[u8], start: usize) -> usize {
    let len = bytes.len();
    let mut i = start;
    if i + 1 < len
        && bytes[i] == b'0'
        && matches!(bytes[i + 1], b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
    {
        i += 2;
        while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        return i;
    }

    while i < len {
        let b = bytes[i];
        if b == b'.' {
            // Stop before `..` range operator or non-digit field/method access.
            if i + 1 < len && bytes[i + 1] == b'.' {
                break;
            }
            if i + 1 < len && bytes[i + 1].is_ascii_digit() {
                i += 1;
                continue;
            }
            break;
        }
        if matches!(b, b'e' | b'E') && i > start {
            i += 1;
            if i < len && matches!(bytes[i], b'+' | b'-') {
                i += 1;
            }
            continue;
        }
        if b.is_ascii_alphanumeric() || b == b'_' {
            i += 1;
        } else {
            break;
        }
    }
    i
}

#[inline]
pub(crate) fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

#[inline]
pub(crate) fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

pub(crate) fn scan_ident(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() && is_ident_continue(bytes[i]) {
        i += 1;
    }
    i
}

#[inline]
pub(crate) fn is_punctuation_byte(b: u8) -> bool {
    matches!(b, b'(' | b')' | b'{' | b'}' | b'[' | b']' | b';' | b',' | b'.' | b':')
}

#[inline]
pub(crate) fn is_operator_byte(b: u8) -> bool {
    matches!(
        b,
        b'+' | b'-' | b'*' | b'/' | b'%' | b'=' | b'!' | b'<' | b'>' | b'&' | b'|' | b'^' | b'~'
            | b'?'
    )
}
