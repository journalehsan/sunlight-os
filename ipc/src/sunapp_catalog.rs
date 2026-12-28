//! Versioned application catalog IPC contract. Payloads are snapshots supplied
//! by the authoritative catalog owner; callers do not provide identity paths.

// Request words are version, operation, and ID hash. The service supplies
// the verified session. Replies carry status, generation, and byte length.
pub const REQUEST: u64 = 0x5341_5043_5245_5101;
pub const REPLY: u64 = 0x5341_5043_5245_5001;
pub const VERSION: u16 = 1;
pub const ENDPOINT: &str = "sunlight.application-catalog.v1";
pub const VIRTUAL_PATH: &str = "/run/sunlight/apps/catalog.json";
pub const NOTIFICATION_LABEL: u64 = 0x5341_5050_4341_5441;

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    List = 1,
    Query = 2,
    Icon = 3,
    Generation = 4,
    Subscribe = 5,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    pub version: u16,
    pub operation: u8,
    pub reserved: u8,
    pub session: u64,
    pub id_hash: u64,
}

impl Request {
    pub const fn new(operation: Operation, session: u64, id_hash: u64) -> Self {
        Self {
            version: VERSION,
            operation: operation as u8,
            reserved: 0,
            session,
            id_hash,
        }
    }
    pub fn valid(&self) -> bool {
        self.version == VERSION && self.session != 0 && matches!(self.operation, 1..=5)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Response {
    pub version: u16,
    pub status: u8,
    pub reserved: u8,
    pub generation: u64,
    pub payload_bytes: u32,
}

/// A catalog generation change notification. Consumers must discard only
/// entries whose scope or application id is affected; a zero id hash means
/// that the whole snapshot changed.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Notification {
    pub version: u16,
    pub reserved: u16,
    pub generation: u64,
    pub scope: u8,
    pub reserved_scope: [u8; 7],
    pub id_hash: u64,
}

impl Notification {
    pub const fn all(generation: u64) -> Self {
        Self {
            version: VERSION,
            reserved: 0,
            generation,
            scope: 0,
            reserved_scope: [0; 7],
            id_hash: 0,
        }
    }

    pub fn valid(&self) -> bool {
        self.version == VERSION && self.generation != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn request_is_versioned_and_fail_closed() {
        assert!(!Request::new(Operation::List, 0, 0).valid());
        assert!(Request::new(Operation::List, 1, 0).valid());
    }

    #[test]
    fn notification_is_generation_bound() {
        assert!(Notification::all(4).valid());
        assert!(!Notification::all(0).valid());
    }
}
