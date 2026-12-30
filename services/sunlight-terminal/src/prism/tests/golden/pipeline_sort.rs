use super::*;
#[test]
fn keys() {
    for (args, want) in [
        ("Length", "Cbac"),
        ("Length -Descending", "cbaC"),
        ("-Property:Length,Name", "Cabc"),
        ("Name -Unique", "abC"),
        ("Name -CaseSensitive", "Cabc"),
    ] {
        assert_eq!(
            names(run(&format!("Sort-Object {args}"), files())).concat(),
            want
        );
    }
}
#[test]
fn mixed() {
    let rows = [
        Value::Bool(true),
        "abc".into(),
        Value::Int(2),
        Value::Int(-1),
    ]
    .into_iter()
    .map(|v| Object::new("T", [("Name", v)]));
    assert_eq!(
        names(run("Sort-Object Name", rows)),
        ["-1", "2", "abc", "True"]
    );
}
#[test]
fn missing() {
    assert_eq!(
        Fixture::new().run(&["pwd | Sort-Object Nope; $?"]),
        "Sort-Object: The property 'Nope' cannot be found.\nFalse\n"
    )
}
