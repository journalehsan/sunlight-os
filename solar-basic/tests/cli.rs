use std::process::{Command, Output};

fn run(file: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_solar-basic"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["run", file])
        .output()
        .unwrap()
}

#[test]
fn prints_example_to_stdout() {
    let output = run("examples/expression.bas");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"42\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn invalid_source_reports_file_line_and_column() {
    let output = run("tests/fixtures/invalid.bas");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        output.stderr,
        b"tests/fixtures/invalid.bas:2:13: syntax error: Invalid character in math expression: '@'\n"
    );
}

#[test]
fn division_by_zero_points_to_operator() {
    let output = run("tests/fixtures/zero.bas");
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        output.stderr,
        b"tests/fixtures/zero.bas:1:9: runtime error: Division by zero error.\n"
    );
}
