use super::*;
#[test]
fn identity() {
    assert_eq!(
        run("ForEach-Object -Process Identity", files()),
        files().collect::<Vec<_>>()
    )
}
#[test]
fn flatten() {
    let input = [Value::Null, Value::Array(vec!["one".into(), "two".into()])]
        .into_iter()
        .map(|v| Object::new("Test", [("Words", v)]));
    assert_eq!(
        run("ForEach-Object -Process Words", input),
        ["one", "two"].map(|v| Object::new("StringValue", [("Value", v.into())]))
    );
}
