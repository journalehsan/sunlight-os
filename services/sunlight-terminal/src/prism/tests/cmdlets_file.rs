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
#[test]
fn literal_and_wildcard_names() {
    let f = Fixture::new();
    std::fs::create_dir(f.0.join("dir")).unwrap();
    assert_eq!(
        f.run(&[
            "Set-Content -LiteralPath '?.TXT' 'literal text'",
            "Set-Content a.txt other",
            "cat -LiteralPath '?.TXT'",
            "ls '*' -Name -Directory",
            "Resolve-Path '?.txt'",
            "ls -File -Name -Filter '*.TXT'",
            "Remove-Item -LiteralPath '?.TXT' -Confirm",
            "Test-Path a.txt"
        ]),
        "literal text\ndir\n/a.txt\n?.TXT\nTrue\n"
    );
}
#[test]
fn confirm_interactively() {
    let f = Fixture::new();
    let mut console = Console {
        lines: [
            "Set-Content a first",
            "rm a -Confirm",
            "n",
            "cat a",
            "rm a -Confirm",
            "yes",
            "Test-Path a",
        ]
        .into_iter()
        .rev()
        .map(String::from)
        .collect(),
        out: String::new(),
        prompt: false,
        interactive: true,
    };
    run_with(
        &mut console,
        &crate::profile::moonlight().prompt,
        Namespace::open(f.0.to_str().unwrap(), DriveAccess::ReadWrite).unwrap(),
    );
    assert_eq!(console.out, "first\r\nFalse\r\n");
}

#[test]
fn force_and_utf8() {
    let f = Fixture::new();
    assert_eq!(
        f.run(&[
            "Set-Content a 'سلام'",
            "Set-Content b old",
            "mv a b",
            "$?",
            "cat b",
            "mv a b -Force",
            "Test-Path a",
            "cat b"
        ]),
        "Move-Item: The item already exists.\nFalse\nold\nFalse\nسلام\n"
    );
    assert_eq!(std::fs::read(f.0.join("b")).unwrap(), "سلام\n".as_bytes());
}
