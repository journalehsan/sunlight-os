//! Per-session C drives with an immutable R view. Imports only from fixed program lists.
use super::{Runtime, Session};
use alloc::format;
use alloc::vec::Vec;
use chronos_core::{CpuProfile, DosDrive, DriveAccess};
#[cfg(target_os = "linux")]
extern crate std;
#[cfg(target_os = "linux")]
fn read(path: &str) -> Option<Vec<u8>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .canonicalize()
        .ok()?;
    let file = root.join(path).canonicalize().ok()?;
    if !file.starts_with(root) || file.metadata().ok()?.len() > 1048576 {
        return None;
    }
    std::fs::read(file).ok()
}
#[cfg(target_os = "none")]
fn read(path: &str) -> Option<Vec<u8>> {
    let fd = sunlight_libc::open_with_flags(
        format!("/Applications/{path}").as_bytes(),
        sunlight_libc::O_NOFOLLOW,
    )
    .ok()?;
    let result = (|| {
        let mut bytes = Vec::new();
        let mut buf = [0; 4096];
        loop {
            let n = sunlight_libc::read(fd, &mut buf).ok()?;
            if n == 0 {
                return Some(bytes);
            }
            if bytes.len() + n > 1048576 {
                return None;
            }
            bytes.extend_from_slice(&buf[..n]);
        }
    })();
    let _ = sunlight_libc::close(fd);
    result
}

pub fn navigator() -> Option<Session> {
    open("DN.COM")
}
pub fn shell() -> Option<Session> {
    open("SUNSH.EXE")
}

fn program(name: &str) -> Option<Vec<u8>> {
    read(&format!("ChronosDosShell.sunapp/Program/{name}"))
}

fn open(entry: &str) -> Option<Session> {
    #[cfg(target_os = "none")]
    let admit = || {
        sunlight_libc::sun_exec::check_chronos_entry(
            b"/Applications/ChronosDosShell.sunapp",
            b"org.sunlight.chronos.shell",
            b"/Applications/ChronosDosShell.sunapp/Program/SUNSH.EXE",
            b"386",
        )
        .ok()
    };
    #[cfg(target_os = "none")]
    admit().filter(|documents| *documents)?;
    let mut r = Runtime::from_program(&program(entry)?, b"").ok()?;
    r.set_application_id(b"org.sunlight.chronos.shell");
    r.set_executable_path(format!("C:\\{entry}").as_bytes());
    r.set_cpu_profile(CpuProfile::I80386RealMode);
    #[cfg(target_os = "none")]
    r.set_guest_unix_time(sunlight_ipc::get_time_utc());
    let drives = r.drives_mut();
    drives.set_access(DosDrive::D, DriveAccess::ReadOnly);
    let mut last = "";
    let navigator = include_str!("../../docs/audit/chronos-dn/dn-23/program.sha256")
        .lines()
        .filter_map(|line| line.split_once("  ").map(|(_, file)| file));
    for name in navigator.chain([
        "SUNSH.EXE",
        "AUTOEXEC.BAT",
        "CHILD.BAT",
        "MIDTERM.BAT",
        "TESTS/SUNMINE.EXE",
        "TESTS/VGALAB.COM",
        "TESTS/PALCYCLE.COM",
        "TESTS/SUNPAINT.COM",
    ]) {
        if let Some((dir, _)) = name.split_once('/') {
            if dir != last {
                drives.add_base_directory(DosDrive::C, dir).ok()?;
                last = dir;
            }
        }
        drives
            .add_base_file(DosDrive::C, name, program(name)?)
            .ok()?;
    }
    #[cfg(target_os = "none")]
    admit().filter(|documents| *documents)?;
    r.drives_mut().mount_resources().ok()?;
    Some(Session::new(r))
}

#[cfg(feature = "demo")]
pub fn mines() -> Option<Runtime> {
    Runtime::from_program(&program("TESTS/SUNMINE.EXE")?, b"").ok()
}
