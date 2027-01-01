use sunlight_libc::sun_exec::{bundle_inspection::metadata, RuntimeKind};

#[test]
fn managed_fixture_declarations_are_closed() {
    for (manifest, entry) in [
        (
            include_str!("../../fixtures/windows/Managed51.sunapp/Manifest.toml"),
            "Program/managed51.exe",
        ),
        (
            include_str!("../../fixtures/windows/Managed53.sunapp/Manifest.toml"),
            "Program/managed53.exe",
        ),
    ] {
        let app = metadata(manifest.as_bytes()).unwrap();
        assert_eq!(app.runtime, RuntimeKind::Windows);
        assert_eq!(app.entry, entry);
        assert_eq!(app.loader, Some("Program/windows-loader"));
        assert_eq!(app.windows_libraries, Some("kernel32.dll"));
        assert!(app.windows_stdio);
        let restricted = manifest.replace(",private-state,stdio", "");
        assert!(!metadata(restricted.as_bytes()).unwrap().windows_stdio);
        for change in ["stdio,home", "stdio,admin", "stdio,stdio", "stdio,"] {
            assert!(metadata(manifest.replace("stdio", change).as_bytes()).is_err());
        }
    }
}
