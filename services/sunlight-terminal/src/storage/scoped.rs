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
        Ok(Self {
            root: platform::Root::open(root)?,
            access,
        })
    }
    pub fn session() -> Result<Self> {
        let root = platform::session_root()?;
        Self::open(&root, DriveAccess::ReadWrite)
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
