//! SunlightOS adapter for the authorized state-storage authority.
//!
//! The native authority is the existing `sunlight-sm` IPC service.  It owns
//! protected namespace provisioning; callers never fall back to direct mkdir
//! when the authority is absent.

use sunlight_ipc::{ipc_call_timeout, nameserver_lookup, shm_alloc, shm_free, IpcMsg, SmMsg};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Unavailable,
    Denied,
    InvalidPath,
    Io,
}

pub fn ensure_namespace(path: &[u8]) -> Result<(), Error> {
    if path.is_empty() || path.len() >= SmMsg::PAGE_CAPACITY {
        return Err(Error::InvalidPath);
    }
    let endpoint = nameserver_lookup("sm").ok_or(Error::Unavailable)?;
    let (ptr, token) = shm_alloc().map_err(|_| Error::Io)?;
    unsafe {
        core::ptr::copy_nonoverlapping(path.as_ptr(), ptr, path.len());
    }
    let result = ipc_call_timeout(
        endpoint,
        IpcMsg::with_label(SmMsg::MKDIR_ALL)
            .word(0, path.len() as u64)
            .word(1, 0)
            .with_cap(0, token),
        250,
    )
    .map_err(|_| Error::Unavailable)
    .and_then(|reply| {
        if reply.label == SmMsg::REPLY_OK {
            Ok(())
        } else {
            match reply.words[0] {
                SmMsg::ERR_DENIED => Err(Error::Denied),
                SmMsg::ERR_INVALID_PATH => Err(Error::InvalidPath),
                _ => Err(Error::Io),
            }
        }
    });
    let _ = shm_free(token);
    result
}
