use syntax_highlight::{
    BuiltinHighlighter, CodeHighlighter, Language, LineState, OwnedSpan, TokenKind,
};

fn assert_incremental_equals_full(lang: Language, code: &str) -> Vec<Vec<OwnedSpan>> {
    let hl = BuiltinHighlighter::new();
    let full: Vec<Vec<OwnedSpan>> = hl
        .highlight_code(lang, code)
        .into_iter()
        .map(|line| line.into_iter().map(OwnedSpan::from).collect())
        .collect();

    let mut state = LineState::INITIAL;
    let mut incremental: Vec<Vec<OwnedSpan>> = Vec::new();
    for line in code.split('\n') {
        let (spans, next_state) = hl.highlight_line(lang, line, state);
        // Verify lossless byte reconstruction for non-ANSI languages.
        if lang != Language::Ansi {
            let reconstructed: String = spans.iter().map(|s| s.text).collect();
            assert_eq!(reconstructed, line, "lossy tokenization in {lang:?}");
        }
        incremental.push(spans.into_iter().map(OwnedSpan::from).collect());
        state = next_state;
    }

    assert_eq!(incremental, full, "incremental mismatch for {lang:?}");
    full
}

#[test]
fn multiline_block_comments_rust_nested_and_c_like() {
    let rust_code = "let x = 1; /* outer\n/* nested comment */\nstill comment */\nlet y = 2;";
    let lines = assert_incremental_equals_full(Language::Rust, rust_code);
    // Line 1 & 2 must be Comment; line 3 must resume normal Rust lexing.
    assert!(lines[1].iter().all(|s| s.kind == TokenKind::Comment));
    assert!(lines[2].iter().all(|s| s.kind == TokenKind::Comment));
    assert_eq!(lines[3][0].text, "let");
    assert_eq!(lines[3][0].kind, TokenKind::Keyword);

    let ts_code = "const a = 1; /* block\ncomment line 2\nend */ const b = 2;";
    let ts_lines = assert_incremental_equals_full(Language::TypeScript, ts_code);
    assert!(ts_lines[1].iter().all(|s| s.kind == TokenKind::Comment));
    assert!(
        ts_lines[2]
            .iter()
            .any(|s| s.text == "const" && s.kind == TokenKind::Keyword)
    );

    let css_code = ".card {\n/* multi\nline comment */\ncolor: red;\n}";
    let css_lines = assert_incremental_equals_full(Language::Css, css_code);
    assert!(css_lines[2].iter().all(|s| s.kind == TokenKind::Comment));
}

#[test]
fn multiline_rust_raw_strings() {
    let code = "let s = r#\"line one\ncontains \"quotes\" inside\n\"#;\nlet n = 42;";
    let lines = assert_incremental_equals_full(Language::Rust, code);

    assert_eq!(lines[1].len(), 1);
    assert_eq!(lines[1][0].kind, TokenKind::String);
    assert_eq!(lines[2][0].text, "\"#");
    assert_eq!(lines[2][0].kind, TokenKind::String);
    assert_eq!(lines[3][0].text, "let");
    assert_eq!(lines[3][0].kind, TokenKind::Keyword);

    // Byte raw string br##"..."##
    let byte_raw = "const B: &[u8] = br##\"hello\n\"# not closed\n\"##;";
    let blines = assert_incremental_equals_full(Language::Rust, byte_raw);
    assert!(blines[1].iter().all(|s| s.kind == TokenKind::String));
    assert_eq!(blines[2][0].text, "\"##");
    assert_eq!(blines[2][0].kind, TokenKind::String);
}

#[test]
fn multiline_js_template_literals() {
    let code = "const msg = `hello\nescaped \\` backtick\nworld`;\nreturn msg;";
    let lines = assert_incremental_equals_full(Language::JavaScript, code);

    assert_eq!(lines[1].len(), 1);
    assert_eq!(lines[1][0].kind, TokenKind::String);
    assert_eq!(lines[2][0].text, "world`");
    assert_eq!(lines[2][0].kind, TokenKind::String);
    assert_eq!(lines[3][0].text, "return");
    assert_eq!(lines[3][0].kind, TokenKind::Keyword);
}

#[test]
fn multiline_python_triple_quoted_strings() {
    let double_code = "doc = \"\"\"first line\nsecond line with \"\" quotes\n\"\"\"\ndef run(): pass";
    let dlines = assert_incremental_equals_full(Language::Python, double_code);
    assert!(dlines[1].iter().all(|s| s.kind == TokenKind::String));
    assert_eq!(dlines[2][0].kind, TokenKind::String);
    assert_eq!(dlines[3][0].text, "def");
    assert_eq!(dlines[3][0].kind, TokenKind::Keyword);

    let single_code = "s = f'''line 1\nline 2\n'''\nreturn s";
    let slines = assert_incremental_equals_full(Language::Python, single_code);
    assert!(slines[1].iter().all(|s| s.kind == TokenKind::String));
    assert_eq!(slines[3][0].text, "return");
    assert_eq!(slines[3][0].kind, TokenKind::Keyword);
}

#[test]
fn multiline_markdown_fenced_blocks_and_embedded_state() {
    let md = "# Title\n```rust\n/* multi\ncomment */\nfn main() {}\n```\nAfter fence";
    let lines = assert_incremental_equals_full(Language::Markdown, md);

    // Line 0: heading
    assert_eq!(lines[0][0].kind, TokenKind::Keyword);
    // Line 1: opening fence + lang info
    assert!(lines[1].iter().any(|s| s.kind == TokenKind::Attribute && s.text.contains("rust")));
    // Line 2 & 3: embedded Rust multi-line block comment!
    assert!(lines[2].iter().all(|s| s.kind == TokenKind::Comment));
    assert!(lines[3].iter().all(|s| s.kind == TokenKind::Comment));
    // Line 4: embedded Rust fn
    assert!(lines[4].iter().any(|s| s.text == "fn" && s.kind == TokenKind::Keyword));
    assert!(lines[4].iter().any(|s| s.text == "main" && s.kind == TokenKind::Function));
    // Line 5: closing fence
    assert!(lines[5].iter().all(|s| s.kind == TokenKind::Comment));
    // Line 6: back to normal prose
    assert_eq!(lines[6][0].kind, TokenKind::Plain);

    // Tilde fence with nested 3-backtick line inside (must not close early)
    let tilde_md = "~~~~\n```\nstill inside\n~~~~\noutside";
    let tlines = assert_incremental_equals_full(Language::Markdown, tilde_md);
    assert_eq!(tlines[1][0].kind, TokenKind::String);
    assert_eq!(tlines[2][0].kind, TokenKind::String);
    assert_eq!(tlines[4][0].kind, TokenKind::Plain);
}

#[test]
fn multiline_html_comment_and_streaming_tail_relex() {
    let html = "<div>\n<!-- open\nstill comment -->\n<span>ok</span>\n</div>";
    let lines = assert_incremental_equals_full(Language::Html, html);
    assert!(lines[2].iter().all(|s| s.kind == TokenKind::Comment));
    assert!(lines[3].iter().any(|s| s.text == "span" && s.kind == TokenKind::Keyword));

    // Simulate streaming character-by-character caching completed lines + tail re-lexing
    let hl = BuiltinHighlighter::new();
    let source = "let s = r#\"abc\ndef\"#;\nlet z = 1;";
    let expected: Vec<Vec<OwnedSpan>> = hl
        .highlight_code(Language::Rust, source)
        .into_iter()
        .map(|l| l.into_iter().map(OwnedSpan::from).collect())
        .collect();

    let mut cached_text = String::new();
    let mut cached_lines: Vec<Vec<OwnedSpan>> = Vec::new();
    let mut cached_state = LineState::INITIAL;

    for end_byte in 1..=source.len() {
        if !source.is_char_boundary(end_byte) {
            continue;
        }
        let chunk = &source[..end_byte];
        if !chunk.starts_with(&cached_text) {
            cached_text.clear();
            cached_lines.clear();
            cached_state = LineState::INITIAL;
        }
        let completed_end = chunk.rfind('\n').map_or(0, |pos| pos + 1);
        if completed_end > cached_text.len() {
            let newly_completed = &chunk[cached_text.len()..completed_end - 1];
            for line in newly_completed.split('\n') {
                let (spans, next_state) = hl.highlight_line(Language::Rust, line, cached_state);
                cached_lines.push(spans.into_iter().map(OwnedSpan::from).collect());
                cached_state = next_state;
            }
            cached_text = chunk[..completed_end].to_string();
        }
        let tail = &chunk[completed_end..];
        let (tail_spans, _) = hl.highlight_line(Language::Rust, tail, cached_state);
        if end_byte == source.len() {
            let mut assembled = cached_lines.clone();
            assembled.push(tail_spans.into_iter().map(OwnedSpan::from).collect());
            assert_eq!(assembled, expected);
        }
    }
}
