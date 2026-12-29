use alloc::vec::Vec;

use crate::language::Language;
use crate::lexer::{
    MODE_BLOCK_COMMENT, MODE_HTML_COMMENT, MODE_MD_FENCE_BACKTICK, MODE_MD_FENCE_TILDE,
    SpanBuilder, char_len_at, encode_md_fence, encode_state, highlight_line, is_ident_continue,
    md_fence_inner, md_fence_lang, scan_block_comment_body, scan_quoted_string, state_mode,
    state_param,
};
use crate::token::{LineState, StyledSpan, TokenKind};

pub(crate) fn highlight_html_line<'a>(
    line: &'a str,
    mut state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = SpanBuilder::new(line);
    let mut i = 0usize;

    if state_mode(state) == MODE_HTML_COMMENT {
        let (end, closed) = scan_html_comment_body(bytes, 0);
        out.push(0, end, TokenKind::Comment);
        i = end;
        state = if closed {
            LineState::INITIAL
        } else {
            encode_state(MODE_HTML_COMMENT, 1)
        };
    } else {
        state = LineState::INITIAL;
    }

    while i < len {
        // HTML comment <!-- ... -->
        if bytes[i..].starts_with(b"<!--") {
            let start = i;
            let (end, closed) = scan_html_comment_body(bytes, i + 4);
            out.push(start, end, TokenKind::Comment);
            i = end;
            if !closed {
                state = encode_state(MODE_HTML_COMMENT, 1);
                break;
            }
            continue;
        }

        // DOCTYPE declaration
        if bytes[i..].starts_with(b"<!") {
            let start = i;
            while i < len && bytes[i] != b'>' {
                i += char_len_at(line, i);
            }
            if i < len {
                i += 1;
            }
            out.push(start, i, TokenKind::Macro);
            continue;
        }

        // Tag <...> or </...>
        if bytes[i] == b'<'
            && i + 1 < len
            && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'/')
        {
            i = scan_html_tag(line, i, &mut out);
            continue;
        }

        // HTML entity &amp; / &#39; / &#x27;
        if bytes[i] == b'&' {
            let mut j = i + 1;
            while j < len && j - i <= 12 && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'#') {
                j += 1;
            }
            if j < len && bytes[j] == b';' && j > i + 1 {
                out.push(i, j + 1, TokenKind::Macro);
                i = j + 1;
                continue;
            }
        }

        let step = char_len_at(line, i);
        out.push(i, i + step, TokenKind::Plain);
        i += step;
    }

    (out.finish(), state)
}

fn scan_html_comment_body(bytes: &[u8], start: usize) -> (usize, bool) {
    let len = bytes.len();
    let mut i = start;
    while i + 2 < len {
        if bytes[i] == b'-' && bytes[i + 1] == b'-' && bytes[i + 2] == b'>' {
            return (i + 3, true);
        }
        i += 1;
    }
    (len, false)
}

fn scan_html_tag(line: &str, start: usize, out: &mut SpanBuilder<'_>) -> usize {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = start + 1;
    if i < len && bytes[i] == b'/' {
        i += 1;
    }
    out.push(start, i, TokenKind::Punctuation);

    // Tag name
    let name_start = i;
    while i < len && (is_ident_continue(bytes[i]) || bytes[i] == b'-' || bytes[i] == b':') {
        i += 1;
    }
    out.push(name_start, i, TokenKind::Keyword);

    // Attributes until '>'
    while i < len {
        if bytes[i] == b'>' {
            out.push(i, i + 1, TokenKind::Punctuation);
            return i + 1;
        }
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'>' {
            out.push(i, i + 2, TokenKind::Punctuation);
            return i + 2;
        }
        if bytes[i].is_ascii_whitespace() {
            let ws_start = i;
            while i < len && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            out.push(ws_start, i, TokenKind::Plain);
            continue;
        }
        if bytes[i] == b'=' {
            out.push(i, i + 1, TokenKind::Operator);
            i += 1;
            continue;
        }
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let str_start = i;
            let end = scan_quoted_string(line, i, bytes[i]);
            out.push(str_start, end, TokenKind::String);
            i = end;
            continue;
        }
        if bytes[i].is_ascii_alphabetic() || matches!(bytes[i], b'_' | b':' | b'@' | b'.') {
            let attr_start = i;
            while i < len
                && (is_ident_continue(bytes[i]) || matches!(bytes[i], b'-' | b':' | b'@' | b'.'))
            {
                i += 1;
            }
            out.push(attr_start, i, TokenKind::Attribute);
            continue;
        }
        let step = char_len_at(line, i);
        out.push(i, i + step, TokenKind::Plain);
        i += step;
    }
    len
}

pub(crate) fn highlight_css_line<'a>(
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
        // Block comment /* ... */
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

        // Strings
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let start = i;
            let end = scan_quoted_string(line, i, bytes[i]);
            out.push(start, end, TokenKind::String);
            i = end;
            continue;
        }

        // Attribute selector [...]
        if bytes[i] == b'[' {
            let start = i;
            i += 1;
            while i < len && bytes[i] != b']' {
                i += char_len_at(line, i);
            }
            if i < len {
                i += 1;
            }
            out.push(start, i, TokenKind::Attribute);
            continue;
        }

        // At-rule @media, @custom-variant, @import, @layer, @theme
        if bytes[i] == b'@' && i + 1 < len && bytes[i + 1].is_ascii_alphabetic() {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-') {
                i += 1;
            }
            out.push(start, i, TokenKind::Keyword);
            continue;
        }

        // Custom property --token-name
        if bytes[i] == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            let start = i;
            i += 2;
            while i < len && (is_ident_continue(bytes[i]) || bytes[i] == b'-') {
                i += 1;
            }
            out.push(start, i, TokenKind::Type);
            continue;
        }

        // Hex color #a626a4
        if bytes[i] == b'#' && i + 1 < len && bytes[i + 1].is_ascii_hexdigit() {
            let start = i;
            i += 1;
            while i < len && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            out.push(start, i, TokenKind::Number);
            continue;
        }

        // Class selector .foo-bar
        if bytes[i] == b'.' && i + 1 < len && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_' || bytes[i + 1] == b'-') {
            let start = i;
            i += 1;
            while i < len && (is_ident_continue(bytes[i]) || bytes[i] == b'-') {
                i += 1;
            }
            out.push(start, i, TokenKind::Type);
            continue;
        }

        // Numbers and units (e.g. 12px, 0.5rem, 100%)
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'%')
            {
                i += 1;
            }
            out.push(start, i, TokenKind::Number);
            continue;
        }

        // CSS function (var(, oklch(, calc() or property name before ':'
        if bytes[i].is_ascii_alphabetic() {
            let start = i;
            while i < len && (is_ident_continue(bytes[i]) || bytes[i] == b'-') {
                i += 1;
            }
            if i < len && bytes[i] == b'(' {
                out.push(start, i, TokenKind::Function);
            } else if i < len && bytes[i] == b':' && !(i + 1 < len && bytes[i + 1] == b':') {
                // Property declaration vs pseudo-selector (check if preceded by whitespace/indent)
                let preceded_by_ws = start == 0 || bytes[..start].iter().all(u8::is_ascii_whitespace);
                let kind = if preceded_by_ws {
                    TokenKind::Attribute
                } else {
                    TokenKind::Plain
                };
                out.push(start, i, kind);
            } else {
                out.push(start, i, TokenKind::Plain);
            }
            continue;
        }

        if matches!(bytes[i], b'{' | b'}' | b'(' | b')' | b';' | b',' | b':') {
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

pub(crate) fn highlight_markdown_line<'a>(
    line: &'a str,
    state: LineState,
) -> (Vec<StyledSpan<'a>>, LineState) {
    let mode = state_mode(state);

    // Inside a fenced code block (``` or ~~~)
    if mode == MODE_MD_FENCE_BACKTICK || mode == MODE_MD_FENCE_TILDE {
        let fence_char = if mode == MODE_MD_FENCE_BACKTICK {
            b'`'
        } else {
            b'~'
        };
        let min_len = usize::from(state_param(state).max(3));
        if is_closing_fence(line, fence_char, min_len) {
            let mut out = SpanBuilder::new(line);
            out.push(0, line.len(), TokenKind::Comment);
            return (out.finish(), LineState::INITIAL);
        }

        let embedded_lang = md_fence_lang(state);
        if embedded_lang != Language::Plain && embedded_lang != Language::Markdown {
            let inner = md_fence_inner(state);
            let (spans, next_inner) = highlight_line(embedded_lang, line, inner);
            let next_state = encode_md_fence(mode, state_param(state), embedded_lang, next_inner);
            return (spans, next_state);
        }

        let mut out = SpanBuilder::new(line);
        out.push(0, line.len(), TokenKind::String);
        return (out.finish(), state);
    }

    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = SpanBuilder::new(line);

    // Opening fenced code block (```lang or ~~~lang)
    if let Some((fence_char, fence_start, fence_end, lang)) = detect_opening_fence(line) {
        out.push(0, fence_start, TokenKind::Plain);
        out.push(fence_start, fence_end, TokenKind::Comment);
        if fence_end < len {
            out.push(fence_end, len, TokenKind::Attribute);
        }
        let next_mode = if fence_char == b'`' {
            MODE_MD_FENCE_BACKTICK
        } else {
            MODE_MD_FENCE_TILDE
        };
        let fence_len = (fence_end - fence_start).min(255) as u8;
        let next_state = encode_md_fence(next_mode, fence_len, lang, LineState::INITIAL);
        return (out.finish(), next_state);
    }

    let leading_ws = bytes.iter().take_while(|&&b| b == b' ').count();

    // ATX Heading: # Heading
    if leading_ws < len && bytes[leading_ws] == b'#' {
        let mut h = leading_ws;
        while h < len && bytes[h] == b'#' && h - leading_ws < 6 {
            h += 1;
        }
        if h == len || bytes[h] == b' ' || bytes[h] == b'\t' {
            out.push(0, leading_ws, TokenKind::Plain);
            out.push(leading_ws, h, TokenKind::Keyword);
            if h < len {
                out.push(h, len, TokenKind::Type);
            }
            return (out.finish(), LineState::INITIAL);
        }
    }

    // Blockquote: > ...
    if leading_ws < len && bytes[leading_ws] == b'>' {
        out.push(0, len, TokenKind::Comment);
        return (out.finish(), LineState::INITIAL);
    }

    // Inline markdown tokens: inline code `...`, bold **...**, links [label](url)
    let mut i = 0usize;

    // Leading list bullet (- , * , + )
    if leading_ws + 1 < len
        && matches!(bytes[leading_ws], b'-' | b'*' | b'+')
        && bytes[leading_ws + 1] == b' '
    {
        out.push(0, leading_ws, TokenKind::Plain);
        out.push(leading_ws, leading_ws + 1, TokenKind::Punctuation);
        i = leading_ws + 1;
    }

    while i < len {
        // Inline code `...`
        if bytes[i] == b'`' {
            let start = i;
            let mut ticks = 0usize;
            while i < len && bytes[i] == b'`' {
                ticks += 1;
                i += 1;
            }
            while i < len {
                if bytes[i] == b'`' {
                    let close_start = i;
                    while i < len && bytes[i] == b'`' {
                        i += 1;
                    }
                    if i - close_start == ticks {
                        break;
                    }
                } else {
                    i += char_len_at(line, i);
                }
            }
            out.push(start, i, TokenKind::String);
            continue;
        }

        // Bold **...**
        if i + 1 < len
            && bytes[i] == b'*'
            && bytes[i + 1] == b'*'
            && let Some(close_rel) = line[i + 2..].find("**")
        {
            let end = i + 2 + close_rel + 2;
            out.push(i, end, TokenKind::Keyword);
            i = end;
            continue;
        }

        // Link [label](url)
        if bytes[i] == b'['
            && let Some(close_bracket_rel) = line[i + 1..].find("](")
        {
            let close_bracket = i + 1 + close_bracket_rel;
            let url_start = close_bracket + 2;
            if let Some(close_paren_rel) = line[url_start..].find(')') {
                let close_paren = url_start + close_paren_rel;
                out.push(i, i + 1, TokenKind::Punctuation);
                out.push(i + 1, close_bracket, TokenKind::Function);
                out.push(close_bracket, url_start, TokenKind::Punctuation);
                out.push(url_start, close_paren, TokenKind::String);
                out.push(close_paren, close_paren + 1, TokenKind::Punctuation);
                i = close_paren + 1;
                continue;
            }
        }

        let step = char_len_at(line, i);
        out.push(i, i + step, TokenKind::Plain);
        i += step;
    }

    (out.finish(), LineState::INITIAL)
}

fn detect_opening_fence(line: &str) -> Option<(u8, usize, usize, Language)> {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    if i >= len || !matches!(bytes[i], b'`' | b'~') {
        return None;
    }
    let ch = bytes[i];
    let fence_start = i;
    while i < len && bytes[i] == ch {
        i += 1;
    }
    let fence_end = i;
    if fence_end - fence_start < 3 {
        return None;
    }
    let info = line[fence_end..].trim();
    // Backtick info strings cannot contain backticks per CommonMark.
    if ch == b'`' && info.contains('`') {
        return None;
    }
    let lang_token = info.split_whitespace().next().unwrap_or("");
    let lang = Language::parse(lang_token);
    Some((ch, fence_start, fence_end, lang))
}

fn is_closing_fence(line: &str, fence_char: u8, min_len: usize) -> bool {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    let start = i;
    while i < len && bytes[i] == fence_char {
        i += 1;
    }
    if i - start < min_len {
        return false;
    }
    line[i..].trim().is_empty()
}
