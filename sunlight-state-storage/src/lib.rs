//! Local persistent state with explicit service namespaces and revisioned files.

#![cfg_attr(all(feature = "sunlightos", not(feature = "host")), no_std)]

// Host builds need the std prelude even when a dependency enables the native adapter.

#[cfg(feature = "host")]
pub mod host;
#[cfg(feature = "sunlightos")]
pub mod native;
#[cfg(feature = "host")]
pub mod protocol;
#[cfg(feature = "host")]
pub mod sdk;

#[cfg(feature = "host")]
pub use host::{Caller, HostConfig, StateStore, StoreError, ALLOWED_SERVICE};

pub const SERVICE_NAME: &str = "sunlight-state-storage.v1";
pub const PROTOCOL_VERSION: u16 = 1;
pub const MAX_OBJECT_BYTES: usize = 1024 * 1024;
pub const MAX_REQUEST_BYTES: usize = MAX_OBJECT_BYTES + 4096;
pub const MAX_NAMESPACE_BYTES: usize = 128;
pub const MAX_NAME_BYTES: usize = 256;
pub const MAX_NAMESPACE_STORAGE_BYTES: u64 = 16 * 1024 * 1024;
