use super::*;
#[test]
fn stats() {
    let rows = run(
        "Measure-Object -Property Length",
        files().chain([Object::new("T", [("Length", "bad".into())])]),
    );
    assert_eq!(rows[0].type_name, "GenericMeasureInfo");
    for (k, v) in [
        ("Count", "4"),
        ("Average", "2.25"),
        ("Sum", "9"),
        ("Minimum", "1"),
        ("Maximum", "4"),
    ] {
        assert_eq!(rows[0].get(k).unwrap().to_string(), v)
    }
}
#[test]
fn zero() {
    assert_eq!(
        Fixture::new()
            .run(&["ls -File | Measure-Object"])
            .split_whitespace()
            .collect::<Vec<_>>(),
        [
            "Count", "Average", "Sum", "Minimum", "Maximum", "-----", "-------", "---", "-------",
            "-------", "0", "0", "0", "0", "0"
        ]
    )
}
#[test]
fn positional() {
    assert_eq!(Fixture::new().run(&["Measure-Object x; $?"]),"Measure-Object: A positional parameter cannot be found that accepts argument 'x'.\nFalse\n")
}
