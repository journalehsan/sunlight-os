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

#[test]
fn recursive_denial_preserves_tree() {
    let f = Fixture::new();
    std::fs::create_dir(f.0.join("src")).unwrap();
    std::fs::write(f.0.join("src/a"), b"keep").unwrap();
    let (out, _) = f.session(
        &[
            "Copy-Item src dest -Recurse",
            "Remove-Item src -Force -Recurse",
            "cat src/a",
            "Test-Path dest",
        ],
        DriveAccess::ReadOnly,
    );
    assert_eq!(
        out,
        "Copy-Item: Access denied.\nRemove-Item: Access denied.\nkeep\nFalse\n"
    );
}
#[test]
fn readonly_mount_attenuates_session() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    std::fs::write(f.0.join("a"), "keep").unwrap();
    std::fs::set_permissions(&f.0, std::fs::Permissions::from_mode(0o500)).unwrap();
    let out = f.run(&["Set-Content a bad", "cat a"]);
    std::fs::set_permissions(&f.0, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(out, "Set-Content: Access denied.\nkeep\n");
}
