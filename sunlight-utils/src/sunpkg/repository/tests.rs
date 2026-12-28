use super::*;
use archive::Reader;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Seek, SeekFrom};
use sunlight_fetch::http::HttpResponse;

const NOW: u64 = 1_798_396_000;
const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const ARTIFACT_PATH: &str = "/api/v1/artifacts/fad4af37-913e-4f0c-953f-6331f72f7c5b/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn hex_string(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut output, byte| {
        write!(&mut output, "{byte:02x}").unwrap();
        output
    })
}

fn signed_index(key: &SigningKey, edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut signed = json!({
        "schema":"org.sunlight.repository-index.v1",
        "repository_id":"org.sunlight.official",
        "key_id": hex_string(&Sha256::digest(key.verifying_key().as_bytes())),
        "sequence":2, "issued_at":NOW-100, "expires_at":NOW+100,
        "transport":"ustar",
        "releases":[{
            "package_id":"org.sunlight.helios.git", "version":"2.56.1+sunlight.1",
            "architecture":"x86_64", "channel":"stable", "bundle_format":1,
            "runtime":"helios", "abi":"HLNX01", "byte_size":2048, "sha256":DIGEST,
            "artifact_url":ARTIFACT_PATH
        }]
    });
    edit(&mut signed);
    // The test Value map independently sorts the fixture keys before signing.
    let signature = key.sign(&serde_json::to_vec(&signed).unwrap());
    serde_json::to_vec(&json!({"data":{
        "signed":signed, "algorithm":"Ed25519", "signature":hex_string(&signature.to_bytes())
    }}))
    .unwrap()
}

#[test]
fn repository_verifies_signature_time_and_release_selection() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let bytes = signed_index(&key, |_| {});
    let accepted = index::verify(&bytes, &key.verifying_key()).unwrap();
    accepted.require_current(NOW).unwrap();
    let release = index::select(&accepted.signed, "git", None, "stable").unwrap();
    assert_eq!(release.artifact_url, ARTIFACT_PATH);
    assert!(index::select(&accepted.signed, "git", None, "testing").is_err());
    assert!(accepted
        .require_current(NOW + 100)
        .unwrap_err()
        .contains("expired"));
    assert!(accepted.require_current(0).is_err());

    let other = SigningKey::from_bytes(&[8; 32]).verifying_key();
    assert!(index::verify(&bytes, &other).err().unwrap().contains("pin"));
    let incorrect = signed_index(&key, |signed| {
        signed["repository_id"] = json!("org.sunlight.other")
    });
    assert!(index::verify(&incorrect, &key.verifying_key()).is_err());
    let mut modified: Value = serde_json::from_slice(&bytes).unwrap();
    modified["data"]["signed"]["sequence"] = json!(3);
    assert!(index::verify(
        &serde_json::to_vec(&modified).unwrap(),
        &key.verifying_key()
    )
    .err()
    .unwrap()
    .contains("signature"));
}

#[test]
fn repository_rejects_replay_conflicts_and_unexpected_origins() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let original = signed_index(&key, |_| {});
    let accepted = index::verify(&original, &key.verifying_key()).unwrap();
    accepted.check_floor(&accepted).unwrap();
    let previous = signed_index(&key, |signed| signed["sequence"] = json!(1));
    let previous = index::verify(&previous, &key.verifying_key()).unwrap();
    assert!(previous
        .check_floor(&accepted)
        .unwrap_err()
        .contains("rollback"));
    let changed = signed_index(&key, |signed| signed["expires_at"] = json!(NOW + 200));
    let changed = index::verify(&changed, &key.verifying_key()).unwrap();
    assert!(changed
        .check_floor(&accepted)
        .unwrap_err()
        .contains("conflicting"));

    let external = signed_index(&key, |signed| {
        signed["releases"][0]["artifact_url"] = json!("https://example.test/other.tar")
    });
    assert!(index::verify(&external, &key.verifying_key()).is_err());
    assert!(transport::origin("https://registry.example:444/").is_ok());
    for invalid in [
        "http://registry.example",
        "https://user@registry.example/",
        "https://registry.example/api",
        "https://registry.example/?abc",
    ] {
        assert!(transport::origin(invalid).is_err());
    }
}

#[test]
fn repository_rejects_html_and_untrusted_clock() {
    let headers = b"HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\r\n";
    let response = HttpResponse::parse(headers).unwrap().unwrap();
    assert!(!transport::has_media(&response, "application/json"));
    let mut status = [0; 8];
    let mut clock = [0; 8];
    status[0] = NtpSyncState::SYNCHRONIZED;
    status[3] = NOW - 1;
    clock[0] = NOW;
    clock[3] = 1;
    assert_eq!(checked_time(status, clock), Ok(NOW));
    status[3] = NOW + 1;
    assert!(checked_time(status, clock).is_err());
    assert!(checked_time([0; 8], clock).is_err());
}

#[test]
fn artifact_stream_rejects_truncation_modification_and_interruption() {
    let expected = hex_string(&Sha256::digest(b"abcd"));
    let mut output = Vec::new();
    transport::copy_verified(
        4,
        &expected,
        b"ab",
        |_| Ok(b"cd".to_vec()),
        |chunk| {
            output.extend_from_slice(chunk);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(output, b"abcd");
    assert!(
        transport::copy_verified(4, &expected, b"ab", |_| Ok(Vec::new()), |_| Ok(()))
            .unwrap_err()
            .contains("byte size")
    );
    assert!(
        transport::copy_verified(4, &expected, b"ab", |_| Ok(b"xx".to_vec()), |_| Ok(()))
            .unwrap_err()
            .contains("SHA-256")
    );
    assert_eq!(
        transport::copy_verified(
            4,
            &expected,
            b"ab",
            |_| Err("interrupted".into()),
            |_| Ok(())
        ),
        Err("interrupted".into())
    );
}

struct TestArchive(Cursor<Vec<u8>>);

impl Reader for TestArchive {
    fn read_exact(&mut self, data: &mut [u8]) -> Result<()> {
        self.0.read_exact(data).map_err(|error| error.to_string())
    }

    fn seek(&mut self, offset: u64) -> Result<()> {
        self.0
            .seek(SeekFrom::Start(offset))
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

fn ustar(members: &[(&str, u8, &[u8])]) -> Vec<u8> {
    let mut output = Vec::new();
    for &(path, kind, bytes) in members {
        let mut header = [0; 512];
        header[..path.len()].copy_from_slice(path.as_bytes());
        header[100..108].copy_from_slice(b"0000755\0");
        header[124..135].copy_from_slice(format!("{:011o}", bytes.len()).as_bytes());
        header[148..156].fill(b' ');
        header[156] = kind;
        header[257..265].copy_from_slice(b"ustar\x0000");
        let checksum: u32 = header.iter().map(|&b| u32::from(b)).sum();
        header[148..156].copy_from_slice(format!("{checksum:06o}\0 ").as_bytes());
        output.extend_from_slice(&header);
        output.extend_from_slice(bytes);
        output.resize(output.len().next_multiple_of(512), 0);
    }
    output.resize(output.len() + 1024, 0);
    output
}

#[test]
fn archive_rejects_traversal_duplicates_links_devices_and_extra_roots() {
    let root = ("Git.sunapp", b'5', &b""[..]);
    let manifest = ("Git.sunapp/Manifest.toml", b'0', &b"fixture"[..]);
    let valid = ustar(&[manifest, root, ("Git.sunapp/Program/git", b'0', b"binary")]);
    let plan = archive::plan(
        &mut TestArchive(Cursor::new(valid.clone())),
        valid.len() as u64,
    )
    .unwrap();
    assert!(plan.directories.contains("Git.sunapp/Program"));
    assert!(plan.files["Git.sunapp/Program/git"].executable);
    for unexpected in [
        manifest,
        ("/Git.sunapp/absolute", b'0', b""),
        ("Git.sunapp/../escape", b'0', b""),
        ("Git.sunapp/link", b'1', b""),
        ("Git.sunapp/link", b'2', b""),
        ("Git.sunapp/device", b'3', b""),
        ("Other.sunapp", b'5', b""),
    ] {
        let bytes = ustar(&[root, manifest, unexpected]);
        let len = bytes.len() as u64;
        assert!(
            archive::plan(&mut TestArchive(Cursor::new(bytes)), len).is_err(),
            "{unexpected:?}"
        );
    }
}

#[test]
fn repository_rejects_manifest_mismatch_and_keeps_local_commands() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let bytes = signed_index(&key, |_| {});
    let index = index::verify(&bytes, &key.verifying_key()).unwrap();
    let release = &index.signed.releases[0];
    let source = include_bytes!("../../../../Git.sunapp/Manifest.toml");
    let source = core::str::from_utf8(source)
        .unwrap()
        .replace("2.56.1", "2.56.1+sunlight.1");
    let metadata = libc::sun_exec::bundle_inspection::metadata(source.as_bytes()).unwrap();
    check_manifest(&metadata, "x86_64", release).unwrap();
    assert!(check_manifest(&metadata, "aarch64", release).is_err());
    let modified = source.replace("org.sunlight.helios.git", "org.sunlight.other");
    let metadata = libc::sun_exec::bundle_inspection::metadata(modified.as_bytes()).unwrap();
    assert!(check_manifest(&metadata, "x86_64", release).is_err());

    use super::super::parse;
    assert_eq!(
        parse(&["install", "Git.sunapp", "--user"]),
        Ok(Command::Install(Scope::User, "Git.sunapp"))
    );
    assert_eq!(
        parse(&["install", "git", "--user"]),
        Ok(Command::RemoteInstall(Scope::User, "git"))
    );
    assert_eq!(
        parse(&["install", "git", "--system"]),
        Ok(Command::RemoteInstall(Scope::System, "git"))
    );
}

#[test]
#[ignore = "requires an externally downloaded, TLS-verified release and independently provisioned key"]
fn hosted_registry_release() {
    let raw = std::fs::read(std::env::var("SUNPKG_QUALIFICATION_INDEX").unwrap()).unwrap();
    let mut key = [0; 32];
    hex::decode_to_slice(
        std::env::var("SUNPKG_QUALIFICATION_PUBLIC_KEY").unwrap(),
        &mut key,
    )
    .unwrap();
    let index = index::verify(&raw, &VerifyingKey::from_bytes(&key).unwrap()).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    index.require_current(now).unwrap();
    let version = std::env::var("SUNPKG_QUALIFICATION_VERSION")
        .unwrap_or_else(|_| "2.56.1+sunlight.1".into());
    let release = index::select(&index.signed, "git", Some(&version), "stable").unwrap();
    let data = std::fs::read(std::env::var("SUNPKG_QUALIFICATION_ARTIFACT").unwrap()).unwrap();
    assert_eq!(data.len() as u64, release.byte_size);
    assert_eq!(hex_string(&Sha256::digest(&data)), release.sha256);
    let mut archive = TestArchive(Cursor::new(data));
    let plan = archive::plan(&mut archive, release.byte_size).unwrap();
    let manifest = &plan.files["Git-Repository.sunapp/Manifest.toml"];
    let mut manifest_bytes = vec![0; manifest.size as usize];
    archive.seek(manifest.offset).unwrap();
    archive.read_exact(&mut manifest_bytes).unwrap();
    let metadata = libc::sun_exec::bundle_inspection::metadata(&manifest_bytes).unwrap();
    let program = &plan.files["Git-Repository.sunapp/Program/git"];
    assert!(program.executable);
    archive.seek(program.offset).unwrap();
    let mut header = [0; 64];
    archive.read_exact(&mut header).unwrap();
    let architecture = super::super::elf_architecture(&header, metadata.runtime).unwrap();
    check_manifest(&metadata, architecture, release).unwrap();
}

#[test]
fn latest_uses_numeric_revisions_and_only_compatible_releases() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let bytes = signed_index(&key, |signed| {
        let entries = signed["releases"].as_array_mut().unwrap();
        for (field, value) in [
            ("channel", "testing"),
            ("architecture", "arm64"),
            ("runtime", "native"),
            ("abi", "HLNX02"),
            ("version", "2.56.1+sunlight.10"),
            ("version", "2.56.1+sunlight.2"),
        ] {
            let mut r = entries[0].clone();
            r["version"] = json!("3.0.0");
            r[field] = json!(value);
            entries.push(r);
        }
    });
    let verified = index::verify(&bytes, &key.verifying_key()).unwrap();
    assert_eq!(
        index::select(&verified.signed, "git", None, "stable")
            .unwrap()
            .version,
        "2.56.1+sunlight.10"
    );
}

#[test]
fn discovery_never_switches_channels_or_uses_a_short_name() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let raw = signed_index(&key, |signed| {
        let entries = signed["releases"].as_array_mut().unwrap();
        let mut next = entries[0].clone();
        next["version"] = json!("2.56.1+sunlight.2");
        entries.push(next.clone());
        next["channel"] = json!("testing");
        entries.push(next);
    });
    let signed = index::verify(&raw, &key.verifying_key()).unwrap().signed;
    let id = "org.sunlight.helios.git";
    let old = "2.56.1+sunlight.1";
    assert!(index::newer(&signed, "git", old, "stable").is_err());
    assert!(index::newer(&signed, id, old, "testing").is_err());
    assert!(index::newer(&signed, id, "2.56.1+sunlight.2", "stable").is_err());
    assert!(index::newer(&signed, id, "2.57.0", "stable").is_err());
    assert_eq!(
        index::newer(&signed, id, old, "stable")
            .unwrap()
            .unwrap()
            .version,
        "2.56.1+sunlight.2"
    );
}
