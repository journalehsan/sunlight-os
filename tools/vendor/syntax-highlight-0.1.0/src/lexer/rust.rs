use alloc::vec::Vec;

use crate::lexer::{
    MODE_BLOCK_COMMENT, MODE_NORMAL, MODE_RUST_ATTR, MODE_RUST_RAW_STR, SpanBuilder, char_len_at,
    encode_state, is_ident_start, is_operator_byte, is_punctuation_byte, scan_ident, scan_number,
    scan_quoted_string, state_mode, state_param,
};
use crate::token::{LineState, StyledSpan, TokenKind};

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
    "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
    "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true",
    "type", "unsafe", "use", "where", "while",
];

const RUST_PRIMITIVE_TYPES: &[&str] = &[
    "bool", "char", "str", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64",
    "u128", "usize", "f32", "f64",
];

pub(crate) fn highlight_rust_line<'a>(
    line: &'a str,
    mut state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = SpanBuilder::new(line);
    let mut i = 0usize;

    // Resume multi-line construct if active from previous line.
    match state_mode(state) {
        MODE_BLOCK_COMMENT => {
            let depth = state_param(state).max(1);
            let (end, rem_depth) = scan_nested_block_comment(bytes, 0, depth);
            out.push(0, end, TokenKind::Comment);
            i = end;
            state = if rem_depth == 0 {
                LineState::INITIAL
            } else {
                encode_state(MODE_BLOCK_COMMENT, rem_depth)
            };
        }
        MODE_RUST_RAW_STR => {
            let hashes = usize::from(state_param(state));
            let (end, closed) = scan_raw_string_body(bytes, 0, hashes);
            out.push(0, end, TokenKind::String);
            i = end;
            state = if closed {
                LineState::INITIAL
            } else {
                encode_state(MODE_RUST_RAW_STR, hashes.min(255) as u8)
            };
        }
        MODE_RUST_ATTR => {
            let depth = state_param(state).max(1);
            let (end, rem_depth) = scan_rust_attr_body(line, 0, depth);
            out.push(0, end, TokenKind::Attribute);
            i = end;
            state = if rem_depth == 0 {
                LineState::INITIAL
            } else {
                encode_state(MODE_RUST_ATTR, rem_depth)
            };
        }
        _ => {
            state = LineState::INITIAL;
        }
    }

    while i < len {
        // Line comment
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            out.push(i, len, TokenKind::Comment);
            break;
        }

        // Nested block comment /* ... */
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let start = i;
            let (end, rem_depth) = scan_nested_block_comment(bytes, i + 2, 1);
            out.push(start, end, TokenKind::Comment);
            i = end;
            if rem_depth > 0 {
                state = encode_state(MODE_BLOCK_COMMENT, rem_depth);
                break;
            }
            continue;
        }

        // Attribute #[...] or #![...]
        if bytes[i] == b'#'
            && i + 1 < len
            && (bytes[i + 1] == b'['
                || (bytes[i + 1] == b'!' && i + 2 < len && bytes[i + 2] == b'['))
        {
            let start = i;
            let bracket_pos = if bytes[i + 1] == b'[' { i + 2 } else { i + 3 };
            let (end, rem_depth) = scan_rust_attr_body(line, bracket_pos, 1);
            out.push(start, end, TokenKind::Attribute);
            i = end;
            if rem_depth > 0 {
                state = encode_state(MODE_RUST_ATTR, rem_depth);
                break;
            }
            continue;
        }

        // Raw strings: r"...", r#"..."#, br#"..."#, cr#"..."#
        if let Some((body_start, hashes)) = detect_rust_raw_string_start(bytes, i) {
            let start = i;
            let (end, closed) = scan_raw_string_body(bytes, body_start, hashes);
            out.push(start, end, TokenKind::String);
            i = end;
            if !closed {
                state = encode_state(MODE_RUST_RAW_STR, hashes.min(255) as u8);
                break;
            }
            continue;
        }

        // Byte or C string literals: b"..." or c"..."
        if (bytes[i] == b'b' || bytes[i] == b'c') && i + 1 < len && bytes[i + 1] == b'"' {
            let start = i;
            let end = scan_quoted_string(line, i + 1, b'"');
            out.push(start, end, TokenKind::String);
            i = end;
            continue;
        }

        // Byte char literal: b'a'
        if bytes[i] == b'b'
            && i + 1 < len
            && bytes[i + 1] == b'\''
            && let Some(end) = try_scan_char_literal(line, i + 1)
        {
            out.push(i, end, TokenKind::String);
            i = end;
            continue;
        }

        // Regular string literal
        if bytes[i] == b'"' {
            let start = i;
            let end = scan_quoted_string(line, i, b'"');
            out.push(start, end, TokenKind::String);
            i = end;
            continue;
        }

        // Char literal vs lifetime ('a, 'static, '_)
        if bytes[i] == b'\'' {
            if let Some(end) = try_scan_char_literal(line, i) {
                out.push(i, end, TokenKind::String);
                i = end;
                continue;
            }
            if i + 1 < len && is_ident_start(bytes[i + 1]) {
                let start = i;
                let end = scan_ident(bytes, i + 1);
                out.push(start, end, TokenKind::Attribute);
                i = end;
                continue;
            }
        }

        // Number
        if bytes[i].is_ascii_digit() {
            let start = i;
            let end = scan_number(bytes, i);
            out.push(start, end, TokenKind::Number);
            i = end;
            continue;
        }

        // Identifier / keyword / macro / type / function
        if is_ident_start(bytes[i]) {
            let start = i;
            let end = scan_ident(bytes, i);
            let ident = &line[start..end];
            if end < len && bytes[end] == b'!' && !(end + 1 < len && bytes[end + 1] == b'=') {
                out.push(start, end + 1, TokenKind::Macro);
                i = end + 1;
            } else if RUST_KEYWORDS.contains(&ident) {
                out.push(start, end, TokenKind::Keyword);
                i = end;
            } else if RUST_PRIMITIVE_TYPES.contains(&ident)
                || ident.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
            {
                out.push(start, end, TokenKind::Type);
                i = end;
            } else if end < len && bytes[end] == b'(' {
                out.push(start, end, TokenKind::Function);
                i = end;
            } else {
                out.push(start, end, TokenKind::Plain);
                i = end;
            }
            continue;
        }

        if is_punctuation_byte(bytes[i]) {
            out.push(i, i + 1, TokenKind::Punctuation);
            i += 1;
            continue;
        }

        if is_operator_byte(bytes[i]) {
            out.push(i, i + 1, TokenKind::Operator);
            i += 1;
            continue;
        }

        let step = char_len_at(line, i);
        out.push(i, i + step, TokenKind::Plain);
        i += step;
    }

    if state_mode(state) == MODE_NORMAL {
        state = LineState::INITIAL;
    }

    (out.finish(), state)
}

/// Scans nested Rust block comments (`/* /* */ */`). Returns `(end_index, remaining_depth)`.
fn scan_nested_block_comment(bytes: &[u8], start: usize, mut depth: u8) -> (usize, u8) {
    let len = bytes.len();
    let mut i = start;
    while i < len {
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            depth = depth.saturating_add(1);
            i += 2;
            continue;
        }
        if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
            depth = depth.saturating_sub(1);
            i += 2;
            if depth == 0 {
                return (i, 0);
            }
            continue;
        }
        i += 1;
    }
    (len, depth)
}

/// Detects the opening delimiter of a Rust raw string (`r"`, `r#"`, `br#"`, `cr#"`).
/// Returns `Some((body_start, hash_count))`.
fn detect_rust_raw_string_start(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    let len = bytes.len();
    let mut j = start;
    if j < len && (bytes[j] == b'b' || bytes[j] == b'c') {
        j += 1;
    }
    if j >= len || bytes[j] != b'r' {
        return None;
    }
    j += 1;
    let mut hashes = 0usize;
    while j < len && bytes[j] == b'#' {
        hashes += 1;
        j += 1;
    }
    if j < len && bytes[j] == b'"' {
        Some((j + 1, hashes))
    } else {
        None
    }
}

/// Scans inside a Rust raw string until `"` followed by `hashes` `#` bytes.
fn scan_raw_string_body(bytes: &[u8], start: usize, hashes: usize) -> (usize, bool) {
    let len = bytes.len();
    let mut j = start;
    while j < len {
        if bytes[j] == b'"' {
            let mut matched = 0usize;
            while matched < hashes && j + 1 + matched < len && bytes[j + 1 + matched] == b'#' {
                matched += 1;
            }
            if matched == hashes {
                return (j + 1 + hashes, true);
            }
        }
        j += 1;
    }
    (len, false)
}

/// Scans inside a Rust attribute (`#[...]`) tracking bracket depth and skipping embedded strings.
fn scan_rust_attr_body(line: &str, start: usize, mut depth: u8) -> (usize, u8) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = start;
    while i < len {
        if let Some((body_start, hashes)) = detect_rust_raw_string_start(bytes, i) {
            let (end, _) = scan_raw_string_body(bytes, body_start, hashes);
            i = end;
            continue;
        }
        if bytes[i] == b'"' {
            i = scan_quoted_string(line, i, b'"');
            continue;
        }
        if bytes[i] == b'[' {
            depth = depth.saturating_add(1);
            i += 1;
            continue;
        }
        if bytes[i] == b']' {
            depth = depth.saturating_sub(1);
            i += 1;
            if depth == 0 {
                return (i, 0);
            }
            continue;
        }
        i += char_len_at(line, i);
    }
    (len, depth)
}

/// Attempts to scan a Rust char literal starting at `start` (`bytes[start] == b'\''`).
fn try_scan_char_literal(line: &str, start: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    if i >= len || bytes[i] == b'\'' {
        return None;
    }
    if bytes[i] == b'\\' {
        i += 1;
        if i >= len {
            return None;
        }
        // Handle \xNN, \u{...}, or single-char escape (\n, \t, \', \\, etc.)
        if bytes[i] == b'u' && i + 1 < len && bytes[i + 1] == b'{' {
            i += 2;
            while i < len && bytes[i] != b'}' {
                if !bytes[i].is_ascii_hexdigit() && bytes[i] != b'_' {
                    return None;
                }
                i += 1;
            }
            if i >= len {
                return None;
            }
            i += 1; // '}'
        } else if bytes[i] == b'x' && i + 2 < len {
            i += 3;
        } else {
            i += char_len_at(line, i);
        }
        if i < len && bytes[i] == b'\'' {
            return Some(i + 1);
        }
        return None;
    }

    let ch_len = char_len_at(line, i);
    let close = i + ch_len;
    if close < len && bytes[close] == b'\'' {
        Some(close + 1)
    } else {
        None
    }
}

