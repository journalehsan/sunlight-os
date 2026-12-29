use alloc::vec::Vec;

use crate::lexer::{
    MODE_BLOCK_COMMENT, MODE_JS_TEMPLATE, SpanBuilder, char_len_at, encode_state,
    is_ident_continue, is_ident_start, is_operator_byte, is_punctuation_byte,
    scan_block_comment_body, scan_ident, scan_number, scan_quoted_string, state_mode,
};
use crate::token::{LineState, StyledSpan, TokenKind};

const JS_KEYWORDS: &[&str] = &[
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "let",
    "new",
    "null",
    "of",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

const TS_KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "asserts",
    "declare",
    "enum",
    "implements",
    "infer",
    "interface",
    "is",
    "keyof",
    "module",
    "namespace",
    "never",
    "override",
    "private",
    "protected",
    "public",
    "readonly",
    "satisfies",
    "type",
    "unknown",
];

const TS_BUILTIN_TYPES: &[&str] = &[
    "any", "bigint", "boolean", "number", "object", "string", "symbol",
];

pub(crate) fn highlight_js_ts_line<'a>(
    line: &'a str,
    state: LineState,
    is_ts: bool,
    is_jsx: bool,
) -> (Vec<StyledSpan<'a>>, LineState) {
    highlight(line, state, is_ts, is_jsx, None)
}

/// SunlightOS C and C++ adaptation of the upstream C-like scanner.
pub fn highlight_c_line(
    line: &str,
    state: LineState,
    cpp: bool,
) -> (Vec<StyledSpan<'_>>, LineState) {
    highlight(line, state, false, false, Some(cpp))
}

fn highlight(
    line: &str,
    mut state: LineState,
    is_ts: bool,
    is_jsx: bool,
    cpp: Option<bool>,
) -> (Vec<StyledSpan<'_>>, LineState) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = SpanBuilder::new(line);
    let mut i = 0usize;

    match state_mode(state) {
        MODE_BLOCK_COMMENT => {
            let (end, closed) = scan_block_comment_body(bytes, 0);
            out.push(0, end, TokenKind::Comment);
            i = end;
            state = if closed {
                LineState::INITIAL
            } else {
                encode_state(MODE_BLOCK_COMMENT, 1)
            };
        }
        MODE_JS_TEMPLATE => {
            let (end, closed) = scan_template_body(line, 0);
            out.push(0, end, TokenKind::String);
            i = end;
            state = if closed {
                LineState::INITIAL
            } else {
                encode_state(MODE_JS_TEMPLATE, 1)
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

        // Block comment
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let start = i;
            let (end, closed) = scan_block_comment_body(bytes, i + 2);
            out.push(start, end, TokenKind::Comment);
            i = end;
            if !closed {
                state = encode_state(MODE_BLOCK_COMMENT, 1);
                break;
            }
            continue;
        }

        // Template literal `...` (multi-line capable)
        if cpp.is_none() && bytes[i] == b'`' {
            let start = i;
            let (end, closed) = scan_template_body(line, i + 1);
            out.push(start, end, TokenKind::String);
            i = end;
            if !closed {
                state = encode_state(MODE_JS_TEMPLATE, 1);
                break;
            }
            continue;
        }

        // Single or double quoted string
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let start = i;
            let end = scan_quoted_string(line, i, bytes[i]);
            out.push(start, end, TokenKind::String);
            i = end;
            continue;
        }

        // Decorator @identifier
        if bytes[i] == b'@' && i + 1 < len && is_ident_start(bytes[i + 1]) {
            let start = i;
            let end = scan_ident(bytes, i + 1);
            out.push(start, end, TokenKind::Attribute);
            i = end;
            continue;
        }

        // JSX/TSX opening or closing tag name: <Tag or </Tag
        if is_jsx && bytes[i] == b'<' {
            let mut j = i + 1;
            let is_closing = j < len && bytes[j] == b'/';
            if is_closing {
                j += 1;
            }
            if j < len && bytes[j].is_ascii_alphabetic() {
                out.push(i, j, TokenKind::Punctuation);
                let tag_start = j;
                while j < len
                    && (is_ident_continue(bytes[j]) || bytes[j] == b'-' || bytes[j] == b'.')
                {
                    j += 1;
                }
                let tag_kind = if bytes[tag_start].is_ascii_uppercase() {
                    TokenKind::Type
                } else {
                    TokenKind::Keyword
                };
                out.push(tag_start, j, tag_kind);
                i = j;
                continue;
            }
        }

        // Numbers
        if bytes[i].is_ascii_digit() {
            let start = i;
            let end = scan_number(bytes, i);
            out.push(start, end, TokenKind::Number);
            i = end;
            continue;
        }

        // Identifiers, keywords, types, functions, JSX props
        if is_ident_start(bytes[i]) || bytes[i] == b'$' {
            let start = i;
            let mut end = i + 1;
            while end < len && (is_ident_continue(bytes[end]) || bytes[end] == b'$') {
                end += 1;
            }
            let ident = &line[start..end];
            if let Some(cxx) = cpp {
                let kind = match ident {
                    "bool" | "char" | "double" | "float" | "int" | "long" | "short" | "signed"
                    | "unsigned" | "void" | "size_t" | "_Bool" => TokenKind::Type,
                    "auto" | "break" | "case" | "const" | "continue" | "default" | "do"
                    | "else" | "enum" | "extern" | "for" | "goto" | "if" | "inline"
                    | "register" | "restrict" | "return" | "sizeof" | "static" | "struct"
                    | "switch" | "typedef" | "union" | "volatile" | "while" | "true" | "false" => {
                        TokenKind::Keyword
                    }
                    "class" | "constexpr" | "consteval" | "delete" | "explicit" | "friend"
                    | "namespace" | "new" | "nullptr" | "operator" | "override" | "private"
                    | "protected" | "public" | "template" | "this" | "throw" | "try" | "catch"
                    | "typename" | "using" | "virtual"
                        if cxx =>
                    {
                        TokenKind::Keyword
                    }
                    _ if start > 0 && bytes[start - 1] == b'#' => TokenKind::Macro,
                    _ if bytes.get(end) == Some(&b'(') => TokenKind::Function,
                    _ if bytes[start].is_ascii_uppercase() => TokenKind::Type,
                    _ => TokenKind::Plain,
                };
                out.push(start, end, kind);
            } else if JS_KEYWORDS.contains(&ident) || (is_ts && TS_KEYWORDS.contains(&ident)) {
                out.push(start, end, TokenKind::Keyword);
            } else if (is_ts && TS_BUILTIN_TYPES.contains(&ident))
                || ident.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
            {
                out.push(start, end, TokenKind::Type);
            } else if end < len && bytes[end] == b'(' {
                out.push(start, end, TokenKind::Function);
            } else if is_jsx && is_jsx_attr_assignment(bytes, end) {
                out.push(start, end, TokenKind::Attribute);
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

/// Scans template literal body starting after opening `` ` `` (or at byte 0 on continuation).
fn scan_template_body(line: &str, start: usize) -> (usize, bool) {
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
        if bytes[i] == b'`' {
            return (i + 1, true);
        }
        i += char_len_at(line, i);
    }
    (len, false)
}

fn is_jsx_attr_assignment(bytes: &[u8], end: usize) -> bool {
    end < bytes.len()
        && bytes[end] == b'='
        && end + 1 < bytes.len()
        && matches!(bytes[end + 1], b'"' | b'\'' | b'{')
}
