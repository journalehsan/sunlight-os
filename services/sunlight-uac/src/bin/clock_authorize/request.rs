use alloc::vec::Vec;
use sunlight_ipc::{IpcMsg, TimeMsg};
use sunlight_uac::{
    accounts::parse_snapshot,
    auth::{AuthError, AuthSuccess},
};
use zeroize::Zeroizing;

#[cfg(test)]
use crate as sunlight_uac;

const ADMINISTRATOR: (u32, u32) = (0, 0);

pub(super) enum CredentialTarget {
    Administrator,
    ForcedSync,
}

pub(super) fn error(code: u64) -> IpcMsg {
    IpcMsg::with_label(TimeMsg::ERROR).word(0, code)
}

pub(super) fn handle_request(
    msg: &IpcMsg,
    caller: Option<(u32, u32, bool)>,
    authenticate: impl FnOnce(CredentialTarget) -> bool,
    dispatch: impl FnOnce(IpcMsg) -> IpcMsg,
) -> IpcMsg {
    let Some((uid, gid, terminal)) = caller else {
        return error(TimeMsg::ERR_PERMISSION);
    };
    let operation = msg.words[0];
    let value = msg.words[1];
    let (target, prompt) = match operation {
        TimeMsg::SET_AUTOMATIC if msg.word_count >= 2 && value <= 1 => (
            CredentialTarget::Administrator,
            administrator_prompt(uid, gid),
        ),
        TimeMsg::SET_MANUAL_UTC if (1..=253402300799).contains(&value) => (
            CredentialTarget::Administrator,
            administrator_prompt(uid, gid),
        ),
        TimeMsg::SYNC_NTP if value == TimeMsg::SYNC_FLAG_FORCE => {
            (CredentialTarget::ForcedSync, TimeMsg::NEED_ADMIN)
        }
        _ => return error(TimeMsg::ERR_PERMISSION),
    };
    if !terminal {
        return error(TimeMsg::ERR_FRONTEND);
    }
    if msg.cap_count == 0 {
        return error(prompt);
    }
    if !authenticate(target) {
        return error(TimeMsg::ERR_AUTH);
    }
    dispatch(IpcMsg::with_label(operation).word(0, value))
}

fn administrator_prompt(uid: u32, gid: u32) -> u64 {
    if (uid, gid) == ADMINISTRATOR {
        TimeMsg::NEED_CALLER
    } else {
        TimeMsg::NEED_ADMIN
    }
}

pub(super) fn verify_account(
    target: CredentialTarget,
    password: &[u8],
    read: impl Fn(&[u8]) -> Option<Vec<u8>>,
    verify: impl FnOnce(&[u8], &[u8], &[u8], &[u8]) -> Result<AuthSuccess, AuthError>,
) -> bool {
    let (Some(passwd), Some(groups)) = (read(b"/etc/passwd"), read(b"/etc/group")) else {
        return false;
    };
    let Ok(snapshot) = parse_snapshot(&passwd, &groups) else {
        return false;
    };
    let Some(account) = snapshot.users().iter().find(|user| match target {
        CredentialTarget::Administrator => (user.uid, user.gid) == ADMINISTRATOR,
        CredentialTarget::ForcedSync => user.uid == 0,
    }) else {
        return false;
    };
    let Some(shadow) = read(b"/etc/shadow").map(Zeroizing::new) else {
        return false;
    };
    let expected = match target {
        CredentialTarget::Administrator => ADMINISTRATOR,
        CredentialTarget::ForcedSync => (account.uid, account.gid),
    };
    verify(&passwd, &shadow, account.login().as_bytes(), password)
        .is_ok_and(|verified| (verified.uid, verified.gid) == expected)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
