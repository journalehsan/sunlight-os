use super::*;
use crate::minix::{Inode, Kind, Volume};
use alloc::boxed::Box;
use core::cell::RefCell;

struct Open {
    node: Inode,
    path: String,
}

pub struct MinixFs {
    volume: RefCell<Volume>,
    slots: [(u32, Option<Open>); 16],
}

impl<D: BlockDevice> Vfs<D> {
    /// Match the exact mount incarnation before selecting lease-free teardown.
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
            volume: RefCell::new(Volume::mount(device)?),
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
fn metadata(node: Inode) -> FileStat {
    FileStat {
        file_type: file_type(node),
        size: node.size as usize,
        uid: node.uid.into(),
        gid: node.gid.into(),
        mode: node.mode & !0o7000,
        nlinks: node.links.into(),
        mtime_ns: u64::from(node.mtime) * 1_000_000_000,
        ctime_ns: u64::from(node.ctime) * 1_000_000_000,
    }
}
impl MinixFs {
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
        Ok(Some(self.get(h)?.node.number.into()))
    }
    fn stat(&mut self, path: &str) -> Result<FileStat, FsError> {
        self.volume.get_mut().lookup(path).map(metadata)
    }
    fn fstat_handle(&mut self, h: FileHandle) -> Result<FileStat, FsError> {
        Ok(metadata(self.get(h)?.node))
    }
    fn open(&mut self, path: &str) -> Result<FileHandle, FsError> {
        let node = self.volume.get_mut().lookup(path)?;
        for (i, (gen, slot)) in self.slots.iter_mut().enumerate() {
            if slot.is_none() {
                if let Some(next) = next_handle_generation(*gen) {
                    *gen = next;
                    *slot = Some(Open {
                        node,
                        path: path.into(),
                    });
                    return Ok(make_local_handle(i, next));
                }
            }
        }
        Err(FsError::TooManyOpenFiles)
    }
    fn close(&mut self, h: FileHandle) -> Result<(), FsError> {
        self.get(h)?;
        self.slots[split_local_handle(h)?.0].1 = None;
        Ok(())
    }
    fn read(&mut self, h: FileHandle, offset: usize, out: &mut [u8]) -> Result<usize, FsError> {
        let number = self.get(h)?.node.number;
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
        out.get_mut(..path.len())
            .ok_or(FsError::BufferTooSmall)?
            .copy_from_slice(path);
        Ok(path.len())
    }
    fn sync_file(&mut self, h: FileHandle) -> Result<(), FsError> {
        self.get(h).map(|_| ())
    }
    fn sync_dir(&mut self, path: &str) -> Result<(), FsError> {
        if self.stat(path)?.file_type == FileType::Directory {
            Ok(())
        } else {
            Err(FsError::NotDir)
        }
    }
    fn write(
        &mut self,
        _handle: FileHandle,
        _offset: usize,
        _buf: &[u8],
    ) -> Result<usize, FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn reserve(&mut self, _handle: FileHandle, _size: usize) -> Result<(), FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn truncate(&mut self, _handle: FileHandle) -> Result<(), FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn create_file(
        &mut self,
        _path: &str,
        _uid: u32,
        _gid: u32,
        _mode: u16,
    ) -> Result<FileHandle, FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn create_file_exclusive(
        &mut self,
        _path: &str,
        _uid: u32,
        _gid: u32,
        _mode: u16,
    ) -> Result<FileHandle, FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn mkdir(&mut self, _path: &str, _uid: u32, _gid: u32, _mode: u16) -> Result<(), FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn chmod(&mut self, _path: &str, _mode: u16) -> Result<(), FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn chown(&mut self, _path: &str, _uid: u32, _gid: u32) -> Result<(), FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn unlink(&mut self, _path: &str) -> Result<(), FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn rmdir(&mut self, _path: &str) -> Result<(), FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
    fn rename(&mut self, _old: &str, _new: &str) -> Result<(), FsError> {
        Err(FsError::ReadOnlyFilesystem)
    }
}
