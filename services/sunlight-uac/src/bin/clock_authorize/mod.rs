use sunlight_ipc::{ipc_call_timeout, nameserver_lookup_timeout, IpcMsg, TimeMsg};

enum Review {
    Deny,
    Session,
    Caller,
    Administrator,
}

fn policy(operation: u64, value: u64, uid: u32, gid: u32) -> Review {
    match operation {
        TimeMsg::SET_AUTOMATIC if value <= 1 => Review::Session,
        TimeMsg::SET_MANUAL_UTC if (1..=253402300799).contains(&value) => {
            if (uid, gid) == (0, 0) {
                Review::Caller
            } else {
                Review::Administrator
            }
        }
        TimeMsg::SYNC_NTP if value == TimeMsg::SYNC_FLAG_FORCE => Review::Administrator,
        _ => Review::Deny,
    }
}

fn error(code: u64) -> IpcMsg {
    IpcMsg::with_label(TimeMsg::ERROR).word(0, code)
}

pub(super) fn handle(msg: &IpcMsg) -> IpcMsg {
    let Some((uid, gid, terminal)) = TimeMsg::caller() else {
        return error(TimeMsg::ERR_PERMISSION);
    };
    let operation = msg.words[0];
    let value = msg.words[1];
    match policy(operation, value, uid, gid) {
        Review::Deny => return error(TimeMsg::ERR_PERMISSION),
        Review::Session => {}
        review => {
            if !terminal {
                return error(TimeMsg::ERR_FRONTEND);
            }
            let admin = matches!(review, Review::Administrator);
            if msg.cap_count == 0 {
                return error(if admin { TimeMsg::NEED_ADMIN } else { TimeMsg::NEED_CALLER });
            }
            if !authenticate(msg, if admin { 0 } else { uid }) {
                return error(TimeMsg::ERR_AUTH);
            }
        }
    }
    let Some(endpoint) = nameserver_lookup_timeout("timed", 100) else {
        return error(TimeMsg::ERR_BUSY);
    };
    ipc_call_timeout(endpoint, IpcMsg::with_label(operation).word(0, value), 3000)
        .unwrap_or_else(|_| error(TimeMsg::ERR_BUSY))
}

fn authenticate(msg: &IpcMsg, target: u32) -> bool {
    use sunlight_ipc::accounts::{clear_secret, SECRET_LIMIT};
    use sunlight_uac::{accounts::parse_snapshot, auth::verify_shadow_credentials};
    use zeroize::Zeroizing;
    let length = msg.words[2] as usize;
    if msg.cap_count != 1 || !(1..=SECRET_LIMIT).contains(&length) {
        return false;
    }
    let Ok(shared) = sunlight_ipc::shm_map(msg.caps[0]) else { return false };
    let mut password = Zeroizing::new([0u8; SECRET_LIMIT]);
    unsafe {
        core::ptr::copy_nonoverlapping(shared, password.as_mut_ptr(), length);
        clear_secret(core::slice::from_raw_parts_mut(shared, length));
    }
    let _ = sunlight_ipc::shm_free(msg.caps[0]);
    let read = super::account_service::read;
    let (Ok(passwd), Ok(groups)) = (read(b"/etc/passwd"), read(b"/etc/group")) else { return false };
    let Ok(snapshot) = parse_snapshot(&passwd, &groups) else { return false };
    let Some(account) = snapshot.users().iter().find(|user| user.uid == target) else { return false };
    let Ok(shadow) = read(b"/etc/shadow").map(Zeroizing::new) else { return false };
    verify_shadow_credentials(&passwd, &shadow, account.login().as_bytes(), &password[..length])
        .is_ok_and(|verified| (verified.uid, verified.gid) == (account.uid, account.gid))
}
