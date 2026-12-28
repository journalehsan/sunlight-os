use super::*;
use libc::sunapp_remove::Target;
use sunlight_ipc::sunapp_install as wire;

pub(super) fn password() -> Result<([u8; 128], usize), &'static str> {
    let mut password = [0u8; 128];
    libc::write_all(libc::STDERR, b"Administrator password: ")
        .map_err(|_| "cannot prompt for administrator password")?;
    let mut length = 0usize;
    loop {
        let mut byte = [0u8; 1];
        match libc::read(libc::STDIN, &mut byte) {
            Ok(1) if byte[0] == b'\n' || byte[0] == b'\r' => break,
            Ok(1) if byte[0] == 3 || byte[0] == 4 || byte[0] == 27 => {
                return Err("authorization cancelled")
            }
            Ok(1) if byte[0].is_ascii_graphic() && length < password.len() => {
                password[length] = byte[0];
                length += 1;
            }
            Ok(1) => return Err("invalid administrator password input"),
            Err(Errno::Again) => libc::yield_now(),
            _ => return Err("cannot read administrator password"),
        }
    }
    libc::write_all(libc::STDERR, b"\n").map_err(|_| "cannot finish password prompt")?;
    if length == 0 {
        return Err("authorization cancelled");
    }
    Ok((password, length))
}

fn confirm(target: &Target, scope: Scope) -> Result<(), &'static str> {
    let prompt = format!(
        "Remove {:?} {:?} ({}) from {:?}? [y/N] ",
        target.name,
        target.version,
        scope.label(),
        target.path
    );
    libc::write_all(libc::STDERR, prompt.as_bytes()).map_err(|_| "cannot prompt")?;
    let mut answer = None;
    loop {
        let mut ch = [0];
        match libc::read(libc::STDIN, &mut ch) {
            Ok(1) if matches!(ch[0], b'\n' | b'\r') => {
                return if answer == Some(true) {
                    Ok(())
                } else {
                    Err("removal cancelled")
                }
            }
            Ok(1) if ch[0].is_ascii_graphic() => {
                answer = Some(answer.is_none() && matches!(ch[0], b'y' | b'Y'))
            }
            Err(Errno::Again) => libc::yield_now(),
            _ => return Err("removal cancelled"),
        }
    }
}

pub(super) fn request(
    scope: Scope,
    id: &str,
    target: &Target,
    label: u64,
    digest: &[u8; 32],
) -> Result<(), u64> {
    let installer = nameserver_lookup_timeout(wire::INSTALLER_SERVICE, 1000).ok_or(200u64)?;
    let (mut secret, n) = if scope == Scope::System {
        password().map_err(|_| 201u64)?
    } else {
        let leaf = target.path.rsplit('/').next().ok_or(wire::CHANGED)?;
        let mut bytes = [0; 128];
        bytes[..leaf.len()].copy_from_slice(leaf.as_bytes());
        (bytes, leaf.len())
    };
    let size = 64 + id.len() + n;
    let (ptr, token) = shm_create(size, 0).map_err(|_| 5u64)?;
    unsafe {
        let payload = core::slice::from_raw_parts_mut(ptr, size);
        payload[..32].copy_from_slice(digest);
        if label != wire::REMOVE && scope == Scope::System {
            payload[32..64].copy_from_slice(&libc::sunapp_remove::update::destination(target));
        } else {
            payload[32..64].copy_from_slice(&target.identity);
        }
        payload[64..64 + id.len()].copy_from_slice(id.as_bytes());
        payload[64 + id.len()..].copy_from_slice(&secret[..n]);
    }
    secret.fill(0);
    let response = ipc_call_timeout(
        installer,
        IpcMsg::with_label(label)
            .word(0, wire::VERSION.into())
            .word(1, if scope == Scope::System { 2 } else { 1 })
            .word(2, id.len() as u64)
            .word(3, n as u64)
            .with_cap(0, token),
        if label == wire::REMOVE { 45000 } else { 145000 },
    );
    unsafe {
        core::ptr::write_bytes(ptr, 0, size);
    }
    let _ = shm_free(token);
    let reply = response.map_err(|_| 5u64)?;
    let expected = if scope == Scope::System {
        InstallState::Completed
    } else {
        InstallState::Validated
    };
    if reply.label == wire::REPLY && reply.words[0] == expected as u64 {
        Ok(())
    } else {
        Err(reply.words[1])
    }
}

pub(super) fn run(scope: Scope, id: &str) -> Result<(), &'static str> {
    let target = libc::sunapp_remove::resolve(libc::getuid() as u32, scope == Scope::System, id)?;
    confirm(&target, scope)?;
    let start = sunlight_ipc::monotonic_millis();
    let authorize = || request(scope, id, &target, wire::REMOVE, &target.digest);
    let result = if scope == Scope::System {
        authorize()
    } else {
        target.retire(authorize)
    };
    if result.is_ok() && scope == Scope::User {
        sunlight_ipc::debug_log(&format!(
            "[SUNPKG] user retirement completed in {} ms",
            sunlight_ipc::monotonic_millis().saturating_sub(start)
        ));
    }
    result.map_err(|code| match code {
        200 => "installer unavailable",
        201 => "authorization cancelled",
        1 => "removal denied by UAC or system policy",
        wire::BUSY => "close the running application before removal",
        wire::CHANGED => "invalid, changed or busy removal target",
        wire::CLEANUP_PENDING => "application retired, cleanup pending",
        wire::SYNC_PENDING => "application retired, durability unconfirmed",
        _ => "removal outcome unknown, check sunpkg list",
    })
}
