//! Versioned request and status types for the SunApp installer boundary.

pub const VERSION: u16 = 1;
pub const MAX_ID_BYTES: usize = 96;
pub const MAX_PATH_BYTES: usize = 256;
pub const MAX_DIGEST_BYTES: usize = 32;
pub const INSTALLER_SERVICE: &str = "sunapp-installer";
pub const REQUEST: u64 = 0xC260;
pub const STATUS: u64 = 0xC261;
pub const CANCEL: u64 = 0xC262;
pub const AUTHORIZE: u64 = 0xC263;
pub const REPLY: u64 = 0xC26F;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scope { User = 1, System = 2 }

impl Scope {
    pub const fn from_raw(value: u8) -> Option<Self> {
        match value { 1 => Some(Self::User), 2 => Some(Self::System), _ => None }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Requested = 1, Validated = 2, Authorized = 3, Staged = 4, Verified = 5,
    Published = 6, Registered = 7, Completed = 8, Failed = 9, Cancelled = 10,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InstallBinding {
    pub operation: u64,
    pub caller_pid: u64,
    pub caller_generation: u64,
    pub session: u64,
    pub session_generation: u64,
    pub transaction: u64,
    pub bundle_digest: [u8; MAX_DIGEST_BYTES],
    pub destination_digest: [u8; MAX_DIGEST_BYTES],
    pub expires_at: u64,
}

impl InstallBinding {
    pub const fn empty() -> Self {
        Self {
            operation: 0,
            caller_pid: 0,
            caller_generation: 0,
            session: 0,
            session_generation: 0,
            transaction: 0,
            bundle_digest: [0; MAX_DIGEST_BYTES],
            destination_digest: [0; MAX_DIGEST_BYTES],
            expires_at: 0,
        }
    }

    pub fn valid_for(&self, request: &InstallRequest, now: u64) -> bool {
        self.operation == 0 && request.reserved == 0 && self.matches_request(request, now)
    }

    pub fn valid_removal(&self, request: &InstallRequest, now: u64, previous: u64) -> bool {
        self.operation == u64::from(REMOVAL) && request.reserved == REMOVAL
            && self.transaction > previous && self.matches_request(request, now)
    }

    pub fn valid_switch(&self, request: &InstallRequest, now: u64, previous: u64) -> bool {
        matches!(request.reserved, UPDATING | ROLLING_BACK)
            && self.operation == u64::from(request.reserved)
            && self.transaction > previous && self.matches_request(request, now)
    }

    fn matches_request(&self, request: &InstallRequest, now: u64) -> bool {
        self.caller_pid != 0
            && self.caller_generation != 0
            && self.caller_pid == request.caller_pid
            && self.caller_generation == request.caller_generation
            && self.session == request.caller_session
            && self.session_generation == request.caller_session_generation
            && self.transaction != 0
            && self.bundle_digest == request.bundle_digest
            && self.destination_digest == request.destination_digest
            && self.bundle_digest.iter().any(|byte| *byte != 0)
            && self.destination_digest.iter().any(|byte| *byte != 0)
            && self.expires_at > now
            && request.valid()
            && Scope::from_raw(request.scope) == Some(Scope::System)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InstallRequest {
    pub version: u16,
    pub scope: u8,
    pub reserved: u8,
    pub caller_pid: u64,
    pub caller_generation: u64,
    pub caller_session: u64,
    pub caller_session_generation: u64,
    pub bundle_id: [u8; MAX_ID_BYTES],
    pub source_path: [u8; MAX_PATH_BYTES],
    pub bundle_digest: [u8; MAX_DIGEST_BYTES],
    pub destination_digest: [u8; MAX_DIGEST_BYTES],
}

impl InstallRequest {
    pub const fn empty() -> Self {
        Self {
            version: VERSION,
            scope: 0,
            reserved: 0,
            caller_pid: 0,
            caller_generation: 0,
            caller_session: 0,
            caller_session_generation: 0,
            bundle_id: [0; MAX_ID_BYTES],
            source_path: [0; MAX_PATH_BYTES],
            bundle_digest: [0; MAX_DIGEST_BYTES],
            destination_digest: [0; MAX_DIGEST_BYTES],
        }
    }
    pub fn valid(&self) -> bool {
        self.version == VERSION && Scope::from_raw(self.scope).is_some()
            && self.caller_pid != 0
            && self.caller_generation != 0
            && self.caller_session != 0
            && self.caller_session_generation != 0
            && text(&self.bundle_id).is_some()
            && text(&self.source_path).is_some()
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InstallStatus {
    pub version: u16,
    pub state: u8,
    pub reserved: u8,
    pub error: u32,
    pub progress_millis: u32,
    pub transaction: u64,
}

impl InstallStatus {
    pub const fn new(state: State, transaction: u64) -> Self {
        Self { version: VERSION, state: state as u8, reserved: 0, error: 0,
            progress_millis: 0, transaction }
    }
    pub fn state(&self) -> Option<State> {
        match self.state {
            1 => Some(State::Requested), 2 => Some(State::Validated),
            3 => Some(State::Authorized), 4 => Some(State::Staged),
            5 => Some(State::Verified), 6 => Some(State::Published),
            7 => Some(State::Registered), 8 => Some(State::Completed),
            9 => Some(State::Failed), 10 => Some(State::Cancelled), _ => None,
        }
    }
}

fn text(bytes: &[u8]) -> Option<&[u8]> {
    let end = bytes.iter().position(|byte| *byte == 0)?;
    (end > 0).then_some(&bytes[..end])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn request_validation_is_fail_closed() {
        let mut request = InstallRequest::empty();
        assert!(!request.valid());
        request.scope = Scope::User as u8;
        request.caller_pid = 11;
        request.caller_generation = 3;
        request.caller_session = 7;
        request.caller_session_generation = 9;
        request.bundle_id[0] = b'x';
        request.source_path[0] = b'/';
        assert!(request.valid());
        request.version += 1;
        assert!(!request.valid());
    }
    #[test]
    fn status_round_trip_preserves_state() {
        let status = InstallStatus::new(State::Published, 42);
        assert_eq!(status.state(), Some(State::Published));
        assert_eq!(status.transaction, 42);
    }

    #[test]
    fn system_binding_expires_and_stays_request_bound() {
        let mut request = InstallRequest::empty();
        request.scope = Scope::System as u8;
        request.caller_pid = 11;
        request.caller_generation = 3;
        request.caller_session = 7;
        request.caller_session_generation = 9;
        request.bundle_id[0] = b'g';
        request.source_path[0] = b'/';
        request.bundle_digest[0] = 1;
        request.destination_digest[0] = 2;
        let mut binding = InstallBinding::empty();
        binding.caller_pid = 11;
        binding.caller_generation = 3;
        binding.session = 7;
        binding.session_generation = 9;
        binding.transaction = 42;
        binding.bundle_digest[0] = 1;
        binding.destination_digest[0] = 2;
        binding.expires_at = 100;
        assert!(binding.valid_for(&request, 99));
        assert!(!binding.valid_removal(&request,99,0));
        let mut removal=request;
        removal.reserved=REMOVAL;
        assert!(!binding.valid_removal(&removal,99,0));
        let mut grant=binding;
        grant.operation=REMOVAL.into();
        assert!(!grant.valid_for(&request,99));
        assert!(grant.valid_removal(&removal,99,41));
        assert!(!grant.valid_removal(&removal,99,42));
        assert!(!grant.valid_removal(&removal,100,41));
        for kind in [UPDATING, ROLLING_BACK] {
            removal.reserved = kind;
            assert!(!grant.valid_switch(&removal,99,41));
            grant.operation = kind.into();
            assert!(grant.valid_switch(&removal,99,41));
            assert!(!grant.valid_switch(&removal,99,42));
            assert!(!grant.valid_removal(&removal,99,41));
            assert!(!grant.valid_for(&removal,99));
            removal.bundle_digest[1] ^= 1;
            assert!(!grant.valid_switch(&removal,99,41));
            removal.bundle_digest[1] ^= 1;
        }
        removal.reserved=REMOVAL;
        grant.operation=REMOVAL.into();
        removal.scope=Scope::User as u8;
        assert!(!grant.valid_removal(&removal,99,41));
        removal.scope=Scope::System as u8;
        removal.bundle_digest[0]^=1;
        assert!(!grant.valid_removal(&removal,99,41));
        assert!(!binding.valid_for(&request, 100));
        request.caller_session = 8;
        assert!(!binding.valid_for(&request, 99));
    }

    #[test]
    fn removal_receipt_rejects_mismatched_caller_and_target() {
        let mut request = InstallRequest::empty();
        request.scope = Scope::System as u8;
        request.reserved = REMOVAL;
        request.caller_pid = 11;
        request.caller_generation = 3;
        request.caller_session = 7;
        request.caller_session_generation = 9;
        request.bundle_id[0] = b'g';
        request.source_path[..13].copy_from_slice(b"/Applications");
        request.bundle_digest[0] = 1;
        request.destination_digest[0] = 2;
        let receipt = InstallBinding {
            operation: REMOVAL.into(),
            caller_pid: request.caller_pid,
            caller_generation: request.caller_generation,
            session: request.caller_session,
            session_generation: request.caller_session_generation,
            transaction: 42,
            bundle_digest: request.bundle_digest,
            destination_digest: request.destination_digest,
            expires_at: 100,
        };
        assert!(receipt.valid_removal(&request, 99, 41));

        let changes: [fn(&mut InstallRequest); 5] = [
            |request| request.caller_pid += 1,
            |request| request.caller_generation += 1,
            |request| request.caller_session += 1,
            |request| request.caller_session_generation += 1,
            |request| request.destination_digest[0] ^= 1,
        ];
        for change in changes {
            let mut mismatched = request;
            change(&mut mismatched);
            assert!(!receipt.valid_removal(&mismatched, 99, 41));
        }
    }
}

pub const REMOVE: u64 = 0xC264;
pub const AUTHORIZE_REMOVE: u64 = 0xC265;
pub const UPDATE: u64 = 0xC266;
pub const ROLLBACK: u64 = 0xC267;
pub const AUTHORIZE_UPDATE: u64 = 0xC268;
pub const AUTHORIZE_ROLLBACK: u64 = 0xC269;
pub const UPDATING: u8 = 2;
pub const ROLLING_BACK: u8 = 3;
pub const REMOVAL: u8 = 1;
pub const BUSY: u64 = 101;
pub const CHANGED: u64 = 102;
pub const CLEANUP_PENDING: u64 = 103;
pub const SYNC_PENDING: u64 = 104;

pub fn valid_id(id: &str) -> bool {
    id.len() <= 80 && id.split('.').all(|part| {
        part.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            && part.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c,b'-'|b'_'))
    })
}

/// Loader-owned directory identity, independent of argv and process names.
pub fn bundle_key(path: &str) -> u64 {
    let path = path.as_bytes();
    let mut hash = 0xcbf29ce484222325u64;
    for (i,&c) in path.iter().enumerate() {
        if c == b'/' && path[..i].ends_with(b".sunapp") {
            return hash.max(1);
        }
        hash = (hash ^ u64::from(c.to_ascii_lowercase())).wrapping_mul(0x100000001b3);
    }
    0
}

pub fn busy(key: u64) -> bool {
    unsafe { super::raw_syscall(super::SunlightSyscall::SunAppBusy,key,0,0,0,0,0,0).0 != 0 }
}
