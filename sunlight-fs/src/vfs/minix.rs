use super::*;
use crate::minix::{Inode, Kind, Volume};
use alloc::boxed::Box;
use core::cell::RefCell;

type Settlement = Box<dyn FnMut() -> Result<(), FsError> + Send>;
struct Open {
    number: u32,
    path: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct MinixOpenCensus {
    pub mount_handles: usize,
    pub inode_references: usize,
    pub distinct_inodes: usize,
    pub path_capacity_bytes: usize,
}

pub struct MinixFs {
    pub(super) volume: RefCell<Volume>,
    pub(super) private_owner: Option<u32>,
    pub(super) settle: Option<Settlement>,
    slots: [(u32, Option<Open>); 16],
}

impl MinixFs {
    pub(super) fn sync_teardown(&mut self, shutdown: bool) -> Result<(), FsError> {
        if self.stat("/")?.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        self.volume.get_mut().sync_teardown(shutdown)
    }
}

impl<D: BlockDevice> Vfs<D> {
    /// Trusted owner stages an exclusively leased device before publication.
    pub fn prepare_minix_rw(
        device: Box<dyn BlockDevice + Send>,
        clock: fn() -> u64,
        settle: Option<Settlement>,
    ) -> Result<FsNode<D>, FsError> {
        Ok(FsNode::Minix(Box::new(MinixFs {
            private_owner: None,
            volume: RefCell::new(Volume::mount_rw(device, clock)?),
            slots: core::array::from_fn(|_| (0, None)),
            settle,
        })))
    }
    pub fn publish_minix_rw(
        &mut self,
        path: &str,
        source: u64,
        backend: &mut Option<FsNode<D>>,
        private_owner: Option<u32>,
    ) -> Result<u64, FsError> {
        if path != "/mnt/minix-test" || !matches!(backend,Some(FsNode::Minix(fs)) if fs.writable())
        {
            return Err(FsError::OperationNotPermitted);
        }
        self.validate_runtime_target(path, source)?;
        let slot = self.install_mount(path, source, false, || {
            let Some(FsNode::Minix(mut fs)) = backend.take() else {
                unreachable!()
            };
            fs.private_owner = private_owner;
            FsNode::Minix(fs)
        })?;
        Ok(u64::from(self.mounts[slot].as_ref().unwrap().tag) + 1)
    }
    pub fn mount_minix_rw(
        &mut self,
        path: &str,
        source: u64,
        device: Box<dyn BlockDevice + Send>,
        clock: fn() -> u64,
    ) -> Result<u64, FsError> {
        self.validate_runtime_target(path, source)?;
        let mut backend = Some(Self::prepare_minix_rw(device, clock, None)?);
        self.publish_minix_rw(path, source, &mut backend, None)
    }
    pub fn minix_truncate_to(&mut self, h: FileHandle, size: usize) -> Result<(), FsError> {
        let (index, local) = self.unpack_handle(h)?;
        let FsNode::Minix(fs) = &mut self.mounts[index].as_mut().ok_or(FsError::BadHandle)?.fs
        else {
            return Err(FsError::Unsupported);
        };
        let id = fs.get(local)?.number;
        fs.volume.get_mut().truncate(id, size)
    }
    /// Owner-only snapshot, without disk reads or an additional barrier.
    pub fn minix_diagnostics(&self, id: u64) -> Result<crate::minix::Diagnostics, FsError> {
        let m = self
            .mounts
            .iter()
            .flatten()
            .find(|m| u64::from(m.tag) + 1 == id)
            .ok_or(FsError::NotFound)?;
        let FsNode::Minix(fs) = &m.fs else {
            return Err(FsError::Unsupported);
        };
        fs.volume.borrow().diagnostics()
    }

    /// Read the actual MINIX slots independently of VFS's mount reference count.
    pub fn minix_open_census(&self, id: u64) -> Result<MinixOpenCensus, FsError> {
        let mount = self.mounts.iter().flatten()
            .find(|mount| u64::from(mount.tag) + 1 == id)
            .ok_or(FsError::NotFound)?;
        let FsNode::Minix(fs) = &mount.fs else {
            return Err(FsError::Unsupported);
        };
        let mut census = MinixOpenCensus {
            mount_handles: mount.open_handles,
            inode_references: 0,
            distinct_inodes: 0,
            path_capacity_bytes: 0,
        };
        for (index, (_, slot)) in fs.slots.iter().enumerate() {
            let Some(open) = slot else { continue };
            census.inode_references += 1;
            census.path_capacity_bytes += open.path.capacity();
            if !fs.slots[..index].iter().filter_map(|(_, slot)| slot.as_ref())
                .any(|previous| previous.number == open.number)
            {
                census.distinct_inodes += 1;
            }
        }
        Ok(census)
    }

    /// Open mount references and exact inode and zone use, under the VFS lock.
    pub fn minix_usage(&mut self, id: u64) -> Result<(usize, u32, u32), FsError> {
        let m = self
            .mounts
            .iter_mut()
            .flatten()
            .find(|m| u64::from(m.tag) + 1 == id)
            .ok_or(FsError::NotFound)?;
        let FsNode::Minix(fs) = &mut m.fs else {
            return Err(FsError::Unsupported);
        };
        let (inodes, zones) = fs.volume.get_mut().allocation()?;
        Ok((m.open_handles as usize, inodes, zones))
    }
    pub fn is_minix_mount(&self, id: u64) -> bool {
        self.mounts
            .iter()
            .flatten()
            .any(|m| u64::from(m.tag) + 1 == id && matches!(m.fs, FsNode::Minix(_)))
    }

    /// Trusted namespace owner only. Never infer authorization from disk data.
    pub fn mount_minix(
        &mut self,
        path: &str,
        source: u64,
        device: Box<dyn BlockDevice + Send>,
    ) -> Result<(), FsError> {
        if path != "/mnt/minix-test" || !device.is_read_only() {
            return Err(FsError::OperationNotPermitted);
        }
        self.validate_runtime_target(path, source)?;
        let fs = MinixFs {
            private_owner: None,
            volume: RefCell::new(Volume::mount(device)?),
            settle: None,
            slots: core::array::from_fn(|_| (0, None)),
        };
        self.mount_with_metadata(path, FsNode::Minix(Box::new(fs)), source, false)
    }
}

fn file_type(node: Inode) -> FileType {
    if node.kind == Kind::Directory {
        FileType::Directory
    } else {
        FileType::File
    }
}
pub(super) fn metadata(node: Inode) -> FileStat {
    FileStat {
        file_type: file_type(node),
        size: node.size as usize,
        uid: node.uid.into(),
        gid: node.gid.into(),
        mode: node.mode & !0o7000,
        nlinks: node.links.into(),
        atime_ns: u64::from(node.atime) * 1_000_000_000,
        mtime_ns: u64::from(node.mtime) * 1_000_000_000,
        ctime_ns: u64::from(node.ctime) * 1_000_000_000,
    }
}
impl MinixFs {
    #[cfg(any(not(target_os = "none"), feature = "attachment-transactions"))]
    pub(super) fn capacity(&self) -> Result<(u32, u32, u32), FsError> {
        self.volume.borrow_mut().capacity()
    }
    pub(super) fn writable(&self) -> bool {
        self.volume.borrow().writable()
    }
    fn remove(&mut self, path: &str, dir: bool) -> Result<(), FsError> {
        if dir
            && self
                .slots
                .iter()
                .any(|(_, s)| s.as_ref().is_some_and(|o| o.path == path))
        {
            return Err(FsError::Busy);
        }
        self.remove_entry(path, dir)
    }
    pub(super) fn remove_guarded_directory(
        &mut self,
        path: &str,
        guard: FileHandle,
    ) -> Result<(), FsError> {
        let id = self.get(guard)?.number;
        if self
            .slots
            .iter()
            .filter_map(|s| s.1.as_ref())
            .filter(|o| o.number == id)
            .count()
            != 1
        {
            return Err(FsError::Busy);
        }
        self.remove_entry(path, true)
    }
    fn remove_entry(&mut self, path: &str, dir: bool) -> Result<(), FsError> {
        let slots = &self.slots;
        self.volume.get_mut().remove(path, dir, |id| {
            slots
                .iter()
                .any(|(_, s)| s.as_ref().is_some_and(|o| o.number == id))
        })?;
        for entry in self.slots.iter_mut().filter_map(|s| s.1.as_mut()) {
            if entry.path == path {
                entry.path.clear()
            }
        }
        Ok(())
    }
    fn get(&self, handle: FileHandle) -> Result<&Open, FsError> {
        let (slot, generation) = split_local_handle(handle)?;
        self.slots
            .get(slot)
            .filter(|s| s.0 == generation)
            .and_then(|s| s.1.as_ref())
            .ok_or(FsError::BadHandle)
    }
    pub(super) fn raw(
        &self,
        path: &str,
        visit: &mut dyn FnMut(&[u8], FileType, usize) -> bool,
    ) -> Result<(), FsError> {
        self.volume.borrow_mut().list(path, &mut |name, node| {
            node.kind == Kind::Special
                || visit(name.as_bytes(), file_type(node), node.size as usize)
        })
    }
    pub(super) fn list_handle(
        &self,
        handle: FileHandle,
        mut skip: usize,
        visit: &mut dyn FnMut(u64, &[u8], FileType) -> bool,
    ) -> Result<(), FsError> {
        let path = &self.get(handle)?.path;
        self.volume.borrow_mut().list(path, &mut |name, node| {
            if node.kind == Kind::Special {
                return true;
            }
            if skip > 0 {
                skip -= 1;
                return true;
            }
            visit(node.number.into(), name.as_bytes(), file_type(node))
        })
    }
}

impl FileSystem for MinixFs {
    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            timestamps: MetadataSource::Stored,
            posix_link_count: MetadataSource::Stored,
            ..BackendCapabilities::TMPFS
        }
    }
    fn object_id(&self, path: &str) -> Result<Option<u64>, FsError> {
        Ok(Some(self.volume.borrow_mut().lookup(path)?.number.into()))
    }
    fn handle_object_id(&self, h: FileHandle) -> Result<Option<u64>, FsError> {
        Ok(Some(self.get(h)?.number.into()))
    }
    fn stat(&mut self, path: &str) -> Result<FileStat, FsError> {
        self.volume.get_mut().lookup(path).map(metadata)
    }
    fn fstat_handle(&mut self, h: FileHandle) -> Result<FileStat, FsError> {
        let id = self.get(h)?.number;
        self.volume.get_mut().inode(id).map(metadata)
    }
    fn open(&mut self, path: &str) -> Result<FileHandle, FsError> {
        let node = self.volume.get_mut().lookup(path)?;
        for (i, (gen, slot)) in self.slots.iter_mut().enumerate() {
            if slot.is_none() {
                if let Some(next) = next_handle_generation(*gen) {
                    let mut owned = String::new();
                    let capacity = if option_env!("SUNLIGHT_VFS_LIFECYCLE_TEST") == Some("1")
                        && path == "/lcpath"
                    {
                        usize::MAX
                    } else {
                        path.len()
                    };
                    owned.try_reserve_exact(capacity).map_err(|_| FsError::NoMemory)?;
                    owned.push_str(path);
                    *gen = next;
                    *slot = Some(Open {
                        number: node.number,
                        path: owned,
                    });
                    return Ok(make_local_handle(i, next));
                }
            }
        }
        Err(FsError::TooManyOpenFiles)
    }
    fn close(&mut self, h: FileHandle) -> Result<(), FsError> {
        let id = self.get(h)?.number;
        self.slots[split_local_handle(h)?.0].1 = None;
        if !self
            .slots
            .iter()
            .any(|s| s.1.as_ref().is_some_and(|o| o.number == id))
        {
            self.volume.get_mut().last_close(id)?;
        }
        Ok(())
    }
    fn read(&mut self, h: FileHandle, offset: usize, out: &mut [u8]) -> Result<usize, FsError> {
        let number = self.get(h)?.number;
        self.volume.get_mut().read(number, offset, out)
    }
    fn read_dir(
        &mut self,
        path: &str,
        f: &mut dyn FnMut(&VfsDirEntry) -> bool,
    ) -> Result<(), FsError> {
        self.raw(path, &mut |name, kind, size| {
            f(&VfsDirEntry::from_bytes(name, kind, size).expect("validated UTF-8 MINIX name"))
        })
    }
    fn handle_path(&self, h: FileHandle, out: &mut [u8]) -> Result<usize, FsError> {
        let path = self.get(h)?.path.as_bytes();
        if path.is_empty() {
            return Err(FsError::NotFound);
        }
        out.get_mut(..path.len())
            .ok_or(FsError::BufferTooSmall)?
            .copy_from_slice(path);
        Ok(path.len())
    }
    fn sync_file(&mut self, h: FileHandle) -> Result<(), FsError> {
        self.get(h)?;
        self.volume.get_mut().sync()
    }
    fn sync_dir(&mut self, path: &str) -> Result<(), FsError> {
        if self.stat(path)?.file_type == FileType::Directory {
            self.volume.get_mut().sync()
        } else {
            Err(FsError::NotDir)
        }
    }
    fn write(&mut self, h: FileHandle, offset: usize, data: &[u8]) -> Result<usize, FsError> {
        let id = self.get(h)?.number;
        self.volume.get_mut().write(id, offset, data)
    }
    fn reserve(&mut self, h: FileHandle, _size: usize) -> Result<(), FsError> {
        if !self.writable() {
            return Err(FsError::ReadOnlyFilesystem);
        }
        self.get(h).map(|_| ())
    }
    fn truncate(&mut self, h: FileHandle) -> Result<(), FsError> {
        let id = self.get(h)?.number;
        self.volume.get_mut().truncate(id, 0)
    }
    fn create_file(
        &mut self,
        path: &str,
        uid: u32,
        gid: u32,
        mode: u16,
    ) -> Result<FileHandle, FsError> {
        match self.create_file_exclusive(path, uid, gid, mode) {
            Err(FsError::AlreadyExists) if self.stat(path)?.file_type == FileType::File => {
                self.open(path)
            }
            r => r,
        }
    }
    fn create_file_exclusive(
        &mut self,
        path: &str,
        uid: u32,
        gid: u32,
        mode: u16,
    ) -> Result<FileHandle, FsError> {
        if !self.writable() {
            return Err(FsError::ReadOnlyFilesystem);
        }
        if !self
            .slots
            .iter()
            .any(|(g, s)| s.is_none() && next_handle_generation(*g).is_some())
        {
            return Err(FsError::TooManyOpenFiles);
        }
        self.volume.get_mut().create(path, uid, gid, mode, false)?;
        self.open(path)
    }
    fn mkdir(&mut self, path: &str, uid: u32, gid: u32, mode: u16) -> Result<(), FsError> {
        self.volume
            .get_mut()
            .create(path, uid, gid, mode, true)
            .map(|_| ())
    }
    fn unlink(&mut self, path: &str) -> Result<(), FsError> {
        self.remove(path, false)
    }
    fn rmdir(&mut self, path: &str) -> Result<(), FsError> {
        self.remove(path, true)
    }
    fn chmod(&mut self, path: &str, mode: u16) -> Result<(), FsError> {
        self.volume.get_mut().chmod(path, mode)
    }
    fn chown(&mut self, path: &str, uid: u32, gid: u32) -> Result<(), FsError> {
        self.volume.get_mut().chown(path, uid, gid)
    }
    fn rename(&mut self, old: &str, new: &str) -> Result<(), FsError> {
        let slots = &mut self.slots;
        for entry in slots.iter().filter_map(|s| s.1.as_ref()) {
            if let Some(tail) = crate::path::strip_mount(&entry.path, old) {
                if entry.path != old
                    && (new.len() + tail.len() > 255
                        || new.matches('/').count() + tail.matches('/').count() > 32)
                {
                    return Err(FsError::NameTooLong);
                }
            }
        }
        if self.volume.get_mut().rename(old, new, |id| {
            slots
                .iter()
                .any(|s| s.1.as_ref().is_some_and(|o| o.number == id))
        })? {
            for entry in slots.iter_mut().filter_map(|s| s.1.as_mut()) {
                if entry.path == new {
                    entry.path.clear()
                } else if crate::path::strip_mount(&entry.path, old).is_some() {
                    entry.path.replace_range(..old.len(), new);
                }
            }
        }
        Ok(())
    }
}
