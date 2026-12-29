use syntax_highlight::{BuiltinHighlighter, CodeHighlighter, Language, TokenKind};

fn has_kind(lang: Language, code: &str, expected: TokenKind) -> bool {
    BuiltinHighlighter
        .highlight_code(lang, code)
        .into_iter()
        .flatten()
        .any(|span| span.kind == expected)
}

#[test]
fn every_language_produces_nontrivial_semantic_tokens() {
    let samples: &[(Language, &str, &[TokenKind])] = &[
        (
            Language::Bash,
            "# deploy\nexport TARGET=\"web\"\nif true; then cargo build --release $TARGET && echo 42; fi",
            &[
                TokenKind::Comment,
                TokenKind::Keyword,
                TokenKind::Function,
                TokenKind::Attribute,
                TokenKind::String,
                TokenKind::Macro,
                TokenKind::Number,
            ],
        ),
        (
            Language::Css,
            "@layer base { .btn[data-slot=\"btn\"] { --hl-kw: #a626a4; width: 12px; color: oklch(0.5 0.1 20); } }",
            &[
                TokenKind::Keyword,
                TokenKind::Type,
                TokenKind::Attribute,
                TokenKind::Number,
                TokenKind::Function,
            ],
        ),
        (
            Language::Diff,
            "diff --git a/f b/f\n--- a/f\n+++ b/f\n@@ -1,2 +1,2 @@\n-old\n+new\n ctx",
            &[
                TokenKind::Comment,
                TokenKind::Attribute,
                TokenKind::DiffDel,
                TokenKind::DiffAdd,
                TokenKind::Plain,
            ],
        ),
        (
            Language::Html,
            "<!DOCTYPE html>\n<!-- note -->\n<div class=\"card\">Hello &amp; world</div>",
            &[
                TokenKind::Macro,
                TokenKind::Comment,
                TokenKind::Keyword,
                TokenKind::Attribute,
                TokenKind::String,
            ],
        ),
        (
            Language::JavaScript,
            "const count = 3;\nfunction greet(name) { return `hi ${name}`; } // ok",
            &[
                TokenKind::Keyword,
                TokenKind::Number,
                TokenKind::Function,
                TokenKind::String,
                TokenKind::Comment,
            ],
        ),
        (
            Language::Json,
            "// jsonc comment\n{ \"name\": \"syntax-highlight\", \"count\": -42, \"ok\": true }",
            &[
                TokenKind::Comment,
                TokenKind::Attribute,
                TokenKind::String,
                TokenKind::Number,
                TokenKind::Keyword,
            ],
        ),
        (
            Language::Jsx,
            "export function App() { return <Button variant=\"outline\">Click</Button>; }",
            &[
                TokenKind::Keyword,
                TokenKind::Type,
                TokenKind::Attribute,
                TokenKind::String,
            ],
        ),
        (
            Language::Markdown,
            "# Heading\n> quote\nUse `code` and **bold** [docs](https://example.com)",
            &[
                TokenKind::Keyword,
                TokenKind::Type,
                TokenKind::Comment,
                TokenKind::String,
                TokenKind::Function,
            ],
        ),
        (
            Language::Python,
            "@dataclass\ndef fib(n: int) -> int:\n    # compute\n    return n + 1",
            &[
                TokenKind::Attribute,
                TokenKind::Keyword,
                TokenKind::Function,
                TokenKind::Type,
                TokenKind::Comment,
                TokenKind::Number,
            ],
        ),
        (
            Language::Rust,
            "#[derive(Debug)]\npub fn main() { println!(\"hi {}\", 42usize); }",
            &[
                TokenKind::Attribute,
                TokenKind::Keyword,
                TokenKind::Function,
                TokenKind::Macro,
                TokenKind::String,
                TokenKind::Number,
            ],
        ),
        (
            Language::Sql,
            "-- query\nSELECT COUNT(id) FROM users WHERE age >= 18 AND name = 'Alice';",
            &[
                TokenKind::Comment,
                TokenKind::Keyword,
                TokenKind::Function,
                TokenKind::Number,
                TokenKind::String,
            ],
        ),
        (
            Language::Toml,
            "# manifest\n[package]\nname = \"demo\"\nedition = 2024\npublish = false",
            &[
                TokenKind::Comment,
                TokenKind::Type,
                TokenKind::Attribute,
                TokenKind::String,
                TokenKind::Number,
                TokenKind::Keyword,
            ],
        ),
        (
            Language::Tsx,
            "interface Props { label: string }\nconst View = ({ label }: Props) => <div data-slot=\"v\">{label}</div>;",
            &[
                TokenKind::Keyword,
                TokenKind::Type,
                TokenKind::Attribute,
                TokenKind::String,
            ],
        ),
        (
            Language::TypeScript,
            "type Result<T> = { ok: boolean; value: T };\nconst x: number = 10;",
            &[TokenKind::Keyword, TokenKind::Type, TokenKind::Number],
        ),
        (
            Language::Yaml,
            "---\n# config\nname: \"demo\"\nretries: 3\nenabled: true\nref: *base",
            &[
                TokenKind::Punctuation,
                TokenKind::Comment,
                TokenKind::Attribute,
                TokenKind::String,
                TokenKind::Number,
                TokenKind::Keyword,
                TokenKind::Macro,
            ],
        ),
    ];

    for (lang, code, expected_kinds) in samples {
        for &kind in *expected_kinds {
            assert!(
                has_kind(*lang, code, kind),
                "expected {kind:?} in {lang:?} for sample:\n{code}"
            );
        }
    }

    // Verify bash alias and jsonc/patch aliases match canonical languages
    assert!(has_kind(
        Language::parse("sh"),
        "echo --flag",
        TokenKind::Attribute
    ));
    assert!(has_kind(
        Language::parse("jsonc"),
        "// note\n{\"a\": 1}",
        TokenKind::Comment
    ));
    assert!(has_kind(
        Language::parse("patch"),
        "+added",
        TokenKind::DiffAdd
    ));
}

#[test]
fn utf8_and_escape_edge_cases_never_panic() {
    let tricky = "const s = \"한글\\한🚀\"; // 주석\nlet c = '한'; let l: &'static str = \"\\한\";";
    for lang in [
        Language::Rust,
        Language::JavaScript,
        Language::TypeScript,
        Language::Jsx,
        Language::Tsx,
        Language::Python,
        Language::Bash,
        Language::Html,
        Language::Css,
        Language::Markdown,
        Language::Json,
        Language::Toml,
        Language::Yaml,
        Language::Sql,
        Language::Diff,
        Language::Ansi,
        Language::Plain,
    ] {
        let lines = BuiltinHighlighter.highlight_code(lang, tricky);
        assert_eq!(lines.len(), 2, "line count mismatch for {lang:?}");
    }
}
