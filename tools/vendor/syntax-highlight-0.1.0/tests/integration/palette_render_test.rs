use syntax_highlight::{
    AnsiColor, AnsiStyle, BuiltinHighlighter, CodeHighlighter, Language, StyledSpan, TokenKind,
    ansi_color_rgba, highlight_to_html, html_escape, render_html_spans, token_rgba,
};

#[test]
fn token_rgba_matches_site_input_css_light_and_dark_tokens() {
    // Light mode (--hl-* from site/assets/input.css:260-267)
    assert_eq!(token_rgba(TokenKind::Keyword, false), [0xa6, 0x26, 0xa4, 0xff]);
    assert_eq!(token_rgba(TokenKind::Type, false), [0x98, 0x68, 0x01, 0xff]);
    assert_eq!(token_rgba(TokenKind::String, false), [0x50, 0xa1, 0x4f, 0xff]);
    assert_eq!(token_rgba(TokenKind::Comment, false), [0x71, 0x71, 0x7a, 0xff]);
    assert_eq!(token_rgba(TokenKind::Function, false), [0x40, 0x78, 0xf2, 0xff]);
    assert_eq!(token_rgba(TokenKind::Macro, false), [0x01, 0x84, 0xbc, 0xff]);
    assert_eq!(token_rgba(TokenKind::Number, false), [0xb7, 0x6b, 0x01, 0xff]);
    assert_eq!(token_rgba(TokenKind::Attribute, false), [0xe4, 0x56, 0x49, 0xff]);
    assert_eq!(token_rgba(TokenKind::DiffAdd, false), [0x03, 0x68, 0x19, 0xff]);
    assert_eq!(token_rgba(TokenKind::DiffDel, false), [0xb3, 0x22, 0x28, 0xff]);

    // Dark mode (--hl-* from site/assets/input.css:317-324)
    assert_eq!(token_rgba(TokenKind::Keyword, true), [0xc6, 0x78, 0xdd, 0xff]);
    assert_eq!(token_rgba(TokenKind::Type, true), [0xe5, 0xc0, 0x7b, 0xff]);
    assert_eq!(token_rgba(TokenKind::String, true), [0x98, 0xc3, 0x79, 0xff]);
    assert_eq!(token_rgba(TokenKind::Comment, true), [0x7f, 0x84, 0x8e, 0xff]);
    assert_eq!(token_rgba(TokenKind::Function, true), [0x61, 0xaf, 0xef, 0xff]);
    assert_eq!(token_rgba(TokenKind::Macro, true), [0x56, 0xb6, 0xc2, 0xff]);
    assert_eq!(token_rgba(TokenKind::Number, true), [0xd1, 0x9a, 0x66, 0xff]);
    assert_eq!(token_rgba(TokenKind::Attribute, true), [0xe0, 0x6c, 0x75, 0xff]);
    assert_eq!(token_rgba(TokenKind::DiffAdd, true), [0x7a, 0xcf, 0x7e, 0xff]);
    assert_eq!(token_rgba(TokenKind::DiffDel, true), [0xff, 0x81, 0x79, 0xff]);

    // ANSI truecolor & indexed resolution
    assert_eq!(
        ansi_color_rgba(AnsiColor::Rgb(10, 20, 30), true),
        [10, 20, 30, 0xff]
    );
    assert_eq!(
        ansi_color_rgba(AnsiColor::Indexed(16), true),
        [0, 0, 0, 0xff]
    );
    assert_eq!(
        ansi_color_rgba(AnsiColor::Indexed(231), true),
        [255, 255, 255, 0xff]
    );
    assert_eq!(
        ansi_color_rgba(AnsiColor::Indexed(232), true),
        [8, 8, 8, 0xff]
    );
    // Dim ANSI reduces alpha
    let dim_style = AnsiStyle {
        fg: Some(AnsiColor::Rgb(100, 150, 200)),
        dim: true,
        ..AnsiStyle::EMPTY
    };
    assert_eq!(
        token_rgba(TokenKind::Ansi(dim_style), true),
        [100, 150, 200, 178]
    );
}

#[test]
fn css_class_mapping_matches_hl_classes() {
    assert_eq!(TokenKind::Keyword.css_class(), Some("hl-kw"));
    assert_eq!(TokenKind::Type.css_class(), Some("hl-ty"));
    assert_eq!(TokenKind::String.css_class(), Some("hl-str"));
    assert_eq!(TokenKind::Comment.css_class(), Some("hl-cm"));
    assert_eq!(TokenKind::Function.css_class(), Some("hl-fn"));
    assert_eq!(TokenKind::Macro.css_class(), Some("hl-mac"));
    assert_eq!(TokenKind::Number.css_class(), Some("hl-num"));
    assert_eq!(TokenKind::Attribute.css_class(), Some("hl-attr"));
    assert_eq!(TokenKind::DiffAdd.css_class(), Some("hl-diff-add"));
    assert_eq!(TokenKind::DiffDel.css_class(), Some("hl-diff-del"));
    assert_eq!(TokenKind::Plain.css_class(), None);
    assert_eq!(TokenKind::Operator.css_class(), None);
    assert_eq!(TokenKind::Punctuation.css_class(), None);
    assert_eq!(TokenKind::Ansi(AnsiStyle::EMPTY).css_class(), None);
}

#[test]
fn render_html_spans_escapes_all_html_metacharacters() {
    let escaped = html_escape("<script>alert(\"x\" & 'y')</script>");
    assert_eq!(
        escaped,
        "&lt;script&gt;alert(&quot;x&quot; &amp; &#39;y&#39;)&lt;/script&gt;"
    );

    let spans = [
        StyledSpan::new("let", TokenKind::Keyword),
        StyledSpan::new(" s = ", TokenKind::Plain),
        StyledSpan::new("\"<a&'b'>\"", TokenKind::String),
    ];
    let html = render_html_spans(&spans);
    assert_eq!(
        html,
        "<span class=\"hl-kw\">let</span> s = <span class=\"hl-str\">&quot;&lt;a&amp;&#39;b&#39;&gt;&quot;</span>"
    );

    let ansi_spans = BuiltinHighlighter
        .highlight_code(Language::Ansi, "\x1b[1;38;2;255;0;128m<ok>\x1b[0m")
        .pop()
        .unwrap();
    let ansi_html = render_html_spans(&ansi_spans);
    assert_eq!(
        ansi_html,
        "<span style=\"color:#ff0080;font-weight:700\">&lt;ok&gt;</span>"
    );

    let diff_html = highlight_to_html(Language::Diff, "+<added>\n-<removed>");
    assert_eq!(
        diff_html,
        "<span class=\"hl-diff-add\">+&lt;added&gt;</span>\n<span class=\"hl-diff-del\">-&lt;removed&gt;</span>"
    );
}
