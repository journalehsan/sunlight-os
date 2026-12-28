//! uac_service — SunlightOS User Access Control daemon.
//!
//! Spawned by `sunlightd` and registered with the init nameserver as `"uac"`.
//! It owns account authentication and the advisory capability rule table.
//!
//!   * `OP_CHECK`  — words[0]=uid, words[1]=gid, words[2..]=NUL-terminated
//!                   path. Reply words[0] is 1 (allow) or 0 (deny) for read.
//! Delegation opcodes 3/4 exchange a delivered root password proof through the
//! kernel broker for one-use, exact-caller VFS authorizations.

#![no_std]
#![no_main]

extern crate alloc;
#[cfg(feature = "session-account-cancel-test")]
mod account_cancel;
#[cfg(any(
    feature = "session-account-exec-test",
    feature = "session-account-cancel-test"
))]
mod account_exec;
mod account_service;
#[cfg(feature = "session-reply-test")]
mod authenticated_reply;
mod runas_authorize;
#[cfg(feature = "ssh-development-fixture")]
#[path = "ssh_development/mod.rs"]
mod ssh_development;

use linked_list_allocator::LockedHeap;
use zeroize::Zeroize;

#[global_allocator]
static ALLOCATOR: LockedHeap = LockedHeap::empty();

const HEAP_SIZE: usize = 2 * 1024 * 1024;
static mut HEAP_MEM: [u8; HEAP_SIZE] = [0; HEAP_SIZE];

unsafe fn init_heap() {
    ALLOCATOR
        .lock()
        .init(core::ptr::addr_of_mut!(HEAP_MEM).cast::<u8>(), HEAP_SIZE);
}

macro_rules! serial_println {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let mut buf = heapless::String::<256>::new();
        let _ = write!(&mut buf, $($arg)*);
        sunlight_ipc::debug_log(&buf);
    }};
}

#[cfg(feature = "vfs-consent")]
mod vfs_consent_broker;

use sunlight_ipc::{
    endpoint_create, ipc_recv, ipc_reply_and_wait, nameserver_register, shm_free, shm_map, IpcMsg,
};
use sunlight_ipc::{ipc_call_timeout, monotonic_millis, nameserver_lookup_timeout, SmMsg};
use sunlight_ipc::sunapp_install::{InstallBinding, InstallRequest, Scope as InstallScope, State as InstallState};
use sunlight_uac::auth::{
    migrate_shadow_contents, verify_shadow_credentials, AUTH_FAILURE, AUTH_PASSWD_PATH,
    AUTH_PASSWORD_OP, AUTH_PASSWORD_SESSION_OP, AUTH_SHADOW_PATH, AUTH_SUCCESS, MAX_PASSWORD_LEN,
};
use sunlight_uac::capability::{AccessFlags, PathRule, RuleTable};

/// Retired mock elevation request. Always denied.
const OP_RUNAS: u64 = 1;
/// Capability access check for a path.
const OP_CHECK: u64 = 2;
/// Exchange a delivered root proof for one exact canonical executable path.
/// words[0]=0; words[1..4]=NUL-terminated path; caps[0]=password proof.
const OP_DELEGATE: u64 = 3;
/// Exchange the caller's delivered root proof for two base VFS authorizations.
/// words[0]=0; caps[0]=password proof. Reply caps contain new broker grants.
const OP_BASE_CAPS: u64 = 4;
/// Path-execute access check. Same wire layout as `OP_CHECK` but tests the
/// execute right instead of read.
const OP_CHECK_EXEC: u64 = 5;
/// Reply label for a handled request.
const REPLY_OK: u64 = 1;
/// Reply label for a rejected/unknown request.
const REPLY_ERR: u64 = 0xff;

/// uid rules / gid rules / rules-per-subject bounds for the rule table.
type Rules = RuleTable<8, 8, 8>;

/// Standard executable directories an elevated session is granted execute
/// access to. Mirrors the kernel broker's `ELEVATED_EXEC_PREFIXES`; each entry
/// is a directory-prefix that acts as a `/bin/*` execution wildcard.
const BASE_EXEC_PREFIXES: [&str; 2] = ["/bin", "/usr/bin"];

/// Decode a NUL-terminated little-endian string packed from `words[start..]`.
fn unpack_str(words: &[u64], start: usize) -> heapless::String<64> {
    let mut s = heapless::String::new();
    'outer: for &word in &words[start..] {
        for j in 0..8 {
            let byte = ((word >> (j * 8)) & 0xff) as u8;
            if byte == 0 {
                break 'outer;
            }
            if s.push(byte as char).is_err() {
                break 'outer;
            }
        }
    }
    s
}

// Authentication and account mutations must use the same live backing store.
fn read_account_bytes(path: &str, out: &mut [u8]) -> Option<usize> {
    let mut bytes = account_service::read(path.as_bytes()).ok()?;
    if bytes.len() > out.len() {
        bytes.zeroize();
        return None;
    }
    let len = bytes.len();
    out[..len].copy_from_slice(&bytes);
    bytes.zeroize();
    Some(len)
}

fn migrate_development_shadow() {
    let mut passwd_data = [0u8; 8192];
    let mut shadow_data = [0u8; 8192];
    let Some(passwd_len) = read_account_bytes(AUTH_PASSWD_PATH, &mut passwd_data) else {
        serial_println!("[UAC] auth migration skipped: passwd unavailable");
        return;
    };
    let Some(shadow_len) = read_account_bytes(AUTH_SHADOW_PATH, &mut shadow_data) else {
        serial_println!("[UAC] auth migration skipped: shadow unavailable");
        return;
    };

    let Ok(mut migrated) =
        migrate_shadow_contents(&passwd_data[..passwd_len], &shadow_data[..shadow_len])
    else {
        serial_println!("[UAC] auth migration failed");
        return;
    };

    if migrated.as_bytes() != &shadow_data[..shadow_len] {
        if account_service::publish_shadow(migrated.as_bytes()).is_ok() {
            serial_println!("[UAC] shadow migration applied");
        } else {
            serial_println!("[UAC] shadow migration write failed");
        }
    }
    migrated.zeroize();
    shadow_data.zeroize();
}

fn handle_auth_password(msg: &IpcMsg, issue_session_grant: bool) -> IpcMsg {
    let mut reply = IpcMsg::empty();
    let username = unpack_str(&msg.words, 0);
    let token = msg.caps[0];
    if username.is_empty() || token == sunlight_ipc::CapabilityToken::INVALID {
        reply.label = AUTH_FAILURE;
        return reply;
    }

    let Ok(ptr) = shm_map(token) else {
        reply.label = AUTH_FAILURE;
        let _ = shm_free(token);
        return reply;
    };

    let mut password = [0u8; MAX_PASSWORD_LEN];
    let mut password_len = 0usize;
    while password_len < password.len() {
        let byte = unsafe { *ptr.add(password_len) };
        if byte == 0 {
            break;
        }
        password[password_len] = byte;
        password_len += 1;
    }
    unsafe {
        core::ptr::write_bytes(ptr, 0, MAX_PASSWORD_LEN.min(password_len.saturating_add(1)));
    }
    let _ = shm_free(token);

    let mut passwd_data = [0u8; 8192];
    let mut shadow_data = [0u8; 8192];
    let result = read_account_bytes(AUTH_PASSWD_PATH, &mut passwd_data).and_then(|passwd_len| {
        read_account_bytes(AUTH_SHADOW_PATH, &mut shadow_data).and_then(|shadow_len| {
            verify_shadow_credentials(
                &passwd_data[..passwd_len],
                &shadow_data[..shadow_len],
                username.as_bytes(),
                &password[..password_len],
            )
            .ok()
        })
    });
    shadow_data.zeroize();
    password.zeroize();

    if let Some(success) = result {
        reply.label = AUTH_SUCCESS;
        reply.words[0] = success.uid as u64;
        reply.words[1] = success.gid as u64;
        reply.word_count = 2;
        if issue_session_grant {
            let grant = unsafe {
                sunlight_libc::sys::syscall3(
                    sunlight_libc::sys::SYS_MINT_AUTH_SESSION_GRANT,
                    msg.badge,
                    success.uid as u64,
                    success.gid as u64,
                )
            };
            if grant == u64::MAX {
                reply.label = AUTH_FAILURE;
                return reply;
            }
            reply = reply.with_cap(0, sunlight_ipc::CapabilityToken(grant));
        }
    } else {
        reply.label = AUTH_FAILURE;
    }
    reply
}

const INSTALL_PASSWORD_MAX: usize = 128;
const INSTALL_AUTH_PAYLOAD: usize = core::mem::size_of::<InstallRequest>() + INSTALL_PASSWORD_MAX;

fn handle_sunapp_install(msg: &IpcMsg) -> IpcMsg {
    use sunlight_ipc::sunapp_install as wire;
    use sunlight_ipc::accounts::Operation;
    let (kind, operation) = match msg.label {
        wire::AUTHORIZE_UPDATE => (wire::UPDATING, Operation::UpdateSystemApp),
        wire::AUTHORIZE_ROLLBACK => (wire::ROLLING_BACK, Operation::RollbackSystemApp),
        wire::AUTHORIZE_REMOVE => (wire::REMOVAL, Operation::RemoveSystemApp),
        _ => (0, Operation::InstallSystemApp),
    };
    let fail = |code: u64| {
        serial_println!("[UAC][SUNAPP] denied code={} badge={}", code, msg.badge);
        IpcMsg::with_label(sunlight_ipc::sunapp_install::REPLY)
            .word(0, InstallState::Failed as u64)
            .word(1, code)
    };
    if msg.cap_count != 1 || msg.word_count < 2 || msg.words[0] == 0 {
        return fail(sunlight_ipc::SmMsg::ERR_INVALID_PATH);
    }
    let password_len = msg.words[0] as usize;
    if password_len == 0 || password_len > INSTALL_PASSWORD_MAX {
        return fail(SmMsg::ERR_INVALID_PATH);
    }
    let transaction = msg.words[1];
    let Some(caller) = sunlight_ipc::session_query_process(msg.badge) else {
        serial_println!("[UAC][SUNAPP] denied installer-identity");
        return fail(SmMsg::ERR_DENIED);
    };
    serial_println!("[UAC][SUNAPP] installer-identity uid={} identity={}", caller.uid, caller.service_identity);
    let Ok((ptr, capacity)) = sunlight_ipc::shm_map_sized(msg.caps[0]) else {
        return fail(SmMsg::ERR_IO);
    };
    if capacity < INSTALL_AUTH_PAYLOAD {
        let _ = shm_free(msg.caps[0]);
        return fail(SmMsg::ERR_INVALID_PATH);
    }
    let bytes = unsafe { core::slice::from_raw_parts(ptr, INSTALL_AUTH_PAYLOAD) };
    let request = unsafe { core::ptr::read_unaligned(bytes.as_ptr().cast::<InstallRequest>()) };
    let mut password = [0u8; INSTALL_PASSWORD_MAX];
    password[..password_len].copy_from_slice(
        &bytes[core::mem::size_of::<InstallRequest>()..
            core::mem::size_of::<InstallRequest>() + password_len],
    );
    let _ = shm_free(msg.caps[0]);
    if InstallScope::from_raw(request.scope) != Some(InstallScope::System)
        || caller.uid != 0
        || caller.service_identity != sunlight_ipc::service_identity::SUNAPP_INSTALLER
    {
        return fail(SmMsg::ERR_DENIED);
    }
    if !request.valid() || request.reserved != kind {
        return fail(SmMsg::ERR_DENIED);
    }
    if request.caller_session == 0 || request.caller_session_generation == 0 {
        serial_println!("[UAC][SUNAPP] denied missing-session");
        return fail(SmMsg::ERR_DENIED);
    }
    serial_println!("[UAC][SUNAPP] validated caller={} session={}", request.caller_pid, request.caller_session);
    let mut passwd = [0u8; 8192];
    let mut shadow = [0u8; 8192];
    let Some(passwd_len) = account_service::read_account_bytes_for_install(b"/etc/passwd", &mut passwd) else {
        return fail(SmMsg::ERR_IO);
    };
    let Some(shadow_len) = account_service::read_account_bytes_for_install(b"/etc/shadow", &mut shadow) else {
        return fail(SmMsg::ERR_IO);
    };
    let verified = verify_shadow_credentials(
        &passwd[..passwd_len],
        &shadow[..shadow_len],
        b"root",
        &password[..password_len],
    )
    .is_ok();
    password.zeroize();
    if !verified {
        serial_println!("[UAC][SUNAPP] denied password");
        return fail(SmMsg::ERR_DENIED);
    }
    let scope = sunlight_ipc::accounts::GrantScope {
        revision: transaction,
        operation,
        target: 0,
        member: 0,
        session: request.caller_session,
        session_generation: request.caller_session_generation,
    };
    let grant = match sunlight_ipc::accounts::try_broker_grant(request.caller_pid, scope, None) {
        Ok(grant) => grant,
        Err(error) => {
            serial_println!("[UAC][SUNAPP] denied broker-mint error={:?}", error);
            return fail(SmMsg::ERR_DENIED);
        }
    };
    if let Err(error) = sunlight_ipc::accounts::try_broker_grant(request.caller_pid, scope, Some(grant)) {
        serial_println!("[UAC][SUNAPP] denied broker-consume error={:?}", error);
        return fail(SmMsg::ERR_DENIED);
    }
    serial_println!("[UAC][SUNAPP] broker-authorized");
    let mut binding = InstallBinding::empty();
    binding.operation = u64::from(request.reserved);
    binding.caller_pid = request.caller_pid;
    binding.caller_generation = request.caller_generation;
    binding.session = request.caller_session;
    binding.session_generation = request.caller_session_generation;
    binding.transaction = transaction;
    binding.bundle_digest = request.bundle_digest;
    binding.destination_digest = request.destination_digest;
    binding.expires_at = monotonic_millis().saturating_add(match kind { 0 => 500, wire::REMOVAL => 25_000, _ => 115_000 });
    let Ok((payload, token)) = sunlight_ipc::shm_create(
        core::mem::size_of::<InstallRequest>() + core::mem::size_of::<InstallBinding>(),
        0,
    ) else {
        return fail(SmMsg::ERR_IO);
    };
    unsafe {
        core::ptr::write_unaligned(payload.cast::<InstallRequest>(), request);
        core::ptr::write_unaligned(
            payload.add(core::mem::size_of::<InstallRequest>()).cast::<InstallBinding>(),
            binding,
        );
    }
    let Some(sm) = nameserver_lookup_timeout(SmMsg::INSTALL_ENDPOINT, 500) else {
        serial_println!("[UAC][SUNAPP] denied sm-lookup");
        let _ = sunlight_ipc::shm_free(token);
        return fail(SmMsg::ERR_IO);
    };
    serial_println!("[UAC][SUNAPP] sm-call-start");
    let reply = ipc_call_timeout(
        sm,
        IpcMsg::with_label(if kind != 0 { SmMsg::RETIRE_SUNAPP } else { SmMsg::PUBLISH_SUNAPP }).with_cap(0, token),
        if kind >= wire::UPDATING { 120_000 } else { 30_000 },
    );
    let _ = sunlight_ipc::shm_free(token);
    match reply {
        Ok(response) if response.label == SmMsg::REPLY_OK => {
            IpcMsg::with_label(sunlight_ipc::sunapp_install::REPLY)
                .word(0, InstallState::Completed as u64)
                .word(1, transaction)
        }
        Ok(response) => fail(response.words[0]),
        Err(error) => {
            serial_println!("[UAC][SUNAPP] denied sm-call error={:?}", error);
            fail(SmMsg::ERR_IO)
        }
    }
}

mod clock_authorize;

fn handle(msg: &IpcMsg, rules: &Rules) -> IpcMsg {
    #[cfg(feature = "ssh-development-fixture")]
    if msg.label == sunlight_ipc::accounts::SSH_KEY_CHECK {
        return ssh_development::check(msg);
    }
    #[cfg(feature = "fastlane-channel-test")]
    if msg.label == sunlight_ipc::fastlane_authority::REQUEST {
        return account_service::channel_authorize(msg);
    }
    #[cfg(feature = "session-race-test")]
    if msg.label == 0xE300 {
        return account_service::consume_probe(msg);
    }
    let mut reply = IpcMsg::empty();

    match msg.label {
        sunlight_ipc::sunapp_install::AUTHORIZE | sunlight_ipc::sunapp_install::AUTHORIZE_REMOVE | sunlight_ipc::sunapp_install::AUTHORIZE_UPDATE | sunlight_ipc::sunapp_install::AUTHORIZE_ROLLBACK => return handle_sunapp_install(msg),
        sunlight_ipc::TimeMsg::AUTHORIZE => return clock_authorize::handle(msg),
        sunlight_ipc::accounts::SNAPSHOT
        | sunlight_ipc::accounts::CHANGE_OWN_PASSWORD
        | sunlight_ipc::accounts::AUTHORIZE
        | sunlight_ipc::accounts::MUTATE_GROUP
        | sunlight_ipc::accounts::UPDATE_OWN_PROFILE => return account_service::handle(msg),
        OP_RUNAS => reply.label = REPLY_ERR,
        sunlight_ipc::runas::AUTHORIZE => return runas_authorize::handle(msg),
        OP_CHECK => {
            let uid = msg.words[0] as u32;
            let gid = msg.words[1] as u32;
            let mut path = unpack_str(&msg.words, 2);
            if path.is_empty() {
                let _ = path.push('/');
            }
            let allow = rules.has_access(uid, gid, path.as_str(), AccessFlags::READ);
            reply.label = REPLY_OK;
            reply.words[0] = allow as u64;
        }
        OP_CHECK_EXEC => {
            let uid = msg.words[0] as u32;
            let gid = msg.words[1] as u32;
            let mut path = unpack_str(&msg.words, 2);
            if path.is_empty() {
                let _ = path.push('/');
            }
            let allow = rules.has_access(uid, gid, path.as_str(), AccessFlags::EXECUTE);
            reply.label = REPLY_OK;
            reply.words[0] = allow as u64;
        }
        AUTH_PASSWORD_OP => return handle_auth_password(msg, false),
        AUTH_PASSWORD_SESSION_OP => return handle_auth_password(msg, true),
        OP_BASE_CAPS | OP_DELEGATE => return sunlight_uac::delegation::handle(msg),
        _ => reply.label = REPLY_ERR,
    }

    reply
}

#[no_mangle]
fn _start() -> ! {
    unsafe {
        init_heap();
    }
    sunlight_ipc::debug_log("[UAC] uac_service main() reached\n");
    serial_println!("[UAC] Starting uac_service v0.1");

    let ep = endpoint_create();
    #[cfg(any(
        feature = "session-account-exec-test",
        feature = "session-account-cancel-test"
    ))]
    account_service::EXEC_ENDPOINT.store(ep.0, core::sync::atomic::Ordering::Relaxed);
    nameserver_register("uac", ep);
    serial_println!("[UAC] Registered as 'uac'");
    migrate_development_shadow();

    let mut rules: Rules = RuleTable::new();

    // Seed the default policy: root (uid 0) has full access to the whole tree.
    let mut root_prefix = heapless::String::<64>::new();
    let _ = root_prefix.push_str("/");
    let _ = rules.add_uid_rule(
        0,
        PathRule {
            allowed_prefix: root_prefix,
            flags: AccessFlags::ALL,
        },
    );

    // Seed the base execute policy for elevated sessions explicitly. The root
    // "/" rule above already covers these by prefix, but seeding the standard
    // binary directories makes the `/bin/*` execution wildcard a first-class,
    // auditable rule that a non-root elevated session can also be granted.
    for prefix in BASE_EXEC_PREFIXES {
        let mut p = heapless::String::<64>::new();
        if p.push_str(prefix).is_ok() {
            let _ = rules.add_uid_rule(
                0,
                PathRule {
                    allowed_prefix: p,
                    flags: AccessFlags::READ_EXECUTE,
                },
            );
        }
    }

    serial_println!("[SunlightOS] uac OK");

    // Receive the first request, then loop: reply to the current request AND
    // atomically wait for the next one. `ipc_reply_and_wait` already returns the
    // next message, so we must NOT call `ipc_recv` again — doing so drops that
    // message and deadlocks the next client (the bug that hung capabilityctl on
    // its second IPC call).
    let mut msg = ipc_recv(ep);
    #[cfg(feature = "vfs-consent")]
    let mut consent = vfs_consent_broker::Queue::new();
    loop {
        #[cfg(feature = "production-grant-test")]
        let reply = if msg.badge == 0xF4F0 && msg.label == 0xF11B07 && msg.cap_count == 0 {
            // Prior synchronous handler has returned and reply-and-wait has
            // settled publication. No delegation/staging registry exists here.
            let heap = ALLOCATOR.lock();
            IpcMsg::with_label(0xF11B07)
                .word(0, msg.words[0])
                .word(1, 0)
                .word(2, 0)
                .word(3, heap.used() as u64)
        } else {
            handle(&msg, &rules)
        };
        #[cfg(not(feature = "production-grant-test"))]
        let reply = handle(&msg, &rules);
        #[cfg(feature = "vfs-consent")]
        {
            #[cfg(feature = "uac-gui")]
            let before = consent.graphical_pending();
            let reply = consent.handle(&msg).unwrap_or(reply);
            #[cfg(feature = "uac-gui")]
            consent.log_graphical_change(before);
            if consent.has_pending() {
                sunlight_ipc::ipc_reply(reply);
                loop {
                    let deadline = (sunlight_ipc::monotonic_millis() + 500) * 1_000_000;
                    match sunlight_ipc::ipc_recv_until(ep, deadline) {
                        Ok(next) => {
                            msg = next;
                            break;
                        }
                        Err(sunlight_ipc::IpcReceiveError::Timeout) => {
                            #[cfg(feature = "uac-gui")]
                            let before = consent.graphical_pending();
                            consent.sweep();
                            #[cfg(feature = "uac-gui")]
                            consent.log_graphical_change(before);
                        }
                        Err(_) => sunlight_ipc::ProcessExit::exit(1),
                    }
                    if !consent.has_pending() {
                        msg = ipc_recv(ep);
                        break;
                    }
                }
                continue;
            }
            msg = ipc_reply_and_wait(ep, reply);
        }
        #[cfg(not(feature = "vfs-consent"))]
        {
            msg = ipc_reply_and_wait(ep, reply);
        }
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    serial_println!("[UAC] PANIC: {}", info);
    loop {}
}
