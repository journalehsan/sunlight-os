use alloc::vec::Vec;

use crate::lexer::{
    MODE_BLOCK_COMMENT, SpanBuilder, char_len_at, encode_state, is_ident_start, is_operator_byte,
    is_punctuation_byte, scan_block_comment_body, scan_ident, scan_number, scan_quoted_string,
    state_mode,
};
use crate::token::{LineState, StyledSpan, TokenKind};

const SQL_KEYWORDS: &[&str] = &[
    "ALL",
    "ALTER",
    "AND",
    "AS",
    "ASC",
    "BEGIN",
    "BETWEEN",
    "BY",
    "CASCADE",
    "CASE",
    "CHECK",
    "COMMIT",
    "CONSTRAINT",
    "CREATE",
    "CROSS",
    "DEFAULT",
    "DELETE",
    "DESC",
    "DISTINCT",
    "DROP",
    "ELSE",
    "END",
    "EXISTS",
    "FALSE",
    "FOREIGN",
    "FROM",
    "FULL",
    "GROUP",
    "HAVING",
    "ILIKE",
    "IN",
    "INDEX",
    "INNER",
    "INSERT",
    "INTO",
    "IS",
    "JOIN",
    "KEY",
    "LEFT",
    "LIKE",
    "LIMIT",
    "NOT",
    "NULL",
    "OFFSET",
    "ON",
    "OR",
    "ORDER",
    "OUTER",
    "PRIMARY",
    "RECURSIVE",
    "REFERENCES",
    "RETURNING",
    "RIGHT",
    "ROLLBACK",
    "SELECT",
    "SET",
    "TABLE",
    "THEN",
    "TRUE",
    "UNION",
    "UNIQUE",
    "UPDATE",
    "VALUES",
    "VIEW",
    "WHEN",
    "WHERE",
    "WITH",
];

const SQL_TYPES: &[&str] = &[
    "BIGINT",
    "BIGSERIAL",
    "BLOB",
    "BOOL",
    "BOOLEAN",
    "BYTEA",
    "CHAR",
    "DATE",
    "DECIMAL",
    "DOUBLE",
    "FLOAT",
    "INT",
    "INTEGER",
    "JSON",
    "JSONB",
    "NUMERIC",
    "REAL",
    "SERIAL",
    "SMALLINT",
    "TEXT",
    "TIME",
    "TIMESTAMP",
    "TIMESTAMPTZ",
    "UUID",
    "VARCHAR",
];

pub(crate) fn highlight_json_line<'a>(
    line: &'a str,
    mut state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = SpanBuilder::new(line);
    let mut i = 0usize;

    if state_mode(state) == MODE_BLOCK_COMMENT {
        let (end, closed) = scan_block_comment_body(bytes, 0);
        out.push(0, end, TokenKind::Comment);
        i = end;
        state = if closed {
            LineState::INITIAL
        } else {
            encode_state(MODE_BLOCK_COMMENT, 1)
        };
    } else {
        state = LineState::INITIAL;
    }

    while i < len {
        // JSONC line comment
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            out.push(i, len, TokenKind::Comment);
            break;
        }
        // JSONC block comment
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
        // String or object key
        if bytes[i] == b'"' {
            let start = i;
            let end = scan_quoted_string(line, i, b'"');
            let mut j = end;
            while j < len && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let kind = if j < len && bytes[j] == b':' {
                TokenKind::Attribute
            } else {
                TokenKind::String
            };
            out.push(start, end, kind);
            i = end;
            continue;
        }
        // Number (including negative)
        if bytes[i].is_ascii_digit()
            || (bytes[i] == b'-' && i + 1 < len && bytes[i + 1].is_ascii_digit())
        {
            let start = i;
            if bytes[i] == b'-' {
                i += 1;
            }
            let end = scan_number(bytes, i);
            out.push(start, end, TokenKind::Number);
            i = end;
            continue;
        }
        // Booleans and null
        if is_ident_start(bytes[i]) {
            let start = i;
            let end = scan_ident(bytes, i);
            let word = &line[start..end];
            let kind = if matches!(word, "true" | "false" | "null") {
                TokenKind::Keyword
            } else {
                TokenKind::Plain
            };
            out.push(start, end, kind);
            i = end;
            continue;
        }
        if is_punctuation_byte(bytes[i]) {
            out.push(i, i + 1, TokenKind::Punctuation);
            i += 1;
            continue;
        }
        let step = char_len_at(line, i);
        out.push(i, i + step, TokenKind::Plain);
        i += step;
    }

    (out.finish(), state)
}

pub(crate) fn highlight_toml_line<'a>(
    line: &'a str,
    _state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    let mut out = SpanBuilder::new(line);
    let trimmed = line.trim_start();

    if trimmed.starts_with('#') {
        out.push(0, line.len(), TokenKind::Comment);
        return (out.finish(), LineState::INITIAL);
    }
    if trimmed.starts_with('[') {
        if let Some(comment_pos) = find_toml_comment(line) {
            out.push(0, comment_pos, TokenKind::Type);
            out.push(comment_pos, line.len(), TokenKind::Comment);
        } else {
            out.push(0, line.len(), TokenKind::Type);
        }
        return (out.finish(), LineState::INITIAL);
    }

    if let Some(eq_pos) = find_unquoted_byte(line, b'=') {
        out.push(0, eq_pos, TokenKind::Attribute);
        out.push(eq_pos, eq_pos + 1, TokenKind::Operator);
        highlight_toml_value(line, eq_pos + 1, &mut out);
        return (out.finish(), LineState::INITIAL);
    }

    highlight_toml_value(line, 0, &mut out);
    (out.finish(), LineState::INITIAL)
}

fn highlight_toml_value(line: &str, start: usize, out: &mut SpanBuilder<'_>) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = start;
    while i < len {
        if bytes[i] == b'#' {
            out.push(i, len, TokenKind::Comment);
            break;
        }
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let s = i;
            let end = scan_quoted_string(line, i, bytes[i]);
            out.push(s, end, TokenKind::String);
            i = end;
            continue;
        }
        if bytes[i].is_ascii_digit()
            || (bytes[i] == b'-' && i + 1 < len && bytes[i + 1].is_ascii_digit())
        {
            let s = i;
            if bytes[i] == b'-' {
                i += 1;
            }
            let end = scan_number(bytes, i);
            out.push(s, end, TokenKind::Number);
            i = end;
            continue;
        }
        if is_ident_start(bytes[i]) {
            let s = i;
            let end = scan_ident(bytes, i);
            let word = &line[s..end];
            let kind = if matches!(word, "true" | "false") {
                TokenKind::Keyword
            } else {
                TokenKind::Plain
            };
            out.push(s, end, kind);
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
}

pub(crate) fn highlight_yaml_line<'a>(
    line: &'a str,
    _state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = SpanBuilder::new(line);

    let trimmed = line.trim_start();
    if trimmed.starts_with('#') {
        out.push(0, len, TokenKind::Comment);
        return (out.finish(), LineState::INITIAL);
    }
    if trimmed == "---" || trimmed == "..." {
        out.push(0, len, TokenKind::Punctuation);
        return (out.finish(), LineState::INITIAL);
    }

    let mut i = bytes.iter().take_while(|&&b| b.is_ascii_whitespace()).count();
    if i > 0 {
        out.push(0, i, TokenKind::Plain);
    }

    // List item prefix "- "
    if i < len && bytes[i] == b'-' && (i + 1 == len || bytes[i + 1].is_ascii_whitespace()) {
        out.push(i, i + 1, TokenKind::Punctuation);
        i += 1;
        let ws_start = i;
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        out.push(ws_start, i, TokenKind::Plain);
    }

    // Mapping key: `key:` (colon followed by whitespace or EOL)
    if let Some(colon_pos) = find_yaml_key_colon(line, i) {
        out.push(i, colon_pos, TokenKind::Attribute);
        out.push(colon_pos, colon_pos + 1, TokenKind::Punctuation);
        i = colon_pos + 1;
    }

    highlight_yaml_value(line, i, &mut out);
    (out.finish(), LineState::INITIAL)
}

fn highlight_yaml_value(line: &str, start: usize, out: &mut SpanBuilder<'_>) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = start;
    while i < len {
        if bytes[i].is_ascii_whitespace() {
            let s = i;
            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            out.push(s, i, TokenKind::Plain);
            continue;
        }
        if bytes[i] == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            out.push(i, len, TokenKind::Comment);
            break;
        }
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let s = i;
            let end = scan_quoted_string(line, i, bytes[i]);
            out.push(s, end, TokenKind::String);
            i = end;
            continue;
        }
        // Anchors (&foo), aliases (*foo), tags (!str, !!int)
        if matches!(bytes[i], b'&' | b'*' | b'!') {
            let s = i;
            i += 1;
            while i < len && !bytes[i].is_ascii_whitespace() && !matches!(bytes[i], b',' | b']' | b'}') {
                i += char_len_at(line, i);
            }
            out.push(s, i, TokenKind::Macro);
            continue;
        }
        if bytes[i].is_ascii_digit()
            || (bytes[i] == b'-' && i + 1 < len && bytes[i + 1].is_ascii_digit())
        {
            let s = i;
            if bytes[i] == b'-' {
                i += 1;
            }
            let end = scan_number(bytes, i);
            // Verify the whole token is numeric (not e.g. `12-foo` unquoted string)
            if end == len || bytes[end].is_ascii_whitespace() || matches!(bytes[end], b',' | b']' | b'}') {
                out.push(s, end, TokenKind::Number);
                i = end;
                continue;
            }
            i = s;
        }
        if matches!(bytes[i], b'[' | b']' | b'{' | b'}' | b',' | b':') {
            out.push(i, i + 1, TokenKind::Punctuation);
            i += 1;
            continue;
        }
        // Unquoted scalar token
        let s = i;
        while i < len
            && !bytes[i].is_ascii_whitespace()
            && !matches!(bytes[i], b',' | b']' | b'}' | b'[' | b'{')
        {
            i += char_len_at(line, i);
        }
        let word = &line[s..i];
        let kind = if word.eq_ignore_ascii_case("true")
            || word.eq_ignore_ascii_case("false")
            || word.eq_ignore_ascii_case("null")
            || word.eq_ignore_ascii_case("yes")
            || word.eq_ignore_ascii_case("no")
            || word == "~"
        {
            TokenKind::Keyword
        } else {
            TokenKind::String
        };
        out.push(s, i, kind);
    }
}

pub(crate) fn highlight_sql_line<'a>(
    line: &'a str,
    mut state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = SpanBuilder::new(line);
    let mut i = 0usize;

    if state_mode(state) == MODE_BLOCK_COMMENT {
        let (end, closed) = scan_block_comment_body(bytes, 0);
        out.push(0, end, TokenKind::Comment);
        i = end;
        state = if closed {
            LineState::INITIAL
        } else {
            encode_state(MODE_BLOCK_COMMENT, 1)
        };
    } else {
        state = LineState::INITIAL;
    }

    while i < len {
        // SQL line comment -- ...
        if i + 1 < len && bytes[i] == b'-' && bytes[i + 1] == b'-' {
            out.push(i, len, TokenKind::Comment);
            break;
        }
        // SQL block comment /* ... */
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
        // Single-quoted SQL string (with '' escape)
        if bytes[i] == b'\'' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\'' {
                    i += 1;
                    if i < len && bytes[i] == b'\'' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                i += char_len_at(line, i);
            }
            out.push(start, i, TokenKind::String);
            continue;
        }
        // Quoted identifier ("col" or `col`)
        if bytes[i] == b'"' || bytes[i] == b'`' {
            let start = i;
            let end = scan_quoted_string(line, i, bytes[i]);
            out.push(start, end, TokenKind::Attribute);
            i = end;
            continue;
        }
        // Numbers
        if bytes[i].is_ascii_digit() {
            let start = i;
            let end = scan_number(bytes, i);
            out.push(start, end, TokenKind::Number);
            i = end;
            continue;
        }
        // Identifiers / keywords / types / functions
        if is_ident_start(bytes[i]) {
            let start = i;
            let end = scan_ident(bytes, i);
            let word = &line[start..end];
            if is_sql_keyword(word) {
                out.push(start, end, TokenKind::Keyword);
            } else if is_sql_type(word) {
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

pub(crate) fn highlight_diff_line<'a>(line: &'a str) -> (Vec<StyledSpan<'a>>, LineState) {
    if line.is_empty() {
        return (Vec::new(), LineState::INITIAL);
    }
    let kind = if line.starts_with("+++")
        || line.starts_with("---")
        || line.starts_with("diff ")
        || line.starts_with("index ")
    {
        TokenKind::Comment
    } else if line.starts_with("@@") {
        TokenKind::Attribute
    } else if line.starts_with('+') {
        TokenKind::DiffAdd
    } else if line.starts_with('-') {
        TokenKind::DiffDel
    } else {
        TokenKind::Plain
    };
    (alloc::vec![StyledSpan::new(line, kind)], LineState::INITIAL)
}

fn is_sql_keyword(word: &str) -> bool {
    SQL_KEYWORDS.iter().any(|kw| kw.eq_ignore_ascii_case(word))
}

fn is_sql_type(word: &str) -> bool {
    SQL_TYPES.iter().any(|ty| ty.eq_ignore_ascii_case(word))
}

fn find_toml_comment(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = scan_quoted_string(line, i, bytes[i]);
            continue;
        }
        if bytes[i] == b'#' {
            return Some(i);
        }
        i += char_len_at(line, i);
    }
    None
}

fn find_unquoted_byte(line: &str, needle: u8) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            return None;
        }
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = scan_quoted_string(line, i, bytes[i]);
            continue;
        }
        if bytes[i] == needle {
            return Some(i);
        }
        i += char_len_at(line, i);
    }
    None
}

fn find_yaml_key_colon(line: &str, start: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let len = bytes.len();
    if start >= len || bytes[start] == b'#' {
        return None;
    }
    let mut i = start;
    if bytes[i] == b'"' || bytes[i] == b'\'' {
        let end = scan_quoted_string(line, i, bytes[i]);
        if end < len && bytes[end] == b':' && (end + 1 == len || bytes[end + 1].is_ascii_whitespace()) {
            return Some(end);
        }
        return None;
    }
    while i < len {
        if bytes[i] == b':' && (i + 1 == len || bytes[i + 1].is_ascii_whitespace()) {
            return if i > start { Some(i) } else { None };
        }
        if matches!(bytes[i], b'#' | b'[' | b'{' | b'"' | b'\'') {
            return None;
        }
        i += char_len_at(line, i);
    }
    None
}

