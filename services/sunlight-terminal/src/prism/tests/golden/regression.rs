use super::*;
#[test]
fn status() {
    for code in [42, 7] {
        assert_eq!(
            Fixture::new().session(
                &[
                    "child; pwd | ForEach-Object -Process Identity; $?; $LASTEXITCODE",
                    &format!("exit {code}")
                ],
                DriveAccess::ReadWrite
            ),
            ("/\nTrue\n23\n".into(), code)
        )
    }
}
