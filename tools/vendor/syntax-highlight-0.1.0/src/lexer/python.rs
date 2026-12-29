use alloc::vec::Vec;

use crate::lexer::{
    MODE_PY_TRIPLE_DOUBLE, MODE_PY_TRIPLE_SINGLE, SpanBuilder, char_len_at, encode_state,
    is_ident_continue, is_ident_start, is_operator_byte, is_punctuation_byte, scan_ident,
    scan_number, scan_quoted_string, state_mode,
};
use crate::token::{LineState, StyledSpan, TokenKind};

const PYTHON_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "case", "class",
    "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if",
    "import", "in", "is", "lambda", "match", "nonlocal", "not", "or", "pass", "raise", "return",
    "try", "while", "with", "yield",
];

const PYTHON_BUILTIN_TYPES: &[&str] = &[
    "bool", "bytes", "dict", "float", "frozenset", "int", "list", "object", "set", "str", "tuple",
    "type",
];

pub(crate) fn highlight_python_line<'a>(
    line: &'a str,
    mut state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = SpanBuilder::new(line);
    let mut i = 0usize;

    match state_mode(state) {
        MODE_PY_TRIPLE_DOUBLE => {
            let (end, closed) = scan_triple_quoted_body(line, 0, b'"');
            out.push(0, end, TokenKind::String);
            i = end;
            state = if closed {
                LineState::INITIAL
            } else {
                encode_state(MODE_PY_TRIPLE_DOUBLE, 1)
            };
        }
        MODE_PY_TRIPLE_SINGLE => {
            let (end, closed) = scan_triple_quoted_body(line, 0, b'\'');
            out.push(0, end, TokenKind::String);
            i = end;
            state = if closed {
                LineState::INITIAL
            } else {
                encode_state(MODE_PY_TRIPLE_SINGLE, 1)
            };
        }
        _ => {
            state = LineState::INITIAL;
        }
    }

    while i < len {
        // Line comment
        if bytes[i] == b'#' {
            out.push(i, len, TokenKind::Comment);
            break;
        }

        // Decorator @foo.bar
        if bytes[i] == b'@' && i + 1 < len && is_ident_start(bytes[i + 1]) {
            let start = i;
            let mut end = i + 1;
            while end < len && (is_ident_continue(bytes[end]) || bytes[end] == b'.') {
                end += 1;
            }
            out.push(start, end, TokenKind::Attribute);
            i = end;
            continue;
        }

        // String prefix (f, r, b, u, fr, rf, br, rb) + quote
        if let Some((quote_pos, quote)) = detect_prefixed_string(bytes, i) {
            let start = i;
            if quote_pos + 2 < len && bytes[quote_pos + 1] == quote && bytes[quote_pos + 2] == quote
            {
                let (end, closed) = scan_triple_quoted_body(line, quote_pos + 3, quote);
                out.push(start, end, TokenKind::String);
                i = end;
                if !closed {
                    let mode = if quote == b'"' {
                        MODE_PY_TRIPLE_DOUBLE
                    } else {
                        MODE_PY_TRIPLE_SINGLE
                    };
                    state = encode_state(mode, 1);
                    break;
                }
            } else {
                let end = scan_quoted_string(line, quote_pos, quote);
                out.push(start, end, TokenKind::String);
                i = end;
            }
            continue;
        }

        // Triple-quoted string """...""" or '''...'''
        if (bytes[i] == b'"' || bytes[i] == b'\'')
            && i + 2 < len
            && bytes[i + 1] == bytes[i]
            && bytes[i + 2] == bytes[i]
        {
            let quote = bytes[i];
            let start = i;
            let (end, closed) = scan_triple_quoted_body(line, i + 3, quote);
            out.push(start, end, TokenKind::String);
            i = end;
            if !closed {
                let mode = if quote == b'"' {
                    MODE_PY_TRIPLE_DOUBLE
                } else {
                    MODE_PY_TRIPLE_SINGLE
                };
                state = encode_state(mode, 1);
                break;
            }
            continue;
        }

        // Regular single/double quoted string
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let start = i;
            let end = scan_quoted_string(line, i, bytes[i]);
            out.push(start, end, TokenKind::String);
            i = end;
            continue;
        }

        // Number
        if bytes[i].is_ascii_digit() {
            let start = i;
            let end = scan_number(bytes, i);
            out.push(start, end, TokenKind::Number);
            i = end;
            continue;
        }

        // Identifier / keyword / type / function
        if is_ident_start(bytes[i]) {
            let start = i;
            let end = scan_ident(bytes, i);
            let ident = &line[start..end];
            if PYTHON_KEYWORDS.contains(&ident) {
                out.push(start, end, TokenKind::Keyword);
            } else if PYTHON_BUILTIN_TYPES.contains(&ident)
                || ident.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
            {
                out.push(start, end, TokenKind::Type);
            } else if end < len && bytes[end] == b'(' {
                out.push(start, end, TokenKind::Function);
            } else {
                out.push(start, end, TokenKind::Plain);
            }
            i = end;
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

    (out.finish(), state)
}

fn detect_prefixed_string(bytes: &[u8], start: usize) -> Option<(usize, u8)> {
    let len = bytes.len();
    let is_prefix_char = |b: u8| matches!(b.to_ascii_lowercase(), b'f' | b'r' | b'b' | b'u');
    if !is_prefix_char(bytes[start]) {
        return None;
    }
    if start + 1 < len && matches!(bytes[start + 1], b'"' | b'\'') {
        return Some((start + 1, bytes[start + 1]));
    }
    if start + 2 < len
        && is_prefix_char(bytes[start + 1])
        && matches!(bytes[start + 2], b'"' | b'\'')
    {
        return Some((start + 2, bytes[start + 2]));
    }
    None
}

fn scan_triple_quoted_body(line: &str, start: usize, quote: u8) -> (usize, bool) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = start;
    while i < len {
        if bytes[i] == b'\\' {
            i += 1;
            if i < len {
                i += char_len_at(line, i);
            }
            continue;
        }
        if i + 2 < len && bytes[i] == quote && bytes[i + 1] == quote && bytes[i + 2] == quote {
            return (i + 3, true);
        }
        i += char_len_at(line, i);
    }
    (len, false)
}
