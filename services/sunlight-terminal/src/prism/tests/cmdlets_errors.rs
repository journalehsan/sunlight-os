use super::*;

#[test]
fn errors() {
    let f = Fixture::new();
    let cases = [
        ("Get-Item -Bogus", "Get-Item: A parameter cannot be found that matches parameter name 'Bogus'."),
        ("Get-Item", "Get-Item: Cannot process command because of one or more missing mandatory parameters: Path."),
        ("cat missing", "Get-Content: Cannot find path '/missing' because it does not exist."),
        ("Resolve-Path '*.txt'", "Resolve-Path: Cannot find path '/*.txt' because it does not exist."),
    ];
    for (line, msg) in cases {
        assert_eq!(
            f.run(&[line, "$?", "echo $?"]),
            format!("{msg}\nFalse\nTrue\n")
        );
    }
}

#[test]
fn property_and_binding() {
    let f = Fixture::new();
    let lines = [
        "(pwd).NoSuch",
        "$?",
        "Set-Content -Path -Value:x",
        "$?",
        "Test-Path -LiteralPath -Value:x",
        "$?",
    ];
    assert_eq!(f.run(&lines), concat!(
        "Get-Location: The property 'NoSuch' cannot be found on this object.\nFalse\n",
        "Set-Content: Cannot process command because of one or more missing mandatory parameters: Path.\nFalse\n",
        "Test-Path: A parameter cannot be found that matches parameter name 'Value'.\nFalse\n",
    ));
}
