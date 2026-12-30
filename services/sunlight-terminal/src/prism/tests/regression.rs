use super::*;
#[test]
fn status() {
    let f = Fixture::new();
    for n in [7, 42] {
        assert_eq!(
            f.session(&[&format!("exit {n}")], DriveAccess::ReadWrite).1,
            n
        )
    }
    let (out, status) = f.session(
        &["child", "pwd", "$LASTEXITCODE", "Get-Item missing"],
        DriveAccess::ReadWrite,
    );
    assert!(out.starts_with("/\n23\n"));
    assert_eq!(status, 0);
}
