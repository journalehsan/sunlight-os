use super::*;
#[test]
fn balanced() {
    let s = r#"{ { "}" }; '{'; 'a;|>' } tail"#;
    assert_eq!(script::block(s).unwrap(), r#"{ { "}" }; '{'; 'a;|>' }"#);
    assert_eq!(
        Fixture::new().run(&["echo a | Where-Object { $_; echo bad", "$?"]),
        "Prism: Missing closing '}' in statement block.\nFalse\n"
    );
}
#[test]
fn variables() {
    assert_eq!(Fixture::new().run(&["echo x | ForEach-Object { $_; $null; $true; $false }","echo $bad; $_; $Error | ForEach-Object -Process CategoryInfo"]),
"x\nTrue\nFalse\nPrism: Variable 'bad' cannot be found.\nPrism: Variable '_' cannot be found.\nInvalidArgument\nInvalidArgument\n");
}

#[test]
fn constants_are_typed_sources() {
    assert_eq!(
        Fixture::new().run(&[
            "$false | Where-Object { $_ }",
            "$true | ForEach-Object { -not $_ }",
            "$null | ForEach-Object { 'unexpected' }"
        ]),
        "False\n"
    );
}
