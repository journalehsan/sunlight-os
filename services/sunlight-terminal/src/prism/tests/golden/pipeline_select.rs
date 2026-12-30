use super::*;
#[test]
fn projection() {
    let rows = run(
        "Select-Object -Property Name,Length -Skip 1 -First 2",
        files(),
    );
    assert_eq!(rows[0].type_name, "Selected.FileInfo");
    assert_eq!(rows[0].properties.len(), 2);
    assert_eq!(rows[0].get("Length"), Some(&Value::Int(2)));
    assert_eq!(names(rows), ["a", "C"]);
    assert_eq!(names(run("Select-Object -Last 2", files())), ["C", "c"]);
    assert_eq!(
        run("Select-Object -Property Length -Unique", files()).len(),
        3
    );
}
#[test]
fn early() {
    let mut seen = 0;
    let rows = run(
        "Select-Object -Skip 17 -First 5",
        (0..1_000_000).map(|i| {
            seen += 1;
            Object::new("N", [("Value", Value::Int(i))])
        }),
    );
    assert_eq!(seen, 22);
    assert_eq!(rows.len(), 5)
}
#[test]
fn negative() {
    assert_eq!(
        Fixture::new().run(&["Select-Object -First -5; $?"]),
        "Select-Object: Parameter '-First' must be greater than or equal to 0.\nFalse\n"
    )
}
