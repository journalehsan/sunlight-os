use super::*;
#[test]
fn files_and_empty() {
    let f = Fixture::new();
    f.run(&["ni d -ItemType Directory"]);
    assert_eq!(f.run(&["cd d; echo old>x; echo 'a>b'>x; echo c>>x; echo d | Out-File -FilePath x -Encoding utf8 -Append; cat x","ls | Where-Object { $false } > empty; Test-Path empty; (Get-Item empty).Length"]),"a>b\nc\nd\nTrue\n0\n");
}
#[test]
fn denial() {
    for (stage, cmd) in [
        ("> x", "Out-File"),
        (">> x", "Out-File"),
        ("| Out-File x", "Out-File"),
        ("| Tee-Object -FilePath x", "Tee-Object"),
    ] {
        let f = Fixture::new();
        let out = f
            .session(
                &[&format!("echo bad {stage}; $?; Test-Path x")],
                DriveAccess::ReadOnly,
            )
            .0;
        assert!(
            out.contains(&format!(
                "{cmd}: The file 'x' cannot be written: Access denied.\n"
            )),
            "{out}"
        );
        assert!(out.ends_with("False\nFalse\n"));
    }
}
#[test]
fn tee() {
    let f = Fixture::new();
    assert_eq!(f.run(&["pwd | Tee-Object -FilePath x | Tee-Object -Variable saved | Select-Object -ExpandProperty Path; cat x"]),"/\n/\n");
    let vars = core::cell::RefCell::new(BTreeMap::new());
    let input = files().collect::<Vec<_>>();
    assert_eq!(
        pipeline::capture(&vars, "saved", Box::new(input.clone().into_iter())).collect::<Vec<_>>(),
        input
    );
    assert_eq!(vars.borrow()["saved"], input);
}
#[test]
fn end_to_end() {
    let f = Fixture::new();
    assert_eq!(f.run(&[&format!("Set-Content big '{}'; Set-Content small x","a".repeat(1001)),"Get-ChildItem | Where-Object { $_.Length -gt 1000 } | ForEach-Object { $_.Name.ToUpper() } | Out-File names.txt","$?; cat names.txt"]),"True\nBIG\n");
}

#[test]
fn denial_precedes_source_and_inherits_action() {
    let f = Fixture::new();
    let out=f.session(&["Get-Item missing -ErrorAction SilentlyContinue > x; $?; $Error.Count; $Error | ForEach-Object -Process FullyQualifiedErrorId"],DriveAccess::ReadOnly).0;
    assert_eq!(out, "False\n1\nAccessDenied\n");
}

#[test]
fn raw_console_bytes() {
    let f = Fixture::new();
    let ns = Namespace::open(f.0.to_str().unwrap(), DriveAccess::ReadWrite).unwrap();
    f.run(&["echo naïve > out; echo سلام >> out"]);
    assert_eq!(ns.read("/out").unwrap(), "naïve\r\nسلام\r\n".as_bytes());
}

#[test]
fn listing_excludes_new_destination_and_handles_directories() {
    let f = Fixture::new();
    f.run(&["ni tmp -ItemType Directory", "Set-Content abc value"]);
    let expected = f.run(&["ls"]);
    f.run(&["ls > out"]);
    let ns = Namespace::open(f.0.to_str().unwrap(), DriveAccess::ReadWrite).unwrap();
    assert_eq!(
        ns.read("/out").unwrap(),
        expected.replace('\n', "\r\n").as_bytes()
    );
    assert_eq!(f.run(&["ls | Where-Object { $_.Length -gt 1000 } | ForEach-Object { $_.Name.ToUpper() } > names.txt; $?; (Get-Item names.txt).Length"]),"True\n0\n");
}

#[test]
fn reject_stderr_and_substitutions() {
    let f = Fixture::new();
    for line in ["echo bad 2>x", "echo bad > $(pwd)", "echo bad > x | child"] {
        assert!(
            f.run(&[line, "$?; Test-Path x"])
                .ends_with("False\nFalse\n"),
            "{line}"
        );
    }
}

#[test]
fn adaptive_output_visible_between_pulls() {
    let f = Fixture::new();
    let ns = Namespace::open(f.0.to_str().unwrap(), DriveAccess::ReadWrite).unwrap();
    let rows = [
        Object::item("a", false, 1, 0, false),
        Object::item("longer", false, 100, 0, false),
    ];
    let observed = core::cell::Cell::new(false);
    let source = rows.clone().into_iter().enumerate().map(|(index, row)| {
        if index == 1 {
            let bytes = ns.read("/partial").unwrap();
            assert!(bytes.windows(1).any(|s| s == b"1") && bytes.windows(2).any(|s| s == b"a "));
            observed.set(true);
        }
        row
    });
    let args = [String::from("partial")];
    let params = commands::Params::parse("Out-File", &args).unwrap();
    let view = pipeline::output::Presentation::new(112, false);
    let mut sink = pipeline::output::file(&ns, "/", params, Box::new(source), false, view, |e| {
        panic!("{e:?}")
    })
    .unwrap();
    assert!(sink.next().is_none());
    assert!(observed.get());
    assert_eq!(
        ns.read("/partial").unwrap(),
        crate::prism::format::table(&rows, 112)
            .replace('\n', "\r\n")
            .as_bytes()
    );
}

#[test]
fn append_preserves_existing_bytes_when_table_widens() {
    let f = Fixture::new();
    f.run(&["Set-Content aa short; Set-Content aLongName longer; echo before > out"]);
    let source = "ls -Filter 'a*'";
    let expected = format!("before\n{}", f.run(&[source])).replace('\n', "\r\n");
    f.run(&[&format!("{source} >> out")]);
    let ns = Namespace::open(f.0.to_str().unwrap(), DriveAccess::ReadWrite).unwrap();
    assert_eq!(ns.read("/out").unwrap(), expected.as_bytes());
}
