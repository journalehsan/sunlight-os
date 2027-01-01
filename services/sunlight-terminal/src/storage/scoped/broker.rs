use super::*;
use alloc::rc::Rc;
use core::cell::Cell;

struct Grant {
    bundle: String,
    root: platform::Root,
    writable: bool,
    allow_child: bool,
    live: Cell<bool>,
    token: Handle,
}

#[derive(Clone)]
pub(crate) struct Broker(Rc<Grant>);
/// Allocation identity cannot be reused while a handle survives.
#[derive(Clone)]
pub(crate) struct Handle(Rc<()>);

pub(super) struct Request<'a> {
    pub path: &'a str,
    pub op: Operation<'a>,
}
/// Flags are operation-specific. Bulk data moves through borrowed
/// buffers so a binary copy never round trips through text.
pub(super) enum Operation<'a> {
    Info,
    ChildCwd,
    Entries(&'a mut Vec<String>),
    Read(&'a mut Vec<u8>),
    CheckWrite,
    Write(&'a [u8], WriteMode),
    Mkdir,
    Remove(bool),
    Rename(&'a str, bool),
}
/// The command boundary converts typed failures to Prism ErrorRecords.
type Reply = Result<PipelineObject>;

impl Broker {
    pub(crate) fn grant(bundle: &str, root: &str, access: DriveAccess) -> Result<Self> {
        if bundle.is_empty()
            || !root.starts_with('/')
            || root
                .split('/')
                .skip(1)
                .any(|p| matches!(p, "" | "." | "..") || p.contains(char::is_control))
        {
            return Err(Failure::Denied);
        }
        let root = platform::Root::open(root)?;
        let info = root.resolve("")?.info()?;
        if !info.directory {
            return Err(Failure::Denied);
        }
        Ok(Self(Rc::new(Grant {
            bundle: bundle.into(),
            allow_child: false,
            root,
            writable: access == DriveAccess::ReadWrite && !info.readonly,
            live: Cell::new(true),
            token: Handle(Rc::new(())),
        })))
    }
    // Only the built-in profile has foreground launch authority.
    // Granting a bundle named "prism" never conveys it.
    pub(super) fn profile(root: &str, access: DriveAccess) -> Result<Self> {
        let mut broker = Self::grant("prism", root, access)?;
        Rc::get_mut(&mut broker.0)
            .ok_or(Failure::Denied)?
            .allow_child = true;
        Ok(broker)
    }
    pub(super) fn writable(&self) -> bool {
        self.0.writable
    }
    pub(crate) fn handle(&self) -> Handle {
        self.0.token.clone()
    }
    pub(crate) fn close(&self) {
        self.0.live.set(false);
    }
    pub(super) fn validate(&self, bundle: &str, h: &Handle) -> Result<()> {
        if self.0.bundle != bundle {
            return Err(Failure::UnknownBundle);
        }
        if !self.0.live.get() || !Rc::ptr_eq(&self.0.token.0, &h.0) {
            return Err(Failure::Stale);
        }
        Ok(())
    }
    pub(super) fn dispatch(&self, h: &Handle, req: Request<'_>) -> Reply {
        use Operation::*;
        let g = &self.0;
        self.validate(&g.bundle, h)?;
        let p = req.path;
        match req.op {
            Info => {
                let i = g.info(p)?;
                return Ok(PipelineObject::new(
                    "FileMetadata",
                    [
                        ("PSIsContainer", Value::Bool(i.directory)),
                        ("Length", Value::Int(i.length)),
                        ("LastWriteTime", Value::DateTime(i.time)),
                        ("ReadOnly", Value::Bool(i.readonly)),
                    ],
                ));
            }
            Read(out) => *out = g.read(p)?,
            Entries(out) => *out = g.entries(p)?,
            ChildCwd if !g.allow_child => return Err(Failure::Denied),
            _ if !g.writable => return Err(Failure::ReadOnly),
            ChildCwd => {
                return Ok(PipelineObject::new(
                    "PathInfo",
                    [("Path", Value::String(g.child_cwd(p)?))],
                ))
            }
            CheckWrite => {}
            Write(bytes, mode) => g.write(p, bytes, mode)?,
            Mkdir => g.mkdir(p)?,
            Remove(force) => g.remove(p, force)?,
            Rename(dest, force) => g.rename(p, dest, force)?,
        }
        Ok(PipelineObject::new("Completed", []))
    }
}

impl Grant {
    fn resolve(&self, relative: &str) -> Result<platform::Path> {
        if !relative.is_empty()
            && relative.split('/').any(|c| {
                matches!(c, "" | "." | "..")
                    || c.contains(char::is_control)
                    || c.contains(['\\', ':'])
            })
        {
            return Err(Failure::Denied);
        }
        self.root.resolve(relative)
    }
    fn info(&self, path: &str) -> Result<Info> {
        self.resolve(path)?.info()
    }
    fn entries(&self, path: &str) -> Result<Vec<String>> {
        let mut names = self.resolve(path)?.entries()?;
        names.retain(|s| {
            !matches!(s.as_str(), "" | "." | "..")
                && !s.contains('/')
                && !s.contains(char::is_control)
        });
        names.sort_unstable();
        Ok(names)
    }
    fn child_cwd(&self, path: &str) -> Result<String> {
        self.resolve(path)?.cwd()
    }
    fn writable(&self, path: &str) -> Result<platform::Path> {
        if path.is_empty() {
            return Err(Failure::Denied);
        }
        self.resolve(path)
    }
    fn read(&self, path: &str) -> Result<Vec<u8>> {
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
    fn write(&self, path: &str, bytes: &[u8], mode: WriteMode) -> Result<()> {
        let file = self.writable(path)?;
        match file.info() {
            Ok(_) if mode == WriteMode::Create => return Err(Failure::Exists),
            Ok(i) if i.directory => return Err(Failure::Denied),
            Ok(_) | Err(Failure::Missing) => {}
            Err(e) => return Err(e),
        }
        file.write(bytes, mode)
    }
    fn mkdir(&self, path: &str) -> Result<()> {
        let dir = self.writable(path)?;
        match dir.info() {
            Err(Failure::Missing) => dir.mkdir(),
            Ok(_) => Err(Failure::Exists),
            Err(error) => Err(error),
        }
    }
    fn remove(&self, path: &str, force: bool) -> Result<()> {
        let file = self.writable(path)?;
        let info = file.info()?;
        if info.readonly && !force {
            return Err(Failure::Denied);
        }
        file.remove(info.directory)
    }
    fn rename(&self, path: &str, dest: &str, force: bool) -> Result<()> {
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
