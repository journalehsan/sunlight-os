use super::*;
use std::{cell::Cell, io::Read, path::Path, string::String};
use sunlight_ipc::vfs_rpc::file_transport::{directory_v1_record_len, DIRECTORY_V1_HEADER};

const GIT: &[u8] = include_bytes!("../../../Git.sunapp/Manifest.toml");
const BTOP: &[u8] = include_bytes!("../../../Btop.sunapp/Manifest.toml");
const QALCULATE: &[u8] = include_bytes!("../../../Qalculate.sunapp/Manifest.toml");

#[derive(Default)]
struct Fixture<'a> {
    home: &'a str,
    uid: u64,
    nodes: &'a [(&'a str, u8, u32)],
    files: &'a [(&'a str, &'a [u8])],
    entries: &'a [(&'a str, &'a str, u8)],
    deny_read: Option<&'a str>,
    reads: Cell<usize>,
}

impl Files for Fixture<'_> {
    fn home(&self, out: &mut [u8; MAX_PATH]) -> Result<(usize, u64), Errno> {
        self.reads.set(self.reads.get() + 1);
        out[..self.home.len()].copy_from_slice(self.home.as_bytes());
        Ok((self.home.len(), self.uid))
    }

    fn stat(&self, path: &str) -> Result<(u8, u32), Errno> {
        self.reads.set(self.reads.get() + 1);
        self.nodes
            .iter()
            .find(|row| row.0 == path)
            .map(|row| (row.1, row.2))
            .ok_or(Errno::NoEntry)
    }

    fn read_prefix(&self, path: &str, out: &mut [u8]) -> Result<usize, Errno> {
        self.reads.set(self.reads.get() + 1);
        if self.deny_read == Some(path) {
            return Err(Errno::Access);
        }
        let (_, bytes) = self
            .files
            .iter()
            .find(|row| row.0 == path)
            .ok_or(Errno::NoEntry)?;
        let count = bytes.len().min(out.len());
        out[..count].copy_from_slice(&bytes[..count]);
        Ok(count)
    }

    fn directory_page(&self, path: &str, offset: usize, out: &mut [u8]) -> Result<usize, Errno> {
        self.reads.set(self.reads.get() + 1);
        let Some((_, name, kind)) = self
            .entries
            .iter()
            .copied()
            .filter(|row| row.0 == path)
            .nth(offset)
        else {
            return Ok(0);
        };
        // One entry per page exercises pagination beyond any single response.
        let count = directory_v1_record_len(name.as_bytes()).unwrap();
        out[..count].fill(0);
        out[8..10].copy_from_slice(&(count as u16).to_le_bytes());
        out[10] = kind;
        out[11] = name.len() as u8;
        out[DIRECTORY_V1_HEADER..DIRECTORY_V1_HEADER + name.len()].copy_from_slice(name.as_bytes());
        Ok(count)
    }
}

fn header(path: &str) -> [u8; 64] {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path);
    let mut bytes = [0; 64];
    std::fs::File::open(path)
        .unwrap()
        .read_exact(&mut bytes)
        .unwrap();
    bytes
}

fn invoke(args: &[&str], fixture: &Fixture<'_>) -> (i32, String, String) {
    let mut out = String::new();
    let mut diagnostic = String::new();
    let code = execute(args, fixture, &mut out, &mut diagnostic).unwrap();
    (code, out, diagnostic)
}

#[test]
fn rejected_requests_never_touch_the_filesystem() {
    let fixture = Fixture::default();
    for args in [
        &[][..],
        &["inspect", "Git.zip"],
        &["install", "Git.sunapp", "--all"],
        &["install", "Git.sunapp", "--user", "--system"],
        &["list", "--user", "--system"],
        &["install", "/elsewhere"],
        &["install", "Git.sunapp", "--uid=1000"],
        &["update"],
    ] {
        let (status, out, error) = invoke(args, &fixture);
        assert_eq!(status, 2, "{args:?}");
        assert!(out.is_empty() && error.contains("--help"));
    }
    for (args, scope) in [
        (&["install", "Git.sunapp"][..], "user"),
        (&["install", "Git.sunapp", "--user"][..], "user"),
        (&["install", "Git.sunapp", "--system"][..], "system"),
    ] {
        let (status, out, error) = invoke(args, &fixture);
        assert_eq!(status, INSTALL_UNAVAILABLE);
        assert!(out.is_empty() && error.contains(&format!("{scope} installation is unavailable")));
    }
    assert_eq!(invoke(&["--help"], &fixture).0, 0);
    let (status, out, _) = invoke(&["--version"], &fixture);
    assert_eq!(status, 0);
    assert!(out.contains(env!("CARGO_PKG_VERSION")));
    assert_eq!(fixture.reads.get(), 0);
}

#[test]
fn reads_existing_git_and_btop_bundles() {
    let git = header("Git.sunapp/Program/git");
    let btop = header("Btop.sunapp/Program/btop");
    let fixture = Fixture {
        nodes: &[("Git.sunapp", FT_DIR, 42), ("Btop.sunapp", FT_DIR, 42)],
        files: &[
            ("Git.sunapp/Manifest.toml", GIT),
            ("Git.sunapp/Program/git", &git),
            ("Btop.sunapp/Manifest.toml", BTOP),
            ("Btop.sunapp/Program/btop", &btop),
        ],
        ..Fixture::default()
    };
    for (path, id, version) in [
        ("Git.sunapp/", "org.sunlight.helios.git", "2.56.1"),
        ("Btop.sunapp", "org.sunlight.helios.btop", "1.4.5"),
    ] {
        let (code, out, error) = invoke(&["inspect", path], &fixture);
        assert_eq!(code, 0, "{error}");
        for expected in [id, version, "x86_64", "Scope: source"] {
            assert!(out.contains(expected), "{out}");
        }
    }
}

#[test]
fn lists_scopes_without_merging_duplicate_ids_or_showing_hidden_staging() {
    let git = header("Git.sunapp/Program/git");
    let fixture = Fixture {
        home: "/home/alice",
        uid: 1000,
        nodes: &[
            (SYSTEM_APPS, FT_DIR, 0),
            ("/Applications/Git.sunapp", FT_DIR, 0),
            ("/home/alice", FT_DIR, 1000),
            ("/home/alice/Applications", FT_DIR, 1000),
            ("/home/alice/Applications/Local.sunapp", FT_DIR, 1000),
        ],
        files: &[
            ("/Applications/Git.sunapp/Manifest.toml", GIT),
            ("/Applications/Git.sunapp/Program/git", &git),
            ("/home/alice/Applications/Local.sunapp/Manifest.toml", GIT),
            ("/home/alice/Applications/Local.sunapp/Program/git", &git),
        ],
        entries: &[
            (SYSTEM_APPS, ".staging.sunapp", FT_DIR),
            (SYSTEM_APPS, "Git.sunapp", FT_DIR),
            ("/home/alice/Applications", "Local.sunapp", FT_DIR),
            ("/home/bob/Applications", "Private.sunapp", FT_DIR),
        ],
        ..Fixture::default()
    };
    let (code, both, error) = invoke(&["list"], &fixture);
    assert_eq!(code, 0, "{error}");
    assert_eq!(both.matches("org.sunlight.helios.git").count(), 2);
    assert!(!both.contains(".staging.sunapp") && !both.contains("Private.sunapp"));

    let (code, user, error) = invoke(&["list", "--user"], &fixture);
    assert_eq!(code, 0, "{error}");
    assert!(user.contains("user\torg.sunlight.helios.git") && !user.contains("system\t"));
    let (code, system, error) = invoke(&["list", "--system"], &fixture);
    assert_eq!(code, 0, "{error}");
    assert!(system.contains("system\torg.sunlight.helios.git") && !system.contains("user\t"));
}

#[test]
fn refuses_wrong_owner_and_ambiguous_home_but_allows_absent_user_catalog() {
    let mut fixture = Fixture {
        home: "/home/alice",
        uid: 1000,
        nodes: &[("/home/alice", FT_DIR, 1000)],
        ..Fixture::default()
    };
    assert_eq!(invoke(&["list", "--user"], &fixture).0, 0);

    fixture.home = "/home/alice/../bob";
    let (code, _, error) = invoke(&["list", "--user"], &fixture);
    assert_eq!(code, 1);
    assert!(error.contains("invalid home directory"));

    fixture.home = "/home/alice";
    fixture.nodes = &[
        ("/home/alice", FT_DIR, 1000),
        ("/home/alice/Applications", FT_DIR, 1001),
    ];
    let (code, _, error) = invoke(&["list", "--user"], &fixture);
    assert_eq!(code, 1);
    assert!(error.contains("wrong type or owner"));
}

#[test]
fn reports_payload_and_manifest_rejections() {
    let valid = core::str::from_utf8(GIT).unwrap();
    for manifest in [
        valid.replace("Program/git", "Program/../git"),
        valid.replace("Program/git", "/bin/git"),
        valid.replace("format = 1", "format = 2"),
        valid.replace("[application]", "[application"),
        valid.replace("version = \"2.56.1\"", "version = 2"),
        valid.replace("id = \"org.sunlight.helios.git\"", "id = \"../git\""),
        valid.replace("name = \"Git\"", "name = \"Git\"\nname = \"Other\""),
        valid.replace("name = \"Git\"", "[application]\nname = \"Git\""),
    ] {
        assert!(
            bundle_inspection::metadata(manifest.as_bytes()).is_err(),
            "{manifest}"
        );
    }
    assert!(bundle_inspection::metadata(&[b' '; MANIFEST_LIMIT + 1]).is_err());
    assert!(bundle_inspection::metadata(b"\0").is_err());

    let mut fixture = Fixture {
        nodes: &[("Git.sunapp", FT_DIR, 0)],
        files: &[("Git.sunapp/Manifest.toml", GIT)],
        ..Fixture::default()
    };
    let (status, _, error) = invoke(&["inspect", "Git.sunapp"], &fixture);
    assert_eq!(status, 1);
    assert!(error.contains("declared executable is missing"));

    fixture.deny_read = Some("Git.sunapp/Manifest.toml");
    let (status, _, error) = invoke(&["inspect", "Git.sunapp"], &fixture);
    assert_eq!(status, 1);
    assert!(error.contains("access denied"));
    fixture.deny_read = None;

    let mut payload = header("Git.sunapp/Program/git");
    payload[18] = 3;
    let files = [
        ("Git.sunapp/Manifest.toml", GIT),
        ("Git.sunapp/Program/git", &payload[..]),
    ];
    fixture.files = &files;
    let (status, _, error) = invoke(&["inspect", "Git.sunapp"], &fixture);
    assert_eq!(status, 1);
    assert!(error.contains("x86_64"));

    let mut payload = header("Git.sunapp/Program/git");
    payload[9..15].fill(0);
    assert!(elf_architecture(&payload, RuntimeKind::Helios)
        .unwrap_err()
        .contains("ABI"));
}

#[test]
fn resolves_existing_chronos_and_native_bundle_layouts() {
    let mut path = [0; MAX_PATH];
    let dos = bundle_inspection::metadata(include_bytes!(
        "../../../ChronosDosShell.sunapp/Manifest.toml"
    ))
    .unwrap();
    let length = dos
        .payload_path(b"/Applications/DOS.sunapp", &mut path)
        .unwrap()
        .unwrap();
    assert_eq!(
        &path[..length],
        b"/Applications/DOS.sunapp/Program/SUNSH.EXE"
    );
    let native = bundle_inspection::metadata(include_bytes!(
        "../../../VoiceRecorder.sunapp/Manifest.toml"
    ))
    .unwrap();
    assert_eq!(
        native.payload_path(b"/Applications/VoiceRecorder.sunapp", &mut path),
        Ok(None)
    );
    let qalculate = bundle_inspection::metadata(QALCULATE).unwrap();
    assert_eq!(qalculate.kind, "gui");
    assert_eq!(qalculate.version, None);
}

#[test]
fn remove_requires_explicit_scope_and_an_id() {
    for flag in ["--user", "--system"] {
        assert_eq!(
            parse(&["remove", "org.sunlight.helios.git", flag]),
            Ok(Command::Remove(
                Scope::flag(flag).unwrap(),
                "org.sunlight.helios.git"
            ))
        );
        for id in [
            "",
            ".",
            "..",
            "../../Git.sunapp",
            "/Applications/Git.sunapp",
            "a..b",
            "a\\b",
            "--user",
            "a\0b",
        ] {
            assert!(parse(&["remove", id, flag]).is_err());
        }
    }
    assert!(parse(&["remove", "git"]).is_err());
    assert!(parse(&["remove", "git", "--system", "--user"]).is_err());
}

#[test]
fn update_commands_require_explicit_scope_and_exact_ids() {
    for verb in ["update","rollback"] {
        for scope in ["--user","--system"]{
            assert!(parse(&[verb,"org.sunlight.helios.git",scope]).is_ok());
            assert!(parse(&[verb,"git@1",scope]).is_err());
            assert!(parse(&[verb,"../git",scope]).is_err());
            assert!(parse(&["outdated",scope]).is_ok());
        }
        assert!(parse(&[verb,"git"]).is_err());
    }
    assert!(parse(&["outdated"]).is_err());
}

#[test]
fn gnu_pie_inspection_requires_explicit_profile_and_matching_header() {
    let source = include_str!("../../../tools/helios-dynamic-elf/gnu/Manifest.toml");
    let mut pie = [0; 64];
    pie[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    pie[16..24].copy_from_slice(&[3, 0, 62, 0, 1, 0, 0, 0]);
    pie[52..56].copy_from_slice(&[64, 0, 56, 0]);
    let inspect = |manifest: &str, header: &[u8]| {
        let fixture = Fixture {
            nodes: &[("/Test.sunapp", FT_DIR, 1000)],
            files: &[
                ("/Test.sunapp/Manifest.toml", manifest.as_bytes()),
                ("/Test.sunapp/Program/hello", header),
            ],
            ..Fixture::default()
        };
        package(&fixture, "/Test.sunapp", &mut [0; MANIFEST_LIMIT + 1], Some(1000)).is_ok()
    };
    assert!(inspect(source, &pie));
    assert!(!inspect(&source.replace("abi = \"gnu-x86_64\"", ""), &pie));
    pie[16] = 2;
    assert!(!inspect(source, &pie));
}
