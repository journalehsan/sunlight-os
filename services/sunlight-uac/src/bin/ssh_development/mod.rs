use sunlight_ipc::{accounts::*, IpcMsg};
use sunlight_uac::{
    auth::{AUTH_PASSWD_PATH, AUTH_SHADOW_PATH},
    ssh_authorization::{authorize, login_field, SLOT_BYTES},
};
use zeroize::Zeroizing;

pub(super) fn check(msg: &IpcMsg) -> IpcMsg {
    match lookup(msg) {
        Some((uid, gid)) if msg.word_count == 1 && msg.words[0] == SSH_SHELL_OPEN => {
            let proof = unsafe {
                sunlight_libc::sys::syscall3(
                    sunlight_libc::sys::SYS_MINT_AUTH_SESSION_GRANT,
                    msg.badge,
                    uid.into(),
                    gid.into(),
                )
            };
            if proof == u64::MAX {
                return IpcMsg::with_label(ERROR);
            }
            IpcMsg::with_label(SSH_KEY_OK)
                .word(0, uid.into())
                .word(1, gid.into())
                .with_cap(0, sunlight_ipc::CapabilityToken(proof))
        }
        Some((uid, gid)) if msg.word_count == 1 => {
            let Some(endpoint) = sunlight_ipc::nameserver_lookup_timeout("pty", TIMEOUT_MS) else {
                sunlight_ipc::debug_log("[SSH2C] broker unavailable");
                return IpcMsg::with_label(ERROR);
            };
            let request = IpcMsg::with_label(SSH_ARM)
                .word(0, msg.badge)
                .word(1, uid.into())
                .word(2, gid.into());
            let Ok(grant) = sunlight_ipc::ipc_call_timeout(endpoint, request, TIMEOUT_MS) else {
                sunlight_ipc::debug_log("[SSH2C] grant transport failure");
                return IpcMsg::with_label(ERROR);
            };
            if grant.label != REPLY || grant.word_count != 1 || grant.words[0] == 0 {
                sunlight_ipc::debug_log("[SSH2C] grant refused");
                return IpcMsg::with_label(ERROR);
            }
            IpcMsg::with_label(SSH_KEY_OK)
                .word(0, uid.into())
                .word(1, gid.into())
                .word(2, grant.words[0])
        }
        Some((uid, gid)) => IpcMsg::with_label(SSH_KEY_OK)
            .word(0, uid.into())
            .word(1, gid.into()),
        None => IpcMsg::with_label(ERROR),
    }
}

fn lookup(msg: &IpcMsg) -> Option<(u32, u32)> {
    use sunlight_ipc::vfs_rpc::file_transport::SSH_AUTHORIZATION;
    if !(msg.word_count == 0
        || (msg.word_count == 1 && matches!(msg.words[0], SSH_ARM | SSH_SHELL_OPEN)))
        || msg.cap_count != 1
    {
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
