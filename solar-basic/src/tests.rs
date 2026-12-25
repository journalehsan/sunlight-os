use super::{parse, vm, Diagnostic, ErrorKind, Span};
use std::io::{self, Write};

#[test]
fn vm_matches_reference_output() {
    for (source, expected) in [
        (include_str!("../examples/expression.bas"), "42\n"),
        ("", ""),
        (
            "\r\n\tPRINT 2 + 3 * 4 == 14\r\nprint -(2 + 3) % 3\nPRINT +7\nPRINT 20 / 3 / 2\nPRINT 8 - 3 - 2",
            "True\n-2\n7\n3\n3\n",
        ),
        (
            "PRINT 1 == 1\nPRINT 1 != 1\nPRINT 1 < 2\nPRINT 1 > 2\nPRINT 2 <= 2\nPRINT 2 >= 3",
            "True\nFalse\nTrue\nFalse\nTrue\nFalse\n",
        ),
        (
            "PRINT 999999999999999999999999\nPRINT 9223372036854775807 + 1\nPRINT -9223372036854775807 - 2\nPRINT 9223372036854775807 * 2\nPRINT (-9223372036854775807 - 1) * 2\nPRINT (-9223372036854775807 - 1) / -1\nPRINT (-9223372036854775807 - 1) % -1",
            "9223372036854775807\n9223372036854775807\n-9223372036854775808\n9223372036854775807\n-9223372036854775808\n9223372036854775807\n0\n",
        ),
    ] {
        let program = parse(source).unwrap();
        let mut reference = Vec::new();
        let mut output = Vec::new();
        program.run_reference(&mut reference).unwrap();
        vm::run(&program, &mut output).unwrap();
        assert_eq!(output, reference, "{source}");
        assert_eq!(output, expected.as_bytes(), "{source}");
    }
}

#[test]
fn vm_matches_reference_runtime_errors_and_partial_output() {
    for (expression, location, message) in [
        ("4 / 0", "/", "Division by zero error."),
        ("4 % 0", "%", "Modulo by zero error."),
        (
            "-(-9223372036854775807 - 1)",
            "-",
            "Integer overflow in unary '-'.",
        ),
        ("+(2 == 2)", "(2 == 2)", "Expected Integer, got Boolean."),
        ("1 + (2 == 2)", "(2 == 2)", "Expected Integer, got Boolean."),
        (
            "(2 == 2) + (4 / 0)",
            "(2 == 2)",
            "Expected Integer, got Boolean.",
        ),
        ("(4 / 0) + (2 == 2)", "/", "Division by zero error."),
        ("1 < (2 == 2)", "(2 == 2)", "Expected Integer, got Boolean."),
    ] {
        let source = format!("PRINT 42\n  PRINT {expression}\nPRINT 99");
        let program = parse(&source).unwrap();
        let mut reference = Vec::new();
        let mut output = Vec::new();
        let expected = program.run_reference(&mut reference).unwrap_err();
        let actual = vm::run(&program, &mut output).unwrap_err();
        let start = source.find(location).unwrap();
        assert_eq!(
            actual,
            Diagnostic::new(
                ErrorKind::Runtime,
                Span::new(start, start + location.len()),
                message
            ),
            "{source}"
        );
        assert_eq!(actual, expected, "{source}");
        assert_eq!(output, reference, "{source}");
        assert_eq!(output, b"42\n", "{source}");
    }
}

#[test]
fn vm_matches_reference_output_failure() {
    struct FailingSink;

    impl Write for FailingSink {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("sink failed"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let source = "  PRINT 42\nPRINT 4 / 0";
    let program = parse(source).unwrap();
    let expected = program.run_reference(FailingSink).unwrap_err();
    let actual = vm::run(&program, FailingSink).unwrap_err();
    assert_eq!(actual, expected);
    assert_eq!(actual.kind, ErrorKind::Output);
    assert_eq!(&source[actual.span.start..actual.span.end], "PRINT 42");
    assert_eq!(actual.message, "sink failed");
}
