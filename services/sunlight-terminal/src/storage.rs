//! Single-writer numbered guest workspaces. Never concatenate DOS names
//! with a host path. An abandoned lock requires explicit offline recovery.
use super::*;
use sunlight_libc as fs;
use sunlight_ui_chronos::Session;

pub struct Workspace(String);
impl Workspace {
    pub fn acquire(session: &mut Session) -> Option<Self> {
        let uid = fs::getuid();
        let home = fs::env::getenv(b"HOME").or_else(|| (uid == 0).then_some("/root"))?;
        if !home.starts_with('/')
            || home == "/"
            || u64::from(fs::stat(home.as_bytes()).ok()?.uid) != uid
        {
            return None;
        }
        let dir = format!("{home}/.config/sunlight/chronos/org.sunlight.chronos.shell/terminal");
        fs::mkdir_recursive(dir.as_bytes()).ok()?;
        for i in 1..=8 {
            let path = format!("{dir}/c{i}");
            let Ok(lock) = fs::open_with_flags_mode(
                format!("{path}.lock").as_bytes(),
                fs::O_WRONLY | fs::O_CREAT | fs::O_EXCL | fs::O_NOFOLLOW,
                0o600,
            ) else {
                continue;
            };
            let owner = Self(path);
            fs::close(lock).ok()?;
            let fd = match fs::open_with_flags(owner.0.as_bytes(), fs::O_NOFOLLOW) {
                Ok(fd) => fd,
                Err(fs::Errno::NoEntry) => return Some(owner),
                Err(_) => return None,
            };
            let mut data = Vec::new();
            let mut block = [0; 4096];
            let loaded = loop {
                match fs::read(fd, &mut block) {
                    Ok(0) => break true,
                    Ok(n) if data.len() + n <= 524288 => data.extend_from_slice(&block[..n]),
                    _ => break false,
                }
            };
            fs::close(fd).ok()?;
            if !loaded {
                return None;
            }
            session.restore_c(&data)?;
            return Some(owner);
        }
        None
    }

    pub fn save(&self, session: &Session) -> Option<()> {
        let data = session.display().drives().snapshot_c()?;
        let temp = format!("{}.new", self.0);
        let fd = fs::open_with_flags_mode(
            temp.as_bytes(),
            fs::O_WRONLY | fs::O_CREAT | fs::O_EXCL | fs::O_NOFOLLOW,
            0o600,
        )
        .ok()?;
        let result = fs::write_all(fd, &data);
        let close = fs::close(fd);
        if result
            .and(close)
            .and_then(|_| fs::rename(temp.as_bytes(), self.0.as_bytes()))
            .is_err()
        {
            let _ = fs::unlink(temp.as_bytes());
            return None;
        }
        Some(())
    }
}
impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::unlink(format!("{}.lock", self.0).as_bytes());
    }
}
