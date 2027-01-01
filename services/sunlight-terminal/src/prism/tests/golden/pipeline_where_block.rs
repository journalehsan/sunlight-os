use super::*;
#[test]
fn truth() {
    for (expr, keep) in [
        ("$null", false),
        ("$false", false),
        ("0", false),
        ("''", false),
        ("$true", true),
        ("-1", true),
        ("'a'", true),
        ("$_", true),
        (
            "$_.Length -ge 2 -and -not ($_.Length -gt 2) -or $false",
            true,
        ),
        (
            "$_ -eq 'AB' -and $_ -ne 'x' -and 1 -lt 2 -and 2 -le 2",
            true,
        ),
    ] {
        assert_eq!(
            Fixture::new().run(&[&format!(
                "echo ab | Where-Object -FilterScript {{ {expr} }}"
            )]),
            if keep { "ab\n" } else { "" },
            "{expr}"
        );
    }
}
#[test]
fn actions() {
    for (a, n, shown) in [
        ("Stop", 1, 1),
        ("Continue", 2, 2),
        ("Ignore", 0, 0),
        ("SilentlyContinue", 2, 0),
    ] {
        let out=Fixture::new().run(&[&format!("echo x | ForEach-Object {{ 1; 2 }} | Where-Object {{ $_ -gt 'bad' }} -ErrorAction {a}; $?; $Error.Count")]);
        assert_eq!(out.matches("Cannot convert").count(), shown, "{out}");
        assert!(out.ends_with(&format!("False\n{n}\n")), "{out}");
    }
}
#[test]
fn operator() {
    assert_eq!(
        Fixture::new().run(&["pwd | Where-Object { $_ -bogus 2 }"]),
        "Where-Object: The operator '-bogus' is not supported on script blocks.\n"
    );
}
#[test]
fn streaming() {
    let mut pulls = 0;
    let args = [String::from("{ $_.Length -gt 0 }")];
    let rows = pipeline::apply(
        "Where-Object",
        &args,
        Box::new(files().inspect(|_| pulls += 1)),
        |_| panic!(),
    )
    .unwrap();
    assert_eq!(names(rows.take(2).collect()), ["b", "a"]);
    assert_eq!(pulls, 2);
}

#[test]
fn m3_predicates_and_short_circuit() {
    for expr in [
        "$_ -like 'A*'",
        "$_ -match '^a'",
        "$_ -contains 'abc'",
        "$true -or $_.Bad()",
    ] {
        assert_eq!(
            Fixture::new().run(&[&format!("echo abc | Where-Object {{ {expr} }}")]),
            "abc\n"
        );
    }
}
