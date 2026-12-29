//! Optional cooperative, viewport-oriented decoration provider.
use super::{
    editor_scheme::EditorScheme, Decoration, DecorationStyle, EditorDocument, TextPosition,
    TextRange,
};
use alloc::{collections::BTreeMap, vec::Vec};
use syntax_highlight::{
    BuiltinHighlighter, CodeHighlighter, Language as Grammar, LineState, StyledSpan, TokenKind,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    Plain,
    Rust,
    C,
    Cpp,
    Python,
    JavaScript,
    TypeScript,
    Html,
    Css,
    Json,
    Toml,
    Yaml,
    Markdown,
    Shell,
    Sql,
    Xml,
    Ini,
    Diff,
}

use Language::{
    Cpp, Css, Diff, Html, Ini, JavaScript, Json, Markdown, Plain, Python, Rust, Shell, Sql, Toml,
    TypeScript, Xml, Yaml, C,
};
pub const LANGUAGES: &[(Language, &str)] = &[
    (Plain, "Plain Text"),
    (Rust, "Rust"),
    (C, "C"),
    (Cpp, "C++"),
    (Python, "Python"),
    (JavaScript, "JavaScript"),
    (TypeScript, "TypeScript"),
    (Html, "HTML"),
    (Css, "CSS"),
    (Json, "JSON"),
    (Toml, "TOML"),
    (Yaml, "YAML"),
    (Markdown, "Markdown"),
    (Shell, "Shell / Bash"),
    (Sql, "SQL"),
    (Xml, "XML"),
    (Ini, "INI"),
    (Diff, "Diff / Patch"),
];

impl Language {
    pub fn name(self) -> &'static str {
        LANGUAGES.iter().find(|p| p.0 == self).unwrap().1
    }

    pub fn detect(path: &str, first: &str) -> Self {
        let name = path.rsplit('/').next().unwrap_or("");
        match name {
            ".bashrc" | ".bash_profile" | ".profile" | ".zshrc" => return Shell,
            ".editorconfig" | ".gitconfig" => return Ini,
            "Cargo.lock" => return Toml,
            "README" | "CHANGELOG" => return Markdown,
            _ => {}
        }
        if let Some((_, ext)) = name.rsplit_once('.') {
            if ext == "C" || ext == "H" {
                return Cpp;
            }
            if ext.len() <= 12 {
                let found = match ext.to_ascii_lowercase().as_str() {
                    "rs" => Rust,
                    "c" | "h" => C,
                    "cc" | "cpp" | "cxx" | "c++" | "hpp" | "hh" | "hxx" => Cpp,
                    "py" | "pyw" | "pyi" => Python,
                    "js" | "jsx" | "mjs" | "cjs" => JavaScript,
                    "ts" | "tsx" | "mts" | "cts" => TypeScript,
                    "html" | "htm" => Html,
                    "css" => Css,
                    "json" | "jsonc" | "jsonl" => Json,
                    "toml" => Toml,
                    "yaml" | "yml" => Yaml,
                    "md" | "markdown" | "mdown" => Markdown,
                    "sh" | "bash" | "zsh" | "ksh" => Shell,
                    "sql" => Sql,
                    "xml" | "svg" | "xhtml" | "xsl" | "rss" => Xml,
                    "ini" | "cfg" => Ini,
                    "diff" | "patch" => Diff,
                    "txt" => return Plain,
                    _ => Plain,
                };
                if found != Plain {
                    return found;
                }
            }
        }
        if let Some(rest) = first.strip_prefix("#!") {
            let header = &rest[..rest.floor_char_boundary(256.min(rest.len()))];
            for word in header.split_ascii_whitespace() {
                let bin = word.rsplit('/').next().unwrap();
                match bin {
                    "env" | "-S" => continue,
                    "bash" | "sh" | "dash" | "zsh" | "ksh" => return Shell,
                    "node" | "nodejs" => return JavaScript,
                    "ts-node" | "deno" => return TypeScript,
                    _ if bin
                        .strip_prefix("python")
                        .is_some_and(|v| v.bytes().all(|b| b.is_ascii_digit() || b == b'.')) =>
                    {
                        return Python
                    }
                    _ => break,
                }
            }
        }
        Plain
    }

    fn lex(self, line: &str, state: LineState) -> (Vec<StyledSpan<'_>>, LineState) {
        use Grammar as G;
        let grammar = match self {
            C | Cpp => return syntax_highlight::lexer::highlight_c_line(line, state, self == Cpp),
            Ini if line.trim_start().starts_with(';') => {
                return (
                    alloc::vec![StyledSpan::new(line, TokenKind::Comment)],
                    LineState::INITIAL,
                )
            }
            Ini | Toml => G::Toml,
            Html | Xml => G::Html,
            Rust => G::Rust,
            Python => G::Python,
            JavaScript => G::JavaScript,
            TypeScript => G::TypeScript,
            Css => G::Css,
            Json => G::Json,
            Yaml => G::Yaml,
            Markdown => G::Markdown,
            Shell => G::Bash,
            Sql => G::Sql,
            Diff => G::Diff,
            Plain => G::Plain,
        };
        BuiltinHighlighter.highlight_line(grammar, line, state)
    }
}

fn color(kind: TokenKind, s: &EditorScheme) -> crate::Color {
    use TokenKind::*;
    match kind {
        Keyword => s.keyword,
        Type => s.ty,
        String => s.string,
        Comment => s.comment,
        Function => s.function,
        Macro => s.constant,
        Number => s.number,
        Attribute => s.variable,
        Operator => s.operator,
        Punctuation => s.punctuation,
        DiffAdd => s.addition,
        DiffDel => s.deletion,
        Plain | Ansi(_) => s.foreground,
    }
}

const MAX_ROWS: usize = 32768;
const MAX_VISIBLE: usize = 96;
const MAX_LINE: usize = 2048;
const MAX_TOKENS: usize = 48;
const LAYER: u32 = 0x53594e;

// A cached row is reusable only with identical input text and incoming lexer state.
struct Row {
    input: LineState,
    spans: Vec<(u16, u16, TokenKind)>,
}

#[derive(Default)]
pub struct SyntaxProvider {
    language: Language,
    revision: u64,
    states: Vec<LineState>, // outgoing state for each row in the verified prefix
    rows: BTreeMap<usize, Row>,
    installed: Option<(usize, usize, EditorScheme)>,
}

impl SyntaxProvider {
    /// Call before painting, then on idle ticks while true. One instance per document.
    /// No text snapshots, threads, or callbacks into platform services.
    pub fn update(
        &mut self,
        doc: &mut EditorDocument,
        language: Language,
        scheme: &EditorScheme,
        visible: usize,
    ) -> bool {
        let rev = doc.revision();
        let first = doc.selection.scroll_line;
        let end = first
            .saturating_add(visible.min(MAX_VISIBLE))
            .min(doc.buffer().line_count());
        let target = (first, end, *scheme);
        if self.language != language || self.revision != rev {
            self.installed = None;
            if let Some(change) = doc
                .last_change()
                .filter(|c| c.previous == self.revision && self.language == language)
            {
                let start = change.replaced.start.line;
                self.rows.retain(|&i, _| {
                    i < start
                        || (i > change.replaced.end.line
                            && change.replaced.end.line == change.inserted.end.line)
                });
                // Most typing leaves the outgoing state unchanged. Keep the suffix in that case.
                if start < self.states.len() {
                    let text = doc.buffer().line(start).unwrap_or("");
                    let stable = start == change.replaced.end.line
                        && start == change.inserted.end.line
                        && text.len() <= MAX_LINE
                        && self.analyze(start, text, first <= start && start < end)
                            == self.states[start];
                    if !stable {
                        self.states.truncate(start);
                    }
                }
            } else {
                self.states.clear();
                self.rows.clear();
            }
            self.language = language;
            self.revision = rev;
        }
        if self.installed == Some(target) {
            return false;
        }
        self.rows.retain(|&i, _| i >= first && i < end);
        let mut pending = false;
        let mut items = Vec::new();
        if language != Plain && end <= MAX_ROWS {
            let mut budget = 16384usize;
            let mut steps = 256;
            for i in self.states.len().min(first)..end {
                let input = self.input(i);
                if i >= self.states.len()
                    || (i >= first && !self.rows.get(&i).is_some_and(|r| r.input == input))
                {
                    let text = doc.buffer().line(i).unwrap();
                    // Never guess the state after an oversized line.
                    if text.len() > MAX_LINE {
                        break;
                    }
                    if steps == 0 || text.len() > budget {
                        pending = true;
                        break;
                    }
                    steps -= 1;
                    budget -= text.len();
                    let output = self.analyze(i, text, i >= first);
                    if i == self.states.len() {
                        self.states.push(output);
                    }
                }
                if i < first {
                    continue;
                }
                for &(a, b, kind) in &self.rows[&i].spans {
                    let pos = |col: u16| TextPosition {
                        line: i,
                        col: col as usize,
                    };
                    let fg = color(kind, scheme);
                    if fg != scheme.foreground && items.len() < 1024 {
                        items.push(Decoration {
                            range: TextRange {
                                start: pos(a),
                                end: pos(b),
                            },
                            style: DecorationStyle::Foreground(fg),
                        });
                    }
                }
            }
        }
        if !pending {
            self.installed = Some(target);
        }
        doc.set_layer(rev, LAYER, items);
        pending
    }

    fn input(&self, i: usize) -> LineState {
        if i == 0 {
            LineState::INITIAL
        } else {
            self.states[i - 1]
        }
    }

    fn analyze(&mut self, i: usize, text: &str, keep: bool) -> LineState {
        let input = self.input(i);
        let (tokens, output) = self.language.lex(text, input);
        if keep {
            let mut spans = Vec::new();
            let mut col = 0;
            for token in tokens {
                let next = col + token.text.chars().count() as u16;
                if !matches!(token.kind, TokenKind::Plain | TokenKind::Ansi(_)) {
                    spans.push((col, next, token.kind));
                    if spans.len() == MAX_TOKENS {
                        break;
                    }
                }
                col = next;
            }
            self.rows.insert(i, Row { input, spans });
        }
        output
    }

    /// Retained vector capacities, excluding map nodes and the installed layer.
    pub fn cache_bytes(&self) -> usize {
        self.states.capacity() * size_of::<LineState>()
            + self
                .rows
                .values()
                .map(|r| r.spans.capacity() * size_of::<(u16, u16, TokenKind)>())
                .sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::super::editor_scheme::SCHEMES;
    use super::*;
    use alloc::string::String;

    #[test]
    fn definitions_and_detection() {
        let fixtures = [
            ("a.txt", "hello"),
            ("main.rs", "fn main() {}"),
            ("a.c", "int x;"),
            ("a.hpp", "class Foo {};"),
            ("x.py", "def f():"),
            ("x.mjs", "const a = 1"),
            ("x.ts", "interface X {}"),
            ("x.html", "<strong>"),
            ("x.css", "/* style */"),
            ("x.json", "{\"a\":2}"),
            ("Cargo.lock", "[package]"),
            ("x.yml", "name: 1"),
            ("x.md", "# Heading"),
            (".bashrc", "echo \"hi\""),
            ("x.SQL", "SELECT 1"),
            ("x.xml", "<a id='2'/>"),
            ("x.ini", "[editor]"),
            ("x.patch", "+added"),
        ];
        assert_eq!(fixtures.len(), LANGUAGES.len());
        for ((path, line), &(lang, _)) in fixtures.into_iter().zip(LANGUAGES) {
            assert_eq!(Language::detect(path, ""), lang);
            let mut doc = EditorDocument::new(line);
            let mut provider = SyntaxProvider::default();
            assert!(!provider.update(&mut doc, lang, &SCHEMES[0], 10));
            assert_eq!(doc.encoded(), line);
            if lang != Plain {
                assert!(!provider.rows[&0].spans.is_empty(), "{lang:?}");
            }
            for sample in [
                line,
                "سلام🙂",
                "/* متغیر \\🙂 <a",
                "#[\"درود",
                "'💡",
                "1.0e-",
                "`abc",
                "[](",
                "'\\🌞'",
            ] {
                let (spans, _) = lang.lex(sample, LineState::INITIAL);
                assert_eq!(
                    spans.iter().map(|s| s.text).collect::<String>(),
                    sample,
                    "{lang:?}"
                );
            }
        }
        assert_eq!(
            Language::detect("run", "#!/usr/bin/env -S python3 -u"),
            Python
        );
        assert_eq!(Language::detect("run", "#!/bin/bash"), Shell);
        assert_eq!(Language::detect("run", "#!/usr/bin/env node"), JavaScript);
        assert_eq!(Language::detect("x", ""), Plain);
    }

    #[test]
    fn state_propagation_and_revision_gaps() {
        let mut d = EditorDocument::new("/*\r\nسلام x\r\n*/ fn f() {}");
        let mut p = SyntaxProvider::default();
        let scheme = &SCHEMES[1];
        p.update(&mut d, Rust, scheme, 10);
        assert_eq!(p.rows[&1].spans, [(0, 6, TokenKind::Comment)]);
        let at = |col| TextPosition { line: 0, col };
        let stale = d.revision();
        d.edit(
            TextRange {
                start: at(0),
                end: at(2),
            },
            "let",
        );
        assert!(!d.set_layer(stale, LAYER, Vec::new()));
        p.update(&mut d, Rust, scheme, 10);
        assert!(!p.rows[&1].spans.iter().any(|t| t.2 == TokenKind::Comment));
        assert!(d.step(false));
        d.edit(
            TextRange {
                start: at(0),
                end: at(0),
            },
            "\n",
        );
        p.update(&mut d, Rust, scheme, 10);
        assert_eq!(p.rows[&2].spans, [(0, 6, TokenKind::Comment)]);
        for (lang, source) in [
            (Python, "\"\"\"\nx\n\"\"\""),
            (JavaScript, "`\nx\n`"),
            (Rust, "r#\"\nx\n\"#"),
        ] {
            d.load_text(source);
            p.update(&mut d, lang, scheme, 10);
            assert_eq!(p.rows[&1].spans, [(0, 1, TokenKind::String)]);
            assert_eq!(d.encoded(), source);
        }
    }

    #[test]
    fn bounded_work_and_independent_palettes() {
        let mut a = EditorDocument::new(&"let a = 1;\n".repeat(900));
        let mut b = EditorDocument::new("/*");
        let mut p = SyntaxProvider::default();
        let mut q = SyntaxProvider::default();
        a.selection.scroll_line = 800;
        assert!(p.update(&mut a, Rust, &SCHEMES[0], 500));
        assert_eq!(p.states.len(), 256);
        q.update(&mut b, Rust, &SCHEMES[1], 1);
        assert!(!q.states[0].is_initial());
        for _ in 0..4 {
            p.update(&mut a, Rust, &SCHEMES[0], 500);
        }
        assert_eq!(p.rows.len(), MAX_VISIBLE);
        let rev = a.revision();
        for scheme in &SCHEMES {
            assert!(!p.update(&mut a, Rust, scheme, 500));
            assert_eq!(a.revision(), rev);
            assert!(p.states.last().unwrap().is_initial());
        }
        a.load_text(&"x".repeat(100000));
        assert!(!p.update(&mut a, Rust, &SCHEMES[1], 1));
        assert!(p.rows.is_empty());
    }
}
