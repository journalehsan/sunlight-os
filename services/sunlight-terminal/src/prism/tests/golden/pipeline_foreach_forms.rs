use super::*;
#[test]
fn forms() {
    assert_eq!(Fixture::new().run(&["echo x | ForEach-Object {}","echo a | ForEach-Object -Process { $_ + 'b'; '};|'; ' c '.Trim() }","pwd | ForEach-Object -MemberName Missing","pwd | ForEach-Object -MemberName Path","echo Ab | ForEach-Object -MemberName ToUpper() | ForEach-Object -MemberName ToLower() | ForEach-Object -MemberName Length"]),"ab\n};|\nc\n/\n2\n");
}
#[test]
fn method() {
    assert_eq!(Fixture::new().run(&["echo x | ForEach-Object -MemberName Fake(); $Error | ForEach-Object -Process CategoryInfo"]),"ForEach-Object: Method 'Fake' cannot be found on type 'StringValue'.\nInvalidOperation\n");
}

#[test]
fn values_and_streaming() {
    let mut seen = 0;
    let args = [String::from("{ $_.Length; $true; $_.Name; $null }")];
    let input = files().inspect(|_| seen += 1);
    let output = pipeline::apply("ForEach-Object", &args, Box::new(input), |_| panic!())
        .unwrap()
        .take(3)
        .collect::<Vec<_>>();
    assert_eq!(seen, 1);
    assert_eq!(output[0].get("Value"), Some(&Value::Int(2)));
    assert_eq!(output[1].type_name, "Bool");
    assert_eq!(output[1].get("Value"), Some(&Value::Bool(true)));
    assert_eq!(output[2].get("Value"), Some(&Value::from("b")));
}
