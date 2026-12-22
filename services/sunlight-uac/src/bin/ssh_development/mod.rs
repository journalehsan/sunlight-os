use sunlight_ipc::{accounts::*, IpcMsg};
use sunlight_uac::{
    auth::{AUTH_PASSWD_PATH, AUTH_SHADOW_PATH},
    ssh_authorization::{authorize, login_field, SLOT_BYTES},
};
use zeroize::Zeroizing;

pub(super) fn check(msg: &IpcMsg) -> IpcMsg {
    match lookup(msg) {
        Some((uid, gid)) => IpcMsg::with_label(SSH_KEY_OK)
            .word(0, uid.into())
            .word(1, gid.into()),
        None => IpcMsg::with_label(ERROR),
    }
}

fn lookup(msg: &IpcMsg) -> Option<(u32, u32)> {
    use sunlight_ipc::vfs_rpc::file_transport::SSH_AUTHORIZATION;
    if msg.word_count != 0 || msg.cap_count != 1 {
        return None;
    }
    let token = msg.caps[0];
    let (address, size) = sunlight_ipc::shm_map_sized(token).ok()?;
    let mut request = [0; SSH_KEY_REQUEST_BYTES];
    if size >= request.len() {
        unsafe { core::ptr::copy_nonoverlapping(address, request.as_mut_ptr(), request.len()) };
    }
    sunlight_ipc::shm_free(token).ok()?;
    let (login, key) = request.split_at(SSH_LOGIN_BYTES);
    let login = login_field(login)?;
    let read = |path: &str| {
        super::account_service::read(path.as_bytes()).map_err(|error| {
            sunlight_ipc::debug_log(match path {
                AUTH_PASSWD_PATH => "[SSH2B-UAC] account file unavailable",
                AUTH_SHADOW_PATH => "[SSH2B-UAC] enabled status unavailable",
                _ => "[SSH2B-UAC] authorization store unavailable",
            });
            error
        })
    };
    let passwd = read(AUTH_PASSWD_PATH).ok()?;
    let shadow = Zeroizing::new(read(AUTH_SHADOW_PATH).ok()?);
    let slot: [u8; SLOT_BYTES] = read(SSH_AUTHORIZATION).ok()?.try_into().ok()?;
    authorize(&passwd, &shadow, &slot, login, key)
}
