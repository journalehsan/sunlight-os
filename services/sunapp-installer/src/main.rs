#![no_std]
#![no_main]

extern crate alloc;

use sunlight_ipc::sunapp_catalog as catalog;
mod discovery;
mod removal;

use core::fmt::Write;
use heapless::String;
use sunlight_ipc::sunapp_install::{
    InstallRequest, State, AUTHORIZE, INSTALLER_SERVICE, REPLY, REQUEST,
};
use sunlight_ipc::{
    debug_log, endpoint_create, ipc_call_timeout, ipc_recv, ipc_reply_and_wait,
    nameserver_lookup_timeout, nameserver_register, shm_free, IpcMsg,
};

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    debug_log("[SUNAPP-INSTALLER] panic");
    let _ = info;
    loop {}
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    let endpoint = endpoint_create();
    nameserver_register(INSTALLER_SERVICE, endpoint);
    if nameserver_register(catalog::ENDPOINT, endpoint) {
        debug_log("[SUNAPP-INSTALLER] catalog registered");
    }
    debug_log("[SUNAPP-INSTALLER] registered");
    let mut message = ipc_recv(endpoint);
    loop {
        if message.label == catalog::REQUEST {
            // Authenticate against the live call before deferral. Ordinary VFS
            // continuations cannot run while an IPC reply target is occupied.
            let caller = sunlight_ipc::installer_caller_credentials(message.badge);
            if let Some(caller) = caller.filter(|c| c.session_id != 0 && c.session_generation != 0)
            {
                if let Ok(token) = sunlight_ipc::ipc_defer_reply() {
                    let reply = discovery::query(&message, caller.uid);
                    let _ = sunlight_ipc::ipc_complete_deferred_reply(token, reply);
                    message = ipc_recv(endpoint);
                    continue;
                }
            }
        }
        if matches!(message.label, sunlight_ipc::sunapp_install::REMOVE | sunlight_ipc::sunapp_install::UPDATE | sunlight_ipc::sunapp_install::ROLLBACK) {
            let reply = removal::handle(&message);
            message = if reply.label == 0 {
                ipc_recv(endpoint)
            } else {
                ipc_reply_and_wait(endpoint, reply)
            };
            continue;
        }
        let reply = handle(&message);
        message = ipc_reply_and_wait(endpoint, reply);
    }
}

const PASSWORD_MAX: usize = 128;
const SOURCE_MAX: usize = 256;
const PAYLOAD_MAX: usize = SOURCE_MAX + PASSWORD_MAX;

fn handle(message: &IpcMsg) -> IpcMsg {
    match message.label {
        REQUEST => install(message),
        catalog::REQUEST => IpcMsg::with_label(catalog::REPLY).word(0, 1),
        _ => IpcMsg::with_label(REPLY)
            .word(0, State::Failed as u64)
            .word(1, 6),
    }
}

fn install(message: &IpcMsg) -> IpcMsg {
    let fail = |code: u64| {
        let mut line = String::<96>::new();
        let _ = write!(
            &mut line,
            "[SUNAPP-INSTALLER] denied code={} badge={}",
            code, message.badge
        );
        debug_log(&line);
        IpcMsg::with_label(REPLY)
            .word(0, State::Failed as u64)
            .word(1, code)
    };
    if message.cap_count != 1 || message.word_count < 2 {
        return fail(2);
    }
    let source_len = message.words[0] as usize;
    let password_len = message.words[1] as usize;
    if source_len == 0
        || source_len >= SOURCE_MAX
        || password_len == 0
        || password_len > PASSWORD_MAX
        || source_len + password_len > PAYLOAD_MAX
    {
        return fail(2);
    }
    let Ok((ptr, capacity)) = sunlight_ipc::shm_map_sized(message.caps[0]) else {
        return fail(5);
    };
    if capacity < source_len + password_len {
        let _ = shm_free(message.caps[0]);
        return fail(2);
    }
    let mut snapshot = [0; PAYLOAD_MAX];
    let bytes = &mut snapshot[..source_len + password_len];
    unsafe {
        core::ptr::copy_nonoverlapping(ptr, bytes.as_mut_ptr(), bytes.len());
    }
    let source = match core::str::from_utf8(&bytes[..source_len]) {
        Ok(value) if value.starts_with('/') => value,
        _ => {
            let _ = shm_free(message.caps[0]);
            return fail(2);
        }
    };
    let mut password_copy = [0u8; PASSWORD_MAX];
    password_copy[..password_len].copy_from_slice(&bytes[source_len..source_len + password_len]);
    let mut request = InstallRequest::empty();
    request.scope = 2;
    let Some(caller) = sunlight_ipc::installer_caller_credentials(message.badge) else {
        let _ = shm_free(message.caps[0]);
        return fail(1);
    };
    request.caller_pid = caller.pid;
    request.caller_generation = caller.generation;
    request.caller_session = caller.session_id;
    request.caller_session_generation = caller.session_generation;
    if request.caller_pid == 0
        || request.caller_generation == 0
        || request.caller_session == 0
        || request.caller_session_generation == 0
    {
        let _ = shm_free(message.caps[0]);
        return fail(1);
    }
    if source.len() >= request.source_path.len() {
        let _ = shm_free(message.caps[0]);
        return fail(2);
    }
    request.source_path[..source.len()].copy_from_slice(source.as_bytes());
    let bundle = match source.rsplit('/').next() {
        Some(value) if value.ends_with(".sunapp") && value.len() > 7 => value,
        _ => {
            let _ = shm_free(message.caps[0]);
            return fail(2);
        }
    };
    if bundle.len() >= request.bundle_id.len() {
        let _ = shm_free(message.caps[0]);
        return fail(2);
    }
    request.bundle_id[..bundle.len()].copy_from_slice(bundle.as_bytes());
    request.bundle_digest = digest(source.as_bytes());
    let mut destination = String::<256>::new();
    if destination.push_str("/Applications/").is_err() || destination.push_str(bundle).is_err() {
        let _ = shm_free(message.caps[0]);
        return fail(2);
    }
    request.destination_digest = digest(destination.as_bytes());
    let _ = shm_free(message.caps[0]);

    authorize(request, password_copy, password_len, AUTHORIZE, fail)
}

fn authorize(
    request: InstallRequest,
    mut password_copy: [u8; PASSWORD_MAX],
    password_len: usize,
    label: u64,
    fail: impl Fn(u64) -> IpcMsg,
) -> IpcMsg {
    let Ok((payload, token)) =
        sunlight_ipc::shm_create(core::mem::size_of::<InstallRequest>() + PASSWORD_MAX, 0)
    else {
        return fail(5);
    };
    unsafe {
        core::ptr::write_unaligned(payload.cast::<InstallRequest>(), request);
        core::ptr::copy_nonoverlapping(
            password_copy.as_ptr(),
            payload.add(core::mem::size_of::<InstallRequest>()),
            password_len,
        );
    }
    password_copy.fill(0);
    let Some(uac) = nameserver_lookup_timeout("uac", 500) else {
        let _ = sunlight_ipc::shm_free(token);
        return fail(5);
    };
    let transaction = sunlight_ipc::monotonic_millis();
    let reply = ipc_call_timeout(
        uac,
        IpcMsg::with_label(label)
            .word(0, password_len as u64)
            .word(1, transaction)
            .with_cap(0, token),
        // UAC waits up to 120 seconds for an authorized SM publication.
        135_000,
    );
    let _ = sunlight_ipc::shm_free(token);
    match reply {
        Ok(reply) if reply.label == REPLY && reply.words[0] == State::Completed as u64 => {
            discovery::published();
            debug_log("[SUNAPP-INSTALLER] system transaction complete");
            reply
        }
        Ok(reply) => reply,
        Err(_) => fail(5),
    }
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut state = 0xcbf29ce484222325u64;
    for (index, byte) in bytes.iter().enumerate() {
        state ^= u64::from(*byte).wrapping_add(index as u64);
        state = state.wrapping_mul(0x100000001b3);
        let offset = (index & 3) * 8;
        out[offset..offset + 8].copy_from_slice(&state.to_le_bytes());
    }
    out
}
