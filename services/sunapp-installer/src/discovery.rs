//! Read-only catalog on the installer endpoint. No caller-supplied paths.
use core::sync::atomic::{AtomicU64, Ordering};
use sunlight_ipc::{self as ipc, sunapp_catalog as api, IpcMsg};
use sunlight_libc::sunapp_catalog::{self, Catalog, MAX_CATALOG_BYTES};

static PUBLICATIONS: AtomicU64 = AtomicU64::new(1);

pub fn published() {
    PUBLICATIONS.fetch_add(1, Ordering::Relaxed);
}

pub fn query(message: &IpcMsg) -> IpcMsg {
    let denied = IpcMsg::with_label(api::REPLY).word(0, 1);
    let Some(caller) = ipc::installer_caller_credentials(message.badge) else {
        return denied;
    };
    if caller.session_id == 0
        || caller.session_generation == 0
        || message.word_count != 3
        || message.words[0] != u64::from(api::VERSION)
        || message.cap_count != 1
        || !matches!(message.words[1], 1 | 2 | 4)
    {
        return denied;
    }
    let Ok((ptr, capacity)) = ipc::shm_map_sized(message.caps[0]) else {
        return denied;
    };
    let reply = sunapp_catalog::with_snapshot(u64::from(caller.uid), |entries| {
        if entries.is_empty() {
            if let Err(error) = sunlight_libc::file_ops::read_directory(
                "/Applications",
                sunapp_catalog::MAX_APPLICATIONS,
            ) {
                ipc::debug_log("[SUNAPP-INSTALLER] catalog directory unavailable");
                ipc::debug_log(error);
                return None;
            }
        }
        let mut bytes = alloc::vec![0; MAX_CATALOG_BYTES];
        let seed = PUBLICATIONS.load(Ordering::Relaxed);
        let len = sunapp_catalog::write_json(
            &Catalog {
                generation: seed,
                entries,
            },
            &mut bytes,
        )
        .ok()?;
        let generation = ipc::name_to_u64(core::str::from_utf8(&bytes[..len]).ok()?);
        let entries = if message.words[1] == api::Operation::Query as u64 {
            core::slice::from_ref(
                entries
                    .iter()
                    .find(|e| ipc::name_to_u64(e.id) == message.words[2])?,
            )
        } else {
            entries
        };
        let len = if message.words[1] == api::Operation::Generation as u64 {
            0
        } else {
            sunapp_catalog::write_json(
                &Catalog {
                    generation,
                    entries,
                },
                &mut bytes,
            )
            .ok()?
        };
        if len > capacity {
            return None;
        }
        // Only copy initialized bytes to the size-checked caller mapping.
        unsafe { core::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, len) };
        Some(
            IpcMsg::with_label(api::REPLY)
                .word(0, 0)
                .word(1, generation)
                .word(2, len as u64),
        )
    });
    let _ = ipc::shm_free(message.caps[0]);
    reply.flatten().unwrap_or(denied)
}
