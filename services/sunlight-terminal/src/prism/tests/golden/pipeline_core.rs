use super::*;
#[test]
fn chain() {
    let f = Fixture::new();
    let out = f.run(&[
        &format!(
            "Set-Content a '{}'; Set-Content b '{}'; Set-Content small x",
            "a".repeat(1001),
            "b".repeat(1200)
        ),
        "Get-ChildItem | Where-Object Length -gt 1000 |",
        "Sort-Object Length -Descending | Select-Object -First 5",
    ]);
    assert!(out.contains("Name Length LastWriteTime"), "{out}");
    assert!(out.find("b      1201").unwrap() < out.find("a      1002").unwrap());
    assert!(!out.contains("small"));
}
#[test]
fn separators() {
    assert_eq!(
        Fixture::new().run(&["echo 'a;b|c'; pwd | ForEach-Object -Process Path\necho end"]),
        "a;b|c\n/\nend\n"
    )
}
#[test]
fn empty() {
    for stage in [
        "Where-Object Name eq x",
        "ForEach-Object -Process Identity",
        "Sort-Object Name",
        "Select-Object -First 1",
    ] {
        assert_eq!(
            Fixture::new().run(&[&format!("ls -File | {stage}; $?")]),
            "True\n"
        );
    }
}
