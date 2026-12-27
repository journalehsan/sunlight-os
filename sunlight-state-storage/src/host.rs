use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::protocol::{ErrorCode, FileValue, Frame, Request, Response};
use crate::{
    MAX_NAMESPACE_BYTES, MAX_NAMESPACE_STORAGE_BYTES, MAX_NAME_BYTES, MAX_OBJECT_BYTES,
    MAX_REQUEST_BYTES, PROTOCOL_VERSION,
};

pub const ALLOWED_SERVICE: &str = "wiseowl-memorydb";
const MAGIC: &[u8; 8] = b"SUNSTATE";
const FORMAT_VERSION: u16 = 1;
const HEADER_BYTES: usize = 8 + 2 + 1 + 1 + 8 + 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    RegisteredService(String),
    Unknown,
}

impl Caller {
    pub fn registered(service: &str) -> Self {
        Self::RegisteredService(service.to_owned())
    }
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("permission denied")]
    PermissionDenied,
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("not found")]
    NotFound,
    #[error("already exists")]
    AlreadyExists,
    #[error("revision conflict: expected {expected}, current {current}")]
    RevisionConflict { expected: u64, current: u64 },
    #[error("edit mismatch")]
    EditMismatch,
    #[error("limit exceeded: {0}")]
    LimitExceeded(String),
    #[error("storage unavailable: {0}")]
    StorageUnavailable(String),
    #[error("I/O failure: {0}")]
    Io(#[from] io::Error),
    #[error("corrupt object")]
    Corrupt,
}

impl StoreError {
    pub fn code(&self) -> ErrorCode {
        match self {
            Self::PermissionDenied => ErrorCode::PermissionDenied,
            Self::InvalidInput(_) => ErrorCode::InvalidInput,
            Self::NotFound => ErrorCode::NotFound,
            Self::AlreadyExists => ErrorCode::AlreadyExists,
            Self::RevisionConflict { .. } => ErrorCode::RevisionConflict,
            Self::EditMismatch => ErrorCode::EditMismatch,
            Self::LimitExceeded(_) => ErrorCode::LimitExceeded,
            Self::StorageUnavailable(_) => ErrorCode::StorageUnavailable,
            Self::Io(_) | Self::Corrupt => ErrorCode::IoFailure,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HostConfig {
    pub root: PathBuf,
    pub allowed_services: HashSet<String>,
}

impl HostConfig {
    pub fn for_tests(root: impl Into<PathBuf>) -> Self {
        let mut allowed_services = HashSet::new();
        allowed_services.insert(ALLOWED_SERVICE.to_owned());
        Self {
            root: root.into(),
            allowed_services,
        }
    }

    pub fn for_service(root: impl Into<PathBuf>, service: &str) -> Self {
        let mut allowed_services = HashSet::new();
        allowed_services.insert(service.to_owned());
        Self {
            root: root.into(),
            allowed_services,
        }
    }
}

#[derive(Clone)]
pub struct StateStore {
    inner: Arc<Mutex<Inner>>,
}

struct Inner {
    cfg: HostConfig,
}

#[derive(Debug, Clone, Copy)]
struct Object {
    revision: u64,
    deleted: bool,
    bytes_len: u64,
}

impl StateStore {
    pub fn open(cfg: HostConfig) -> Result<Self, StoreError> {
        if cfg.root.exists() {
            let meta = fs::symlink_metadata(&cfg.root)?;
            if !meta.is_dir() || meta.file_type().is_symlink() {
                return Err(StoreError::StorageUnavailable(
                    "root is not a real directory".into(),
                ));
            }
        } else {
            fs::create_dir_all(&cfg.root)?;
        }
        Ok(Self {
            inner: Arc::new(Mutex::new(Inner { cfg })),
        })
    }

    pub fn request(&self, caller: &Caller, request: Request) -> Result<Response, StoreError> {
        let inner = self.inner.lock().expect("state store mutex poisoned");
        let service = match caller {
            Caller::RegisteredService(name) if inner.cfg.allowed_services.contains(name) => {
                name.as_str()
            }
            _ => return Err(StoreError::PermissionDenied),
        };
        match request {
            Request::Read { name } => self
                .read_locked(&inner.cfg, service, &name)
                .map(Response::Value),
            Request::Create { name, bytes } => {
                self.mutate_locked(&inner.cfg, service, &name, |current| {
                    if current.map(|o| !o.deleted).unwrap_or(false) {
                        return Err(StoreError::AlreadyExists);
                    }
                    Ok((bytes, current.map_or(1, |o| o.revision.saturating_add(1))))
                })
            }
            Request::Append { name, bytes } => {
                self.mutate_locked(&inner.cfg, service, &name, |current| {
                    let object = current.filter(|o| !o.deleted).ok_or(StoreError::NotFound)?;
                    let mut old = self.read_bytes(&inner.cfg, service, &name, object)?;
                    old.extend_from_slice(&bytes);
                    Ok((old, object.revision.saturating_add(1)))
                })
            }
            Request::Replace {
                name,
                bytes,
                expected_revision,
            } => self.mutate_locked(&inner.cfg, service, &name, |current| {
                let object = current.filter(|o| !o.deleted).ok_or(StoreError::NotFound)?;
                check_revision(object.revision, expected_revision)?;
                Ok((bytes, object.revision.saturating_add(1)))
            }),
            Request::Edit {
                name,
                old_text,
                new_text,
                expected_revision,
            } => self.mutate_locked(&inner.cfg, service, &name, |current| {
                let object = current.filter(|o| !o.deleted).ok_or(StoreError::NotFound)?;
                check_revision(object.revision, expected_revision)?;
                if old_text.is_empty() {
                    return Err(StoreError::EditMismatch);
                }
                let mut bytes = self.read_bytes(&inner.cfg, service, &name, object)?;
                let text = std::str::from_utf8(&bytes).map_err(|_| StoreError::EditMismatch)?;
                let mut matches = text.match_indices(&old_text);
                let Some((start, _)) = matches.next() else {
                    return Err(StoreError::EditMismatch);
                };
                if matches.next().is_some() {
                    return Err(StoreError::EditMismatch);
                }
                let end = start + old_text.len();
                let mut replacement =
                    Vec::with_capacity(bytes.len() - old_text.len() + new_text.len());
                replacement.extend_from_slice(&bytes[..start]);
                replacement.extend_from_slice(new_text.as_bytes());
                replacement.extend_from_slice(&bytes[end..]);
                bytes.clear();
                Ok((replacement, object.revision.saturating_add(1)))
            }),
            Request::Delete {
                name,
                expected_revision,
            } => {
                let object = self
                    .current_locked(&inner.cfg, service, &name)?
                    .filter(|o| !o.deleted)
                    .ok_or(StoreError::NotFound)?;
                check_revision(object.revision, expected_revision)?;
                self.write_object(
                    &inner.cfg,
                    service,
                    &name,
                    Object {
                        revision: object.revision.saturating_add(1),
                        deleted: true,
                        bytes_len: 0,
                    },
                    &[],
                )?;
                Ok(Response::Ok {
                    revision: object.revision.saturating_add(1),
                })
            }
        }
    }

    fn read_locked(
        &self,
        cfg: &HostConfig,
        service: &str,
        name: &str,
    ) -> Result<FileValue, StoreError> {
        let object = self
            .current_locked(cfg, service, name)?
            .filter(|o| !o.deleted)
            .ok_or(StoreError::NotFound)?;
        Ok(FileValue {
            bytes: self.read_bytes(cfg, service, name, object)?,
            revision: object.revision,
        })
    }

    fn mutate_locked<F>(
        &self,
        cfg: &HostConfig,
        service: &str,
        name: &str,
        f: F,
    ) -> Result<Response, StoreError>
    where
        F: FnOnce(Option<Object>) -> Result<(Vec<u8>, u64), StoreError>,
    {
        validate_name(name)?;
        let current = self.current_locked(cfg, service, name)?;
        let (bytes, revision) = f(current)?;
        if bytes.len() > MAX_OBJECT_BYTES {
            return Err(StoreError::LimitExceeded("object exceeds 1 MiB".into()));
        }
        self.enforce_namespace_limit(cfg, service, name, bytes.len() as u64)?;
        self.write_object(
            cfg,
            service,
            name,
            Object {
                revision,
                deleted: false,
                bytes_len: bytes.len() as u64,
            },
            &bytes,
        )?;
        Ok(Response::Ok { revision })
    }

    fn current_locked(
        &self,
        cfg: &HostConfig,
        service: &str,
        name: &str,
    ) -> Result<Option<Object>, StoreError> {
        validate_name(name)?;
        let path = self.object_path(cfg, service, name)?;
        if !path.exists() {
            return Ok(None);
        }
        let mut file = File::open(path)?;
        read_header(&mut file).map(Some)
    }

    fn read_bytes(
        &self,
        cfg: &HostConfig,
        service: &str,
        name: &str,
        object: Object,
    ) -> Result<Vec<u8>, StoreError> {
        let path = self.object_path(cfg, service, name)?;
        let mut file = File::open(path)?;
        let header = read_header(&mut file)?;
        if header.deleted
            || header.revision != object.revision
            || header.bytes_len as usize > MAX_OBJECT_BYTES
        {
            return Err(StoreError::Corrupt);
        }
        let mut bytes = vec![0; header.bytes_len as usize];
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn write_object(
        &self,
        cfg: &HostConfig,
        service: &str,
        name: &str,
        object: Object,
        bytes: &[u8],
    ) -> Result<(), StoreError> {
        let path = self.object_path(cfg, service, name)?;
        let parent = path
            .parent()
            .ok_or_else(|| StoreError::StorageUnavailable("missing namespace directory".into()))?;
        fs::create_dir_all(parent)?;
        let tmp = parent.join(format!(".tmp-{}-{}", std::process::id(), object.revision));
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        write_header(&mut file, object)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&tmp, &path)?;
        sync_directory(parent)?;
        Ok(())
    }

    fn object_path(
        &self,
        cfg: &HostConfig,
        service: &str,
        name: &str,
    ) -> Result<PathBuf, StoreError> {
        validate_name(name)?;
        if service.len() > MAX_NAMESPACE_BYTES {
            return Err(StoreError::LimitExceeded("namespace too long".into()));
        }
        let objects = cfg.root.join(".objects");
        ensure_directory(&objects)?;
        let namespace = objects.join(hex(service.as_bytes()));
        ensure_directory(&namespace)?;
        let path = namespace.join(hex(name.as_bytes()));
        Ok(path)
    }

    fn enforce_namespace_limit(
        &self,
        cfg: &HostConfig,
        service: &str,
        name: &str,
        new_len: u64,
    ) -> Result<(), StoreError> {
        let dir = self
            .object_path(cfg, service, name)?
            .parent()
            .unwrap()
            .to_path_buf();
        let mut total = 0u64;
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries {
                let entry = entry?;
                let meta = fs::symlink_metadata(entry.path())?;
                if meta.is_file() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
        if total.saturating_add(new_len) > MAX_NAMESPACE_STORAGE_BYTES {
            return Err(StoreError::LimitExceeded("namespace exceeds 16 MiB".into()));
        }
        Ok(())
    }
}

fn check_revision(current: u64, expected: u64) -> Result<(), StoreError> {
    if current == expected {
        Ok(())
    } else {
        Err(StoreError::RevisionConflict { expected, current })
    }
}

fn validate_name(name: &str) -> Result<(), StoreError> {
    if name.is_empty()
        || name.len() > MAX_NAME_BYTES
        || name.starts_with('/')
        || name.contains('\\')
        || name.as_bytes().contains(&0)
    {
        return Err(StoreError::InvalidInput(
            "name must be a relative UTF-8 path".into(),
        ));
    }
    for component in name.split('/') {
        if component.is_empty()
            || component == "."
            || component == ".."
            || component.starts_with('.')
        {
            return Err(StoreError::InvalidInput(
                "empty, dot, and hidden components are reserved".into(),
            ));
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0xf) as usize] as char);
    }
    out
}

fn write_header(file: &mut File, object: Object) -> io::Result<()> {
    file.write_all(MAGIC)?;
    file.write_all(&FORMAT_VERSION.to_le_bytes())?;
    file.write_all(&[u8::from(object.deleted), 0])?;
    file.write_all(&object.revision.to_le_bytes())?;
    file.write_all(&object.bytes_len.to_le_bytes())
}

fn read_header(file: &mut File) -> Result<Object, StoreError> {
    let mut buf = [0u8; HEADER_BYTES];
    file.read_exact(&mut buf)?;
    if &buf[..8] != MAGIC
        || u16::from_le_bytes(buf[8..10].try_into().unwrap()) != FORMAT_VERSION
        || buf[11] != 0
    {
        return Err(StoreError::Corrupt);
    }
    Ok(Object {
        revision: u64::from_le_bytes(buf[12..20].try_into().unwrap()),
        bytes_len: u64::from_le_bytes(buf[20..28].try_into().unwrap()),
        deleted: buf[10] != 0,
    })
}

fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

fn ensure_directory(path: &Path) -> Result<(), StoreError> {
    if !path.exists() {
        fs::create_dir(path)?;
    }
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(StoreError::StorageUnavailable(
            "private state directory is not a real directory".into(),
        ));
    }
    Ok(())
}

pub fn response_for_error(error: StoreError) -> Response {
    Response::Error {
        code: error.code(),
        message: error.to_string(),
    }
}

pub fn decode_request(bytes: &[u8]) -> Result<Frame, StoreError> {
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(StoreError::LimitExceeded("request too large".into()));
    }
    let frame: Frame =
        bincode::deserialize(bytes).map_err(|e| StoreError::InvalidInput(e.to_string()))?;
    if frame.version != PROTOCOL_VERSION {
        return Err(StoreError::InvalidInput(format!(
            "unsupported protocol version {}",
            frame.version
        )));
    }
    Ok(frame)
}

pub fn service_from_peer(
    stream: &std::os::unix::net::UnixStream,
    configured_uid: Option<u32>,
    service: &str,
) -> Caller {
    let uid = unsafe {
        let mut cred = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        if libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut cred as *mut _ as *mut _,
            &mut len,
        ) != 0
        {
            return Caller::Unknown;
        }
        cred.uid
    };
    if configured_uid == Some(uid) {
        Caller::registered(service)
    } else {
        Caller::Unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn store() -> StateStore {
        StateStore::open(HostConfig::for_tests(tempdir().unwrap().keep())).unwrap()
    }
    fn caller() -> Caller {
        Caller::registered(ALLOWED_SERVICE)
    }
    fn req(store: &StateStore, request: Request) -> Response {
        store.request(&caller(), request).unwrap()
    }

    #[test]
    fn full_file_api_and_restart() {
        let dir = tempdir().unwrap().keep();
        let cfg = HostConfig::for_tests(&dir);
        let store = StateStore::open(cfg.clone()).unwrap();
        let created = req(
            &store,
            Request::Create {
                name: "notes/a.txt".into(),
                bytes: b"one two".to_vec(),
            },
        );
        assert_eq!(created, Response::Ok { revision: 1 });
        assert!(matches!(
            store.request(
                &caller(),
                Request::Create {
                    name: "notes/a.txt".into(),
                    bytes: vec![]
                }
            ),
            Err(StoreError::AlreadyExists)
        ));
        assert_eq!(
            req(
                &store,
                Request::Append {
                    name: "notes/a.txt".into(),
                    bytes: b" three".to_vec()
                }
            ),
            Response::Ok { revision: 2 }
        );
        assert_eq!(
            req(
                &store,
                Request::Edit {
                    name: "notes/a.txt".into(),
                    old_text: "two".into(),
                    new_text: "TWO".into(),
                    expected_revision: 2
                }
            ),
            Response::Ok { revision: 3 }
        );
        assert_eq!(
            req(
                &store,
                Request::Read {
                    name: "notes/a.txt".into()
                }
            ),
            Response::Value(FileValue {
                bytes: b"one TWO three".to_vec(),
                revision: 3
            })
        );
        assert_eq!(
            req(
                &store,
                Request::Delete {
                    name: "notes/a.txt".into(),
                    expected_revision: 3
                }
            ),
            Response::Ok { revision: 4 }
        );
        drop(store);
        let restarted = StateStore::open(cfg).unwrap();
        assert!(matches!(
            restarted.request(
                &caller(),
                Request::Read {
                    name: "notes/a.txt".into()
                }
            ),
            Err(StoreError::NotFound)
        ));
        assert_eq!(
            req(
                &restarted,
                Request::Create {
                    name: "notes/a.txt".into(),
                    bytes: b"new".to_vec()
                }
            ),
            Response::Ok { revision: 5 }
        );
        assert!(matches!(
            restarted.request(
                &caller(),
                Request::Replace {
                    name: "notes/a.txt".into(),
                    bytes: vec![],
                    expected_revision: 3
                }
            ),
            Err(StoreError::RevisionConflict { .. })
        ));
    }

    #[test]
    fn denies_unknown_and_invalid_names() {
        let store = store();
        assert!(matches!(
            store.request(&Caller::Unknown, Request::Read { name: "x".into() }),
            Err(StoreError::PermissionDenied)
        ));
        assert!(matches!(
            store.request(
                &Caller::registered("other-service"),
                Request::Read { name: "x".into() }
            ),
            Err(StoreError::PermissionDenied)
        ));
        for name in ["/x", "../x", "a/../x", "a//x", ".meta", "a/.hidden", "a\\b"] {
            assert!(matches!(
                store.request(&caller(), Request::Read { name: name.into() }),
                Err(StoreError::InvalidInput(_))
            ));
        }
    }

    #[test]
    fn unavailable_root_is_typed() {
        let file = tempfile::NamedTempFile::new().unwrap();
        assert!(matches!(
            StateStore::open(HostConfig::for_tests(file.path())),
            Err(StoreError::StorageUnavailable(_))
        ));
    }

    #[test]
    fn edit_mismatch_is_atomic() {
        let store = store();
        req(
            &store,
            Request::Create {
                name: "x".into(),
                bytes: b"abc abc".to_vec(),
            },
        );
        assert!(matches!(
            store.request(
                &caller(),
                Request::Edit {
                    name: "x".into(),
                    old_text: "abc".into(),
                    new_text: "z".into(),
                    expected_revision: 1
                }
            ),
            Err(StoreError::EditMismatch)
        ));
        assert_eq!(
            req(&store, Request::Read { name: "x".into() }),
            Response::Value(FileValue {
                bytes: b"abc abc".to_vec(),
                revision: 1
            })
        );
    }

    #[test]
    fn concurrent_appends_are_serialized() {
        let store = store();
        req(
            &store,
            Request::Create {
                name: "x".into(),
                bytes: vec![],
            },
        );
        let mut threads = Vec::new();
        for _ in 0..8 {
            let s = store.clone();
            threads.push(std::thread::spawn(move || {
                s.request(
                    &caller(),
                    Request::Append {
                        name: "x".into(),
                        bytes: b"x".to_vec(),
                    },
                )
                .unwrap();
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }
        let Response::Value(value) = req(&store, Request::Read { name: "x".into() }) else {
            panic!()
        };
        assert_eq!(value.bytes.len(), 8);
        assert_eq!(value.revision, 9);
    }
}
