use super::*;
#[test]
fn operators() {
    for (op, v, expected) in [
        ("eq", "b", "b"),
        ("ne", "b", "aCc"),
        ("gt", "b", "Cc"),
        ("ge", "b", "bCc"),
        ("lt", "b", "a"),
        ("le", "b", "ba"),
        ("like", "c*", "Cc"),
        ("notlike", "c*", "ba"),
        ("match", "^[ab]$", "ba"),
        ("notmatch", "^[ab]$", "Cc"),
        ("contains", "a", "a"),
        ("notcontains", "a", "bCc"),
    ] {
        assert_eq!(
            names(run(
                &format!("Where-Object -Property Name -Operator {op} -Value {v}"),
                files()
            ))
            .concat(),
            expected,
            "{op}"
        )
    }
}
#[test]
fn shorthand() {
    assert_eq!(
        names(run("Where-Object Length -gt -1", files())),
        ["b", "a", "C", "c"]
    );
    assert!(run("Where-Object Missing -ne x", files()).is_empty());
}
#[test]
fn mismatch() {
    assert_eq!(
        Fixture::new().run(&["Set-Content x a; ls -File | Where-Object Length -gt bad; $?"]),
        "Where-Object: Cannot convert value 'bad' to type 'Int64'.\nFalse\n"
    )
}
