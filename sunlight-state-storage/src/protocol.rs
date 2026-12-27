use serde::{Deserialize, Serialize};

use crate::PROTOCOL_VERSION;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Request {
    Read {
        name: String,
    },
    Create {
        name: String,
        bytes: Vec<u8>,
    },
    Append {
        name: String,
        bytes: Vec<u8>,
    },
    Replace {
        name: String,
        bytes: Vec<u8>,
        expected_revision: u64,
    },
    Edit {
        name: String,
        old_text: String,
        new_text: String,
        expected_revision: u64,
    },
    Delete {
        name: String,
        expected_revision: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileValue {
    pub bytes: Vec<u8>,
    pub revision: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Response {
    Ok { revision: u64 },
    Value(FileValue),
    Error { code: ErrorCode, message: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ErrorCode {
    PermissionDenied,
    InvalidInput,
    NotFound,
    AlreadyExists,
    RevisionConflict,
    EditMismatch,
    LimitExceeded,
    StorageUnavailable,
    IoFailure,
    ProtocolMismatch,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Frame {
    pub version: u16,
    pub request: Request,
}

impl Frame {
    pub fn new(request: Request) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            request,
        }
    }
}
