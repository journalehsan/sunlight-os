//! Private, disposable C drives. Imports only from fixed program lists.
use super::{Runtime, Session};
#[cfg(target_os = "none")]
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

// Only import fixed repository fixture paths. No guest-controlled host I/O,
// overlay persistence, documents drive or sharing between the two guests.
pub fn navigator() -> Option<Session> {
    #[cfg(target_os = "none")]
    sunlight_libc::sun_exec::check_chronos_entry(
        b"/Applications/DosNavigator.sunapp",
        b"org.sunlight.chronos.dos-navigator",
        b"/Applications/DosNavigator.sunapp/Program/DN.COM",
        b"386",
    )
    .ok()?;
    let launcher = read("DosNavigator.sunapp/Program/DN.COM")?;
    let mut r = Runtime::from_program(&launcher, b"").ok()?;
    r.set_executable_path(b"C:\\DN.COM");
    r.set_application_id(b"org.sunlight.chronos.dos-navigator");
    r.set_cpu_profile(CpuProfile::I80386RealMode);
    #[cfg(target_os = "none")]
    r.set_guest_unix_time(sunlight_ipc::get_time_utc());
    let drives = r.drives_mut();
    drives.set_access(DosDrive::D, DriveAccess::ReadOnly);
    let mut last = "";
    for line in include_str!("../../docs/audit/chronos-dn/dn-27/package.sha256").lines() {
        let (_, file) = line.split_once("  ")?;
        let Some(name) = file.strip_prefix("DosNavigator.sunapp/Program/") else {
            continue;
        };
        if let Some((dir, _)) = name.split_once('/') {
            if dir != last {
                drives.add_base_directory(DosDrive::C, dir).ok()?;
                last = dir
            }
        }
        drives.add_base_file(DosDrive::C, name, read(file)?).ok()?;
    }
    Some(Session::new(r))
}

pub fn shell() -> Option<Session> {
    #[cfg(target_os = "none")]
    sunlight_libc::sun_exec::check_chronos_entry(
        b"/Applications/ChronosDosShell.sunapp",
        b"org.sunlight.chronos.shell",
        b"/Applications/ChronosDosShell.sunapp/Program/SUNSH.EXE",
        b"8086",
    )
    .ok()?;
    let image = read("ChronosDosShell.sunapp/Program/SUNSH.EXE")?;
    let mut r = Runtime::from_program(&image, b"").ok()?;
    r.set_application_id(b"org.sunlight.chronos.shell");
    r.set_executable_path(b"C:\\SUNSH.EXE");
    #[cfg(target_os = "none")]
    r.set_guest_unix_time(sunlight_ipc::get_time_utc());
    let drives = r.drives_mut();
    drives.set_access(DosDrive::D, DriveAccess::ReadOnly);
    drives.add_base_file(DosDrive::C, "SUNSH.EXE", image).ok()?;
    drives
        .add_base_file(
            DosDrive::C,
            "AUTOEXEC.BAT",
            read("ChronosDosShell.sunapp/Program/AUTOEXEC.BAT")?,
        )
        .ok()?;
    Some(Session::new(r))
}
#[cfg(feature = "demo")]
pub fn mines() -> Option<Runtime> {
    Runtime::from_program(&read("SunlightMines.sunapp/Program/SUNMINE.EXE")?, b"").ok()
}
