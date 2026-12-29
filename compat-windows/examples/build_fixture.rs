use std::{fs, path::Path};

fn main() -> std::io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let bundle = root.join("target/windows/hello-exit42.sunapp");
    let program = bundle.join("Program");
    fs::create_dir_all(&program)?;
    fs::copy(
        root.join("target/x86_64-unknown-none/release/windows-loader"),
        program.join("windows-loader"),
    )?;
    fs::write(program.join("hello.exe"), compat_windows::fixture::build())?;
    fs::copy(
        root.join("fixtures/windows/hello-exit42.sunapp/Manifest.toml"),
        bundle.join("Manifest.toml"),
    )?;
    println!("{}", bundle.display());
    Ok(())
}
