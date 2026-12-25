use sunlight_ipc::{ipc_call_timeout, nameserver_lookup_timeout, IpcMsg, TimeMsg};
use sunlight_uac::auth::verify_shadow_credentials;

mod request;
use request::{error, handle_request, verify_account, CredentialTarget};

pub(super) fn handle(msg: &IpcMsg) -> IpcMsg {
    handle_request(
        msg,
        TimeMsg::caller(),
        |target| authenticate(msg, target),
        |request| {
            let Some(endpoint) = nameserver_lookup_timeout("timed", 100) else {
                return error(TimeMsg::ERR_BUSY);
            };
            ipc_call_timeout(endpoint, request, 3000).unwrap_or_else(|_| error(TimeMsg::ERR_BUSY))
        },
    )
}

fn authenticate(msg: &IpcMsg, target: CredentialTarget) -> bool {
    use sunlight_ipc::accounts::{clear_secret, SECRET_LIMIT};
    use zeroize::Zeroizing;
    let length = msg.words[2] as usize;
    if msg.cap_count != 1 || !(1..=SECRET_LIMIT).contains(&length) {
        return false;
    }
    let Ok(shared) = sunlight_ipc::shm_map(msg.caps[0]) else {
        return false;
    };
    let mut password = Zeroizing::new([0u8; SECRET_LIMIT]);
    unsafe {
        core::ptr::copy_nonoverlapping(shared, password.as_mut_ptr(), length);
        clear_secret(core::slice::from_raw_parts_mut(shared, length));
    }
    let _ = sunlight_ipc::shm_free(msg.caps[0]);
    verify_account(
        target,
        &password[..length],
        |path| super::account_service::read(path).ok(),
        verify_shadow_credentials,
    )
}
