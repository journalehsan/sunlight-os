//! Development-only explicit filesystem consent, version 1.

use crate::{raw_syscall, IpcMsg, SunlightSyscall};

pub const REQUEST: u64 = 0xC230;
pub const STATUS: u64 = 0xC231;
pub const CANCEL: u64 = 0xC232;
pub const COMMIT: u64 = 0xC233;
pub const REVIEW: u64 = 0xC234;
pub const DECIDE: u64 = 0xC235;
pub const SNAPSHOT: u64 = 0xC236;
pub const APPLY: u64 = 0xC237;
pub const DETAILS: u64 = 0xC238;
pub const RESULT: u64 = 0xC239;
pub const VFS_REPLY: u64 = 0xC23A;
pub const GUI_REQUEST: u64 = 0xC23B;
pub const GUI_NEXT: u64 = 0xC23C;
pub const GUI_ACCOUNT: u64 = 0xC23D;
pub const GUI_IDENTITY: u64 = 0xC23E;
pub const GUI_DECIDE: u64 = 0xC23F;
pub const GUI_RETIRE: u64 = 0xC240;
pub const GUI_AUTH: u64 = 0xC241;
pub const GUI_DESKTOP_SHORTCUT: u64 = 0xC242;
pub const GUI_CAN_COPY: u64 = 1 << 12;

pub fn graphical_review(label: u64) -> bool {
    (GUI_NEXT..=GUI_AUTH).contains(&label)
}

pub const APP_NAME: &str = "SunlightOS filesystem consent fixture";
pub const APP_EXECUTABLE: &str = "/bin/runas";
pub const VERIFIED_PUBLISHER: Option<&str> = None;
pub const DIRECTORY: &str = "/run/uac-vfs-03";
pub const LIFETIME_MS: u64 = 60_000;
pub const AUTHORIZED_MS: u64 = 15_000;

pub fn protected(path: &str) -> bool {
    path == DIRECTORY
        || path
            .strip_prefix(DIRECTORY)
            .is_some_and(|rest| rest.starts_with('/'))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u64)]
pub enum Action {
    Create = 1,
    Replace = 2,
    Mkdir = 3,
}

impl Action {
    pub fn description(self) -> &'static str {
        match self {
            Self::Create => "Create file (create and write)",
            Self::Replace => "Replace file contents (replace and write)",
            Self::Mkdir => "Create directory (mkdir)",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Operation {
    pub action: Action,
    pub leaf: u8,
    len: u8,
    value: u64,
}

impl Operation {
    pub fn new(action: Action, leaf: u8, data: &[u8]) -> Option<Self> {
        if !leaf.is_ascii_lowercase()
            || data.len() > 8
            || (action == Action::Mkdir && !data.is_empty())
        {
            return None;
        }
        let mut value = [0; 8];
        value[..data.len()].copy_from_slice(data);
        Some(Self {
            action,
            leaf,
            len: data.len() as u8,
            value: u64::from_le_bytes(value),
        })
    }

    pub fn decode(spec: u64, value: u64) -> Option<Self> {
        if spec >> 16 != 0 {
            return None;
        }
        let action = match (spec >> 8) & 0xf {
            1 => Action::Create,
            2 => Action::Replace,
            3 => Action::Mkdir,
            _ => return None,
        };
        let bytes = value.to_le_bytes();
        let operation = Self::new(action, spec as u8, bytes.get(..(spec >> 12) as usize)?)?;
        (operation.value == value).then_some(operation)
    }

    pub fn spec(self) -> u64 {
        u64::from(self.leaf) | ((self.action as u64) << 8) | (u64::from(self.len) << 12)
    }

    pub fn value(self) -> u64 {
        self.value
    }

    pub fn contents(&self) -> ([u8; 8], usize) {
        (self.value.to_le_bytes(), usize::from(self.len))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u64)]
pub enum Decision {
    Cancel = 0,
    SaveOrdinary = 1,
    AuthorizeOnce = 2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u64)]
pub enum Outcome {
    Denied = 0,
    Pending = 1,
    Approved = 2,
    Completed = 3,
    Cancelled = 4,
    SaveOrdinary = 5,
    Busy = 6,
    Stale = 7,
    Unavailable = 8,
}

impl Outcome {
    pub fn reply(self) -> IpcMsg {
        IpcMsg::with_label(RESULT).word(0, self as u64)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u64)]
pub enum Peer {
    Requester = 0,
    Inspect = 1,
    Reviewer = 2,
    Relay = 3,
    GraphicalReviewer = 4,
    InspectDisplay = 5,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[repr(C)]
pub struct Identity {
    pub pid: u64,
    pub incarnation: u64,
    pub image_generation: u64,
    pub uid: u64,
    pub gid: u64,
    pub session: u64,
    pub epoch: u64,
    pub revision: u64,
    pub observer_incarnation: u64,
}

pub fn peer(kind: Peer, pid: u64) -> Option<Identity> {
    let mut identity = Identity::default();
    let (status, _) = unsafe {
        raw_syscall(
            SunlightSyscall::VfsConsentPeer,
            kind as u64,
            pid,
            (&mut identity as *mut Identity) as u64,
            0,
            0,
            0,
            0,
        )
    };
    (status == 0 && identity.incarnation != 0).then_some(identity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operation_wire_accepts_only_canonical_bounded_values() {
        let operation = Operation::new(Action::Replace, b'a', b"sample").unwrap();
        assert_eq!(
            Operation::decode(operation.spec(), operation.value()),
            Some(operation)
        );
        assert_eq!(
            Operation::decode(operation.spec(), operation.value() | (1 << 56)),
            None
        );
        assert_eq!(
            Operation::decode(operation.spec() | (1 << 16), operation.value()),
            None
        );
        assert_eq!(Operation::new(Action::Mkdir, b'a', b"sample"), None);
        assert_eq!(Operation::new(Action::Create, b'/', b""), None);
        assert_eq!(Operation::new(Action::Create, b'a', b"123456789"), None);
        assert!(protected("/run/uac-vfs-03/a"));
        assert!(!protected("/run/uac-vfs-030/a"));
    }
}
