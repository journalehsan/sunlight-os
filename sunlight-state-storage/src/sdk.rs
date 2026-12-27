//! Scoped host SDK for State Storage.
//!
//! This adapter keeps the data path on the existing `StateStore` contract. It
//! does not authenticate a service by name: production callers must obtain a
//! `Caller` from the authenticated transport (`SO_PEERCRED` on the host or the
//! kernel-stamped service identity on SunlightOS) before constructing a state
//! handle.

use crate::host::{Caller, StateStore, StoreError};
use crate::protocol::{FileValue, Request, Response};

#[derive(Clone)]
pub struct ServiceState {
    store: StateStore,
    caller: Caller,
}

impl ServiceState {
    pub fn acquire(store: &StateStore, caller: Caller) -> Result<Self, StoreError> {
        if matches!(caller, Caller::Unknown) {
            return Err(StoreError::PermissionDenied);
        }
        Ok(Self {
            store: store.clone(),
            caller,
        })
    }

    pub fn open_or_create(&self, name: &str) -> Result<StateFile, StoreError> {
        match self.read(name) {
            Ok(value) => Ok(StateFile {
                state: self.clone(),
                name: name.to_owned(),
                revision: value.revision,
            }),
            Err(StoreError::NotFound) => {
                let response = self.request(Request::Create {
                    name: name.to_owned(),
                    bytes: Vec::new(),
                })?;
                let Response::Ok { revision } = response else {
                    return Err(StoreError::StorageUnavailable(
                        "invalid create response".into(),
                    ));
                };
                Ok(StateFile {
                    state: self.clone(),
                    name: name.to_owned(),
                    revision,
                })
            }
            Err(error) => Err(error),
        }
    }

    pub fn atomic_write(&self, name: &str, bytes: &[u8]) -> Result<u64, StoreError> {
        match self.request(Request::Create {
            name: name.to_owned(),
            bytes: bytes.to_vec(),
        }) {
            Ok(Response::Ok { revision }) => Ok(revision),
            Err(StoreError::AlreadyExists) => {
                let mut current = self.open_or_create(name)?;
                current.replace(bytes)
            }
            Ok(_) => Err(StoreError::StorageUnavailable(
                "invalid create response".into(),
            )),
            Err(error) => Err(error),
        }
    }

    pub fn read(&self, name: &str) -> Result<FileValue, StoreError> {
        match self.request(Request::Read {
            name: name.to_owned(),
        })? {
            Response::Value(value) => Ok(value),
            _ => Err(StoreError::StorageUnavailable(
                "invalid read response".into(),
            )),
        }
    }

    fn request(&self, request: Request) -> Result<Response, StoreError> {
        self.store.request(&self.caller, request)
    }
}

#[derive(Clone)]
pub struct StateFile {
    state: ServiceState,
    name: String,
    revision: u64,
}

impl StateFile {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn read(&self) -> Result<FileValue, StoreError> {
        self.state.read(&self.name)
    }

    pub fn replace(&mut self, bytes: &[u8]) -> Result<u64, StoreError> {
        let response = self.state.request(Request::Replace {
            name: self.name.clone(),
            bytes: bytes.to_vec(),
            expected_revision: self.revision,
        })?;
        let Response::Ok { revision } = response else {
            return Err(StoreError::StorageUnavailable(
                "invalid replace response".into(),
            ));
        };
        self.revision = revision;
        Ok(revision)
    }

    pub fn append(&mut self, bytes: &[u8]) -> Result<u64, StoreError> {
        let response = self.state.request(Request::Append {
            name: self.name.clone(),
            bytes: bytes.to_vec(),
        })?;
        let Response::Ok { revision } = response else {
            return Err(StoreError::StorageUnavailable(
                "invalid append response".into(),
            ));
        };
        self.revision = revision;
        Ok(revision)
    }

    pub fn delete(self) -> Result<u64, StoreError> {
        let response = self.state.request(Request::Delete {
            name: self.name,
            expected_revision: self.revision,
        })?;
        let Response::Ok { revision } = response else {
            return Err(StoreError::StorageUnavailable(
                "invalid delete response".into(),
            ));
        };
        Ok(revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{HostConfig, ALLOWED_SERVICE};

    #[test]
    fn scoped_sdk_preserves_revision_and_authorization() {
        let root = tempfile::tempdir().unwrap().keep();
        let store = StateStore::open(HostConfig::for_tests(root)).unwrap();
        assert!(ServiceState::acquire(&store, Caller::Unknown).is_err());
        let state = ServiceState::acquire(&store, Caller::registered(ALLOWED_SERVICE)).unwrap();
        let mut file = state.open_or_create("settings.toml").unwrap();
        assert_eq!(file.replace(b"one").unwrap(), 2);
        assert_eq!(file.append(b" two").unwrap(), 3);
        assert_eq!(file.read().unwrap().bytes, b"one two");
        assert_eq!(file.delete().unwrap(), 4);
    }
}
