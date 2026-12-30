//! Session authority for case-sensitive bundle-relative names. Only storage
//! adapters see host paths. DOS spelling and aliases stay in Chronos.
#![forbid(unsafe_code)]
use alloc::{string::String, vec::Vec};
use chronos_core::DriveAccess;
#[cfg(target_os = "linux")]
#[path = "scoped/host.rs"]
mod platform;
#[cfg(target_os = "none")]
#[path = "scoped/native.rs"]
mod platform;
#[derive(Debug)]
pub enum Failure {
    Missing,
    Denied,
    Exists,
    Io,
    Limit,
}
type Result<T> = core::result::Result<T, Failure>;
pub struct Info {
    pub directory: bool,
    pub length: i64,
    pub time: i64,
    pub readonly: bool,
}
pub struct Namespace {
    root: platform::Root,
    access: DriveAccess,
}
impl Namespace {
    pub fn open(root: &str, access: DriveAccess) -> Result<Self> {
        let root = platform::Root::open(root)?;
        let access = if root.resolve("")?.info()?.readonly {
            DriveAccess::ReadOnly
        } else {
            access
        };
        Ok(Self { root, access })
    }
    pub fn session() -> Result<Self> {
        let root = platform::session_root()?;
        let ns = Self::open(&root, DriveAccess::ReadWrite)?;
        if ns.access.ensure_writable().is_ok() && matches!(ns.info("/tmp"), Err(Failure::Missing)) {
            if ns.mkdir("/tmp").is_err() && !ns.info("/tmp")?.directory {
                return Err(Failure::Denied);
            }
        }
        Ok(ns)
    }
    fn resolve(&self, path: &str) -> Result<platform::Path> {
        let relative = path.strip_prefix('/').ok_or(Failure::Denied)?;
        if !relative.is_empty()
            && relative
                .split('/')
                .any(|c| matches!(c, "" | "." | "..") || c.contains(char::is_control))
        {
            return Err(Failure::Denied);
        }
        self.root.resolve(relative)
    }
    pub fn info(&self, path: &str) -> Result<Info> {
        self.resolve(path)?.info()
    }
    pub fn entries(&self, path: &str) -> Result<Vec<String>> {
        let mut names = self.resolve(path)?.entries()?;
        names.retain(|s| {
            !matches!(s.as_str(), "" | "." | "..")
                && !s.contains('/')
                && !s.contains(char::is_control)
        });
        names.sort_unstable();
        Ok(names)
    }
    pub fn child_cwd(&self, path: &str) -> Result<String> {
        self.resolve(path)?.cwd()
    }
}

const MAX_BYTES: usize = 1024 * 1024;
#[derive(Clone, Copy, PartialEq)]
pub enum WriteMode {
    Create,
    Replace,
    Append,
}
impl Namespace {
    fn writable(&self, path: &str) -> Result<platform::Path> {
        self.access.ensure_writable().map_err(|_| Failure::Denied)?;
        if path == "/" {
            return Err(Failure::Denied);
        }
        self.resolve(path)
    }
    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        let file = self.resolve(path)?;
        let meta = file.info()?;
        if meta.directory {
            return Err(Failure::Denied);
        }
        if meta.length > MAX_BYTES as i64 {
            return Err(Failure::Limit);
        }
        file.read()
    }
    pub fn write(&self, path: &str, bytes: &[u8], mode: WriteMode) -> Result<()> {
        let file = self.writable(path)?;
        match file.info() {
            Ok(_) if mode == WriteMode::Create => return Err(Failure::Exists),
            Ok(i) if i.directory => return Err(Failure::Denied),
            Ok(_) | Err(Failure::Missing) => {}
            Err(e) => return Err(e),
        }
        file.write(bytes, mode)
    }
    pub fn mkdir(&self, path: &str) -> Result<()> {
        self.writable(path)?.mkdir()
    }
    pub fn remove(&self, path: &str, force: bool) -> Result<()> {
        let file = self.writable(path)?;
        let info = file.info()?;
        if info.readonly && !force {
            return Err(Failure::Denied);
        }
        file.remove(info.directory)
    }
    pub fn rename(&self, path: &str, dest: &str, force: bool) -> Result<()> {
        let source = self.writable(path)?;
        source.info()?;
        let target = self.writable(dest)?;
        match target.info() {
            Ok(_) if !force => return Err(Failure::Exists),
            Ok(_) | Err(Failure::Missing) => {}
            Err(e) => return Err(e),
        }
        source.rename(&target, force)
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "scoped/tests.rs"]
mod tests;
