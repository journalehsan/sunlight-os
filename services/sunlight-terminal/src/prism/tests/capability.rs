use super::*;
#[test]
fn read_only() {
    let f = Fixture::new();
    std::fs::write(f.0.join("a"), "hello").unwrap();
    for line in [
        "New-Item b",
        "Set-Content a bad",
        "Add-Content a bad",
        "Copy-Item a b",
        "Move-Item a b -Force",
        "Remove-Item a -Force",
    ] {
        assert_eq!(
            f.session(&["cat a", line, "$?"], DriveAccess::ReadOnly).0,
            format!(
                "hello\n{}: Access denied.\nFalse\n",
                line.split_whitespace().next().unwrap()
            )
        );
        assert_eq!(std::fs::read(f.0.join("a")).unwrap(), b"hello");
        assert_eq!(std::fs::read_dir(&f.0).unwrap().count(), 1);
    }
}
#[test]
fn no_escape() {
    let f = Fixture::new();
    std::os::unix::fs::symlink("/", f.0.join("link")).unwrap();
    assert_eq!(
        f.run(&["Test-Path ../../etc/passwd", "cat link/etc/passwd", "$?"]),
        "False\nGet-Content: Access denied.\nFalse\n"
    );
}
