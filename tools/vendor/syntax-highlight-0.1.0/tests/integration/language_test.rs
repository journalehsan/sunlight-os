use syntax_highlight::Language;

#[test]
fn parses_all_13_upstream_languages_and_9_aliases_and_extras() {
    let cases = [
        // 13 upstream languages
        ("bash", Language::Bash),
        ("css", Language::Css),
        ("diff", Language::Diff),
        ("html", Language::Html),
        ("javascript", Language::JavaScript),
        ("json", Language::Json),
        ("jsx", Language::Jsx),
        ("markdown", Language::Markdown),
        ("python", Language::Python),
        ("sql", Language::Sql),
        ("tsx", Language::Tsx),
        ("typescript", Language::TypeScript),
        ("yaml", Language::Yaml),
        // 9 upstream aliases
        ("js", Language::JavaScript),
        ("md", Language::Markdown),
        ("py", Language::Python),
        ("sh", Language::Bash),
        ("shell", Language::Bash),
        ("shellscript", Language::Bash),
        ("zsh", Language::Bash),
        ("ts", Language::TypeScript),
        ("yml", Language::Yaml),
        // Additional ecosystem languages & aliases
        ("rust", Language::Rust),
        ("rs", Language::Rust),
        ("toml", Language::Toml),
        ("jsonc", Language::Json),
        ("patch", Language::Diff),
        ("ansi", Language::Ansi),
        ("plain", Language::Plain),
        ("text", Language::Plain),
        ("txt", Language::Plain),
    ];

    for (input, expected) in cases {
        assert_eq!(Language::parse(input), expected, "failed for {input:?}");
        assert_eq!(
            Language::try_parse(input),
            Some(expected),
            "try_parse failed for {input:?}"
        );
        // Case-insensitive + surrounding whitespace
        let upper = format!("  {}  ", input.to_ascii_uppercase());
        assert_eq!(Language::parse(&upper), expected, "failed for {upper:?}");
    }
}

#[test]
fn unknown_and_empty_languages_fallback_to_plain() {
    for unknown in ["", "   ", "cobol", "fortran90", "unknown-lang"] {
        assert_eq!(Language::parse(unknown), Language::Plain);
        assert_eq!(Language::try_parse(unknown), None);
    }
}

#[test]
fn display_and_from_str_roundtrip() {
    let all = [
        Language::Bash,
        Language::Css,
        Language::Diff,
        Language::Html,
        Language::JavaScript,
        Language::Json,
        Language::Jsx,
        Language::Markdown,
        Language::Python,
        Language::Rust,
        Language::Sql,
        Language::Toml,
        Language::Tsx,
        Language::TypeScript,
        Language::Yaml,
        Language::Ansi,
        Language::Plain,
    ];
    for lang in all {
        let s = lang.to_string();
        assert_eq!(s, lang.as_str());
        assert_eq!(s.parse::<Language>().unwrap(), lang);
    }
}
