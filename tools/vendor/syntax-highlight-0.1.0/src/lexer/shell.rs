use alloc::vec::Vec;

use crate::lexer::{SpanBuilder, char_len_at, is_ident_continue, scan_quoted_string};
use crate::token::{LineState, StyledSpan, TokenKind};

const BASH_KEYWORDS: &[&str] = &[
    "break", "case", "continue", "declare", "do", "done", "elif", "else", "esac", "exit", "export",
    "false", "fi", "for", "function", "if", "in", "local", "readonly", "return", "set", "shift",
    "source", "then", "true", "unset", "until", "while",
];

pub(crate) fn highlight_bash_line<'a>(
    line: &'a str,
    _state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = SpanBuilder::new(line);

    if line.trim_start().starts_with('#') {
        out.push(0, len, TokenKind::Comment);
        return (out.finish(), LineState::INITIAL);
    }

    let mut i = 0usize;
    let mut expect_command = true;

    while i < len {
        if bytes[i].is_ascii_whitespace() {
            let start = i;
            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            out.push(start, i, TokenKind::Plain);
            continue;
        }

        // Inline comment preceded by whitespace
        if bytes[i] == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            out.push(i, len, TokenKind::Comment);
            break;
        }

        // Quoted string
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let start = i;
            let end = if bytes[i] == b'\'' {
                let mut j = i + 1;
                while j < len && bytes[j] != b'\'' {
                    j += char_len_at(line, j);
                }
                if j < len { j + 1 } else { len }
            } else {
                scan_quoted_string(line, i, b'"')
            };
            out.push(start, end, TokenKind::String);
            i = end;
            expect_command = false;
            continue;
        }

        // Shell variable: $VAR, ${VAR}, $1, $?, $@
        if bytes[i] == b'$' {
            let start = i;
            i += 1;
            if i < len && bytes[i] == b'{' {
                i += 1;
                while i < len && bytes[i] != b'}' {
                    i += char_len_at(line, i);
                }
                if i < len {
                    i += 1;
                }
            } else if i < len && (is_ident_continue(bytes[i]) || matches!(bytes[i], b'?' | b'@' | b'#' | b'*' | b'$')) {
                while i < len && is_ident_continue(bytes[i]) {
                    i += 1;
                }
                if i == start + 1 {
                    i += 1;
                }
            }
            out.push(start, i, TokenKind::Macro);
            expect_command = false;
            continue;
        }

        // Pipeline / command separators reset command position
        if matches!(bytes[i], b'|' | b';' | b'&' | b'>' | b'<') {
            let start = i;
            let b = bytes[i];
            i += 1;
            if i < len && bytes[i] == b && matches!(b, b'|' | b'&' | b'>' | b'<') {
                i += 1;
            }
            out.push(start, i, TokenKind::Operator);
            if matches!(b, b'|' | b';' | b'&') {
                expect_command = true;
            }
            continue;
        }

        // CLI flag (--flag or -f)
        if bytes[i] == b'-' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
            let start = i;
            while i < len && !bytes[i].is_ascii_whitespace() && !matches!(bytes[i], b'|' | b';' | b'&') {
                i += char_len_at(line, i);
            }
            out.push(start, i, TokenKind::Attribute);
            expect_command = false;
            continue;
        }

        // Word token (command, keyword, env assignment KEY=val, number, or argument)
        let start = i;
        while i < len
            && !bytes[i].is_ascii_whitespace()
            && !matches!(bytes[i], b'"' | b'\'' | b'$' | b'|' | b';' | b'&' | b'>' | b'<')
        {
            i += char_len_at(line, i);
        }
        let word = &line[start..i];

        if BASH_KEYWORDS.contains(&word) {
            out.push(start, i, TokenKind::Keyword);
            expect_command =
                matches!(word, "then" | "do" | "else" | "elif" | "if" | "while" | "until");
        } else if let Some(eq_off) = word.find('=')
            && eq_off > 0
            && word.as_bytes()[..eq_off].iter().all(|&b| is_ident_continue(b))
        {
            out.push(start, start + eq_off, TokenKind::Attribute);
            out.push(start + eq_off, start + eq_off + 1, TokenKind::Operator);
            out.push(start + eq_off + 1, i, TokenKind::Plain);
        } else if expect_command {
            out.push(start, i, TokenKind::Function);
            expect_command = false;
        } else if word.as_bytes().iter().all(u8::is_ascii_digit) {
            out.push(start, i, TokenKind::Number);
        } else {
            out.push(start, i, TokenKind::Plain);
        }
    }

    (out.finish(), LineState::INITIAL)
}
