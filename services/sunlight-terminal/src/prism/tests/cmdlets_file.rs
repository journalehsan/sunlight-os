use super::*;
#[test]
fn files() {
    let f = Fixture::new();
    assert!(f
        .run(&[
            "ni d -ItemType Directory",
            "New-Item d/file.txt -ItemType File"
        ])
        .contains("LastWriteTime"));
    assert_eq!(
        f.run(&[
            "Set-Content d/file.txt -Value:abc -NoNewline",
            "Add-Content -path d/file.txt def -Encoding utf8 -NoNewline",
            "(Get-Item d/file.txt).length",
            "cat d/file.txt -Raw",
            "ls -Directory -Name",
            "gci -Name -Recurse -File -Filter '*.txt'",
            "cp d e -Recurse",
            "mv e/file.txt f",
            "rm d -Recurse -Force",
            "Test-Path d",
            "type f"
        ]),
        "6\nabcdef\nd\nd/file.txt\nFalse\nabcdef\n"
    );
    assert_eq!(std::fs::read(f.0.join("f")).unwrap(), b"abcdef");
}
#[test]
fn lines() {
    let f = Fixture::new();
    std::fs::write(f.0.join("a"), b"a\r\nb\r\nc\r\n").unwrap();
    assert_eq!(
        f.run(&[
            "cat a -TotalCount 2",
            "cat a -Tail 1",
            "Get-Content -LiteralPath a -Raw"
        ]),
        "a\nb\nc\na\nb\nc\n\n"
    );
}
