//! Keep the parent directory pinned through each operation. Never follow
//! untrusted intermediate or leaf symlinks, including on create.
use super::*;
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
        io::AsRawFd,
    },
    path::PathBuf,
};
use Failure::*;
impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::NotFound => Missing,
            io::ErrorKind::AlreadyExists => Exists,
            io::ErrorKind::PermissionDenied | io::ErrorKind::NotADirectory => Denied,
            _ if e.raw_os_error() == Some(libc::ELOOP) => Denied,
            _ => Io,
        }
    }
}
#[cfg(test)]
pub fn session_root() -> Result<String> {
    let path = std::env::temp_dir().join(format!(
        "prism-host-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::DirBuilder::new().mode(0o700).create(&path)?;
    fs::create_dir(path.join("tmp"))?;
    path.into_os_string().into_string().map_err(|_| Denied)
}
#[cfg(not(test))]
pub fn session_root() -> Result<String> {
    let mut root = PathBuf::from(std::env::var_os("HOME").ok_or(Denied)?);
    if !root.is_absolute() {
        return Err(Denied);
    }
    root.push(".local/share/sunlight/prism");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(root.join("tmp"))?;
    root.into_os_string().into_string().map_err(|_| Denied)
}
fn directory(p: &std::path::Path) -> Result<File> {
    Ok(OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY)
        .open(p)?)
}
fn fd(file: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", file.as_raw_fd()))
}
pub struct Root(File);
pub struct Path {
    _parent: File,
    name: PathBuf,
}
impl Root {
    pub fn open(path: &str) -> Result<Self> {
        Ok(Self(directory(path.as_ref())?))
    }
    pub fn resolve(&self, relative: &str) -> Result<Path> {
        let (parent, leaf) = relative.rsplit_once('/').unwrap_or(("", relative));
        let mut file = self.0.try_clone()?;
        for part in parent.split('/').filter(|s| !s.is_empty()) {
            file = directory(&fd(&file).join(part))?
        }
        let name = fd(&file).join(if leaf.is_empty() { "." } else { leaf });
        Ok(Path {
            _parent: file,
            name,
        })
    }
}
impl Path {
    pub fn info(&self) -> Result<Info> {
        let m = fs::symlink_metadata(&self.name)?;
        if !(m.is_dir() || m.is_file() && m.nlink() == 1) {
            return Err(Denied);
        }
        Ok(Info {
            directory: m.is_dir(),
            length: m.len().try_into().map_err(|_| Limit)?,
            time: m
                .mtime()
                .saturating_mul(1_000_000_000)
                .saturating_add(m.mtime_nsec()),
            readonly: m.permissions().readonly(),
        })
    }
    pub fn entries(&self) -> Result<Vec<String>> {
        let dir = directory(&self.name)?;
        let mut out = Vec::new();
        for e in fs::read_dir(fd(&dir))? {
            if out.len() == 8192 {
                return Err(Limit);
            }
            out.push(e?.file_name().into_string().map_err(|_| Io)?);
        }
        Ok(out)
    }
    pub fn cwd(&self) -> Result<String> {
        let dir = directory(&self.name)?;
        fs::read_link(fd(&dir))?
            .into_os_string()
            .into_string()
            .map_err(|_| Io)
    }
}
