use solar_basic::{parse, ErrorKind, Span};

#[test]
fn evaluates_sbsp_precedence_and_retains_statement_locations() {
    let source = "\r\n\tPRINT 2 + 3 * 4 == 14\r\nprint -(2 + 3) % 3";
    let program = parse(source).unwrap();
    let locations: Vec<_> = program
        .statement_spans()
        .map(|span| span.line_column(source).unwrap())
        .collect();
    assert_eq!(locations, [(2, 2), (3, 1)]);
    let mut output = Vec::new();
    program.run(&mut output).unwrap();
    assert_eq!(output, b"True\n-2\n");
}

#[test]
fn parser_rejects_invalid_source_before_execution() {
    for (source, position, message) in [
        ("LET 1", (1, 1), "Expected PRINT."),
        ("PRINT 1 2", (1, 9), "Unexpected token after expression."),
        (
            "PRINT 1 < 2 < 3",
            (1, 13),
            "Unexpected token after expression.",
        ),
        ("PRINT (1", (1, 9), "Missing closing parenthesis ')'."),
        ("PRINT", (1, 6), "Expected a number or '('."),
        (
            "PRINT 1 = 2",
            (1, 9),
            "Single '=' not allowed in math. Use '==' for comparison.",
        ),
        (
            "PRINT 1 ! 2",
            (1, 9),
            "Unexpected '!'. Use '!=' for not-equal.",
        ),
        (
            "PRINT 4 / 0\n\tPRINT 2 + é",
            (2, 12),
            "Invalid character in math expression: 'é'",
        ),
    ] {
        let diagnostic = parse(source).unwrap_err();
        assert_eq!(diagnostic.kind, ErrorKind::Syntax, "{source}");
        assert_eq!(
            diagnostic.span.line_column(source),
            Some(position),
            "{source}"
        );
        assert_eq!(diagnostic.message, message, "{source}");
    }

    let source = format!("PRINT {}1", "1 + ".repeat(32));
    let diagnostic = parse(&source).unwrap_err();
    assert_eq!(diagnostic.kind, ErrorKind::Syntax);
    assert_eq!(diagnostic.span.start, source.len() - 1);
    assert_eq!(diagnostic.message, "Expression exceeds 64 tokens.");
}

#[test]
fn source_columns_count_unicode_scalars_instead_of_bytes_or_graphemes() {
    let source = "previous line\r\n\té界e\u{301}@";
    let start = source.find('@').unwrap();
    let span = Span {
        start,
        end: start + 1,
    };
    assert_eq!(span.line_column(source), Some((2, 6)));

    let source = "\tPRINT 2 + é";
    let diagnostic = parse(source).unwrap_err();
    assert_eq!(&source[diagnostic.span.start..diagnostic.span.end], "é");
    assert_eq!(diagnostic.span.end - diagnostic.span.start, 2);
    assert_eq!(diagnostic.span.line_column(source), Some((1, 12)));
}
