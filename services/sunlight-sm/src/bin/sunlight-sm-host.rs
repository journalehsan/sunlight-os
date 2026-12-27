#![cfg(feature = "host")]

fn main() -> std::io::Result<()> {
    sunlight_sm::host::run_from_env()
}
