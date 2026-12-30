use super::*;
use crate::storage::directory::{ensure, owned, Native};
use alloc::format;
use sunlight_libc as fs;
use Failure::*;
impl From<fs::Errno> for Failure {
    fn from(e: fs::Errno) -> Self {
        match e {
            fs::Errno::NoEntry => Missing,
            fs::Errno::Access => Denied,
            _ => Io,
        }
    }
}
pub fn session_root() -> Result<String> {
    let mut buf = [0; fs::MAX_PATH];
    let n = fs::account::home_path(&mut buf)?;
    let home = core::str::from_utf8(&buf[..n]).map_err(|_| Denied)?;
    let uid = fs::getuid();
    if !home.starts_with('/') || home == "/" || !owned(fs::stat(home.as_bytes())?, uid, fs::FT_DIR)
    {
        return Err(Denied);
    }
    let root = format!("{home}/Documents/Prism");
    for d in [&format!("{home}/Documents"), &root, &format!("{root}/tmp")] {
        ensure(d, uid).ok_or(Denied)?;
    }
    Ok(root)
}
pub struct Root(Native);
pub struct Path(String);
impl Root {
    pub fn open(path: &str) -> Result<Self> {
        Native::scoped(path).map(Self).ok_or(Denied)
    }
    pub fn resolve(&self, relative: &str) -> Result<Path> {
        self.0.resolve(relative).map(Path).map_err(|_| Denied)
    }
}
impl Path {
    pub fn info(&self) -> Result<Info> {
        let stat = fs::stat_timed(self.0.as_bytes())?;
        let s = stat.stat;
        if !matches!(s.file_type, fs::FT_DIR | fs::FT_FILE) || !owned(s, fs::getuid(), s.file_type)
        {
            return Err(Denied);
        }
        Ok(Info {
            directory: s.file_type == fs::FT_DIR,
            length: s.size.try_into().map_err(|_| Limit)?,
            time: stat.mtime_ns.try_into().map_err(|_| Limit)?,
            readonly: s.mode & 0o200 == 0,
        })
    }
    pub fn entries(&self) -> Result<Vec<String>> {
        if !self.info()?.directory {
            return Err(Denied);
        }
        let mut out = Vec::new();
        let mut page = [fs::DirEntry::zeroed(); 16];
        loop {
            let n = fs::read_dir_from(self.0.as_bytes(), &mut page, out.len())?;
            if n == 0 {
                return Ok(out);
            }
            if out.len() + n > 8192 {
                return Err(Limit);
            }
            for entry in page.get(..n).ok_or(Io)? {
                out.push(
                    core::str::from_utf8(entry.name_bytes())
                        .map_err(|_| Io)?
                        .into(),
                );
            }
        }
    }
    pub fn cwd(&self) -> Result<String> {
        fs::chdir(self.0.as_bytes())?;
        Ok(self.0.clone())
    }
}
