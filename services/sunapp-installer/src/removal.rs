use sunlight_ipc::{self as ipc, sunapp_install::*, IpcMsg};

fn fail(code: u64) -> IpcMsg {
    IpcMsg::with_label(REPLY)
        .word(0, State::Failed as u64)
        .word(1, code)
}

pub fn handle(msg: &IpcMsg) -> IpcMsg {
    let Some(caller) = ipc::installer_caller_credentials(msg.badge) else {
        return fail(1);
    };
    if caller.session_id == 0
        || caller.session_generation == 0
        || msg.cap_count != 1
        || msg.word_count != 4
        || msg.words[0] != u64::from(VERSION)
        || !matches!(msg.words[1], 1 | 2)
        || !(1..=80).contains(&msg.words[2])
        || msg.words[3] > 128
        || msg.words[3] == 0
    {
        return fail(2);
    }
    let len = msg.words[2] as usize;
    let tail = msg.words[3] as usize;
    let size = 64 + len + tail;
    let Ok((ptr, capacity)) = ipc::shm_map_sized(msg.caps[0]) else {
        return fail(5);
    };
    let mut bytes = [0; 64 + 80 + 128];
    if capacity >= size {
        unsafe {
            core::ptr::copy_nonoverlapping(ptr, bytes.as_mut_ptr(), size);
        }
    }
    let _ = ipc::shm_free(msg.caps[0]);
    let Ok(id) = core::str::from_utf8(&bytes[64..64 + len]) else {
        return fail(2);
    };
    if capacity < size || !valid_id(id) {
        return fail(2);
    }
    if msg.words[1] == 1 {
        // Defer only for VFS lookups. Keep the system chain synchronous for UAC.
        let Ok(token) = ipc::ipc_defer_reply() else {
            return fail(5);
        };
        let reply = match sunlight_libc::sunapp_remove::user_key(
            caller.uid,
            id,
            &bytes[64 + len..size],
            &bytes[32..64],
        ) {
            Some(key) => {
                if busy(key) {
                    fail(BUSY)
                } else {
                    IpcMsg::with_label(REPLY).word(0, State::Validated as u64)
                }
            }
            _ => fail(CHANGED),
        };
        let _ = ipc::ipc_complete_deferred_reply(token, reply);
        return IpcMsg::with_label(0);
    }
    let mut request = InstallRequest::empty();
    request.scope = Scope::System as u8;
    let (operation,label) = match msg.label {
        UPDATE => (UPDATING,AUTHORIZE_UPDATE),
        ROLLBACK => (ROLLING_BACK,AUTHORIZE_ROLLBACK),
        REMOVE => (REMOVAL,AUTHORIZE_REMOVE),
        _ => return fail(2),
    };
    request.reserved = operation;
    request.caller_pid = caller.pid;
    request.caller_generation = caller.generation;
    request.caller_session = caller.session_id;
    request.caller_session_generation = caller.session_generation;
    request.bundle_id[..len].copy_from_slice(id.as_bytes());
    request.source_path[..13].copy_from_slice(b"/Applications");
    request.bundle_digest.copy_from_slice(&bytes[..32]);
    request.destination_digest.copy_from_slice(&bytes[32..64]);
    let mut secret = [0; 128];
    secret[..tail].copy_from_slice(&bytes[64 + len..size]);
    bytes.fill(0);
    super::authorize(request, secret, tail, label, fail)
}
