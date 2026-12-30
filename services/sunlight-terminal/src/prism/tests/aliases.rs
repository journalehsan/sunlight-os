use super::*;
#[test]
fn aliases() {
    let out = Fixture::new().run(&["Get-Command"]);
    for (cmd, list) in [
        ("Get-ChildItem", "ls dir gci"),
        ("Set-Location", "cd"),
        ("Get-Location", "pwd"),
        ("Get-Content", "cat type"),
        ("Remove-Item", "rm del"),
        ("Copy-Item", "cp copy"),
        ("Move-Item", "mv move"),
        ("New-Item", "ni"),
    ] {
        for a in list.split_whitespace() {
            assert_eq!(commands::resolve(a), Some(cmd));
            assert!(out.lines().any(|l| l.trim() == a));
            assert!(out.lines().any(|l| l.trim() == cmd));
        }
    }
}
