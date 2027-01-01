//! Owning directory references in the service mounted namespace. Paths supplied to `pin` are trusted policy,
//! never decoded object numbers or application cwd strings.
use alloc::sync::Arc;
use core::sync::atomic::AtomicBool;
use spin::Mutex;
use sunlight_fs::{BlockDevice, NullDevice};
use sunlight_fs::{FileHandle, FileStat, FileSystem, FileType, FsError, Tmpfs, Vfs};

/// Owns the backend independently of a service's mount-table lifetime. Each pin
/// owns generation-tagged backend handles; rename does not change their object.
/// The separate boot share-page adapter is not part of this mount table.
pub struct DirectoryNamespace<D: BlockDevice = NullDevice> {
    filesystem: Backend<D>,
    executable_slot: Arc<AtomicBool>,
}

/// Root and relative starting directory acquired in one serialized operation.
/// Handles and backend access stay private so callers cannot close/reuse them.
/// Store this value in `retention::Table`; Drop closes both handles exactly once.
pub struct DirectoryPair<D: BlockDevice = NullDevice> {
    filesystem: Backend<D>,
    executable_slot: Arc<AtomicBool>,
    root: FileHandle,
    directory: FileHandle,
    downloads_cwd: bool,
}

enum Backend<D: BlockDevice> {
    Isolated(Arc<Mutex<Tmpfs>>),
    Mounted(Arc<Mutex<Vfs<D>>>),
}

impl<D: BlockDevice> Clone for Backend<D> {
    fn clone(&self) -> Self {
        match self {
            Self::Isolated(fs) => Self::Isolated(fs.clone()),
            Self::Mounted(fs) => Self::Mounted(fs.clone()),
        }
    }
}

impl DirectoryNamespace {
    /// Isolated fixtures keep their small backend rather than allocating a full
    /// mount table. Production provisioning uses `mounted` and the shared VFS.
    pub fn new(filesystem: Tmpfs) -> Result<Self, FsError> {
        Ok(Self {
            filesystem: Backend::Isolated(
                Arc::try_new(Mutex::new(filesystem)).map_err(|_| FsError::NoMemory)?,
            ),
            executable_slot: Arc::try_new(AtomicBool::new(false)).map_err(|_| FsError::NoMemory)?,
        })
    }

    pub fn mounted(filesystem: Vfs) -> Result<Self, FsError> {
        Self::mount_owner(filesystem)
    }
}

impl<D: BlockDevice> DirectoryNamespace<D> {
    pub fn mount_owner(filesystem: Vfs<D>) -> Result<Self, FsError> {
        Ok(Self {
            filesystem: Backend::Mounted(
                Arc::try_new(Mutex::new(filesystem)).map_err(|_| FsError::NoMemory)?,
            ),
            executable_slot: Arc::try_new(AtomicBool::new(false)).map_err(|_| FsError::NoMemory)?,
        })
    }

    pub fn shared(&self) -> Arc<Mutex<Vfs<D>>> {
        match &self.filesystem {
            Backend::Mounted(fs) => Arc::clone(fs),
            Backend::Isolated(_) => panic!("isolated fixture has no mounted VFS"),
        }
    }

    #[cfg(test)]
    fn isolated(&self) -> &Arc<Mutex<Tmpfs>> {
        match &self.filesystem {
            Backend::Isolated(fs) => fs,
            _ => panic!("expected isolated fixture"),
        }
    }

    /// Resolve canonical filesystem-local policy paths, rejecting escapes and
    /// non-directories before ownership is returned. This does not grant search
    /// permission, bind a caller/scope, or implement request path traversal.
    pub fn pin(&self, root: &str, directory: &str) -> Result<DirectoryPair<D>, FsError> {
        canonical(root)?;
        canonical(directory)?;
        if root != "/"
            && directory != root
            && !directory
                .strip_prefix(root)
                .is_some_and(|suffix| suffix.starts_with('/'))
        {
            return Err(FsError::PermissionDenied);
        }
        let (root, directory) = match &self.filesystem {
            Backend::Isolated(fs) => pin_pair(&mut *fs.lock(), root, directory)?,
            Backend::Mounted(fs) => {
                let mut fs = fs.lock();
                let root = open_mounted_directory(&mut fs, root)?;
                match open_mounted_directory(&mut fs, directory) {
                    Ok(directory) => (root, directory),
                    Err(error) => {
                        fs.close(root).expect("private root handle remains owned");
                        return Err(error);
                    }
                }
            }
        };
        Ok(DirectoryPair {
            filesystem: self.filesystem.clone(),
            executable_slot: self.executable_slot.clone(),
            root,
            directory,
            downloads_cwd: false,
        })
    }
}

impl<D: BlockDevice> DirectoryPair<D> {
    pub fn cwd(&self) -> Result<alloc::string::String, FsError> {
        let mut bytes = [0; 4096];
        let len = match &self.filesystem {
            Backend::Mounted(fs) => fs
                .lock()
                .cwd_beneath(self.root, self.directory, &mut bytes)?,
            Backend::Isolated(_) => return Err(FsError::Unsupported),
        };
        let text = core::str::from_utf8(&bytes[..len]).map_err(|_| FsError::InvalidPath)?;
        let mut cwd = alloc::string::String::new();
        cwd.try_reserve_exact(len).map_err(|_| FsError::NoMemory)?;
        cwd.push_str(text);
        Ok(cwd)
    }

    /// Prepare a replacement from retained objects, with caller search checks.
    /// Existing pairs and leases keep their own handles until explicitly dropped.
    pub fn change_directory(
        &self,
        path: &str,
        caller: sunlight_fs::Credential,
    ) -> Result<Self, FsError> {
        let (root, directory) = match &self.filesystem {
            Backend::Mounted(fs) => {
                fs.lock()
                    .pin_directory_beneath(self.root, self.directory, path, caller)?
            }
            Backend::Isolated(_) => return Err(FsError::Unsupported),
        };
        Ok(Self {
            filesystem: self.filesystem.clone(),
            executable_slot: self.executable_slot.clone(),
            root,
            directory,
            downloads_cwd: false,
        })
    }

    pub(crate) fn downloads_exit(
        &self,
        path: &str,
        caller: sunlight_fs::Credential,
    ) -> Result<Option<alloc::string::String>, FsError> {
        match &self.filesystem {
            Backend::Mounted(fs) => {
                fs.lock()
                    .downloads_exit(self.root, self.directory, path, caller)
            }
            Backend::Isolated(_) => Err(FsError::Unsupported),
        }
    }

    pub(crate) fn change_downloads(
        &self,
        path: &str,
        caller: sunlight_fs::Credential,
    ) -> Result<Self, FsError> {
        let (root, directory) = match &self.filesystem {
            Backend::Mounted(fs) => {
                fs.lock()
                    .pin_downloads_beneath(self.root, self.directory, path, caller)?
            }
            Backend::Isolated(_) => return Err(FsError::Unsupported),
        };
        Ok(Self {
            filesystem: self.filesystem.clone(),
            executable_slot: self.executable_slot.clone(),
            root,
            directory,
            downloads_cwd: true,
        })
    }

    /// Trusted root-policy narrowing. Reset cwd to the new root so no retained
    /// relative anchor can reach the old namespace outside that root.
    pub fn change_root(
        &self,
        path: &str,
        caller: sunlight_fs::Credential,
    ) -> Result<Self, FsError> {
        let (root, directory) = match &self.filesystem {
            Backend::Mounted(fs) => {
                fs.lock()
                    .pin_root_beneath(self.root, self.directory, path, caller)?
            }
            Backend::Isolated(_) => return Err(FsError::Unsupported),
        };
        Ok(Self {
            filesystem: self.filesystem.clone(),
            executable_slot: self.executable_slot.clone(),
            root,
            directory,
            downloads_cwd: false,
        })
    }

    /// Traverse under the same mounted namespace lock used by mutation and pin
    /// lifetime. Isolated retention fixtures do not supply a mount identity.
    pub fn stat(
        &self,
        path: &str,
        caller: sunlight_fs::Credential,
    ) -> Result<sunlight_fs::vfs::ObjectMetadata, FsError> {
        match &self.filesystem {
            Backend::Mounted(fs) => {
                let mut fs = fs.lock();
                if self.downloads_cwd {
                    fs.check_downloads_beneath(self.root, self.directory, path, caller)?;
                }
                fs.stat_beneath(self.root, self.directory, path, caller)
            }
            Backend::Isolated(_) => Err(FsError::Unsupported),
        }
    }
}

impl<Device: BlockDevice> DirectoryPair<Device> {
    #[cfg(any(feature = "vfs-c1e2-test", feature = "vfs-c2e-candidate"))]
    pub(crate) fn mutate(
        &self,
        anchors: (Option<FileHandle>, Option<FileHandle>),
        request: sunlight_ipc::vfs_rpc::file_transport::Request<'_>,
    ) -> Result<(), FsError> {
        use sunlight_fs::{Credential, FsOperation};
        use sunlight_ipc::vfs_rpc::file_transport as api;
        let Backend::Mounted(fs) = &self.filesystem else {
            return Err(FsError::Unsupported);
        };
        let caller = Credential {
            uid: request.uid,
            gid: request.gid,
        };
        let memorydb = request.arg1 & api::MEMORYDB_MUTATION != 0 && caller.uid == 0;
        let authorize = |fs: &mut Vfs<Device>, path: &str, op| {
            if wiseowl_state_path(path) {
                return wiseowl_state_access(fs, path, memorydb);
            }
            if path.eq_ignore_ascii_case(api::SSH_AUTHORIZATION) {
                return Err(FsError::PermissionDenied);
            }
            if cfg!(feature = "vfs-persistent-kv") && api::kv_session_path(path) {
                return Err(FsError::PermissionDenied);
            }
            authorize_write(fs, path, caller, op, request.arg1 & 1 != 0)
        };
        let paths = core::str::from_utf8(request.payload).map_err(|_| FsError::InvalidPath)?;
        let mut fs = fs.lock();
        // State synthesizes 0700 /users/<uid> on FAT. Its parent belongs to
        // root. Provision only the authenticated user's missing container
        // when they create an application directory on the protected volume.
        if request.op == api::MKDIR && paths.starts_with("/state/users/") {
            let parent = alloc::format!("/state/users/{}", caller.uid);
            if let Some((base, leaf)) = paths.rsplit_once('/') {
                if base == parent && leaf.len() == 64 && leaf.bytes().all(|b| b.is_ascii_hexdigit()) {
                    if !fs.is_trusted_state_path(paths)
                        || fs.handle_path(self.root, &mut [0; 1]) != Ok(1)
                        || anchors != (None, None)
                    {
                        return Err(FsError::PermissionDenied);
                    }
                    authorize(&mut fs, paths, FsOperation::Mkdir)?;
                    match fs.stat(base) {
                        Ok(stat) if stat.file_type == FileType::Directory && stat.uid == caller.uid => {}
                        Ok(_) => return Err(FsError::PermissionDenied),
                        Err(FsError::NotFound) => {
                            fs.mkdir(base, caller.uid, caller.gid, 0o700)?;
                            fs.sync_dir(base)?;
                        }
                        Err(error) => return Err(error),
                    }
                }
            }
        }
        let (anchor, target_anchor) = anchors;
        let guarded = request.op == api::GUARDED_MUTATION;
        let cwd = if guarded {
            self.directory
        } else {
            anchor.unwrap_or(self.directory)
        };
        if self.downloads_cwd || (anchor.is_some() && !guarded) {
            let first = paths.split('\0').next().ok_or(FsError::InvalidPath)?;
            fs.check_downloads_beneath(self.root, cwd, first, caller)?;
        }
        match request.op {
            api::GUARDED_MUTATION => {
                let object = anchor.ok_or(FsError::BadHandle)?;
                let (source, target) = paths
                    .split_once('\0')
                    .map_or((paths, None), |(old, new)| (old, Some(new)));
                if self.downloads_cwd {
                    if let Some(target) = target {
                        fs.check_downloads_beneath(self.root, cwd, target, caller)?;
                    }
                }
                fs.guard_file_mutation(
                    (self.root, cwd),
                    (object, source),
                    target.zip(target_anchor),
                    caller,
                    |fs, path, create| {
                        authorize_transfer(
                            fs,
                            path,
                            caller,
                            if create {
                                FsOperation::Create
                            } else {
                                FsOperation::Delete
                            },
                            request.arg1 & 1 != 0,
                        )
                    },
                )
            }
            api::DIR_SYNC => {
                authorize(&mut fs, paths, FsOperation::Write)?;
                fs.sync_dir(paths)
            }
            api::CHMOD => fs.chmod_beneath(
                self.root,
                cwd,
                paths,
                caller,
                request.arg0 as u16,
                |fs, path| {
                    if matches!(path, "/" | "/etc" | "/etc/sunlight")
                        || api::private_child(path)
                        || fs.is_trusted_state_path(path)
                    {
                        return Err(FsError::PermissionDenied);
                    }
                    authorize(fs, path, FsOperation::Write)
                },
            ),
            api::MKDIR => fs.mkdir_beneath(
                self.root,
                cwd,
                paths,
                caller,
                request.arg0 as u16,
                |fs, path| authorize(fs, path, FsOperation::Mkdir),
            ),
            api::UNLINK => fs.unlink_beneath(self.root, cwd, paths, caller, |fs, path| {
                authorize(fs, path, FsOperation::Delete)
            }),
            api::RMDIR => fs.rmdir_beneath(self.root, cwd, paths, caller, |fs, path| {
                authorize(fs, path, FsOperation::Delete)
            }),
            api::LINK | api::SYMLINK => {
                if self.downloads_cwd || anchor.is_some() {
                    return Err(FsError::Unsupported);
                }
                let (old, new) = paths.split_once('\0').ok_or(FsError::InvalidPath)?;
                if request.op == api::LINK {
                    fs.link_beneath(self.root, cwd, old, new, caller, |fs, source, dest| {
                        authorize(fs, source, FsOperation::Write)?;
                        authorize(fs, dest, FsOperation::Create)
                    })
                } else {
                    fs.symlink_beneath(self.root, cwd, old, new, caller, |fs, dest| {
                        authorize(fs, dest, FsOperation::Create)
                    })
                }
            }
            api::RENAME => {
                let (old, new) = paths.split_once('\0').ok_or(FsError::InvalidPath)?;
                let target = target_anchor.unwrap_or(cwd);
                if self.downloads_cwd || anchor.is_some() {
                    fs.check_downloads_beneath(self.root, target, new, caller)?;
                }
                fs.rename_between(
                    self.root,
                    (cwd, old),
                    (target, new),
                    caller,
                    target_anchor.is_none() && request.arg0 != 0,
                    |fs, old, new| {
                        authorize(fs, old, FsOperation::Delete)?;
                        authorize(fs, new, FsOperation::Create)
                    },
                )
            }
            _ => Err(FsError::Unsupported),
        }
    }

    #[cfg(feature = "vfs-c2e-candidate")]
    pub(crate) fn stat_at(
        &self,
        anchor: FileHandle,
        path: &str,
        caller: sunlight_fs::Credential,
    ) -> Result<sunlight_fs::FileStat, FsError> {
        let Backend::Mounted(fs) = &self.filesystem else {
            return Err(FsError::Unsupported);
        };
        let mut fs = fs.lock();
        fs.check_downloads_beneath(self.root, anchor, path, caller)?;
        Ok(fs.stat_beneath(self.root, anchor, path, caller)?.stat)
    }

    #[cfg(feature = "vfs-c2e-candidate")]
    pub(crate) fn inspect_leaf(
        &self,
        path: &str,
        caller: sunlight_fs::Credential,
        readlink: bool,
    ) -> Result<alloc::vec::Vec<u8>, FsError> {
        use sunlight_ipc::vfs_rpc::file_transport as api;
        let Backend::Mounted(fs) = &self.filesystem else {
            return Err(FsError::Unsupported);
        };
        if self.downloads_cwd {
            return Err(FsError::PermissionDenied);
        }
        let mut fs = fs.lock();
        if readlink {
            let mut target = [0; 255];
            let n = fs.readlink_beneath(self.root, self.directory, path, caller, &mut target)?;
            return Ok(target[..n].to_vec());
        }
        let stat = fs.lstat_beneath(self.root, self.directory, path, caller)?.stat;
        let kind = match stat.file_type {
            sunlight_fs::FileType::Directory => 2,
            sunlight_fs::FileType::File if stat.mode & 0o170000 == 0o120000 => 3,
            sunlight_fs::FileType::File => 1,
        };
        Ok(api::encode_native_stat(
            stat.size as u64, stat.uid, stat.gid, stat.mode, kind, stat.nlinks,
            [stat.mtime_ns, stat.ctime_ns, stat.atime_ns],
        ).to_vec())
    }

    #[cfg(feature = "vfs-c2e-candidate")]
    pub(crate) fn resolve_path(
        &self,
        path: &str,
        caller: sunlight_fs::Credential,
        directory: bool,
        access_mode: u8,
    ) -> Result<alloc::vec::Vec<u8>, FsError> {
        let Backend::Mounted(fs) = &self.filesystem else {
            return Err(FsError::Unsupported);
        };
        let mut fs = fs.lock();
        if self.downloads_cwd {
            fs.check_downloads_beneath(self.root, self.directory, path, caller)?;
        }
        if access_mode != 0 {
            let stat = fs
                .stat_beneath(self.root, self.directory, path, caller)?
                .stat;
            if (access_mode & 4 != 0
                && !sunlight_fs::check_permission(&stat, &caller, sunlight_fs::PermCheck::Read))
                || (access_mode & 1 != 0
                    && ((stat.file_type == FileType::File && stat.mode & 0o111 == 0)
                        || !sunlight_fs::check_permission(
                            &stat,
                            &caller,
                            sunlight_fs::PermCheck::Execute,
                        )))
            {
                return Err(FsError::PermissionDenied);
            }
        }
        fs.canonical_path_beneath(self.root, self.directory, path, caller, directory)
    }

    #[cfg(feature = "vfs-c2e-candidate")]
    pub(crate) fn read_directory(
        &self,
        path: &str,
        caller: sunlight_fs::Credential,
        offset: usize,
        count: usize,
        extended: bool,
    ) -> Result<(usize, alloc::vec::Vec<u8>), FsError> {
        use api::DIRECTORY_ENTRY_BYTES;
        use sunlight_ipc::vfs_rpc::file_transport as api;
        let Backend::Mounted(fs) = &self.filesystem else {
            return Err(FsError::Unsupported);
        };
        let mut fs = fs.lock();
        if self.downloads_cwd {
            fs.check_downloads_beneath(self.root, self.directory, path, caller)?;
        }
        let mut rows = alloc::vec::Vec::new();
        if extended {
            if !(1..=api::IO_BYTES).contains(&count) {
                return Err(FsError::InvalidPath);
            }
            rows.try_reserve_exact(count)
                .map_err(|_| FsError::NoMemory)?;
            let mut skip = offset;
            let mut emitted = 0;
            let mut stopped = None;
            fs.read_dir_raw_beneath(
                self.root,
                self.directory,
                path,
                caller,
                &mut |name, kind, size| {
                    if skip != 0 {
                        skip -= 1;
                        return true;
                    }
                    let Some(length) = api::directory_v1_record_len(name) else {
                        stopped = Some(if name.len() > api::NATIVE_NAME_MAX {
                            FsError::NameTooLong
                        } else {
                            FsError::InvalidPath
                        });
                        return false;
                    };
                    let start = rows.len();
                    if length > count - start {
                        stopped = Some(FsError::BufferTooSmall);
                        return false;
                    }
                    rows.resize(start + length, 0);
                    let record = &mut rows[start..];
                    record[..8].copy_from_slice(&(size as u64).to_le_bytes());
                    record[8..10].copy_from_slice(&(length as u16).to_le_bytes());
                    record[10] = match kind {
                        FileType::File => 1,
                        FileType::Directory => 2,
                    };
                    record[11] = name.len() as u8;
                    record[api::DIRECTORY_V1_HEADER..][..name.len()].copy_from_slice(name);
                    emitted += 1;
                    count - rows.len() >= 24
                },
            )?;
            if let Some(error) = stopped {
                if emitted == 0 || error != FsError::BufferTooSmall {
                    return Err(error);
                }
            }
            return Ok((emitted, rows));
        }
        rows.try_reserve_exact(count * DIRECTORY_ENTRY_BYTES)
            .map_err(|_| FsError::NoMemory)?;
        let mut skip = offset;
        fs.read_dir_beneath(self.root, self.directory, path, caller, &mut |entry| {
            if skip != 0 {
                skip -= 1;
                return true;
            }
            if rows.len() == count * DIRECTORY_ENTRY_BYTES {
                return false;
            }
            let mut row = [0; DIRECTORY_ENTRY_BYTES];
            let name = entry.name_bytes();
            let length = name.len();
            row[..length].copy_from_slice(name);
            row[64] = length as u8;
            row[65] = match entry.file_type {
                FileType::File => 1,
                FileType::Directory => 2,
            };
            row[72..].copy_from_slice(&(entry.size as u64).to_le_bytes());
            rows.extend_from_slice(&row);
            rows.len() < count * DIRECTORY_ENTRY_BYTES
        })?;
        Ok((rows.len() / DIRECTORY_ENTRY_BYTES, rows))
    }

    pub(crate) fn open_file(
        &self,
        path: &str,
        caller: sunlight_fs::Credential,
        options: sunlight_fs::vfs::OpenOptions,
        storage_admin: bool,
        directory_open: bool,
        executable: bool,
        private: bool,
        trusted_kv: bool,
        memorydb: bool,
        timed: bool,
        transfer: bool,
        anchor: Option<FileHandle>,
    ) -> Result<crate::open::File<Device>, FsError> {
        match &self.filesystem {
            Backend::Mounted(fs) => {
                let cwd = anchor.unwrap_or(self.directory);
                let mut namespace = fs.lock();
                use sunlight_ipc::vfs_rpc::file_transport as api;
                if timed
                    && (caller.uid != 0
                        || path != api::TIMED_CONFIG
                        || anchor.is_some()
                        || !namespace.is_trusted_state_path(path)
                        || options.truncate
                        || transfer
                        || directory_open
                        || executable
                        || private
                        || trusted_kv
                        || memorydb)
                {
                    return Err(FsError::PermissionDenied);
                }
                if transfer {
                    #[cfg(not(feature = "vfs-c2e-candidate"))]
                    return Err(FsError::Unsupported);
                    #[cfg(feature = "vfs-c2e-candidate")]
                    {
                        let parent = anchor.ok_or(FsError::BadHandle)?;
                        if self.downloads_cwd {
                            namespace.check_downloads_beneath(
                                self.root,
                                self.directory,
                                path,
                                caller,
                            )?;
                        }
                        let (handle, retained) = namespace.guarded_transfer_create(
                            (self.root, self.directory),
                            (parent, path),
                            caller,
                            options.create_mode.ok_or(FsError::InvalidPath)?,
                            directory_open,
                            |fs, path| {
                                authorize_transfer(
                                    fs,
                                    path,
                                    caller,
                                    if directory_open {
                                        sunlight_fs::FsOperation::Mkdir
                                    } else {
                                        sunlight_fs::FsOperation::Create
                                    },
                                    storage_admin,
                                )
                            },
                        )?;
                        return Ok(if directory_open {
                            crate::open::File::directory(Arc::clone(fs), handle)
                        } else {
                            crate::open::File::new(Arc::clone(fs), handle).staging(retained)
                        });
                    }
                }
                let state_log = |candidate: &str| {
                    api::KV_STATE_LOGS
                        .iter()
                        .any(|log| candidate.eq_ignore_ascii_case(log))
                };
                let session_log = |candidate: &str| {
                    cfg!(feature = "vfs-persistent-kv") && api::KV_SESSION_LOGS.contains(&candidate)
                };
                if wiseowl_state_path(path) {
                    wiseowl_state_access(&namespace, path, memorydb && caller.uid == 0)?;
                }
                if trusted_kv {
                    if session_log(path) {
                        let parent = path.rsplit_once('/').unwrap().0;
                        let metadata = namespace.resolve_existing("/", parent, &caller)?.metadata;
                        if namespace.handle_path(self.root, &mut [0; 1]) != Ok(1)
                            || metadata.mount_id != namespace.metadata_handle(self.root)?.mount_id
                            || metadata.capabilities != sunlight_fs::vfs::BackendCapabilities::TMPFS
                            || metadata.native.file_type != FileType::Directory
                            || metadata.native.uid != 0
                            || metadata.native.gid != 0
                            || metadata.native.mode & 0o077 != 0
                        {
                            return Err(FsError::PermissionDenied);
                        }
                    } else if !state_log(path) || !namespace.is_trusted_state_path(path) {
                        return Err(FsError::PermissionDenied);
                    }
                }
                if self.downloads_cwd
                    || (directory_open && !cfg!(feature = "vfs-c2i1-candidate"))
                    || anchor.is_some()
                {
                    namespace.check_downloads_beneath(self.root, cwd, path, caller)?;
                }
                if directory_open {
                    if options.nofollow {
                        namespace.reject_final_link(self.root, cwd, path, caller)?;
                    }
                    let handle = namespace.open_directory_beneath(self.root, cwd, path, caller)?;
                    return Ok(crate::open::File::directory(Arc::clone(fs), handle));
                }
                let protected =
                    private && matches!(path, api::HOST_IDENTITY | api::SSH_AUTHORIZATION);
                if protected
                    && (caller.uid != 0
                        || !namespace.is_trusted_state_path(path)
                        || anchor.is_some()
                        || options.create_mode.is_some()
                        || options.truncate)
                {
                    return Err(FsError::PermissionDenied);
                }
                if path == api::SSH_AUTHORIZATION && options.write {
                    return Err(FsError::PermissionDenied);
                }
                let requested_path = path;
                #[cfg(feature = "vfs-c2e-candidate")]
                if private && !protected {
                    use sunlight_ipc::vfs_rpc::file_transport as api;
                    let mut root_path = [0; 1];
                    if namespace.handle_path(self.root, &mut root_path) != Ok(1)
                        || root_path != *b"/"
                    {
                        return Err(FsError::PermissionDenied);
                    }
                    let parent =
                        namespace.resolve_existing("/", api::PRIVATE_DIRECTORY, &caller)?;
                    if parent.metadata.mount_id != namespace.metadata_handle(self.root)?.mount_id
                        || parent.metadata.native.file_type != FileType::Directory
                        || parent.metadata.native.uid != 0
                        || parent.metadata.native.gid != 0
                        || parent.metadata.native.mode & 0o022 != 0
                        || parent.metadata.capabilities
                            != sunlight_fs::vfs::BackendCapabilities::TMPFS
                    {
                        return Err(FsError::PermissionDenied);
                    }
                    if api::private_temp(path) && options.write && options.exclusive {
                        let mut staging = alloc::string::String::new();
                        staging
                            .try_reserve_exact(path.len())
                            .map_err(|_| FsError::NoMemory)?;
                        staging.push_str(path);
                        let handle = namespace.create_private_file_exclusive(
                            path,
                            caller.uid,
                            caller.gid,
                            api::PRIVATE_MODE,
                        )?;
                        return Ok(crate::open::File::new(Arc::clone(fs), handle).staging(staging));
                    }
                }
                #[cfg(feature = "vfs-c2e-candidate")]
                let runtime_stage = if path == sunlight_ipc::storage::runtime_resource::STAGE
                    && options.create_mode.is_some()
                    && options.exclusive
                    && options.write
                    && namespace.handle_path(self.root, &mut [0; 1]) == Ok(1)
                {
                    let mut name = alloc::string::String::new();
                    name.try_reserve_exact(path.len())
                        .map_err(|_| FsError::NoMemory)?;
                    name.push_str(path);
                    Some(name)
                } else {
                    None
                };
                let handle = namespace.open_file_guarded_beneath(
                    self.root,
                    cwd,
                    path,
                    caller,
                    options,
                    |path| {
                        if timed || path.eq_ignore_ascii_case(api::TIMED_CONFIG) {
                            return if timed && path == api::TIMED_CONFIG {
                                Ok(())
                            } else {
                                Err(FsError::PermissionDenied)
                            };
                        }
                        if wiseowl_state_path(path)
                            && (!memorydb || caller.uid != 0 || path != requested_path)
                        {
                            return Err(FsError::PermissionDenied);
                        }
                        if protected
                            || path.eq_ignore_ascii_case(api::HOST_IDENTITY)
                            || path.eq_ignore_ascii_case(api::SSH_AUTHORIZATION)
                        {
                            return if protected && path == requested_path {
                                Ok(())
                            } else {
                                Err(FsError::PermissionDenied)
                            };
                        }
                        if path.split('/').nth(1) == Some("state")
                            && path
                                .split('/')
                                .nth(2)
                                .is_some_and(|part| part.eq_ignore_ascii_case("sunlight-kv"))
                            && !(trusted_kv && state_log(path))
                        {
                            return Err(FsError::PermissionDenied);
                        }
                        if trusted_kv && !(state_log(path) || session_log(path)) {
                            return Err(FsError::PermissionDenied);
                        }
                        if (session_log(path) && !trusted_kv)
                            || (!cfg!(feature = "vfs-persistent-kv")
                                && path == api::KV_SESSION_LOGS[1])
                        {
                            return Err(FsError::PermissionDenied);
                        }
                        if cfg!(feature = "vfs-c2e-candidate")
                            && sunlight_ipc::vfs_rpc::file_transport::private_child(path)
                            && !private
                        {
                            return Err(FsError::PermissionDenied);
                        }
                        Ok(())
                    },
                    |fs, path| {
                        use sunlight_fs::FsOperation;
                        if timed && path == api::TIMED_CONFIG && fs.is_trusted_state_path(path) {
                            return Ok(());
                        }
                        if wiseowl_state_path(path) {
                            return wiseowl_state_access(fs, path, memorydb && caller.uid == 0);
                        }
                        if protected && fs.is_trusted_state_path(path) {
                            return Ok(());
                        }
                        if trusted_kv
                            && (session_log(path)
                                || (state_log(path) && fs.is_trusted_state_path(path)))
                        {
                            return Ok(());
                        }
                        if fs.is_protected_boot_path(path) {
                            return authorize_write(fs, path, caller, FsOperation::Write, false)
                                .map_err(|_| FsError::PermissionDenied);
                        }
                        authorize_write(fs, path, caller, FsOperation::Create, storage_admin)
                    },
                )?;
                let snapshot = if executable {
                    let result = (|| {
                        let stat = namespace.fstat_handle(handle)?;
                        if stat.mode & 0o111 == 0
                            || !sunlight_fs::check_permission(
                                &stat,
                                &caller,
                                sunlight_fs::PermCheck::Execute,
                            )
                        {
                            return Err(FsError::PermissionDenied);
                        }
                        let mut snapshot =
                            crate::open::Snapshot::allocate(stat.size, &self.executable_slot)?;
                        // The snapshot is local to VFS. Read under the namespace lock
                        // in one pass so FAT follows the cluster chain only once.
                        let bytes = snapshot.as_mut_slice();
                        if namespace.read(handle, 0, bytes)? != bytes.len() {
                            return Err(FsError::Io);
                        }
                        Ok((snapshot, stat))
                    })();
                    match result {
                        Ok(snapshot) => Some(snapshot),
                        Err(error) => {
                            namespace.close(handle)?;
                            return Err(error);
                        }
                    }
                } else {
                    None
                };
                let file = crate::open::File::new(Arc::clone(fs), handle);
                #[cfg(feature = "vfs-c2e-candidate")]
                let file = match runtime_stage {
                    Some(path) => file.staging(path),
                    None => file,
                };
                Ok(match snapshot {
                    Some((bytes, stat)) => file.executable(bytes, stat),
                    None => file,
                })
            }
            Backend::Isolated(_) => Err(FsError::Unsupported),
        }
    }
}

fn wiseowl_state_path(path: &str) -> bool {
    sunlight_ipc::vfs_rpc::file_transport::wiseowl_state_owner(path).is_some()
}

fn wiseowl_state_access<D: BlockDevice>(
    fs: &Vfs<D>,
    path: &str,
    authenticated: bool,
) -> Result<(), FsError> {
    if authenticated
        && wiseowl_state_path(path)
        && fs.is_trusted_state_path(path)
        && path
            .split('/')
            .skip(1)
            .all(|part| !matches!(part, "" | "." | ".."))
    {
        Ok(())
    } else {
        Err(FsError::PermissionDenied)
    }
}

#[cfg(any(feature = "vfs-c1e2-test", feature = "vfs-c2e-candidate"))]
fn authorize_transfer<D: BlockDevice>(
    fs: &mut Vfs<D>,
    path: &str,
    caller: sunlight_fs::Credential,
    op: sunlight_fs::FsOperation,
    storage_admin: bool,
) -> Result<(), FsError> {
    use sunlight_ipc::vfs_rpc::file_transport as api;
    if api::private_child(path)
        || api::kv_session_path(path)
        || wiseowl_state_path(path)
        || fs.is_trusted_state_path(path)
        || path.eq_ignore_ascii_case(api::SSH_AUTHORIZATION)
    {
        return Err(FsError::PermissionDenied);
    }
    if fs.is_protected_boot_path(path) {
        return Err(FsError::ReadOnlyFilesystem);
    }
    authorize_write(fs, path, caller, op, storage_admin)
}

fn authorize_write<D: BlockDevice>(
    fs: &mut Vfs<D>,
    path: &str,
    caller: sunlight_fs::Credential,
    op: sunlight_fs::FsOperation,
    storage_admin: bool,
) -> Result<(), FsError> {
    #[cfg(feature = "vfs-consent")]
    if sunlight_ipc::vfs_consent::protected(path) {
        return Err(FsError::PermissionDenied);
    }
    // A configured but absent Applications volume must never receive a
    // successful, transient installation into its empty tmpfs mountpoint.
    if (path == "/Applications" || path.starts_with("/Applications/"))
        && !fs.is_runtime_path(path)
        && fs.stat("/.app-seed").is_ok()
    {
        return Err(FsError::ReadOnlyFilesystem);
    }
    if let Some(uid) = fs.private_user_data_owner(path) {
        return if uid == caller.uid {
            Ok(())
        } else {
            Err(FsError::PermissionDenied)
        };
    }
    let mut name = "";
    if caller.uid != 0 {
        if let Some((component, _)) = path
            .strip_prefix("/home/")
            .and_then(|rest| rest.split_once('/'))
        {
            let home = &path[.."/home/".len() + component.len()];
            let stat = fs.stat(home)?;
            if stat.file_type == FileType::Directory && stat.uid == caller.uid {
                name = component;
            }
        }
    }
    let decision = sunlight_fs::can_write(
        sunlight_fs::Actor::User {
            uid: caller.uid,
            name,
        },
        path,
        op,
        None,
        false,
    );
    if decision.allowed
        || (storage_admin
            && (fs.is_runtime_path(path)
                || path == "/Applications"
                || path.starts_with("/Applications/")))
    {
        Ok(())
    } else {
        Err(decision.error.unwrap_or(FsError::PermissionDenied))
    }
}

impl<D: BlockDevice> DirectoryPair<D> {
    /// Observe the retained objects under one backend lock, without pathname
    /// relookup. IDs are backend-local diagnostics, never wire lease identities.
    pub fn metadata(&self) -> Result<[(u64, FileStat); 2], FsError> {
        match &self.filesystem {
            Backend::Isolated(fs) => {
                let mut fs = fs.lock();
                let mut observe = |handle| {
                    let id = fs.handle_object_id(handle)?.ok_or(FsError::Unsupported)?;
                    Ok((id, fs.fstat_handle(handle)?))
                };
                Ok([observe(self.root)?, observe(self.directory)?])
            }
            Backend::Mounted(fs) => {
                let mut fs = fs.lock();
                let mut observe = |handle| {
                    let id = fs.handle_object_id(handle)?.ok_or(FsError::Unsupported)?;
                    Ok((id, fs.fstat_handle(handle)?))
                };
                Ok([observe(self.root)?, observe(self.directory)?])
            }
        }
    }
}

impl<D: BlockDevice> Drop for DirectoryPair<D> {
    fn drop(&mut self) {
        match &self.filesystem {
            Backend::Isolated(fs) => {
                let mut fs = fs.lock();
                fs.close(self.directory)
                    .expect("private directory handle remains owned");
                fs.close(self.root)
                    .expect("private root handle remains owned");
            }
            Backend::Mounted(fs) => {
                let mut fs = fs.lock();
                fs.close(self.directory)
                    .expect("private directory handle remains owned");
                fs.close(self.root)
                    .expect("private root handle remains owned");
            }
        }
    }
}

fn pin_pair(
    fs: &mut Tmpfs,
    root: &str,
    directory: &str,
) -> Result<(FileHandle, FileHandle), FsError> {
    let root = open_directory(fs, root)?;
    match open_directory(fs, directory) {
        Ok(directory) => Ok((root, directory)),
        Err(error) => {
            fs.close(root).expect("private root handle remains owned");
            Err(error)
        }
    }
}

fn open_directory(fs: &mut Tmpfs, path: &str) -> Result<FileHandle, FsError> {
    if fs.stat(path)?.file_type != FileType::Directory {
        return Err(FsError::NotDir);
    }
    fs.open(path)
}

fn open_mounted_directory<D: BlockDevice>(
    fs: &mut Vfs<D>,
    path: &str,
) -> Result<FileHandle, FsError> {
    if fs.stat(path)?.file_type != FileType::Directory {
        return Err(FsError::NotDir);
    }
    fs.open(path)
}

fn canonical(path: &str) -> Result<(), FsError> {
    if !path.starts_with('/')
        || path.contains('\0')
        || (path != "/"
            && path
                .split('/')
                .skip(1)
                .any(|part| part.is_empty() || part == "." || part == ".."))
    {
        return Err(FsError::InvalidPath);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

pub mod attachment;
