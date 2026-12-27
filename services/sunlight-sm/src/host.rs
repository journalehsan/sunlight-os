//! Host-first Secret Manager service.
//!
//! The host adapter is deliberately separate from the native block/file broker in
//! `main.rs`. It authenticates Unix peers with `SO_PEERCRED`, stores only one
//! encrypted, revisioned record per wallet through `sunlight-state-storage`, and
//! fails closed when either transport is unavailable.

use std::borrow::ToOwned;
use std::collections::{BTreeMap, HashMap};
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::string::String;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use std::vec::Vec;
use std::{format, vec};

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sunlight_state_storage::protocol::{
    FileValue, Frame, Request as StateRequest, Response as StateResponse,
};
use zeroize::{Zeroize, Zeroizing};

pub const SERVICE_NAME: &str = "sunlight-sm.v1";
pub const FORMAT_VERSION: u16 = 1;
pub const MAX_WALLET_NAME: usize = 96;
pub const MAX_ENTRY_NAME: usize = 128;
pub const MAX_USERNAME_BYTES: usize = 4096;
pub const MAX_SECRET_BYTES: usize = 64 * 1024;
pub const MAX_ENTRIES: usize = 256;
pub const MAX_RECORD_BYTES: usize = 256 * 1024;
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(300);
const MAGIC: &[u8; 8] = b"SUNWAL01";
const SALT_BYTES: usize = 16;
const NONCE_BYTES: usize = 24;
const HEADER_BYTES: usize = 8 + 2 + 4 + 4 + SALT_BYTES + NONCE_BYTES + 4;
const ARGON_MEMORY_KIB: u32 = 19_456;
const ARGON_TIME: u32 = 2;
const ARGON_LANES: u32 = 1;
const KEY_BYTES: usize = 32;
const FAILURE_LIMIT: u32 = 3;
const FAILURE_BACKOFF: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Request {
    Initialize {
        wallet: String,
        passphrase: Vec<u8>,
    },
    Unlock {
        wallet: String,
        passphrase: Vec<u8>,
    },
    Lock {
        wallet: String,
    },
    Status {
        wallet: String,
    },
    Put {
        wallet: String,
        entry: String,
        username: Vec<u8>,
        secret: Vec<u8>,
        expected_revision: u64,
    },
    Get {
        wallet: String,
        entry: String,
    },
    Delete {
        wallet: String,
        entry: String,
        expected_revision: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Response {
    Initialized {
        revision: u64,
    },
    Unlocked {
        revision: u64,
    },
    Locked,
    Status {
        state: WalletState,
        revision: u64,
    },
    EntryWritten {
        revision: u64,
    },
    Entry {
        username: Vec<u8>,
        secret: Vec<u8>,
        revision: u64,
    },
    EntryDeleted {
        revision: u64,
    },
    Error {
        code: ErrorCode,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum WalletState {
    Locked,
    Unlocked,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ErrorCode {
    PermissionDenied,
    InvalidInput,
    NotFound,
    AlreadyExists,
    Locked,
    AuthenticationFailed,
    RateLimited,
    RevisionConflict,
    CorruptRecord,
    StorageUnavailable,
    LimitExceeded,
    ProtocolError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VaultData {
    entries: BTreeMap<String, VaultEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct VaultEntry {
    username: Vec<u8>,
    secret: Vec<u8>,
}

#[derive(Debug, Clone, Copy)]
struct RecordHeader {
    owner_uid: u32,
    management_uid: u32,
    salt: [u8; SALT_BYTES],
    nonce: [u8; NONCE_BYTES],
}

struct Session {
    key: Zeroizing<[u8; KEY_BYTES]>,
    last_activity: Instant,
    revision: u64,
}

#[derive(Default)]
struct FailureState {
    failures: u32,
    blocked_until: Option<Instant>,
}

struct ServiceState {
    sessions: HashMap<String, Session>,
    failures: HashMap<(u32, String), FailureState>,
}

pub struct ServiceConfig {
    pub socket: PathBuf,
    pub storage_socket: PathBuf,
    pub allowed_uid: u32,
    pub idle_timeout: Duration,
}

impl ServiceConfig {
    pub fn from_env() -> io::Result<Self> {
        Ok(Self {
            socket: required_path("SUNLIGHT_SM_SOCKET")?,
            storage_socket: required_path("SUNLIGHT_SM_STORAGE_SOCKET")?,
            allowed_uid: std::env::var("SUNLIGHT_SM_ALLOWED_UID")
                .map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "SUNLIGHT_SM_ALLOWED_UID is required",
                    )
                })?
                .parse()
                .map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "SUNLIGHT_SM_ALLOWED_UID is invalid",
                    )
                })?,
            idle_timeout: std::env::var("SUNLIGHT_SM_IDLE_SECONDS")
                .ok()
                .and_then(|value| value.parse::<u64>().ok())
                .map(Duration::from_secs)
                .unwrap_or(DEFAULT_IDLE_TIMEOUT),
        })
    }
}

pub fn run_from_env() -> io::Result<()> {
    let config = ServiceConfig::from_env()?;
    run(config)
}

pub fn run(config: ServiceConfig) -> io::Result<()> {
    if let Some(parent) = config.socket.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let _ = std::fs::remove_file(&config.socket);
    let listener = UnixListener::bind(&config.socket)?;
    let state = Arc::new(Mutex::new(ServiceState {
        sessions: HashMap::new(),
        failures: HashMap::new(),
    }));
    for incoming in listener.incoming() {
        let mut stream = incoming?;
        let uid = peer_uid(stream.as_raw_fd()).ok_or_else(|| {
            io::Error::new(io::ErrorKind::PermissionDenied, "SO_PEERCRED unavailable")
        })?;
        if uid != config.allowed_uid {
            let _ = send(
                &mut stream,
                &Response::Error {
                    code: ErrorCode::PermissionDenied,
                },
            );
            continue;
        }
        loop {
            let Some(request) = receive_request(&mut stream)? else {
                break;
            };
            let response = dispatch(&state, &config, uid, request);
            send(&mut stream, &response)?;
        }
    }
    Ok(())
}

fn dispatch(
    state: &Arc<Mutex<ServiceState>>,
    config: &ServiceConfig,
    uid: u32,
    request: Request,
) -> Response {
    if uid != config.allowed_uid {
        return error(ErrorCode::PermissionDenied);
    }
    let mut state = state.lock().expect("secret manager state mutex poisoned");
    expire_idle(&mut state, config.idle_timeout);
    match request {
        Request::Initialize { wallet, passphrase } => {
            initialize(&mut state, config, uid, wallet, passphrase)
        }
        Request::Unlock { wallet, passphrase } => {
            unlock(&mut state, config, uid, wallet, passphrase)
        }
        Request::Lock { wallet } => lock(&mut state, config, uid, wallet),
        Request::Status { wallet } => status(&mut state, config, uid, wallet),
        Request::Put {
            wallet,
            entry,
            username,
            secret,
            expected_revision,
        } => put(
            &mut state,
            config,
            uid,
            wallet,
            entry,
            username,
            secret,
            expected_revision,
        ),
        Request::Get { wallet, entry } => get(&mut state, config, uid, wallet, entry),
        Request::Delete {
            wallet,
            entry,
            expected_revision,
        } => delete(&mut state, config, uid, wallet, entry, expected_revision),
    }
}

fn initialize(
    state: &mut ServiceState,
    config: &ServiceConfig,
    uid: u32,
    wallet: String,
    passphrase: Vec<u8>,
) -> Response {
    if validate_wallet(&wallet).is_err() || passphrase.is_empty() {
        return error(ErrorCode::InvalidInput);
    }
    let passphrase = Zeroizing::new(passphrase);
    let existing = match storage_read(config, &wallet) {
        Ok(value) => Some(value),
        Err(ErrorCode::NotFound) => None,
        Err(code) => return error(code),
    };
    if let Some(value) = existing {
        if let Ok(header) = parse_header(&value.bytes) {
            if header.owner_uid != uid {
                return error(ErrorCode::PermissionDenied);
            }
        }
        return error(ErrorCode::AlreadyExists);
    }
    let mut salt = [0u8; SALT_BYTES];
    let mut nonce = [0u8; NONCE_BYTES];
    if secure_random(&mut salt).is_err() || secure_random(&mut nonce).is_err() {
        return error(ErrorCode::StorageUnavailable);
    }
    let key = match derive_key(&passphrase, &salt) {
        Ok(key) => key,
        Err(code) => return error(code),
    };
    let record = match seal_record(
        uid,
        &wallet,
        &salt,
        &nonce,
        &key,
        VaultData {
            entries: BTreeMap::new(),
        },
    ) {
        Ok(record) => record,
        Err(code) => return error(code),
    };
    match storage_create(config, &wallet, &record) {
        Ok(revision) => {
            state.sessions.remove(&wallet);
            Response::Initialized { revision }
        }
        Err(code) => error(code),
    }
}

fn unlock(
    state: &mut ServiceState,
    config: &ServiceConfig,
    uid: u32,
    wallet: String,
    passphrase: Vec<u8>,
) -> Response {
    if validate_wallet(&wallet).is_err() || passphrase.is_empty() {
        return error(ErrorCode::InvalidInput);
    }
    if rate_limited(state, uid, &wallet) {
        return error(ErrorCode::RateLimited);
    }
    let passphrase = Zeroizing::new(passphrase);
    let value = match storage_read(config, &wallet) {
        Ok(value) => value,
        Err(code) => return error(code),
    };
    let header = match parse_header(&value.bytes) {
        Ok(header) => header,
        Err(code) => return error(code),
    };
    if header.owner_uid != uid || header.management_uid != uid {
        return error(ErrorCode::PermissionDenied);
    }
    let key = match derive_key(&passphrase, &header.salt) {
        Ok(key) => key,
        Err(_) => return failed_unlock(state, uid, wallet),
    };
    if open_record(&wallet, &value.bytes, &key).is_err() {
        return failed_unlock(state, uid, wallet);
    }
    state.failures.remove(&(uid, wallet.clone()));
    state.sessions.insert(
        wallet,
        Session {
            key,
            last_activity: Instant::now(),
            revision: value.revision,
        },
    );
    Response::Unlocked {
        revision: value.revision,
    }
}

fn lock(state: &mut ServiceState, config: &ServiceConfig, uid: u32, wallet: String) -> Response {
    if validate_wallet(&wallet).is_err() {
        return error(ErrorCode::InvalidInput);
    }
    match authorized_header(config, uid, &wallet) {
        Ok(_) => {
            state.sessions.remove(&wallet);
            Response::Locked
        }
        Err(code) => error(code),
    }
}

fn status(state: &mut ServiceState, config: &ServiceConfig, uid: u32, wallet: String) -> Response {
    if validate_wallet(&wallet).is_err() {
        return error(ErrorCode::InvalidInput);
    }
    let value = match authorized_header(config, uid, &wallet) {
        Ok(value) => value,
        Err(code) => return error(code),
    };
    let unlocked = state.sessions.contains_key(&wallet);
    Response::Status {
        state: if unlocked {
            WalletState::Unlocked
        } else {
            WalletState::Locked
        },
        revision: value.revision,
    }
}

fn put(
    state: &mut ServiceState,
    config: &ServiceConfig,
    uid: u32,
    wallet: String,
    entry: String,
    username: Vec<u8>,
    secret: Vec<u8>,
    expected_revision: u64,
) -> Response {
    if validate_wallet(&wallet).is_err()
        || validate_entry(&entry).is_err()
        || username.len() > MAX_USERNAME_BYTES
        || secret.len() > MAX_SECRET_BYTES
    {
        return error(ErrorCode::InvalidInput);
    }
    let (value, key) = match unlocked_record(state, config, uid, &wallet) {
        Ok(result) => result,
        Err(code) => return error(code),
    };
    if value.revision != expected_revision {
        return error(ErrorCode::RevisionConflict);
    }
    let mut data = match open_record(&wallet, &value.bytes, &key) {
        Ok(data) => data,
        Err(code) => return error(code),
    };
    if data.entries.len() >= MAX_ENTRIES && !data.entries.contains_key(&entry) {
        return error(ErrorCode::LimitExceeded);
    }
    data.entries.insert(entry, VaultEntry { username, secret });
    let bytes = match reseal_record(&wallet, &value.bytes, &key, data) {
        Ok(bytes) => bytes,
        Err(code) => return error(code),
    };
    match storage_replace(config, &wallet, &bytes, value.revision) {
        Ok(revision) => {
            if let Some(session) = state.sessions.get_mut(&wallet) {
                session.last_activity = Instant::now();
                session.revision = revision;
            }
            Response::EntryWritten { revision }
        }
        Err(code) => error(code),
    }
}

fn get(
    state: &mut ServiceState,
    config: &ServiceConfig,
    uid: u32,
    wallet: String,
    entry: String,
) -> Response {
    if validate_wallet(&wallet).is_err() || validate_entry(&entry).is_err() {
        return error(ErrorCode::InvalidInput);
    }
    let (value, key) = match unlocked_record(state, config, uid, &wallet) {
        Ok(result) => result,
        Err(code) => return error(code),
    };
    let data = match open_record(&wallet, &value.bytes, &key) {
        Ok(data) => data,
        Err(code) => return error(code),
    };
    let Some(entry) = data.entries.get(&entry) else {
        return error(ErrorCode::NotFound);
    };
    if let Some(session) = state.sessions.get_mut(&wallet) {
        session.last_activity = Instant::now();
        session.revision = value.revision;
    }
    Response::Entry {
        username: entry.username.clone(),
        secret: entry.secret.clone(),
        revision: value.revision,
    }
}

fn delete(
    state: &mut ServiceState,
    config: &ServiceConfig,
    uid: u32,
    wallet: String,
    entry: String,
    expected_revision: u64,
) -> Response {
    if validate_wallet(&wallet).is_err() || validate_entry(&entry).is_err() {
        return error(ErrorCode::InvalidInput);
    }
    let (value, key) = match unlocked_record(state, config, uid, &wallet) {
        Ok(result) => result,
        Err(code) => return error(code),
    };
    if value.revision != expected_revision {
        return error(ErrorCode::RevisionConflict);
    }
    let mut data = match open_record(&wallet, &value.bytes, &key) {
        Ok(data) => data,
        Err(code) => return error(code),
    };
    if data.entries.remove(&entry).is_none() {
        return error(ErrorCode::NotFound);
    }
    let bytes = match reseal_record(&wallet, &value.bytes, &key, data) {
        Ok(bytes) => bytes,
        Err(code) => return error(code),
    };
    match storage_replace(config, &wallet, &bytes, value.revision) {
        Ok(revision) => {
            if let Some(session) = state.sessions.get_mut(&wallet) {
                session.last_activity = Instant::now();
                session.revision = revision;
            }
            Response::EntryDeleted { revision }
        }
        Err(code) => error(code),
    }
}

fn unlocked_record(
    state: &mut ServiceState,
    config: &ServiceConfig,
    uid: u32,
    wallet: &str,
) -> Result<(FileValue, Zeroizing<[u8; KEY_BYTES]>), ErrorCode> {
    let value = authorized_header(config, uid, wallet)?;
    let Some(session) = state.sessions.get_mut(wallet) else {
        return Err(ErrorCode::Locked);
    };
    if session.last_activity.elapsed() >= config.idle_timeout {
        state.sessions.remove(wallet);
        return Err(ErrorCode::Locked);
    }
    session.last_activity = Instant::now();
    Ok((value, Zeroizing::new(*session.key)))
}

fn authorized_header(
    config: &ServiceConfig,
    uid: u32,
    wallet: &str,
) -> Result<FileValue, ErrorCode> {
    let value = storage_read(config, wallet)?;
    let header = parse_header(&value.bytes)?;
    if header.owner_uid != uid || header.management_uid != uid {
        return Err(ErrorCode::PermissionDenied);
    }
    Ok(value)
}

fn expire_idle(state: &mut ServiceState, timeout: Duration) {
    state
        .sessions
        .retain(|_, session| session.last_activity.elapsed() < timeout);
}

fn failed_unlock(state: &mut ServiceState, uid: u32, wallet: String) -> Response {
    let failure = state.failures.entry((uid, wallet)).or_default();
    failure.failures = failure.failures.saturating_add(1);
    if failure.failures >= FAILURE_LIMIT {
        failure.blocked_until = Some(Instant::now() + FAILURE_BACKOFF);
    }
    error(ErrorCode::AuthenticationFailed)
}

fn rate_limited(state: &mut ServiceState, uid: u32, wallet: &str) -> bool {
    let Some(failure) = state.failures.get_mut(&(uid, wallet.to_owned())) else {
        return false;
    };
    if let Some(until) = failure.blocked_until {
        if Instant::now() < until {
            return true;
        }
        failure.blocked_until = None;
    }
    false
}

fn storage_read(config: &ServiceConfig, wallet: &str) -> Result<FileValue, ErrorCode> {
    match storage_request(
        config,
        StateRequest::Read {
            name: storage_name(wallet),
        },
    )? {
        StateResponse::Value(value) => Ok(value),
        StateResponse::Error { code, .. } => Err(map_storage_error(code)),
        _ => Err(ErrorCode::ProtocolError),
    }
}

fn storage_create(config: &ServiceConfig, wallet: &str, bytes: &[u8]) -> Result<u64, ErrorCode> {
    match storage_request(
        config,
        StateRequest::Create {
            name: storage_name(wallet),
            bytes: bytes.to_vec(),
        },
    )? {
        StateResponse::Ok { revision } => Ok(revision),
        StateResponse::Error { code, .. } => Err(map_storage_error(code)),
        _ => Err(ErrorCode::ProtocolError),
    }
}

fn storage_replace(
    config: &ServiceConfig,
    wallet: &str,
    bytes: &[u8],
    expected_revision: u64,
) -> Result<u64, ErrorCode> {
    match storage_request(
        config,
        StateRequest::Replace {
            name: storage_name(wallet),
            bytes: bytes.to_vec(),
            expected_revision,
        },
    )? {
        StateResponse::Ok { revision } => Ok(revision),
        StateResponse::Error { code, .. } => Err(map_storage_error(code)),
        _ => Err(ErrorCode::ProtocolError),
    }
}

fn storage_request(
    config: &ServiceConfig,
    request: StateRequest,
) -> Result<StateResponse, ErrorCode> {
    let mut stream =
        UnixStream::connect(&config.storage_socket).map_err(|_| ErrorCode::StorageUnavailable)?;
    let bytes = bincode::serialize(&Frame::new(request)).map_err(|_| ErrorCode::ProtocolError)?;
    write_frame(&mut stream, &bytes).map_err(|_| ErrorCode::StorageUnavailable)?;
    let response = read_frame(&mut stream).map_err(|_| ErrorCode::StorageUnavailable)?;
    bincode::deserialize(&response).map_err(|_| ErrorCode::ProtocolError)
}

fn map_storage_error(code: sunlight_state_storage::protocol::ErrorCode) -> ErrorCode {
    use sunlight_state_storage::protocol::ErrorCode as StateError;
    match code {
        StateError::PermissionDenied => ErrorCode::PermissionDenied,
        StateError::InvalidInput | StateError::EditMismatch => ErrorCode::InvalidInput,
        StateError::NotFound => ErrorCode::NotFound,
        StateError::AlreadyExists => ErrorCode::AlreadyExists,
        StateError::RevisionConflict => ErrorCode::RevisionConflict,
        StateError::LimitExceeded => ErrorCode::LimitExceeded,
        StateError::StorageUnavailable | StateError::IoFailure => ErrorCode::StorageUnavailable,
        StateError::ProtocolMismatch => ErrorCode::ProtocolError,
    }
}

fn seal_record(
    uid: u32,
    wallet: &str,
    salt: &[u8; SALT_BYTES],
    nonce: &[u8; NONCE_BYTES],
    key: &[u8; KEY_BYTES],
    data: VaultData,
) -> Result<Vec<u8>, ErrorCode> {
    validate_data(&data)?;
    let plaintext =
        Zeroizing::new(bincode::serialize(&data).map_err(|_| ErrorCode::ProtocolError)?);
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| ErrorCode::ProtocolError)?;
    let encrypted = cipher
        .encrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: &plaintext,
                aad: &aad(wallet),
            },
        )
        .map_err(|_| ErrorCode::AuthenticationFailed)?;
    if encrypted.len() > MAX_RECORD_BYTES.saturating_sub(HEADER_BYTES) {
        return Err(ErrorCode::LimitExceeded);
    }
    let mut output = Vec::with_capacity(HEADER_BYTES + encrypted.len());
    output.extend_from_slice(MAGIC);
    output.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    output.extend_from_slice(&uid.to_le_bytes());
    output.extend_from_slice(&uid.to_le_bytes());
    output.extend_from_slice(salt);
    output.extend_from_slice(nonce);
    output.extend_from_slice(&(encrypted.len() as u32).to_le_bytes());
    output.extend_from_slice(&encrypted);
    Ok(output)
}

fn reseal_record(
    wallet: &str,
    record: &[u8],
    key: &[u8; KEY_BYTES],
    data: VaultData,
) -> Result<Vec<u8>, ErrorCode> {
    let header = parse_header(record)?;
    let mut nonce = [0u8; NONCE_BYTES];
    secure_random(&mut nonce)?;
    seal_record(header.owner_uid, wallet, &header.salt, &nonce, key, data)
}

fn open_record(wallet: &str, record: &[u8], key: &[u8; KEY_BYTES]) -> Result<VaultData, ErrorCode> {
    let header = parse_header(record)?;
    let encrypted = &record[HEADER_BYTES..];
    let cipher = XChaCha20Poly1305::new_from_slice(key).map_err(|_| ErrorCode::ProtocolError)?;
    let plaintext = cipher
        .decrypt(
            XNonce::from_slice(&header.nonce),
            Payload {
                msg: encrypted,
                aad: &aad(wallet),
            },
        )
        .map_err(|_| ErrorCode::AuthenticationFailed)?;
    let data: VaultData = bincode::deserialize(&plaintext).map_err(|_| ErrorCode::CorruptRecord)?;
    validate_data(&data)?;
    Ok(data)
}

fn parse_header(record: &[u8]) -> Result<RecordHeader, ErrorCode> {
    if record.len() < HEADER_BYTES || record.len() > MAX_RECORD_BYTES || &record[..8] != MAGIC {
        return Err(ErrorCode::CorruptRecord);
    }
    if u16::from_le_bytes(record[8..10].try_into().unwrap()) != FORMAT_VERSION {
        return Err(ErrorCode::CorruptRecord);
    }
    let owner_uid = u32::from_le_bytes(record[10..14].try_into().unwrap());
    let management_uid = u32::from_le_bytes(record[14..18].try_into().unwrap());
    let salt: [u8; SALT_BYTES] = record[18..34].try_into().unwrap();
    let nonce: [u8; NONCE_BYTES] = record[34..58].try_into().unwrap();
    let ciphertext_len = u32::from_le_bytes(record[58..62].try_into().unwrap()) as usize;
    if ciphertext_len == 0 || ciphertext_len != record.len() - HEADER_BYTES {
        return Err(ErrorCode::CorruptRecord);
    }
    Ok(RecordHeader {
        owner_uid,
        management_uid,
        salt,
        nonce,
    })
}

fn derive_key(
    passphrase: &[u8],
    salt: &[u8; SALT_BYTES],
) -> Result<Zeroizing<[u8; KEY_BYTES]>, ErrorCode> {
    let params = Params::new(ARGON_MEMORY_KIB, ARGON_TIME, ARGON_LANES, Some(KEY_BYTES))
        .map_err(|_| ErrorCode::ProtocolError)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; KEY_BYTES]);
    argon
        .hash_password_into(passphrase, salt, key.as_mut())
        .map_err(|_| ErrorCode::AuthenticationFailed)?;
    Ok(key)
}

fn secure_random(bytes: &mut [u8]) -> Result<(), ErrorCode> {
    getrandom::getrandom(bytes).map_err(|_| ErrorCode::StorageUnavailable)
}

fn validate_data(data: &VaultData) -> Result<(), ErrorCode> {
    if data.entries.len() > MAX_ENTRIES {
        return Err(ErrorCode::LimitExceeded);
    }
    for (name, entry) in &data.entries {
        validate_entry(name)?;
        if entry.username.len() > MAX_USERNAME_BYTES || entry.secret.len() > MAX_SECRET_BYTES {
            return Err(ErrorCode::LimitExceeded);
        }
    }
    Ok(())
}

fn validate_wallet(wallet: &str) -> Result<(), ErrorCode> {
    if wallet.is_empty()
        || wallet.len() > MAX_WALLET_NAME
        || wallet.contains('/')
        || wallet.contains('\0')
    {
        Err(ErrorCode::InvalidInput)
    } else {
        Ok(())
    }
}

fn validate_entry(entry: &str) -> Result<(), ErrorCode> {
    if entry.is_empty()
        || entry.len() > MAX_ENTRY_NAME
        || entry.contains('/')
        || entry.contains('\0')
    {
        Err(ErrorCode::InvalidInput)
    } else {
        Ok(())
    }
}

fn storage_name(wallet: &str) -> String {
    let digest = Sha256::digest(wallet.as_bytes());
    format!("wallet-{}", hex(&digest))
}

fn aad(wallet: &str) -> Vec<u8> {
    let mut aad = b"sunlight-sm:v1:wallet:".to_vec();
    aad.extend_from_slice(wallet.as_bytes());
    aad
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

fn peer_uid(fd: RawFd) -> Option<u32> {
    unsafe {
        let mut cred = libc::ucred {
            pid: 0,
            uid: 0,
            gid: 0,
        };
        let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        if libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            &mut cred as *mut _ as *mut _,
            &mut len,
        ) == 0
        {
            Some(cred.uid)
        } else {
            None
        }
    }
}

fn send(stream: &mut UnixStream, response: &Response) -> io::Result<()> {
    let bytes = bincode::serialize(response)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "encode response"))?;
    write_frame(stream, &bytes)
}

fn receive_request(stream: &mut UnixStream) -> io::Result<Option<Request>> {
    let Some(bytes) = read_frame_optional(stream)? else {
        return Ok(None);
    };
    bincode::deserialize(&bytes)
        .map(Some)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "decode request"))
}

fn write_frame(stream: &mut UnixStream, bytes: &[u8]) -> io::Result<()> {
    if bytes.len() > MAX_RECORD_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "frame too large",
        ));
    }
    stream.write_all(&(bytes.len() as u32).to_le_bytes())?;
    stream.write_all(bytes)
}

fn read_frame(stream: &mut UnixStream) -> io::Result<Vec<u8>> {
    read_frame_optional(stream)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "peer closed"))
}

fn read_frame_optional(stream: &mut UnixStream) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0u8; 4];
    match stream.read_exact(&mut len) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_RECORD_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    let mut bytes = vec![0u8; len];
    stream.read_exact(&mut bytes)?;
    Ok(Some(bytes))
}

fn required_path(name: &str) -> io::Result<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("{name} is required")))
}

fn error(code: ErrorCode) -> Response {
    Response::Error { code }
}

pub struct Client {
    stream: UnixStream,
}

impl Client {
    pub fn connect(path: impl AsRef<Path>) -> io::Result<Self> {
        Ok(Self {
            stream: UnixStream::connect(path)?,
        })
    }

    pub fn request(&mut self, request: Request) -> io::Result<Response> {
        let bytes = bincode::serialize(&request)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "encode request"))?;
        write_frame(&mut self.stream, &bytes)?;
        let bytes = read_frame(&mut self.stream)?;
        bincode::deserialize(&bytes)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "decode response"))
    }
}

impl Drop for ServiceState {
    fn drop(&mut self) {
        for session in self.sessions.values_mut() {
            session.key.zeroize();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use tempfile::tempdir;

    fn config(root: &Path) -> ServiceConfig {
        ServiceConfig {
            socket: root.join("sm.sock"),
            storage_socket: root.join("missing.sock"),
            allowed_uid: 1000,
            idle_timeout: Duration::from_millis(50),
        }
    }

    #[test]
    fn policy_uses_authenticated_uid_and_denies_other_users() {
        let state = Arc::new(Mutex::new(ServiceState {
            sessions: HashMap::new(),
            failures: HashMap::new(),
        }));
        let cfg = config(tempdir().unwrap().path());
        assert!(matches!(
            dispatch(&state, &cfg, 1001, Request::Status { wallet: "w".into() }),
            Response::Error {
                code: ErrorCode::PermissionDenied
            }
        ));
    }

    #[test]
    fn encrypted_record_does_not_contain_plaintext_secret() {
        let mut salt = [0u8; SALT_BYTES];
        let mut nonce = [0u8; NONCE_BYTES];
        secure_random(&mut salt).unwrap();
        secure_random(&mut nonce).unwrap();
        let key = derive_key(b"passphrase", &salt).unwrap();
        let sentinel = b"synthetic-sentinel-secret";
        let mut entries = BTreeMap::new();
        entries.insert(
            "entry".into(),
            VaultEntry {
                username: b"user".to_vec(),
                secret: sentinel.to_vec(),
            },
        );
        let record =
            seal_record(1000, "wallet", &salt, &nonce, &key, VaultData { entries }).unwrap();
        assert!(!record
            .windows(sentinel.len())
            .any(|window| window == sentinel));
        assert_eq!(
            open_record("wallet", &record, &key).unwrap().entries["entry"].secret,
            sentinel
        );
    }

    #[test]
    fn idle_expiry_relocks_session() {
        let mut state = ServiceState {
            sessions: HashMap::new(),
            failures: HashMap::new(),
        };
        state.sessions.insert(
            "w".into(),
            Session {
                key: Zeroizing::new([1; KEY_BYTES]),
                last_activity: Instant::now() - Duration::from_secs(1),
                revision: 1,
            },
        );
        expire_idle(&mut state, Duration::from_millis(1));
        assert!(state.sessions.is_empty());
        thread::yield_now();
    }
}
