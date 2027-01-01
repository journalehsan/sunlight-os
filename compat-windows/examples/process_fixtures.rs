use std::{fs, path::Path};
fn main() -> std::io::Result<()> {
    let target = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("target");
    for package in compat_windows::computation::PACKAGES {
        let bundle = target.join("prism-process-01").join(package.folder);
        let program = bundle.join("Program");
        fs::create_dir_all(&program)?;
        fs::copy(
            target.join("x86_64-unknown-none/release/windows-loader"),
            program.join("windows-loader"),
        )?;
        fs::write(program.join(package.entry), package.image())?;
        fs::write(bundle.join("Manifest.toml"), package.manifest)?;
    }
    Ok(())
}
