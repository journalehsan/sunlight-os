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
    Unavailable,
    UnknownBundle,
    Stale,
    Malformed,
    ReadOnly,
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
const MAX_BYTES: usize = 1024 * 1024;
#[derive(Clone, Copy, PartialEq)]
pub enum WriteMode {
    Create,
    Replace,
    Append,
}
#[cfg(all(test, target_os = "linux"))]
#[path = "scoped/tests.rs"]
mod tests;

#[path = "scoped/broker.rs"]
mod broker;
use crate::prism::object::{PipelineObject, PropertyValue as Value};
pub(crate) use broker::{Broker, Handle};
use broker::{Operation, Request};

/// Only conhost provisions the built-in Windows profile. A failed
/// connection must never be retried with this profile's authority.
pub fn windows_session() -> Result<Namespace> {
    let root = platform::session_root()?;
    let b = Broker::profile(&root, DriveAccess::ReadWrite)?;
    let ns = Namespace::connect(Some(&b), "prism", Some(b.handle()))?;
    if b.writable() && matches!(ns.info("/tmp"), Err(Failure::Missing)) {
        if ns.mkdir("/tmp").is_err() && !ns.info("/tmp")?.directory {
            return Err(Failure::Denied);
        }
    }
    Ok(ns)
}

pub struct Namespace {
    broker: Broker,
    handle: Handle,
}
impl Drop for Namespace {
    fn drop(&mut self) {
        self.broker.close();
    }
}

fn relative(path: &str) -> Result<&str> {
    path.strip_prefix('/').ok_or(Failure::Denied)
}

impl Namespace {
    #[cfg(test)]
    pub fn open(root: &str, access: DriveAccess) -> Result<Self> {
        let b = Broker::profile(root, access)?;
        Self::connect(Some(&b), "prism", Some(b.handle()))
    }

    pub(crate) fn connect(
        endpoint: Option<&Broker>,
        bundle: &str,
        reply: Option<Handle>,
    ) -> Result<Self> {
        let broker = endpoint.ok_or(Failure::Unavailable)?;
        let handle = reply.ok_or(Failure::Malformed)?;
        broker.validate(bundle, &handle)?;
        Ok(Self {
            broker: broker.clone(),
            handle,
        })
    }

    fn call(&self, path: &str, op: Operation<'_>) -> Result<PipelineObject> {
        self.broker.dispatch(
            &self.handle,
            Request {
                path: relative(path)?,
                op,
            },
        )
    }

    pub fn info(&self, path: &str) -> Result<Info> {
        let row = self.call(path, Operation::Info)?;
        match (
            row.get("PSIsContainer"),
            row.get("Length"),
            row.get("LastWriteTime"),
            row.get("ReadOnly"),
        ) {
            (
                Some(Value::Bool(directory)),
                Some(Value::Int(length)),
                Some(Value::DateTime(time)),
                Some(Value::Bool(readonly)),
            ) => Ok(Info {
                directory: *directory,
                length: *length,
                time: *time,
                readonly: *readonly,
            }),
            _ => Err(Failure::Malformed),
        }
    }
    pub fn entries(&self, path: &str) -> Result<Vec<String>> {
        let mut names = Vec::new();
        self.complete(path, Operation::Entries(&mut names))?;
        Ok(names)
    }
    pub fn child_cwd(&self, path: &str) -> Result<String> {
        let row = self.call(path, Operation::ChildCwd)?;
        match row.get("Path") {
            Some(Value::String(s)) => Ok(s.clone()),
            _ => Err(Failure::Malformed),
        }
    }
    fn complete(&self, path: &str, op: Operation<'_>) -> Result<()> {
        let reply = self.call(path, op)?;
        if reply.type_name != "Completed" || !reply.properties.is_empty() {
            return Err(Failure::Malformed);
        }
        Ok(())
    }
    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.complete(path, Operation::Read(&mut bytes))?;
        Ok(bytes)
    }
    /// Check authority before starting a pipeline source. Each actual write
    /// still validates the handle and resolves the target independently.
    pub fn check_write(&self, path: &str) -> Result<()> {
        self.complete(path, Operation::CheckWrite)
    }
    pub fn write(&self, path: &str, bytes: &[u8], mode: WriteMode) -> Result<()> {
        self.complete(path, Operation::Write(bytes, mode))
    }
    pub fn mkdir(&self, path: &str) -> Result<()> {
        self.complete(path, Operation::Mkdir)
    }
    pub fn remove(&self, path: &str, force: bool) -> Result<()> {
        self.complete(path, Operation::Remove(force))
    }
    pub fn rename(&self, path: &str, dest: &str, force: bool) -> Result<()> {
        self.complete(path, Operation::Rename(relative(dest)?, force))
    }
}
