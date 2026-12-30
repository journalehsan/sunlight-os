use super::*;
#[test]
fn paths() {
    let f = Fixture::new();
    std::fs::create_dir(f.0.join("dir")).unwrap();
    assert_eq!(
        f.run(&[
            "Get-Location",
            "cd -literalpath:dir",
            "pwd",
            "Resolve-Path .././d?r",
            "Resolve-Path ~",
            "Join-Path /dir child",
            "Split-Path /dir/a.txt -Leaf",
            "Split-Path /dir/a.txt -Parent",
            "Split-Path /dir/a.txt -Extension",
            "Test-Path ..",
            "Test-Path -LiteralPath '../*'",
            "(Get-Location).ProviderPath"
        ]),
        "/\n/dir\n/dir\n/\n/dir/child\na.txt\n/dir\n.txt\nTrue\nFalse\n/dir\n"
    );
}
