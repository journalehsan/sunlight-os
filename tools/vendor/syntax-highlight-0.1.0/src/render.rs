use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use crate::ansi::AnsiStyle;
use crate::language::Language;
use crate::palette::ansi_color_rgba;
use crate::token::{OwnedSpan, StyledSpan, TokenKind};
use crate::{BuiltinHighlighter, CodeHighlighter};

/// Escapes HTML metacharacters (`&`, `<`, `>`, `"`, `'`).
pub fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    push_html_escaped(&mut out, text);
    out
}

/// Appends HTML-escaped `text` into `out`.
pub fn push_html_escaped(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
}

/// Renders a slice of [`StyledSpan`]s into HTML `<span>` markup with full HTML escaping.
pub fn render_html_spans(spans: &[StyledSpan<'_>]) -> String {
    let estimated: usize = spans.iter().map(|s| s.text.len() + 24).sum();
    let mut out = String::with_capacity(estimated);
    for span in spans {
        render_single_span(&mut out, span.text, span.kind);
    }
    out
}

/// Renders a slice of [`OwnedSpan`]s into HTML `<span>` markup with full HTML escaping.
pub fn render_html_owned_spans(spans: &[OwnedSpan]) -> String {
    let estimated: usize = spans.iter().map(|s| s.text.len() + 24).sum();
    let mut out = String::with_capacity(estimated);
    for span in spans {
        render_single_span(&mut out, &span.text, span.kind);
    }
    out
}

/// Renders multi-line span slices joined by `'\n'` into HTML markup.
pub fn render_html_lines(lines: &[Vec<StyledSpan<'_>>]) -> String {
    let mut out = String::new();
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        for span in line {
            render_single_span(&mut out, span.text, span.kind);
        }
    }
    out
}

/// Highlights `code` in `lang` using [`BuiltinHighlighter`] and renders HTML spans.
pub fn highlight_to_html(lang: Language, code: &str) -> String {
    let lines = BuiltinHighlighter.highlight_code(lang, code);
    render_html_lines(&lines)
}

fn render_single_span(out: &mut String, text: &str, kind: TokenKind) {
    if text.is_empty() {
        return;
    }

    if let Some(cls) = kind.css_class() {
        out.push_str("<span class=\"");
        out.push_str(cls);
        out.push_str("\">");
        push_html_escaped(out, text);
        out.push_str("</span>");
        return;
    }

    if let TokenKind::Ansi(style) = kind
        && !style.is_empty()
    {
        out.push_str("<span style=\"");
        push_ansi_inline_style(out, style);
        out.push_str("\">");
        push_html_escaped(out, text);
        out.push_str("</span>");
        return;
    }

    push_html_escaped(out, text);
}

fn push_ansi_inline_style(out: &mut String, style: AnsiStyle) {
    let mut need_sep = false;

    if let Some(fg) = style.fg {
        let [r, g, b, _] = ansi_color_rgba(fg, true);
        let _ = write!(out, "color:#{r:02x}{g:02x}{b:02x}");
        need_sep = true;
    }
    if let Some(bg) = style.bg {
        if need_sep {
            out.push(';');
        }
        let [r, g, b, _] = ansi_color_rgba(bg, true);
        let _ = write!(out, "background-color:#{r:02x}{g:02x}{b:02x}");
        need_sep = true;
    }
    if style.bold {
        if need_sep {
            out.push(';');
        }
        out.push_str("font-weight:700");
        need_sep = true;
    }
    if style.dim {
        if need_sep {
            out.push(';');
        }
        out.push_str("opacity:0.7");
        need_sep = true;
    }
    if style.italic {
        if need_sep {
            out.push(';');
        }
        out.push_str("font-style:italic");
        need_sep = true;
    }
    if style.underline {
        if need_sep {
            out.push(';');
        }
        out.push_str("text-decoration:underline");
    }
}
