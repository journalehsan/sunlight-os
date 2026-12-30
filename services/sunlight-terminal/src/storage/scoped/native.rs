use super::*;
use crate::storage::directory::{owned, Native};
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
    if !home.starts_with('/')
        || home == "/"
        || !owned(fs::lstat(home.as_bytes())?.timed.stat, uid, fs::FT_DIR)
    {
        return Err(Denied);
    }
    let root = format!("{home}/Documents/Prism");
    for d in [&format!("{home}/Documents"), &root] {
        if matches!(fs::lstat(d.as_bytes()), Err(fs::Errno::NoEntry)) {
            let _ = fs::mkdir(d.as_bytes(), 0o700);
        }
        if !owned(fs::lstat(d.as_bytes())?.timed.stat, uid, fs::FT_DIR) {
            return Err(Denied);
        }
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
        let path = self.0.resolve(relative).map_err(|_| Denied)?;
        for (i, _) in path.match_indices('/').skip(1) {
            if fs::lstat(&path.as_bytes()[..i])?.timed.stat.file_type != fs::FT_DIR {
                return Err(Denied);
            }
        }
        Ok(Path(path))
    }
}
impl Path {
    pub fn info(&self) -> Result<Info> {
        let stat = fs::lstat(self.0.as_bytes())?.timed;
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
        if !self.info()?.directory {
            return Err(Denied);
        }
        fs::chdir(self.0.as_bytes())?;
        Ok(self.0.clone())
    }
}
impl Path {
    pub fn read(&self) -> Result<Vec<u8>> {
        let fd = fs::open_with_flags(
            self.0.as_bytes(),
            fs::O_RDONLY | fs::O_NOFOLLOW | fs::O_CLOEXEC,
        )?;
        let result = (|| {
            if !owned(fs::fstat(fd)?, fs::getuid(), fs::FT_FILE) {
                return Err(Denied);
            }
            let mut bytes = Vec::new();
            let mut block = [0; 4096];
            loop {
                let n = fs::read(fd, &mut block)?;
                if n == 0 {
                    return Ok(bytes);
                }
                if bytes.len() + n > MAX_BYTES {
                    return Err(Limit);
                }
                bytes.extend_from_slice(block.get(..n).ok_or(Io)?)
            }
        })();
        fs::close(fd)?;
        result
    }
    pub fn write(&self, bytes: &[u8], mode: WriteMode) -> Result<()> {
        let flags = fs::O_WRONLY
            | fs::O_CREAT
            | fs::O_CLOEXEC
            | fs::O_NOFOLLOW
            | match mode {
                WriteMode::Create => fs::O_EXCL,
                WriteMode::Replace => fs::O_TRUNC,
                WriteMode::Append => fs::O_APPEND,
            };
        let fd = fs::open_with_flags_mode(self.0.as_bytes(), flags, 0o600)?;
        let result = fs::write_all(fd, bytes).and_then(|_| fs::file_finish(fd));
        result.and(fs::close(fd))?;
        Ok(())
    }
    pub fn mkdir(&self) -> Result<()> {
        Ok(fs::mkdir(self.0.as_bytes(), 0o700)?)
    }
    pub fn remove(&self, dir: bool) -> Result<()> {
        if dir {
            let path = alloc::ffi::CString::new(self.0.as_bytes()).map_err(|_| Denied)?;
            fs::rmdir_v1(&path)?
        } else {
            fs::unlink(self.0.as_bytes())?
        }
        Ok(())
    }
    pub fn rename(&self, target: &Self, force: bool) -> Result<()> {
        let (src, dst) = (self.0.as_bytes(), target.0.as_bytes());
        Ok(if force {
            fs::rename(src, dst)?
        } else {
            fs::rename_no_replace(src, dst)?
        })
    }
}
