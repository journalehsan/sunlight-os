#[test]
fn console_pressure() {
    assert!(
        std::process::Command::new(env!("CARGO_BIN_EXE_console_pressure"))
            .status()
            .unwrap()
            .success()
    );
}
