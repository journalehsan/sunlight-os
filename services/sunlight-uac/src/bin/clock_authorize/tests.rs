use super::*;
use crate::auth::{hash_password, verify_shadow_credentials};
use alloc::{format, string::String};
use sunlight_ipc::CapabilityToken;

const UTC: u64 = 1_798_186_900;
const REQUESTER: (u32, u32, bool) = (1000, 1000, true);
const ADMIN_CALLER: (u32, u32, bool) = (0, 0, true);
const ADMIN_PASSWORD: &[u8] = b"administrator test password";
const USER_PASSWORD: &[u8] = b"ordinary test password";
const PASSWD: &[u8] = b"root:x:0:0:root:/root:/bin/sh\nuser:x:1000:1000:User:/home/user:/bin/sh\n";

fn shadow() -> String {
    let admin = hash_password(ADMIN_PASSWORD).unwrap();
    let user = hash_password(USER_PASSWORD).unwrap();
    format!("root:{admin}:0:0:99999:7:::\nuser:{user}:0:0:99999:7:::\n")
}

fn request() -> IpcMsg {
    clock_request(TimeMsg::SET_MANUAL_UTC, UTC)
}

fn clock_request(operation: u64, value: u64) -> IpcMsg {
    IpcMsg::with_label(TimeMsg::AUTHORIZE)
        .word(0, operation)
        .word(1, value)
}

fn submit(
    request: IpcMsg,
    caller: (u32, u32, bool),
    passwd: &[u8],
    shadow: &[u8],
    password: &[u8],
    verify: impl FnOnce(&[u8], &[u8], &[u8], &[u8]) -> Result<AuthSuccess, AuthError>,
) -> (IpcMsg, Option<IpcMsg>) {
    let msg = request
        .word(2, password.len() as u64)
        .with_cap(0, CapabilityToken::INVALID);
    let mut dispatched = None;
    let reply = handle_request(
        &msg,
        Some(caller),
        |target| {
            verify_account(
                target,
                password,
                |path| match path {
                    b"/etc/passwd" => Some(passwd.to_vec()),
                    b"/etc/group" => Some(b"root:x:0:\nuser:x:1000:\n".to_vec()),
                    b"/etc/shadow" => Some(shadow.to_vec()),
                    _ => None,
                },
                verify,
            )
        },
        |outgoing| {
            dispatched = Some(outgoing);
            IpcMsg::with_label(TimeMsg::REPLY)
        },
    );
    (reply, dispatched)
}

fn assert_approval(caller: (u32, u32, bool), prompt: u64) {
    assert_request_approval(request(), caller, prompt, shadow().as_bytes());
}

fn assert_request_approval(request: IpcMsg, caller: (u32, u32, bool), prompt: u64, shadow: &[u8]) {
    let reply = handle_request(
        &request,
        Some(caller),
        |_| panic!("prompt request authenticated without credentials"),
        |_| panic!("prompt request dispatched to timed"),
    );
    assert_eq!((reply.label, reply.words[0]), (TimeMsg::ERROR, prompt));

    let (reply, dispatched) = submit(
        request,
        caller,
        PASSWD,
        shadow,
        ADMIN_PASSWORD,
        verify_shadow_credentials,
    );
    assert_eq!(reply.label, TimeMsg::REPLY);
    let outgoing = dispatched.expect("approved request did not dispatch");
    assert_eq!(outgoing.label, request.words[0]);
    assert_eq!(outgoing.words[0], request.words[1]);
    assert_eq!((outgoing.word_count, outgoing.cap_count), (1, 0));
}

fn assert_denied((reply, dispatched): (IpcMsg, Option<IpcMsg>)) {
    assert_eq!(
        (reply.label, reply.words[0]),
        (TimeMsg::ERROR, TimeMsg::ERR_AUTH)
    );
    assert!(dispatched.is_none(), "refused request dispatched to timed");
}

#[test]
fn administrator_reauthenticates() {
    assert_approval(ADMIN_CALLER, TimeMsg::NEED_CALLER);
}

#[test]
fn administrator_approves_ordinary_requester() {
    assert_approval(REQUESTER, TimeMsg::NEED_ADMIN);
}

#[test]
fn uid_zero_with_nonzero_gid_cannot_approve() {
    assert_denied(submit(
        request(),
        REQUESTER,
        b"root:x:0:1000:root:/root:/bin/sh\n",
        shadow().as_bytes(),
        ADMIN_PASSWORD,
        verify_shadow_credentials,
    ));
}

#[test]
fn mismatched_verified_tuple_cannot_approve() {
    assert_denied(submit(
        request(),
        ADMIN_CALLER,
        PASSWD,
        shadow().as_bytes(),
        ADMIN_PASSWORD,
        |passwd, shadow, login, password| {
            let mut verified = verify_shadow_credentials(passwd, shadow, login, password)?;
            verified.gid = 1000;
            Ok(verified)
        },
    ));
}

#[test]
fn ordinary_requester_cannot_approve_with_own_password() {
    assert_denied(submit(
        request(),
        REQUESTER,
        PASSWD,
        shadow().as_bytes(),
        USER_PASSWORD,
        verify_shadow_credentials,
    ));
}

#[test]
fn missing_or_ambiguous_approver_cannot_dispatch() {
    let shadow = shadow();
    for passwd in [
        &b"user:x:1000:1000:User:/home/user:/bin/sh\n"[..],
        &b"root:x:0:0:root:/root:/bin/sh\nother:x:0:0:Other:/root:/bin/sh\n"[..],
    ] {
        assert_denied(submit(
            request(),
            REQUESTER,
            passwd,
            shadow.as_bytes(),
            ADMIN_PASSWORD,
            verify_shadow_credentials,
        ));
    }
}

#[test]
fn both_automatic_approval_paths_forward_the_exact_requested_value() {
    let shadow = shadow();
    for (caller, prompt) in [
        (ADMIN_CALLER, TimeMsg::NEED_CALLER),
        (REQUESTER, TimeMsg::NEED_ADMIN),
    ] {
        for value in [0, 1, 0] {
            assert_request_approval(
                clock_request(TimeMsg::SET_AUTOMATIC, value),
                caller,
                prompt,
                shadow.as_bytes(),
            );
        }
    }
}

#[test]
fn invalid_automatic_values_are_rejected_before_prompt_or_authentication() {
    for msg in [
        IpcMsg::with_label(TimeMsg::AUTHORIZE).word(0, TimeMsg::SET_AUTOMATIC),
        clock_request(TimeMsg::SET_AUTOMATIC, 2),
        clock_request(TimeMsg::SET_AUTOMATIC, u64::MAX).with_cap(0, CapabilityToken::INVALID),
    ] {
        assert_eq!(
            reject_automatic(&msg, Some((REQUESTER.0, REQUESTER.1, false))),
            TimeMsg::ERR_PERMISSION,
        );
    }
}

#[test]
fn cancelled_automatic_prompt_leaves_nothing_to_dispatch() {
    let msg = clock_request(TimeMsg::SET_AUTOMATIC, 0);
    assert_eq!(reject_automatic(&msg, Some(REQUESTER)), TimeMsg::NEED_ADMIN);
    assert_eq!(
        reject_automatic(&msg, Some(ADMIN_CALLER)),
        TimeMsg::NEED_CALLER
    );
}

#[test]
fn automatic_without_active_session_or_trusted_prompt_cannot_dispatch() {
    let msg = clock_request(TimeMsg::SET_AUTOMATIC, 0);
    assert_eq!(reject_automatic(&msg, None), TimeMsg::ERR_PERMISSION);
    for (uid, gid, _) in [REQUESTER, ADMIN_CALLER] {
        let caller = Some((uid, gid, false));
        assert_eq!(reject_automatic(&msg, caller), TimeMsg::ERR_FRONTEND);
        let with_secret = msg
            .word(2, ADMIN_PASSWORD.len() as u64)
            .with_cap(0, CapabilityToken::INVALID);
        assert_eq!(
            reject_automatic(&with_secret, caller),
            TimeMsg::ERR_FRONTEND
        );
    }
}

fn reject_automatic(msg: &IpcMsg, caller: Option<(u32, u32, bool)>) -> u64 {
    let reply = handle_request(
        msg,
        caller,
        |_| panic!("refused request tried to authenticate"),
        |_| panic!("refused request dispatched to timed"),
    );
    assert_eq!(reply.label, TimeMsg::ERROR);
    reply.words[0]
}

#[test]
fn ordinary_credentials_and_invalid_approvers_cannot_approve_automatic() {
    let msg = clock_request(TimeMsg::SET_AUTOMATIC, 1);
    let shadow = shadow();
    for (passwd, password) in [
        (PASSWD, USER_PASSWORD),
        (
            &b"user:x:1000:1000:User:/home/user:/bin/sh\n"[..],
            ADMIN_PASSWORD,
        ),
        (&b"root:x:0:1000:root:/root:/bin/sh\n"[..], ADMIN_PASSWORD),
        (
            &b"root:x:0:0:root:/root:/bin/sh\nother:x:0:0:Other:/root:/bin/sh\n"[..],
            ADMIN_PASSWORD,
        ),
    ] {
        assert_denied(submit(
            msg,
            REQUESTER,
            passwd,
            shadow.as_bytes(),
            password,
            verify_shadow_credentials,
        ));
    }
    assert_denied(submit(
        msg,
        ADMIN_CALLER,
        PASSWD,
        shadow.as_bytes(),
        ADMIN_PASSWORD,
        |passwd, shadow, login, password| {
            let mut verified = verify_shadow_credentials(passwd, shadow, login, password)?;
            verified.gid = 1000;
            Ok(verified)
        },
    ));
}
