use sunlight_ui_terminal::{demo, hosted::LinuxPtyBackend, Error};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = demo::Demo::new(|size| {
        LinuxPtyBackend::spawn(
            std::process::Command::new("/bin/sh")
                .arg("-i")
                .env("TERM", "vt100"),
            size,
        )
        .map_err(|_| Error::Launch)
    });
    sunlight_ui::wayland::run(&mut app, demo::config())
}
