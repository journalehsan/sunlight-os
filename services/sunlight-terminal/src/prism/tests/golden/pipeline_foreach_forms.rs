use super::*;
#[test]
fn forms() {
    assert_eq!(Fixture::new().run(&["echo x | ForEach-Object {}","echo a | ForEach-Object -Process { $_ + 'b'; '};|'; ' c '.Trim() }","pwd | ForEach-Object -MemberName Missing","pwd | ForEach-Object -MemberName Path","echo Ab | ForEach-Object -MemberName ToUpper() | ForEach-Object -MemberName ToLower() | ForEach-Object -MemberName Length"]),"ab\n};|\nc\n/\n2\n");
}
#[test]
fn method() {
    assert_eq!(Fixture::new().run(&["echo x | ForEach-Object -MemberName Fake(); $Error | ForEach-Object -Process CategoryInfo"]),"ForEach-Object: Method 'Fake' cannot be found on type 'StringValue'.\nInvalidOperation\n");
}
