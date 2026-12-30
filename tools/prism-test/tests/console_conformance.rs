#[test]
fn console_conformance() {
    assert!(
        std::process::Command::new(env!("CARGO_BIN_EXE_console_conformance"))
            .status()
            .unwrap()
            .success()
    );
}
