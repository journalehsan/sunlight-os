use syntax_highlight::{
    AnsiColor, AnsiParser, AnsiStyle, BuiltinHighlighter, CodeHighlighter, Language, LineState,
    TokenKind,
};

#[test]
fn parses_sgr_decorations_and_16_colors() {
    let line = "\x1b[1;3;4;31;44mERR\x1b[0m plain \x1b[2;92;107mOK\x1b[m";
    let spans = AnsiParser::parse_line(line);

    assert_eq!(spans.len(), 3);
    assert_eq!(spans[0].text, "ERR");
    assert_eq!(
        spans[0].kind,
        TokenKind::Ansi(AnsiStyle {
            fg: Some(AnsiColor::Standard(1)),
            bg: Some(AnsiColor::Standard(4)),
            bold: true,
            dim: false,
            italic: true,
            underline: true,
        })
    );

    assert_eq!(spans[1].text, " plain ");
    assert_eq!(spans[1].kind, TokenKind::Plain);

    assert_eq!(spans[2].text, "OK");
    assert_eq!(
        spans[2].kind,
        TokenKind::Ansi(AnsiStyle {
            fg: Some(AnsiColor::Bright(2)),
            bg: Some(AnsiColor::Bright(7)),
            bold: false,
            dim: true,
            italic: false,
            underline: false,
        })
    );
}

#[test]
fn parses_256_color_and_truecolor_fg_and_bg() {
    let line = "\x1b[38;5;196;48;5;236m256\x1b[0m\x1b[38;2;12;34;56;48;2;200;210;220mRGB\x1b[0m";
    let spans = AnsiParser::parse_line(line);

    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].text, "256");
    assert_eq!(
        spans[0].kind,
        TokenKind::Ansi(AnsiStyle {
            fg: Some(AnsiColor::Indexed(196)),
            bg: Some(AnsiColor::Indexed(236)),
            ..AnsiStyle::EMPTY
        })
    );

    assert_eq!(spans[1].text, "RGB");
    assert_eq!(
        spans[1].kind,
        TokenKind::Ansi(AnsiStyle {
            fg: Some(AnsiColor::Rgb(12, 34, 56)),
            bg: Some(AnsiColor::Rgb(200, 210, 220)),
            ..AnsiStyle::EMPTY
        })
    );
}

#[test]
fn resets_statelessly_between_lines() {
    let code = "\x1b[31mred line without reset\nsecond line must be plain";
    let lines = BuiltinHighlighter.highlight_code(Language::Ansi, code);
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[0][0].kind,
        TokenKind::Ansi(AnsiStyle {
            fg: Some(AnsiColor::Standard(1)),
            ..AnsiStyle::EMPTY
        })
    );
    assert_eq!(lines[1][0].text, "second line must be plain");
    assert_eq!(lines[1][0].kind, TokenKind::Plain);

    let (_, next) = BuiltinHighlighter.highlight_line(Language::Ansi, "\x1b[31mred", LineState(99));
    assert_eq!(next, LineState::INITIAL);
}

#[test]
fn strips_malformed_escape_sequences_safely_across_utf8_boundaries() {
    let cases = [
        // Truncated CSI at EOF
        ("ok\x1b[31", "ok"),
        // Bare ESC at EOF
        ("ok\x1b", "ok"),
        // Malformed CSI immediately before multi-byte UTF-8
        ("\x1b[31한글🚀", "한글🚀"),
        // Bare ESC immediately before multi-byte UTF-8
        ("\x1b한글", "한글"),
        // Truncated 256-color and truecolor SGR params
        ("\x1b[38;5mA\x1b[38;2;1;2mB\x1b[38;2;999;0;0mC", "ABC"),
        // Non-SGR CSI cursor/erase sequences stripped cleanly
        ("\x1b[2K\x1b[1Ahello\x1b[?25h", "hello"),
        // OSC hyperlink sequence terminated by BEL and ST
        ("\x1b]8;;https://example.com\x07link\x1b]8;;\x1b\\", "link"),
        // Unterminated OSC
        ("before\x1b]0;title without terminator", "before"),
    ];

    for (input, expected_plain_text) in cases {
        let spans = AnsiParser::parse_line(input);
        let text: String = spans.iter().map(|s| s.text).collect();
        assert_eq!(text, expected_plain_text, "failed on input {input:?}");
    }
}
