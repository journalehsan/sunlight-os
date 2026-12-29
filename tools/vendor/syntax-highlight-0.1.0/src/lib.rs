#![no_std]
#![forbid(unsafe_code)]

//! Zero-dependency `#![no_std]` (`alloc`-only) syntax highlighter and ANSI SGR parser.
//!
//! Designed for streaming code blocks, build-time SSG rendering, and GPU/canvas
//! text renderers without pulling in heavy regex or TextMate grammar bundles.

extern crate alloc;

pub mod ansi;
pub mod language;
pub mod lexer;
pub mod palette;
pub mod render;
pub mod token;

use alloc::vec::Vec;

pub use ansi::{AnsiColor, AnsiParser, AnsiStyle};
pub use language::Language;
pub use palette::{ansi_color_rgba, token_rgba};
pub use render::{
    highlight_to_html, html_escape, render_html_lines, render_html_owned_spans, render_html_spans,
};
pub use token::{LineState, OwnedSpan, StyledSpan, TokenKind};

/// Trait for incremental line-oriented syntax highlighters.
pub trait CodeHighlighter {
    /// Highlights a single line starting from `state`, returning borrowed spans
    /// and the resulting state to pass into the next line.
    fn highlight_line<'a>(
        &self,
        lang: Language,
        line: &'a str,
        state: LineState,
    ) -> (Vec<StyledSpan<'a>>, LineState);

    /// Highlights a multi-line source string, returning one span list per line.
    fn highlight_code<'a>(&self, lang: Language, code: &'a str) -> Vec<Vec<StyledSpan<'a>>> {
        let mut state = LineState::INITIAL;
        let mut lines = Vec::new();
        for line in code.split('\n') {
            let (spans, next_state) = self.highlight_line(lang, line, state);
            lines.push(spans);
            state = next_state;
        }
        lines
    }
}

/// Stateless built-in syntax highlighter supporting all [`Language`] variants.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinHighlighter;

impl BuiltinHighlighter {
    /// Creates a new stateless [`BuiltinHighlighter`].
    pub const fn new() -> Self {
        Self
    }
}

impl CodeHighlighter for BuiltinHighlighter {
    fn highlight_line<'a>(
        &self,
        lang: Language,
        line: &'a str,
        state: LineState,
    ) -> (Vec<StyledSpan<'a>>, LineState) {
        lexer::highlight_line(lang, line, state)
    }
}
