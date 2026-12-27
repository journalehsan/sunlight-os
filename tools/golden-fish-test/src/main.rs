#[cfg(target_os = "linux")]
mod cli;
#[cfg(target_os = "linux")]
mod engine;
#[cfg(target_os = "linux")]
mod inspect;
#[cfg(target_os = "linux")]
mod model;
#[cfg(target_os = "linux")]
mod process;
#[cfg(target_os = "linux")]
mod resources;
#[cfg(target_os = "linux")]
mod visual;

#[cfg(target_os = "linux")]
fn main() {
    let code = cli::main().unwrap_or_else(|error| {
        eprintln!("golden-fish-test: {error}");
        2
    });
    std::process::exit(i32::from(code));
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("golden-fish-test requires a Linux host");
    std::process::exit(2);
}
