use sunlight_ipc::{
    accounts::{self, Error, SECRET_LIMIT},
    runas::{self, Command, LOGIN_LIMIT},
    CapabilityToken, IpcMsg,
};
use sunlight_libc::{self as libc, sys};
use zeroize::Zeroizing;

fn read_password(password: &mut [u8]) -> Option<usize> {
    let mut length = 0;
    loop {
        let mut byte = Zeroizing::new([0]);
        match libc::read(libc::STDIN, &mut byte[..]) {
            Ok(1) => match byte[0] {
                b'\r' | b'\n' => return (length != 0).then_some(length),
                3 | 4 | 27 => return None,
                8 | 127 if length != 0 => {
                    length -= 1;
                    password[length] = 0;
                }
                32..=126 if length < password.len() => {
                    password[length] = byte[0];
                    length += 1;
                }
                _ => return None,
            },
            Err(libc::Errno::Again) => libc::yield_now(),
            _ => return None,
        }
    }
}

fn request(
    endpoint: CapabilityToken,
    command: Command,
    username: &str,
) -> Result<CapabilityToken, Error> {
    let mut password = Zeroizing::new([0; SECRET_LIMIT]);
    super::stdout_write("Administrator password: ");
    let length = read_password(&mut password[..]);
    super::stdout_write("\n");
    let length = length.ok_or(Error::Denied)?;
    let size = LOGIN_LIMIT + SECRET_LIMIT;
    let (shared, cap) = sunlight_ipc::shm_create(size, 0).map_err(|_| Error::Unavailable)?;
    unsafe {
        core::ptr::copy_nonoverlapping(username.as_ptr(), shared, username.len());
        core::ptr::copy_nonoverlapping(password.as_ptr(), shared.add(LOGIN_LIMIT), length);
    }
    drop(password);
    let result = sunlight_ipc::ipc_call_timeout(
        endpoint,
        IpcMsg::with_label(runas::AUTHORIZE)
            .word(0, command as u64)
            .word(1, username.len() as u64)
            .word(2, length as u64)
            .with_cap(0, cap),
        5000,
    );
    unsafe { accounts::clear_secret(core::slice::from_raw_parts_mut(shared, size)) };
    let _ = sunlight_ipc::shm_free(cap);
    let reply = result.map_err(|_| Error::Unavailable)?;
    if reply.label == accounts::REPLY
        && reply.cap_count == 1
        && reply.caps[0] != CapabilityToken::INVALID
    {
        Ok(reply.caps[0])
    } else {
        Err(Error::from_raw(reply.words[0]))
    }
}

pub(super) fn run(args: &[&str]) -> u64 {
    run_command(args, Probe::None)
}

#[derive(Clone, Copy)]
enum Probe {
    None,
    #[cfg(feature = "vfs-consent")]
    Replay,
    #[cfg(feature = "vfs-consent")]
    Expiry,
    #[cfg(feature = "vfs-consent")]
    Retire,
    #[cfg(feature = "vfs-consent")]
    RestartIssuer,
}

#[cfg(feature = "vfs-consent")]
pub(super) fn probe(args: &[&str]) -> u64 {
    let [_, check, account] = args else {
        return 2;
    };
    let check = match *check {
        "replay" => Probe::Replay,
        "expiry" => Probe::Expiry,
        "retire" => Probe::Retire,
        "restart-issuer" => Probe::RestartIssuer,
        _ => return 2,
    };
    run_command(&["runas", "--user", account, "/bin/id"], check)
}

fn run_command(args: &[&str], probe: Probe) -> u64 {
    let [_, _, username, path, operands @ ..] = args else {
        return 2;
    };
    let Some(command) = Command::from_path(path) else {
        println!("runas: command elevation is unavailable");
        return 1;
    };
    if !(1..LOGIN_LIMIT).contains(&username.len())
        || !command.accepts(operands.len(), operands.iter())
    {
        println!("runas: invalid account or operands");
        return 2;
    }
    let Some(endpoint) = sunlight_ipc::nameserver_lookup_timeout("uac", 500) else {
        println!("runas: command elevation is unavailable");
        return 1;
    };
    let invoke = |path: u64, argv: u64, grant: u64| unsafe {
        sys::syscall6(
            sys::SYS_SPAWN,
            path,
            argv,
            grant,
            0,
            0,
            runas::SPAWN_EXTENSION,
        )
    };
    if invoke(endpoint.0, 0, 0) != 0 {
        println!("runas: command elevation is unavailable");
        return 1;
    }
    println!("Run {} as {}", command.path(), username);
    let grant = match request(endpoint, command, username) {
        Ok(grant) => grant,
        Err(error) => {
            println!("runas: {}", error.message());
            return 1;
        }
    };
    #[cfg(feature = "vfs-consent")]
    if matches!(probe, Probe::Retire) {
        println!("runas probe: delivered ticket; exiting without spawn");
        return 0;
    }
    let mut strings = [[0u8; 256]; 3];
    let mut argv = [core::ptr::null::<u8>(); 4];
    for (index, arg) in args[3..].iter().enumerate() {
        strings[index][..arg.len()].copy_from_slice(arg.as_bytes());
        argv[index] = strings[index].as_ptr();
    }
    let launch = || invoke(argv[0] as u64, argv.as_ptr() as u64, grant.0);
    #[cfg(feature = "vfs-consent")]
    if matches!(probe, Probe::RestartIssuer) {
        let started = sunlight_ipc::monotonic_millis();
        sunlight_ipc::debug_log("[UAC-VFS-03] RunAs ticket delivered before issuer restart\n");
        if !super::runas_vfs_consent::restart_uac() {
            return 1;
        }
        let denied = sys::check(launch()).is_err();
        let elapsed = sunlight_ipc::monotonic_millis().saturating_sub(started);
        println!(
            "runas probe: old issuer ticket denied={} elapsed-ms={}",
            denied, elapsed
        );
        return u64::from(!denied || elapsed >= 3000);
    }
    #[cfg(feature = "vfs-consent")]
    if matches!(probe, Probe::Expiry) {
        let deadline = sunlight_ipc::monotonic_millis().saturating_add(6000);
        while let Some(remaining) = deadline
            .checked_sub(sunlight_ipc::monotonic_millis())
            .filter(|remaining| *remaining != 0)
        {
            if sunlight_ipc::native_poll(&mut [], remaining as i32).is_err() {
                return 1;
            }
        }
        let denied = sys::check(launch()).is_err();
        println!("runas probe: expired ticket denied={}", denied);
        return u64::from(!denied);
    }
    let child = launch();
    let _ = probe;
    #[cfg(feature = "vfs-consent")]
    if matches!(probe, Probe::Replay) {
        let status = sys::check(child).and_then(libc::waitpid);
        let denied = sys::check(launch()).is_err();
        println!("runas probe: completed ticket denied={}", denied);
        return u64::from(status != Ok(0) || !denied);
    }
    match sys::check(child).and_then(libc::waitpid) {
        Ok(status) => status,
        Err(_) => {
            println!("runas: authorized launch did not complete");
            1
        }
    }
}
