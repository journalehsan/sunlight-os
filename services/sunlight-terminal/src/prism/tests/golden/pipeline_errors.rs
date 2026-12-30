use super::*;
#[test]
fn actions() {
    for (action, print, count, success) in [
        ("Continue", true, 1, "False"),
        ("SilentlyContinue", false, 1, "False"),
        ("Stop", true, 1, "False"),
        ("Ignore", false, 0, "False"),
    ] {
        let out = Fixture::new().run(&[&format!(
            "Get-Item missing -ErrorAction:{action}; $?; $Error.Count"
        )]);
        let msg = if print {
            "Get-Item: Cannot find path '/missing' because it does not exist.\n"
        } else {
            ""
        };
        assert_eq!(out, format!("{msg}{success}\n{count}\n"))
    }
}
#[test]
fn stop() {
    for (a, n) in [("Continue", 2), ("Stop", 1)] {
        let out=Fixture::new().run(&[&format!("Set-Content a x; Set-Content b y; ls -File | Where-Object Length -eq bad -ErrorAction {a} | Measure-Object; $?")]);
        assert_eq!(out.matches("Cannot convert").count(), n);
        assert_eq!(out.contains("Count"), n == 2);
        assert!(out.ends_with("False\n"));
    }
}
#[test]
fn window() {
    let f = Fixture::new();
    let line = (0..35)
        .map(|i| format!("Get-Item x{i} -ErrorAction SilentlyContinue;"))
        .collect::<String>();
    assert_eq!(
        f.run(&[
            &line,
            "$Error.Count",
            "$Error | ForEach-Object -Process TargetObject"
        ]),
        format!(
            "32\n{}",
            (3..35).map(|i| format!("/x{i}\n")).collect::<String>()
        )
    );
    assert_eq!(f.run(&["$Error.Count"]), "0\n")
}
#[test]
fn invalid() {
    assert_eq!(Fixture::new().run(&["pwd -ErrorAction Bad; $?; $Error | ForEach-Object -Process CategoryInfo"]),"Get-Location: Cannot bind parameter 'ErrorAction'. Cannot convert value 'Bad' to type 'ActionPreference'.\nFalse\nInvalidArgument\n")
}

#[test]
fn binding_precedes_mutation() {
    let out = Fixture::new().run(&[
        "Set-Content x abc | Where-Object Name -eq",
        "$?; Test-Path x; $Error.Count",
    ]);
    assert_eq!(out, concat!(
        "Where-Object: Cannot process command because of one or more missing mandatory parameters: Value.\n",
        "False\nFalse\n1\n"
    ));
}

#[test]
fn mixed_input_continues() {
    let fixture = Fixture::new();
    fixture.run(&["ni m -ItemType Directory"]);
    let out = fixture.run(&[
        "Set-Content f abc; ls | Sort-Object Length -ErrorAction SilentlyContinue | ForEach-Object -Process Name",
        "$?; $Error.Count; $Error | ForEach-Object -Process FullyQualifiedErrorId",
    ]);
    assert_eq!(out, "f\nFalse\n1\nPropertyNotFound\n");
}

#[test]
fn wildcard_read_continues() {
    let fixture = Fixture::new();
    fixture.run(&["ni m -ItemType Directory"]);
    let out = fixture.run(&[
        "Set-Content a abc; Set-Content z xyz; cat '*' -ErrorAction SilentlyContinue",
        "$?; $Error.Count",
    ]);
    assert_eq!(out, "abc\nxyz\nFalse\n1\n");
}
