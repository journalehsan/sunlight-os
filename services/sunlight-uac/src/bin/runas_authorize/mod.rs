use sunlight_ipc::{
    accounts::{self, Error, GrantScope, Operation, SECRET_LIMIT},
    runas::{Command, LOGIN_LIMIT, ORDINARY_MIN},
    CapabilityToken, IpcMsg,
};
use sunlight_uac::{accounts::parse_snapshot, auth::verify_shadow_credentials};
use zeroize::Zeroizing;

pub(super) fn handle(msg: &IpcMsg) -> IpcMsg {
    match authorize(msg) {
        Ok(token) => IpcMsg::with_label(accounts::REPLY).with_cap(0, token),
        Err(error) => IpcMsg::with_label(accounts::ERROR).word(0, error as u64),
    }
}

fn authorize(msg: &IpcMsg) -> Result<CapabilityToken, Error> {
    if msg.cap_count != 1 || msg.word_count != 3 {
        return Err(Error::InvalidInput);
    }
    let command = Command::from_raw(msg.words[0]).ok_or(Error::InvalidInput)?;
    let username_len = usize::try_from(msg.words[1]).map_err(|_| Error::InvalidInput)?;
    let password_len = usize::try_from(msg.words[2]).map_err(|_| Error::InvalidInput)?;
    if !(1..LOGIN_LIMIT).contains(&username_len) || !(1..=SECRET_LIMIT).contains(&password_len) {
        return Err(Error::InvalidInput);
    }
    let mut scope = GrantScope {
        operation: Operation::RunAsCommand,
        target: 0,
        member: 0,
        revision: 0,
        session: 0,
        session_generation: 0,
    };
    accounts::try_broker_grant(msg.badge, scope, None)?;
    let shared = sunlight_ipc::shm_map(msg.caps[0]).map_err(|_| Error::InvalidInput)?;
    let mut request = Zeroizing::new([0; LOGIN_LIMIT + SECRET_LIMIT]);
    unsafe {
        core::ptr::copy_nonoverlapping(shared, request.as_mut_ptr(), request.len());
        accounts::clear_secret(core::slice::from_raw_parts_mut(shared, request.len()));
    }
    let _ = sunlight_ipc::shm_free(msg.caps[0]);
    let username =
        core::str::from_utf8(&request[..username_len]).map_err(|_| Error::InvalidInput)?;
    let passwd = super::account_service::read(b"/etc/passwd")?;
    let groups = super::account_service::read(b"/etc/group")?;
    let snapshot = parse_snapshot(&passwd, &groups)?;
    let admin = snapshot
        .users()
        .iter()
        .find(|user| (user.uid, user.gid) == (0, 0))
        .ok_or(Error::Denied)?;
    let target = snapshot
        .users()
        .iter()
        .find(|user| {
            user.login() == username && user.uid >= ORDINARY_MIN && user.gid >= ORDINARY_MIN
        })
        .ok_or(Error::Denied)?;
    let shadow = Zeroizing::new(super::account_service::read(b"/etc/shadow")?);
    let verified = verify_shadow_credentials(
        &passwd,
        &shadow,
        admin.login().as_bytes(),
        &request[LOGIN_LIMIT..LOGIN_LIMIT + password_len],
    )
    .map_err(|_| Error::IncorrectPassword)?;
    if (verified.uid, verified.gid) != (0, 0) {
        return Err(Error::Denied);
    }
    scope.target = target.uid;
    scope.member = target.gid;
    scope.revision = command as u64;
    accounts::try_broker_grant(msg.badge, scope, None)
}
