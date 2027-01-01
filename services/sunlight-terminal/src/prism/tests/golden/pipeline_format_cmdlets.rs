use super::*;
#[test]
fn bytes() {
    let f = Fixture::new();
    f.run(&["Set-Content a abc"]);
    for cmd in ["Format-Table", "Format-List"] {
        for src in [
            "ls",
            "ls | Where-Object Length -gt 0",
            "echo abc",
            "ls -Directory",
        ] {
            assert_eq!(
                f.run(&[&format!("{src} | {cmd} -AutoSize -Wrap")]),
                f.run(&[src])
            );
        }
        assert_eq!(
            f.run(&[&format!("ls | {cmd} -Property Length,Name")]),
            "\nLength Name\n------ ----\n     4 a\n\n"
        );
    }
}
#[test]
fn missing() {
    assert_eq!(
        Fixture::new().run(&["pwd | Format-Table -Property Nope"]),
        "Format-Table: The property 'Nope' cannot be found.\n"
    );
}
