# syntax-highlight

Zero-dependency `#![no_std]` (`alloc`-only), `#![forbid(unsafe_code)]` syntax highlighter and ANSI SGR escape-sequence parser in Rust.

## Features

- **17 languages and aliases**: `bash` (`sh`, `shell`, `shellscript`, `zsh`), `css`, `diff` (`patch`), `html`, `javascript` (`js`), `json` (`jsonc`), `jsx`, `markdown` (`md`), `python` (`py`), `rust` (`rs`), `sql`, `toml`, `tsx`, `typescript` (`ts`), `yaml` (`yml`), `ansi`, and `plain`.
- **Incremental line-by-line lexing**: `CodeHighlighter::highlight_line` threads a compact `LineState(u32)` across lines for multi-line block comments, Rust raw strings, JavaScript/TypeScript template literals, Python triple-quoted strings, HTML comments, Rust multi-line attributes, and Markdown fenced code blocks.
- **ANSI SGR parser**: `AnsiParser::parse_line` parses reset, bold, dim, italic, underline, 16-color, 256-color (`38;5;n` / `48;5;n`), and 24-bit truecolor (`38;2;r;g;b` / `48;2;r;g;b`) with stateless per-line reset and UTF-8-safe malformed sequence stripping.
- **Dual-host rendering helpers**: `TokenKind::css_class()` emits `.hl-*` class names, `render_html_spans` renders HTML-escaped `<span>` markup, and `token_rgba(kind, dark)` returns matching Light/Dark sRGB RGBA tuples for canvas/GPU renderers.
- **Pluggable trait**: Implement `CodeHighlighter` to swap in custom grammars while reusing `StyledSpan`, `OwnedSpan`, `LineState`, `token_rgba`, and `render_html_spans`.

## Usage

```rust
use syntax_highlight::{
    BuiltinHighlighter, CodeHighlighter, Language, LineState, render_html_spans, token_rgba,
};

let hl = BuiltinHighlighter::new();
let (spans, state) = hl.highlight_line(Language::Rust, "fn main() {}", LineState::INITIAL);
assert_eq!(state, LineState::INITIAL);

let html = render_html_spans(&spans);
assert!(html.contains("<span class=\"hl-kw\">fn</span>"));

let dark_kw = token_rgba(spans[0].kind, true);
assert_eq!(dark_kw, [0xc6, 0x78, 0xdd, 0xff]);
```

## License

Dual-licensed under `MIT OR Apache-2.0`.
