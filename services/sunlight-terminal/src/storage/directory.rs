//! Native Sunlight VFS has no symlink objects. Each operation uses the
//! caller's credentials. Never enable this adapter on a link-following VFS.
use super::*;
use alloc::rc::Rc;
use chronos_core::{
    DirectoryBackend, DirectoryEntry, DosDrive, DosError, DriveAccess, ATTR_ARCHIVE,
    ATTR_DIRECTORY, ATTR_READ_ONLY,
};
use DosError::AccessDenied as Denied;

struct File(fs::Fd);
impl Drop for File {
    fn drop(&mut self) {
        let _ = fs::close(self.0);
    }
}

#[derive(Debug)]
pub(crate) struct Native {
    uid: u64,
    root: String,
}

pub(crate) fn owned(stat: fs::Stat, uid: u64, kind: u8) -> bool {
    u64::from(stat.uid) == uid && stat.file_type == kind && (kind == fs::FT_DIR || stat.nlinks == 1)
}

fn open(path: &str, uid: u64, kind: u8, flags: u64) -> Result<File, DosError> {
    if fs::getuid() != uid {
        return Err(Denied);
    }
    let directory = if kind == fs::FT_DIR { 0x1_0000 } else { 0 };
    let file = File(
        fs::open_with_flags(
            path.as_bytes(),
            flags | directory | fs::O_NOFOLLOW | fs::O_CLOEXEC,
        )
        .map_err(|_| Denied)?,
    );
    if !owned(fs::fstat(file.0).map_err(|_| Denied)?, uid, kind) {
        return Err(Denied);
    }
    Ok(file)
}

impl Native {
    pub(crate) fn scoped(root: &str) -> Option<Self> {
        let uid = fs::getuid();
        open(root, uid, fs::FT_DIR, 0).ok()?;
        Some(Self {
            uid,
            root: root.into(),
        })
    }
    pub(crate) fn resolve(&self, name: &str) -> Result<String, DosError> {
        if name.split('/').any(|p| matches!(p, "." | "..")) {
            return Err(Denied);
        }
        self.checked_path(name, false)
    }
    fn path(&self, name: &str) -> Result<String, DosError> {
        self.checked_path(name, true)
    }
    fn checked_path(&self, name: &str, dos: bool) -> Result<String, DosError> {
        if self.uid != fs::getuid() {
            return Err(Denied);
        }
        if name.is_empty() {
            return Ok(self.root.clone());
        }
        if name
            .split('/')
            .any(|p| p.is_empty() || (dos && p.starts_with('.')) || p.contains(['\\', ':', '\0']))
        {
            return Err(Denied);
        }
        Ok(format!("{}/{name}", self.root))
    }
    fn parent(&self, path: &str) -> Result<File, DosError> {
        open(
            path.rsplit_once('/').ok_or(Denied)?.0,
            self.uid,
            fs::FT_DIR,
            0,
        )
    }
}

impl DirectoryBackend for Native {
    fn owner(&self) -> u64 {
        self.uid
    }
    fn entries(&self, parent: &str) -> Result<Vec<DirectoryEntry>, DosError> {
        let dir = self.path(parent)?;
        let _dir = open(&dir, self.uid, fs::FT_DIR, 0)?;
        let mut page = [fs::DirEntry::zeroed(); 32];
        let mut out = Vec::new();
        let mut offset = 0;
        loop {
            let n = fs::read_dir_from(dir.as_bytes(), &mut page, offset).map_err(|_| Denied)?;
            if n == 0 {
                return Ok(out);
            }
            offset += n;
            if offset > 512 {
                return Err(Denied);
            }
            for item in &page[..n] {
                let Ok(name) = core::str::from_utf8(item.name_bytes()) else {
                    continue;
                };
                if name.starts_with('.')
                    || name.len() > 12
                    || !name.is_ascii()
                    || name.contains(['/', ':', '\\', '\0'])
                {
                    continue;
                }
                let kind = item.file_type;
                if !matches!(kind, fs::FT_FILE | fs::FT_DIR) {
                    return Err(Denied);
                }
                let info =
                    fs::stat_timed(format!("{dir}/{name}").as_bytes()).map_err(|_| Denied)?;
                if !owned(info.stat, self.uid, kind) {
                    return Err(Denied);
                }
                let mut attributes = if kind == fs::FT_DIR {
                    ATTR_DIRECTORY
                } else {
                    ATTR_ARCHIVE
                };
                if info.stat.mode & 0o200 == 0 {
                    attributes |= ATTR_READ_ONLY;
                }
                out.push(DirectoryEntry {
                    name: String::from(name),
                    attributes,
                    size: info.stat.size.try_into().map_err(|_| Denied)?,
                    modified: DirectoryEntry::dos_timestamp(info.mtime_ns / 1_000_000_000),
                });
            }
        }
    }

    fn read(&self, name: &str, offset: usize, limit: usize) -> Result<Vec<u8>, DosError> {
        let file = open(&self.path(name)?, self.uid, fs::FT_FILE, 0)?;
        let size = fs::fstat(file.0).map_err(|_| Denied)?.size as usize;
        let length = size.saturating_sub(offset).min(limit);
        if length > 1048576 {
            return Err(DosError::InsufficientMemory);
        }
        if length == 0 {
            return Ok(Vec::new());
        }
        if offset != 0 {
            fs::lseek(file.0, offset as i64, 0).map_err(|_| Denied)?;
        }
        let mut out = alloc::vec![0;length];
        let mut used = 0;
        while used < length {
            let n = fs::read(file.0, &mut out[used..]).map_err(|_| Denied)?;
            if n == 0 {
                return Err(Denied);
            }
            used += n;
        }
        Ok(out)
    }
    fn write(&self, name: &str, offset: usize, bytes: &[u8]) -> Result<usize, DosError> {
        if offset.saturating_add(bytes.len()) > 16 * 1024 * 1024 {
            return Err(Denied);
        }
        let file = open(&self.path(name)?, self.uid, fs::FT_FILE, fs::O_WRONLY)?;
        if offset != 0 {
            fs::lseek(file.0, offset as i64, 0).map_err(|_| Denied)?;
        }
        fs::write_all(file.0, bytes)
            .and_then(|_| fs::file_finish(file.0))
            .map_err(|_| Denied)?;
        Ok(bytes.len())
    }
    fn create(&self, name: &str, directory: bool) -> Result<(), DosError> {
        let path = self.path(name)?;
        let _parent = self.parent(&path)?;
        // The guarded staging protocol is RAM-only. Native exclusive
        // creation checks parent authority and vacancy under one VFS lock
        // on both private FAT Home and seeded tmpfs.
        if directory {
            fs::mkdir(path.as_bytes(), 0o700).map_err(|_| Denied)?;
        } else {
            let fd = fs::open_with_flags_mode(
                path.as_bytes(),
                fs::O_CREAT | fs::O_EXCL | fs::O_NOFOLLOW | fs::O_WRONLY | fs::O_CLOEXEC,
                0o600,
            )
            .map_err(|_| Denied)?;
            fs::close(fd).map_err(|_| Denied)?;
        }
        Ok(())
    }
    fn remove(&self, name: &str) -> Result<(), DosError> {
        let path = self.path(name)?;
        let file = open(&path, self.uid, fs::FT_FILE, 0)?;
        match fs::guarded_file_mutation(file.0, path.as_bytes(), None) {
            // Private FAT Home has no guarded transfer objects. VFS
            // authorizes the current name within the UID-private volume.
            Err(fs::Errno::Unsupported) if self.uid != 0 => {
                drop(file);
                fs::unlink(path.as_bytes()).map_err(|_| Denied)
            }
            result => result.map_err(|_| Denied),
        }
    }
    fn rename(&self, name: &str, target: &str) -> Result<(), DosError> {
        let path = self.path(name)?;
        let target = self.path(target)?;
        let file = open(&path, self.uid, fs::FT_FILE, 0)?;
        let parent = self.parent(&target)?;
        match fs::guarded_file_mutation(
            file.0,
            path.as_bytes(),
            Some((parent.0, target.as_bytes())),
        ) {
            Err(fs::Errno::Unsupported) if self.uid != 0 => {
                drop(file);
                fs::rename_no_replace(path.as_bytes(), target.as_bytes()).map_err(|_| Denied)
            }
            result => result.map_err(|_| Denied),
        }
    }
}

pub(crate) fn ensure(path: &str, uid: u64) -> Option<()> {
    if matches!(fs::stat(path.as_bytes()), Err(fs::Errno::NoEntry)) {
        let _ = fs::mkdir(path.as_bytes(), 0o700);
    }
    owned(fs::stat(path.as_bytes()).ok()?, uid, fs::FT_DIR).then_some(())
}

pub(super) fn configure(session: &mut Session, home: &str, dir: &str, writer: bool) -> Option<()> {
    let uid = fs::getuid();
    let documents = format!("{home}/Documents");
    let shared = format!("{documents}/Chronos/Shared");
    let apps = format!("{dir}/dos");
    for path in [
        &documents,
        &format!("{documents}/Chronos"),
        &shared,
        &apps,
        &format!("{apps}/APPS"),
        &format!("{apps}/BIN"),
        &format!("{apps}/CONFIG"),
    ] {
        ensure(path, uid)?;
    }
    let access = if writer {
        DriveAccess::ReadWrite
    } else {
        DriveAccess::ReadOnly
    };
    for (letter, root) in [(DosDrive::D, apps), (DosDrive::S, shared)] {
        session
            .mount_directory(letter, access, Rc::new(Native { uid, root }))
            .ok()?;
    }
    let config = format!("{dir}/home.map");
    if matches!(fs::stat(config.as_bytes()), Err(fs::Errno::NoEntry)) {
        return Some(());
    }
    let file = open(&config, uid, fs::FT_FILE, 0).ok()?;
    let stat = fs::fstat(file.0).ok()?;
    if stat.mode & 0o022 != 0 || stat.size > 72 {
        return None;
    }
    let mut buf = [0; 72];
    let n = fs::read(file.0, &mut buf).ok()?;
    if n as u64 != stat.size {
        return None;
    }
    let (mode, leaf) = core::str::from_utf8(&buf[..n])
        .ok()?
        .trim_end()
        .split_once(' ')?;
    if leaf.is_empty()
        || leaf.eq_ignore_ascii_case("chronos")
        || !leaf
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return None;
    }
    let access = match mode {
        "ro" => DriveAccess::ReadOnly,
        "rw" => access,
        _ => return None,
    };
    session
        .mount_directory(
            DosDrive::H,
            access,
            Rc::new(Native {
                uid,
                root: format!("{documents}/{leaf}"),
            }),
        )
        .ok()
}
