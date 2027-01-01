use super::*;
#[test]
fn raw() {
    assert_eq!(
        run("Select-Object -ExpandProperty Name -First 1", files()),
        [Object::new("StringValue", [("Value", "b".into())])]
    );
    assert_eq!(
        Fixture::new().run(&["pwd | Select-Object -ExpandProperty Nope"]),
        "Select-Object: The property 'Nope' cannot be found on this object.\n"
    );
}
