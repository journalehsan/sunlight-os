//! Retained-anchor metadata lookup. The owner must serialize this operation
//! with namespace mutation (the service holds its mounted-VFS mutex throughout).
use super::*;
use crate::{check_permission, Credential, PermCheck};

/// Stable identity within one live mount incarnation. Tmpfs inode IDs never
/// reuse within that incarnation; the implicit root is encoded as object 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectMetadata {
    pub stat: FileStat,
    pub mount_id: u64,
    pub mount_generation: u64,
    pub object_id: u64,
    pub object_generation: u64,
}

#[derive(Clone, Copy, Default)]
pub struct OpenOptions {
    pub read: bool,
    pub write: bool,
    pub create_mode: Option<u16>,
    pub exclusive: bool,
    pub truncate: bool,
    pub nofollow: bool,
}

const LOOKUP_PATH_MAX: usize = crate::tmpfs::TMPFS_PATH_MAX;

/// Fixed backing matters for services whose allocator cannot reclaim temporary
/// heap allocations. Every append checks capacity before writing.
#[derive(Clone)]
pub(super) struct LookupPath {
    bytes: [u8; LOOKUP_PATH_MAX],
    len: usize,
}
impl LookupPath {
    fn new() -> Self {
        Self {
            bytes: [0; LOOKUP_PATH_MAX],
            len: 0,
        }
    }
    pub(super) fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).expect("only UTF-8 components appended")
    }
    fn append(&mut self, value: &str) -> Result<(), FsError> {
        let end = self
            .len
            .checked_add(value.len())
            .filter(|n| *n <= LOOKUP_PATH_MAX)
            .ok_or(FsError::InvalidPath)?;
        self.bytes[self.len..end].copy_from_slice(value.as_bytes());
        self.len = end;
        Ok(())
    }
    fn pop_parent(&mut self) {
        self.len = self.as_str().rfind('/').unwrap_or(0).max(1);
    }
}

impl<D: BlockDevice> Vfs<D> {
    /// Stat relative to retained root/cwd, never a saved policy pathname. Both
    /// anchor path recovery and inode/mount authentication happen under the same
    /// exclusive VFS borrow as traversal. No syscall or callback may interleave.
    /// Backends without stable object identities fail closed.
    pub fn canonical_path_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        directory: bool,
    ) -> Result<alloc::vec::Vec<u8>, FsError> {
        let (resolved, metadata) = self.resolve_beneath(root, cwd, path, caller)?;
        if directory {
            if metadata.stat.file_type != FileType::Directory {
                return Err(FsError::NotDir);
            }
            if !check_permission(&metadata.stat, &caller, PermCheck::Execute) {
                return Err(FsError::PermissionDenied);
            }
        }
        let root = self.lookup_anchor(root)?;
        let relative = if resolved.as_str() == root.as_str() {
            "/"
        } else if root.as_str() == "/" {
            resolved.as_str()
        } else {
            resolved
                .as_str()
                .get(root.len..)
                .ok_or(FsError::InvalidPath)?
        };
        let mut bytes = alloc::vec::Vec::new();
        bytes
            .try_reserve_exact(relative.len())
            .map_err(|_| FsError::NoMemory)?;
        bytes.extend_from_slice(relative.as_bytes());
        Ok(bytes)
    }

    pub fn stat_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<ObjectMetadata, FsError> {
        self.resolve_beneath(root, cwd, path, caller)
            .map(|(_, metadata)| metadata)
    }

    pub fn chmod_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        mode: u16,
        authorize: impl FnOnce(&mut Self, &str) -> Result<(), FsError>,
    ) -> Result<(), FsError> {
        let (resolved, metadata) = self.resolve_beneath(root, cwd, path, caller)?;
        let path = resolved.as_str();
        self.check_service_reservation(path)?;
        if self.is_protected_boot_path(path) {
            return Err(FsError::ReadOnlyFilesystem);
        }
        authorize(self, path)?;
        if caller.uid != 0 && caller.uid != metadata.stat.uid {
            return Err(FsError::OperationNotPermitted);
        }
        if self.private_user_data_owner(path).is_some() {
            return self.chmod(path, mode);
        }
        let mode = if caller.uid != 0 && caller.gid != metadata.stat.gid {
            mode & !0o2000
        } else {
            mode
        };
        self.chmod(path, mode)
    }

    /// Create a directory under authenticated anchors. The namespace owner
    /// supplies its write policy for the resolved, mount-visible path.
    pub fn mkdir_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        mode: u16,
        authorize: impl FnOnce(&mut Self, &str) -> Result<(), FsError>,
    ) -> Result<(), FsError> {
        let resolved = self.mutation_leaf(root, cwd, path, caller)?;
        authorize(self, resolved.as_str())?;
        self.mkdir(resolved.as_str(), caller.uid, caller.gid, mode & 0o777)
    }

    pub fn unlink_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        authorize: impl FnOnce(&mut Self, &str) -> Result<(), FsError>,
    ) -> Result<(), FsError> {
        let resolved = self.mutation_leaf(root, cwd, path, caller)?;
        authorize(self, resolved.as_str())?;
        let metadata = self.mutation_kind(resolved.as_str())?;
        if metadata == FileType::Directory {
            return Err(FsError::IsDir);
        }
        if path.ends_with('/') {
            return Err(FsError::NotDir);
        }
        self.unlink(resolved.as_str())
    }

    pub fn rmdir_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        authorize: impl FnOnce(&mut Self, &str) -> Result<(), FsError>,
    ) -> Result<(), FsError> {
        let trimmed = path.trim_end_matches('/');
        if !trimmed.is_empty() && matches!(trimmed.rsplit('/').next(), Some("." | "..")) {
            return Err(FsError::InvalidPath);
        }
        if !path.is_empty() && trimmed.is_empty() {
            return Err(FsError::Busy);
        }
        let resolved = self.mutation_leaf(root, cwd, path, caller)?;
        authorize(self, resolved.as_str())?;
        let metadata = self.lookup_metadata(resolved.as_str())?;
        if metadata.stat.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        if caller.uid != 0 && caller.uid != metadata.stat.uid {
            let (parent, _) = resolved
                .as_str()
                .rsplit_once('/')
                .ok_or(FsError::InvalidPath)?;
            let parent = self
                .lookup_metadata(if parent.is_empty() { "/" } else { parent })?
                .stat;
            if parent.mode & 0o1000 != 0 && parent.uid != caller.uid {
                return Err(FsError::PermissionDenied);
            }
        }
        self.rmdir(resolved.as_str())
    }

    pub fn rename_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        old: &str,
        new: &str,
        caller: Credential,
        no_replace: bool,
        authorize: impl FnOnce(&mut Self, &str, &str) -> Result<(), FsError>,
    ) -> Result<(), FsError> {
        self.rename_between(root, (cwd, old), (cwd, new), caller, no_replace, authorize)
    }

    pub fn guard_file_mutation(
        &mut self,
        (root, cwd): (FileHandle, FileHandle),
        (object, source): (FileHandle, &str),
        target: Option<(&str, FileHandle)>,
        caller: Credential,
        authorize: impl Fn(&mut Self, &str, bool) -> Result<(), FsError>,
    ) -> Result<(), FsError> {
        let source = self.mutation_leaf(root, cwd, source, caller)?;
        let source = source.as_str();
        authorize(self, source, false)?;
        let (index, local) = self.unpack_handle(object)?;
        let (visible, name) = self.resolve_mount(source)?;
        let filesystem = &mut self.mounts[index].as_mut().ok_or(FsError::BadHandle)?.fs;
        if !matches!(filesystem, FsNode::Ram(_) | FsNode::Minix(_)) {
            return Err(FsError::Unsupported);
        }
        if let FsNode::Minix(fs) = filesystem {
            if index != visible
                || fs.volume.get_mut().lookup_leaf(name)?.kind == crate::minix::Kind::Symlink
            {
                return Err(FsError::BadHandle);
            }
        }
        if index != visible
            || filesystem.handle_object_id(local)? != Some(Self::path_id(filesystem, name)?)
        {
            return Err(FsError::BadHandle);
        }
        let stat = filesystem.fstat_handle(local)?;
        if stat.uid != caller.uid && caller.uid != 0 {
            let (parent, _) = source.rsplit_once('/').ok_or(FsError::InvalidPath)?;
            let parent = self
                .lookup_metadata(if parent.is_empty() { "/" } else { parent })?
                .stat;
            if parent.mode & 0o1000 != 0 && parent.uid != caller.uid {
                return Err(FsError::PermissionDenied);
            }
        }
        let Some((target, directory)) = target else {
            if stat.file_type == FileType::Directory {
                self.check_service_reservation(source)?;
                self.check_downloads_mountpoint(source)?;
                #[cfg(any(not(target_os = "none"), feature = "attachment-transactions"))]
                self.check_attachment_ancestor(source)?;
                if let FsNode::Minix(fs) = &mut self.mounts[index].as_mut().unwrap().fs {
                    return fs.remove_guarded_directory(name, local);
                }
                return Err(FsError::Unsupported);
            }
            return self.unlink(source);
        };
        let target = self.mutation_leaf(root, cwd, target, caller)?;
        let target = target.as_str();
        let (parent, _) = target.rsplit_once('/').ok_or(FsError::InvalidPath)?;
        let parent = if parent.is_empty() { "/" } else { parent };
        if self.lookup_anchor(directory)?.as_str() != parent {
            return Err(FsError::BadHandle);
        }
        authorize(self, target, true)?;
        if stat.file_type == FileType::Directory && beneath(source, parent) {
            return Err(FsError::InvalidPath);
        }
        self.rename_no_replace(source, target)
    }

    pub fn guarded_transfer_create(
        &mut self,
        (root, cwd): (FileHandle, FileHandle),
        (parent, path): (FileHandle, &str),
        caller: Credential,
        mode: u16,
        directory: bool,
        authorize: impl FnOnce(&mut Self, &str) -> Result<(), FsError>,
    ) -> Result<(FileHandle, alloc::string::String), FsError> {
        let path = self.mutation_leaf(root, cwd, path, caller)?;
        let path = path.as_str();
        let (name, _) = path.rsplit_once('/').ok_or(FsError::InvalidPath)?;
        let name = if name.is_empty() { "/" } else { name };
        if self.lookup_anchor(parent)?.as_str() != name {
            return Err(FsError::BadHandle);
        }
        let (parent_mount, _) = self.unpack_handle(parent)?;
        let (target_mount, _) = self.resolve_mount_for_create(path)?;
        if parent_mount != target_mount
            || !matches!(
                self.mounts[parent_mount].as_ref().map(|mount| &mount.fs),
                Some(FsNode::Ram(_) | FsNode::Minix(_))
            )
        {
            return Err(FsError::Unsupported);
        }
        authorize(self, path)?;
        let retained = copy_boundary_path(path, "")?;
        let handle = if directory {
            self.mkdir(path, caller.uid, caller.gid, mode)?;
            match self.open(path) {
                Ok(handle) => handle,
                Err(error) => {
                    let _ = self.rmdir(path);
                    return Err(error);
                }
            }
        } else {
            self.create_file_exclusive(path, caller.uid, caller.gid, mode & 0o777)?
        };
        Ok((handle, retained))
    }

    pub fn rename_between(
        &mut self,
        root: FileHandle,
        (source_dir, old): (FileHandle, &str),
        (target_dir, new): (FileHandle, &str),
        caller: Credential,
        no_replace: bool,
        authorize: impl FnOnce(&mut Self, &str, &str) -> Result<(), FsError>,
    ) -> Result<(), FsError> {
        let source = self.mutation_leaf(root, source_dir, old, caller)?;
        let target = self.mutation_leaf(root, target_dir, new, caller)?;
        let source = source.as_str();
        let target = target.as_str();
        authorize(self, source, target)?;
        let metadata = self.mutation_kind(source)?;
        if (old.ends_with('/') || new.ends_with('/')) && metadata != FileType::Directory {
            return Err(FsError::NotDir);
        }
        if new.ends_with('/') {
            match self.mutation_kind(target) {
                Ok(entry) if entry != FileType::Directory => {
                    return Err(FsError::NotDir);
                }
                Ok(_) | Err(FsError::NotFound) => {}
                Err(error) => return Err(error),
            }
        }
        if no_replace {
            self.rename_no_replace(source, target)
        } else {
            self.rename(source, target)
        }
    }

    /// Hard links require ownership of a regular source, in addition to
    /// search and destination mutation authority. Never follow the source leaf.
    pub fn link_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        old: &str,
        new: &str,
        caller: Credential,
        authorize: impl FnOnce(&mut Self, &str, &str) -> Result<(), FsError>,
    ) -> Result<(), FsError> {
        if old.ends_with('/') || new.ends_with('/') {
            return Err(FsError::InvalidPath);
        }
        let (parent, leaf) = old
            .rsplit_once('/')
            .map(|(p, l)| (if p.is_empty() { "/" } else { p }, l))
            .unwrap_or((".", old));
        let (mut source, metadata) = self.resolve_beneath(root, cwd, parent, caller)?;
        if metadata.stat.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        if !check_permission(&metadata.stat, &caller, PermCheck::Execute) {
            return Err(FsError::PermissionDenied);
        }
        if source.as_str() != "/" {
            source.append("/")?
        }
        source.append(leaf)?;
        let source = source.as_str();
        self.check_private_user_data(source, caller)?;
        let target = self.mutation_leaf(root, cwd, new, caller)?;
        let target = target.as_str();
        authorize(self, source, target)?;
        self.check_service_reservation(target)?;
        let (index, src) = self.resolve_mount(source)?;
        let (dst_index, dst) = self.resolve_mount_for_create(target)?;
        if index != dst_index {
            return Err(FsError::Unsupported);
        }
        let FsNode::Minix(fs) = &mut self.mounts[index].as_mut().unwrap().fs else {
            return Err(FsError::Unsupported);
        };
        let volume = fs.volume.get_mut();
        let node = volume.lookup_leaf(src)?;
        if caller.uid != 0 && caller.uid != u32::from(node.uid) {
            return Err(FsError::OperationNotPermitted);
        }
        volume.link(src, dst)
    }

    pub fn symlink_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        target: &str,
        path: &str,
        caller: Credential,
        authorize: impl FnOnce(&mut Self, &str) -> Result<(), FsError>,
    ) -> Result<(), FsError> {
        if path.ends_with('/') {
            return Err(FsError::InvalidPath);
        }
        let dest = self.mutation_leaf(root, cwd, path, caller)?;
        let dest = dest.as_str();
        authorize(self, dest)?;
        self.check_service_reservation(dest)?;
        let (index, local) = self.resolve_mount_for_create(dest)?;
        let FsNode::Minix(fs) = &mut self.mounts[index].as_mut().unwrap().fs else {
            return Err(FsError::Unsupported);
        };
        fs.volume
            .get_mut()
            .symlink(target, local, caller.uid, caller.gid)
    }

    pub(super) fn mutation_kind(&mut self, path: &str) -> Result<FileType, FsError> {
        let (index, local) = self.resolve_mount(path)?;
        if let FsNode::Minix(fs) = &mut self.mounts[index].as_mut().unwrap().fs {
            return Ok(
                if fs.volume.get_mut().lookup_leaf(local)?.kind == crate::minix::Kind::Directory {
                    FileType::Directory
                } else {
                    FileType::File
                },
            );
        }
        self.lookup_metadata(path).map(|m| m.stat.file_type)
    }

    fn mutation_leaf(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<LookupPath, FsError> {
        if path.is_empty() || path.len() > LOOKUP_PATH_MAX || path.as_bytes().contains(&0) {
            return Err(FsError::InvalidPath);
        }
        let trimmed = path.trim_end_matches('/');
        if trimmed.is_empty() {
            self.resolve_beneath(root, cwd, path, caller)?;
            return Err(FsError::AlreadyExists);
        }
        let (parent, leaf) = match trimmed.rsplit_once('/') {
            Some(("", leaf)) => ("/", leaf),
            Some((parent, leaf)) => (parent, leaf),
            None => (".", trimmed),
        };
        let (mut resolved, metadata) = self.resolve_beneath(root, cwd, parent, caller)?;
        if metadata.stat.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        if !check_permission(&metadata.stat, &caller, PermCheck::Execute) {
            return Err(FsError::PermissionDenied);
        }
        if matches!(leaf, "." | "..") {
            return Err(FsError::AlreadyExists);
        }
        if !check_permission(&metadata.stat, &caller, PermCheck::Write) {
            return Err(FsError::PermissionDenied);
        }
        if resolved.as_str() != "/" {
            resolved.append("/")?;
        }
        resolved.append(leaf)?;
        self.check_private_user_data(resolved.as_str(), caller)?;
        Ok(resolved)
    }

    /// Keep directory-descriptor traversal within the mounted Downloads tree.
    /// Walking only the parents also permits an absent final creation target.
    pub fn check_downloads_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<(), FsError> {
        if self.downloads_authority != super::DownloadsAuthority::Mounted {
            return Err(FsError::Unsupported);
        }
        let relative = !path.starts_with('/');
        let resolved = self.walk_beneath(root, cwd, path, caller, |fs, parent, _| {
            if relative && !crate::path::service_downloads(parent) {
                return Err(FsError::Unsupported);
            }
            fs.lookup_metadata(parent).map(|metadata| metadata.stat)
        })?;
        if !crate::path::service_downloads(resolved.as_str()) {
            return Err(FsError::Unsupported);
        }
        Ok(())
    }

    /// Walk from an authenticated Downloads cwd up to the first legacy component.
    /// The returned path includes the unwalked suffix for the legacy owner.
    pub fn downloads_exit(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<Option<alloc::string::String>, FsError> {
        if self.downloads_authority != super::DownloadsAuthority::Mounted
            || self.lookup_anchor(root)?.as_str() != "/"
            || !crate::path::service_downloads(self.lookup_anchor(cwd)?.as_str())
        {
            return Err(FsError::PermissionDenied);
        }
        let absolute = path.starts_with('/');
        if absolute && !crate::path::service_downloads(path) {
            return Ok(Some(copy_boundary_path("", path)?));
        }
        let mut exit = None;
        let mut entered = !absolute;
        let result = self.walk_beneath(root, cwd, path, caller, |fs, parent, suffix| {
            let owned = crate::path::service_downloads(parent);
            if entered && !owned {
                exit = Some(copy_boundary_path(parent, suffix)?);
                return Err(FsError::Unsupported);
            }
            entered |= owned;
            fs.lookup_metadata(parent).map(|metadata| metadata.stat)
        });
        match (result, exit) {
            (_, Some(path)) => Ok(Some(path)),
            (Ok(final_path), None) if !crate::path::service_downloads(final_path.as_str()) => {
                Ok(Some(copy_boundary_path(final_path.as_str(), "")?))
            }
            (Ok(_), None) => Ok(None),
            (Err(error), None) => Err(error),
        }
    }

    /// Verify that traversal ends on the mounted authority and does not leave
    /// Downloads after entering it. Hold the same borrow through pinning.
    pub fn pin_downloads_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<(FileHandle, FileHandle), FsError> {
        if self.downloads_authority != super::DownloadsAuthority::Mounted {
            return Err(FsError::Unsupported);
        }
        let mut entered = false;
        let resolved = self.walk_beneath(root, cwd, path, caller, |fs, parent, _| {
            let owned = crate::path::service_downloads(parent);
            if entered && !owned {
                return Err(FsError::Unsupported);
            }
            entered |= owned;
            fs.lookup_metadata(parent).map(|metadata| metadata.stat)
        })?;
        if !crate::path::service_downloads(resolved.as_str()) {
            return Err(FsError::Unsupported);
        }
        let stat = self.lookup_metadata(resolved.as_str())?.stat;
        self.pin_resolved_directory(root, resolved, stat, caller, false)
    }

    /// Open a searchable directory for a read-only directory description.
    pub fn open_directory_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<FileHandle, FsError> {
        let (resolved, metadata) = self.resolve_beneath(root, cwd, path, caller)?;
        if metadata.stat.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        if !check_permission(&metadata.stat, &caller, PermCheck::Read) {
            return Err(FsError::PermissionDenied);
        }
        self.open(resolved.as_str())
    }

    /// Enumerate through retained anchors under the same borrow as permission checks.
    pub fn read_dir_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        callback: &mut impl FnMut(&VfsDirEntry) -> bool,
    ) -> Result<(), FsError> {
        let (resolved, metadata) = self.resolve_beneath(root, cwd, path, caller)?;
        if metadata.stat.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        if !check_permission(&metadata.stat, &caller, PermCheck::Read) {
            return Err(FsError::PermissionDenied);
        }
        self.read_dir(resolved.as_str(), callback)
    }

    pub fn read_dir_raw_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        visit: &mut dyn FnMut(&[u8], FileType, usize) -> bool,
    ) -> Result<(), FsError> {
        let (resolved, metadata) = self.resolve_beneath(root, cwd, path, caller)?;
        if metadata.stat.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        if !check_permission(&metadata.stat, &caller, PermCheck::Read) {
            return Err(FsError::PermissionDenied);
        }
        self.read_dir_raw(resolved.as_str(), visit)
    }

    /// Open an existing regular file under retained anchors. Search, access
    /// checks and handle acquisition share this exclusive borrow. The returned
    /// handle owns the inode independently of subsequent unlink or rename.
    pub fn open_file_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        read: bool,
        write: bool,
    ) -> Result<FileHandle, FsError> {
        self.open_file_options_beneath(
            root,
            cwd,
            path,
            caller,
            OpenOptions {
                read,
                write,
                ..OpenOptions::default()
            },
            |_, _| Ok(()),
        )
    }

    /// Resolve, optionally create, and truncate under the namespace owner's
    /// exclusive borrow. A created name survives later descriptor failures.
    pub fn open_file_options_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        options: OpenOptions,
        authorize: impl FnOnce(&mut Self, &str) -> Result<(), FsError>,
    ) -> Result<FileHandle, FsError> {
        self.open_file_guarded_beneath(root, cwd, path, caller, options, |_| Ok(()), authorize)
    }

    /// Resolve parents with the same permissions and confinement as stat.
    /// The two-kind legacy FileType uses File for links. S_IFLNK is in mode.
    pub fn lstat_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<ObjectMetadata, FsError> {
        let current = self.walk_leaf(root, cwd, path, caller)?;
        let (index, local) = self.resolve_mount(current.as_str())?;
        let mount = self.mounts[index].as_mut().ok_or(FsError::NotFound)?;
        if let FsNode::Minix(fs) = &mut mount.fs {
            let node = fs.volume.get_mut().lookup_leaf(local)?;
            return Ok(ObjectMetadata {
                stat: super::minix::metadata(node),
                mount_id: index as u64 + 1,
                mount_generation: u64::from(mount.tag) / MAX_MOUNTS as u64 + 1,
                object_id: u64::from(node.number) + 1,
                object_generation: 1,
            });
        }
        self.lookup_metadata(current.as_str())
    }

    fn walk_leaf(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<LookupPath, FsError> {
        self.walk_anchored_components(root, cwd, path, caller, false, |fs, parent, _| {
            fs.lookup_metadata(parent).map(|m| m.stat)
        })
    }

    /// Copy the stored bytes without a terminator, truncating to caller space.
    pub fn readlink_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        out: &mut [u8],
    ) -> Result<usize, FsError> {
        let current = self.walk_leaf(root, cwd, path, caller)?;
        let (index, local) = self.resolve_mount(current.as_str())?;
        let FsNode::Minix(fs) = &mut self.mounts[index].as_mut().ok_or(FsError::NotFound)?.fs
        else {
            return Err(FsError::Unsupported);
        };
        let volume = fs.volume.get_mut();
        let node = volume.lookup_leaf(local)?;
        let mut bytes = [0; 255];
        let len = volume.read_link(node.number, &mut bytes)?.min(out.len());
        out[..len].copy_from_slice(&bytes[..len]);
        Ok(len)
    }

    pub fn reject_final_link(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<(), FsError> {
        let trimmed = path.trim_end_matches('/');
        if trimmed.is_empty() {
            return Ok(());
        }
        let current = self.walk_leaf(root, cwd, trimmed, caller)?;
        let (idx, local) = self.resolve_mount(current.as_str())?;
        if let FsNode::Minix(fs) = &mut self.mounts[idx].as_mut().unwrap().fs {
            match fs.volume.get_mut().lookup_leaf(local) {
                Ok(n) if n.kind == crate::minix::Kind::Symlink => {
                    return Err(FsError::OperationNotPermitted)
                }
                Ok(_) | Err(FsError::NotFound) => (),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    pub fn open_file_guarded_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        options: OpenOptions,
        check_path: impl FnOnce(&str) -> Result<(), FsError>,
        authorize: impl FnOnce(&mut Self, &str) -> Result<(), FsError>,
    ) -> Result<FileHandle, FsError> {
        if !options.read && !options.write
            || options.exclusive && options.create_mode.is_none()
            || options.truncate && !options.write
        {
            return Err(FsError::InvalidPath);
        }
        if options.nofollow || options.exclusive {
            match self.reject_final_link(root, cwd, path, caller) {
                // FAT canonicalization can miss a new leaf. Keep parent and creation policy checks below.
                Err(FsError::NotFound) if options.create_mode.is_some() => (),
                Err(FsError::OperationNotPermitted) if options.exclusive => {
                    return Err(FsError::AlreadyExists)
                }
                result => result?,
            }
        }
        let handle = match self.resolve_beneath(root, cwd, path, caller) {
            Ok((resolved, metadata)) => {
                check_path(resolved.as_str())?;
                if options.exclusive {
                    return Err(FsError::AlreadyExists);
                }
                if metadata.stat.file_type != FileType::File {
                    return Err(FsError::IsDir);
                }
                if options.write {
                    let (mount, local) = self.resolve_mount(resolved.as_str())?;
                    if matches!(
                        self.mounts[mount].as_ref().map(|m| &m.fs),
                        Some(FsNode::Minix(fs)) if !fs.writable()
                    ) {
                        return Err(FsError::ReadOnlyFilesystem);
                    }
                    if let Some(super::Mount {
                        fs: super::FsNode::Ram(fs),
                        ..
                    }) = &self.mounts[mount]
                    {
                        if fs.runtime_sealed_path(local)? {
                            return Err(FsError::ReadOnlyFilesystem);
                        }
                    }
                }
                let private = self.private_user_data_owner(resolved.as_str()).is_some();
                if private && (options.write || options.truncate) && metadata.stat.mode & 0o200 == 0
                {
                    return Err(FsError::ReadOnlyFilesystem);
                }
                if (options.read && !check_permission(&metadata.stat, &caller, PermCheck::Read))
                    || (options.write
                        && !check_permission(&metadata.stat, &caller, PermCheck::Write))
                {
                    return Err(FsError::PermissionDenied);
                }
                if options.truncate
                    || (options.write
                        && (private || self.is_protected_boot_path(resolved.as_str())))
                {
                    authorize(self, resolved.as_str())?;
                }
                self.open(resolved.as_str())?
            }
            Err(FsError::NotFound) if options.create_mode.is_some() && !path.ends_with('/') => {
                let resolved = self.mutation_leaf(root, cwd, path, caller)?;
                check_path(resolved.as_str())?;
                authorize(self, resolved.as_str())?;
                self.create_file_exclusive(
                    resolved.as_str(),
                    caller.uid,
                    caller.gid,
                    options.create_mode.unwrap() & 0o777,
                )?
            }
            Err(error) => return Err(error),
        };
        if options.truncate {
            if let Err(error) = self.truncate(handle) {
                self.close(handle)?;
                return Err(error);
            }
        }
        Ok(handle)
    }

    /// Acquire an independently owned root/cwd pair for a cwd transition.
    /// Traversal, final search permission, and both opens share one exclusive
    /// VFS borrow. Failure closes any provisional handle; old anchors stay live.
    pub fn pin_directory_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<(FileHandle, FileHandle), FsError> {
        self.pin_pair_beneath(root, cwd, path, caller, false)
    }

    /// Narrow the retained root to a searched directory and reset cwd to it.
    /// Both returned handles are independently owned; the previous cwd cannot
    /// survive outside the new confinement boundary.
    pub fn pin_root_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<(FileHandle, FileHandle), FsError> {
        self.pin_pair_beneath(root, cwd, path, caller, true)
    }

    /// Recover cwd relative to the retained root, authenticating both anchors
    /// under the same borrow as the containment check.
    pub fn cwd_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        output: &mut [u8],
    ) -> Result<usize, FsError> {
        let root = self.lookup_anchor(root)?;
        let cwd = self.lookup_anchor(cwd)?;
        if !beneath(root.as_str(), cwd.as_str()) {
            return Err(FsError::PermissionDenied);
        }
        let relative = if root.as_str() == cwd.as_str() {
            "/"
        } else if root.as_str() == "/" {
            cwd.as_str()
        } else {
            &cwd.as_str()[root.len..]
        };
        if output.len() < relative.len() {
            return Err(FsError::InvalidPath);
        }
        output[..relative.len()].copy_from_slice(relative.as_bytes());
        Ok(relative.len())
    }

    fn pin_pair_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        replace_root: bool,
    ) -> Result<(FileHandle, FileHandle), FsError> {
        let (resolved, metadata) = self.resolve_beneath(root, cwd, path, caller)?;
        self.pin_resolved_directory(root, resolved, metadata.stat, caller, replace_root)
    }

    fn pin_resolved_directory(
        &mut self,
        root: FileHandle,
        resolved: LookupPath,
        stat: FileStat,
        caller: Credential,
        replace_root: bool,
    ) -> Result<(FileHandle, FileHandle), FsError> {
        if stat.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        if !check_permission(&stat, &caller, PermCheck::Execute) {
            return Err(FsError::PermissionDenied);
        }
        let root_path = if replace_root {
            resolved.clone()
        } else {
            self.lookup_anchor(root)?
        };
        let new_root = self.open(root_path.as_str())?;
        match self.open(resolved.as_str()) {
            Ok(directory) => Ok((new_root, directory)),
            Err(error) => {
                self.close(new_root)
                    .expect("provisional root remains owned");
                Err(error)
            }
        }
    }

    fn resolve_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
    ) -> Result<(LookupPath, ObjectMetadata), FsError> {
        let current = self.walk_beneath(root, cwd, path, caller, |fs, parent, _| {
            fs.lookup_metadata(parent).map(|metadata| metadata.stat)
        })?;
        let result = self.lookup_metadata(current.as_str())?;
        if path.ends_with('/') && result.stat.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        Ok((current, result))
    }

    pub(super) fn walk_beneath(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        stat_parent: impl FnMut(&mut Self, &str, &str) -> Result<FileStat, FsError>,
    ) -> Result<LookupPath, FsError> {
        self.walk_anchored_components(root, cwd, path, caller, true, stat_parent)
    }

    fn walk_anchored_components(
        &mut self,
        root: FileHandle,
        cwd: FileHandle,
        path: &str,
        caller: Credential,
        follow_leaf: bool,
        mut stat_parent: impl FnMut(&mut Self, &str, &str) -> Result<FileStat, FsError>,
    ) -> Result<LookupPath, FsError> {
        if path.is_empty() || path.len() > LOOKUP_PATH_MAX || path.as_bytes().contains(&0) {
            return Err(FsError::InvalidPath);
        }
        let root_path = self.lookup_anchor(root)?;
        let mut current = if path.starts_with('/') {
            root_path.clone()
        } else {
            self.lookup_anchor(cwd)?
        };
        if !beneath(root_path.as_str(), current.as_str()) {
            return Err(FsError::PermissionDenied);
        }
        self.check_private_user_data(current.as_str(), caller)?;
        // Expand under the same retained anchors and namespace lock. A
        // redirect may not carry the original grant to another mount.
        let mut pending = None::<alloc::string::String>;
        let mut confined: Option<usize> = None;
        let mut hops = 0;
        'expand: loop {
            let path = pending.as_deref().unwrap_or(path);
            for component in path.split('/').filter(|part| !part.is_empty()) {
                let start = component.as_ptr() as usize - path.as_ptr() as usize;
                let parent = stat_parent(self, current.as_str(), &path[start..])?;
                if parent.file_type != FileType::Directory {
                    return Err(FsError::NotDir);
                }
                if !check_permission(&parent, &caller, PermCheck::Execute) {
                    return Err(FsError::PermissionDenied);
                }
                match component {
                    "." => {}
                    ".." => {
                        if current.as_str() != root_path.as_str() {
                            current.pop_parent();
                            if let Some(id) = confined {
                                if self.resolve_mount(current.as_str())?.0 != id {
                                    return Err(FsError::PermissionDenied);
                                }
                            }
                        }
                    }
                    name => {
                        if current.as_str() != "/" {
                            current.append("/")?;
                        }
                        current.append(name)?;
                        self.check_private_user_data(current.as_str(), caller)?;
                        if let Some(id) = confined {
                            let prefix = self.mounts[id].as_ref().unwrap().path.as_str();
                            if !beneath(prefix, current.as_str())
                                && !beneath(current.as_str(), prefix)
                            {
                                return Err(FsError::PermissionDenied);
                            }
                        }
                        self.canonicalize_fat(&mut current)?;
                        let (mount, local) = self.resolve_mount(current.as_str())?;
                        if let FsNode::Minix(fs) = &mut self.mounts[mount].as_mut().unwrap().fs {
                            let volume = fs.volume.get_mut();
                            let link = match volume.lookup_leaf(local) {
                                Ok(node) if node.kind == crate::minix::Kind::Symlink => Some(node),
                                Ok(_) | Err(FsError::NotFound) => None,
                                Err(e) => return Err(e),
                            };
                            if let Some(node) = link {
                                if !follow_leaf && start + name.len() == path.len() {
                                    break 'expand;
                                }
                                hops += 1;
                                if hops > 8 {
                                    return Err(FsError::InvalidPath);
                                }
                                let mut bytes = [0; 255];
                                let len = volume.read_link(node.number, &mut bytes)?;
                                let target = core::str::from_utf8(&bytes[..len])
                                    .map_err(|_| FsError::InvalidPath)?;
                                let suffix = &path[start + name.len()..];
                                if target.len() + suffix.len() > LOOKUP_PATH_MAX {
                                    return Err(FsError::NameTooLong);
                                }
                                let mut next = alloc::string::String::new();
                                next.try_reserve_exact(target.len() + suffix.len())
                                    .map_err(|_| FsError::NoMemory)?;
                                next.push_str(target);
                                next.push_str(suffix);
                                if target.starts_with('/') {
                                    current = root_path.clone();
                                } else {
                                    current.pop_parent();
                                }
                                pending = Some(next);
                                if confined.is_some_and(|id| id != mount) {
                                    return Err(FsError::PermissionDenied);
                                }
                                confined = Some(mount);
                                continue 'expand;
                            }
                        }
                    }
                }
            }
            if (pending.is_some() || !follow_leaf)
                && path.ends_with('/')
                && self.lookup_metadata(current.as_str())?.stat.file_type != FileType::Directory
            {
                return Err(FsError::NotDir);
            }
            break;
        }
        if let Some(mount) = confined {
            if self.resolve_mount(current.as_str())?.0 != mount {
                return Err(FsError::PermissionDenied);
            }
        }
        Ok(current)
    }

    pub(super) fn lookup_anchor(&mut self, handle: FileHandle) -> Result<LookupPath, FsError> {
        let (mount_idx, local_handle) = self.unpack_handle(handle)?;
        let mount = self.mounts[mount_idx].as_mut().ok_or(FsError::BadHandle)?;
        let fs = &mut mount.fs;
        if fs.fstat_handle(local_handle)?.file_type != FileType::Directory {
            return Err(FsError::NotDir);
        }
        let id = fs
            .handle_object_id(local_handle)?
            .ok_or(FsError::Unsupported)?;
        let mut bytes = [0; LOOKUP_PATH_MAX];
        let len = fs.handle_path(local_handle, &mut bytes)?;
        let local = core::str::from_utf8(&bytes[..len]).map_err(|_| FsError::InvalidPath)?;
        if Self::path_id(fs, local)? != id {
            return Err(FsError::BadHandle);
        }
        let mut absolute = LookupPath::new();
        let prefix = if mount.path == "/" {
            ""
        } else {
            mount.path.as_str()
        };
        let suffix = if local == "/" && !prefix.is_empty() {
            ""
        } else {
            local
        };
        absolute.append(prefix)?;
        absolute.append(suffix)?;
        // A new overmount must not silently replace a retained root or cwd.
        let (visible_mount, visible_local) = self.resolve_mount(absolute.as_str())?;
        if visible_mount != mount_idx
            || Self::path_id(
                &mut self.mounts[visible_mount]
                    .as_mut()
                    .ok_or(FsError::BadHandle)?
                    .fs,
                visible_local,
            )? != id
        {
            return Err(FsError::BadHandle);
        }
        Ok(absolute)
    }

    fn path_id(fs: &mut FsNode<D>, local: &str) -> Result<u64, FsError> {
        match fs {
            FsNode::Ram(fs) => fs.object_id(local)?.ok_or(FsError::Unsupported),
            FsNode::Minix(fs) => fs.object_id(local)?.ok_or(FsError::Unsupported),
            FsNode::Fat(fs) if fs.stable_objects => fs.stable_id(local),
            _ => Err(FsError::Unsupported),
        }
    }

    fn canonicalize_fat(&mut self, current: &mut LookupPath) -> Result<(), FsError> {
        let (index, local) = self.resolve_mount(current.as_str())?;
        let mount = self.mounts[index].as_mut().ok_or(FsError::NotFound)?;
        if let FsNode::Fat(fs) = &mut mount.fs {
            if fs.stable_objects && local != "/" {
                let mut bytes = [0; 128];
                let (len, _) = fs.canonical_location(local, &mut bytes)?;
                current.len -= local.len();
                current.append(
                    core::str::from_utf8(&bytes[..len]).map_err(|_| FsError::InvalidPath)?,
                )?;
            }
        }
        Ok(())
    }

    pub(super) fn lookup_metadata(&mut self, path: &str) -> Result<ObjectMetadata, FsError> {
        let (index, local) = self.resolve_mount(path)?;
        let mount = self.mounts[index].as_mut().ok_or(FsError::NotFound)?;
        let id = Self::path_id(&mut mount.fs, local)?;
        let stat = mount.fs.stat(local)?;
        Ok(ObjectMetadata {
            stat,
            mount_id: index as u64 + 1,
            mount_generation: u64::from(mount.tag) / MAX_MOUNTS as u64 + 1,
            object_id: id.checked_add(1).ok_or(FsError::Unsupported)?,
            object_generation: 1,
        })
    }
}

fn beneath(root: &str, path: &str) -> bool {
    root == "/"
        || path == root
        || path
            .strip_prefix(root)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

#[cfg(test)]
#[path = "anchored_tests.rs"]
mod tests;

fn copy_boundary_path(parent: &str, suffix: &str) -> Result<alloc::string::String, FsError> {
    let separator = !parent.is_empty() && parent != "/" && !suffix.is_empty();
    let len = parent.len() + usize::from(separator) + suffix.len();
    if len > LOOKUP_PATH_MAX {
        return Err(FsError::InvalidPath);
    }
    let mut path = alloc::string::String::new();
    path.try_reserve_exact(len).map_err(|_| FsError::NoMemory)?;
    path.push_str(parent);
    if separator {
        path.push('/');
    }
    path.push_str(suffix);
    Ok(path)
}
