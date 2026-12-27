use sunlight_ipc::vfs_consent::{self as wire, Action, Decision, Operation, Outcome};
use sunlight_ipc::{ipc_call_timeout, monotonic_millis, CapabilityToken, IpcMsg};

type RequestId = (u64, u64);

fn call(endpoint: CapabilityToken, message: IpcMsg) -> IpcMsg {
    ipc_call_timeout(endpoint, message, 2500).unwrap_or_else(|_| Outcome::Unavailable.reply())
}

fn request(endpoint: CapabilityToken, label: u64, id: RequestId) -> IpcMsg {
    call(
        endpoint,
        IpcMsg::with_label(label).word(0, id.0).word(1, id.1),
    )
}

fn outcome(reply: IpcMsg) -> u64 {
    if reply.label == wire::RESULT && reply.word_count >= 1 && reply.cap_count == 0 {
        reply.words[0]
    } else {
        Outcome::Unavailable as u64
    }
}

pub(super) fn run(args: &[&str]) -> u64 {
    let Some(endpoint) = sunlight_ipc::nameserver_lookup_timeout("uac", 500) else {
        return 1;
    };
    match args {
        #[cfg(feature = "uac-gui-lifecycle-test")]
        ["--vfs-work", "fixture", phase] => interrupt(phase),
        ["--vfs-review", issuer, id] => {
            let (Ok(issuer), Ok(id)) = (issuer.parse(), id.parse()) else {
                return 2;
            };
            review(endpoint, (issuer, id))
        }
        ["--vfs-work", action, leaf, data, remainder @ ..] if leaf.len() == 1 => {
            let action = match *action {
                "create" => Action::Create,
                "replace" => Action::Replace,
                "mkdir" => Action::Mkdir,
                _ => return 2,
            };
            let data = if action == Action::Mkdir && *data == "-" {
                ""
            } else {
                data
            };
            let Some(operation) = Operation::new(action, leaf.as_bytes()[0], data.as_bytes())
            else {
                return 2;
            };
            if !matches!(
                remainder,
                [] | ["review"]
                    | ["cancel"]
                    | ["retire"]
                    | ["review-hold"]
                    | ["review-race"]
                    | ["review-restart"]
            ) && !(cfg!(feature = "uac-gui")
                && (remainder == ["gui"]
                    || matches!(remainder, ["gui", path]
                    if action != Action::Mkdir && path.starts_with('/') && !wire::protected(path))))
            {
                return 2;
            }
            if remainder == ["review-race"] && operation.action != Action::Replace {
                return 2;
            }
            work(endpoint, operation, remainder)
        }
        _ => {
            println!("usage: runas --vfs-work create|replace|mkdir a data-or-dash [review|cancel|retire|review-hold]");
            println!("       runas --vfs-review ISSUER REQUEST");
            2
        }
    }
}

fn work(endpoint: CapabilityToken, operation: Operation, flags: &[&str]) -> u64 {
    let before = (sunlight_libc::getuid(), sunlight_libc::getgid());
    let gui = flags.first() == Some(&"gui");
    let mut message = IpcMsg::with_label(if gui {
        wire::GUI_REQUEST
    } else {
        wire::REQUEST
    })
    .word(0, operation.spec())
    .word(1, operation.value());
    if gui {
        message = message.word(2, u64::from(flags.len() == 2));
    }
    let reply = call(endpoint, message);
    let status = outcome(reply);
    if status != Outcome::Pending as u64 || reply.word_count != 3 {
        println!("vfs consent: request refused ({})", status);
        return 1;
    }
    let id = (reply.words[1], reply.words[2]);
    println!(
        "vfs consent: pending {} {} uid={} gid={}",
        id.0, id.1, before.0, before.1
    );
    if flags == ["retire"] {
        return 0;
    }
    if flags == ["cancel"] {
        let cancelled = outcome(request(endpoint, wire::CANCEL, id));
        let retry = outcome(request(endpoint, wire::COMMIT, id));
        println!("vfs consent: cancellation={} retry={}", cancelled, retry);
        return u64::from(cancelled != Outcome::Cancelled as u64 || retry != Outcome::Stale as u64);
    }
    let early = outcome(request(endpoint, wire::COMMIT, id));
    if early != Outcome::Denied as u64 {
        println!("vfs consent: commit before approval refused ({})", early);
        return 1;
    }
    println!("vfs consent: commit before approval denied");
    let hold = flags == ["review-hold"];
    let race = flags == ["review-race"];
    let restart = flags == ["review-restart"];
    if race {
        let control =
            sunlight_libc::spawn(b"/bin/id", &[b"id"], None).and_then(sunlight_libc::waitpid);
        if control != Ok(0) {
            let _ = request(endpoint, wire::CANCEL, id);
            return 1;
        }
        sunlight_ipc::debug_log(
            "[UAC-VFS-03] unrelated native spawn settled while request pending\n",
        );
    }
    if (flags == ["review"] || hold || race || restart) && review(endpoint, id) != 0 {
        let _ = request(endpoint, wire::CANCEL, id);
        return 1;
    }
    if restart {
        if !restart_uac() {
            let _ = request(endpoint, wire::CANCEL, id);
            return 1;
        }
        let result = outcome(request(endpoint, wire::COMMIT, id));
        sunlight_ipc::debug_log(if result == Outcome::Unavailable as u64 {
            "[UAC-VFS-03] old consent issuer endpoint unavailable\n"
        } else {
            "[UAC-VFS-03] unexpected reply from old consent issuer\n"
        });
        return u64::from(result != Outcome::Unavailable as u64);
    }
    if race {
        let leaf = [operation.leaf];
        let child = sunlight_libc::spawn(
            b"/bin/runas",
            &[
                b"runas",
                b"--vfs-work",
                b"replace",
                &leaf,
                b"racewin",
                b"review",
            ],
            None,
        )
        .and_then(sunlight_libc::waitpid);
        if child != Ok(0) {
            let _ = request(endpoint, wire::CANCEL, id);
            return 1;
        }
        let result = outcome(request(endpoint, wire::COMMIT, id));
        if result == Outcome::Stale as u64 {
            sunlight_ipc::debug_log("[UAC-VFS-03] stale destination retry refused\n");
            return 0;
        }
        return 1;
    }
    let deadline = monotonic_millis().saturating_add(wire::LIFETIME_MS + 1000);
    loop {
        let status = outcome(request(endpoint, wire::STATUS, id));
        if status == Outcome::Approved as u64 && !hold {
            #[cfg(feature = "uac-gui-lifecycle-test")]
            if gui && operation.leaf == b'z' {
                println!("commit-start");
            }
            let result = outcome(request(endpoint, wire::COMMIT, id));
            let replay = outcome(request(endpoint, wire::COMMIT, id));
            let after = (sunlight_libc::getuid(), sunlight_libc::getgid());
            println!(
                "vfs consent: result={} replay={} uid={} gid={}",
                result, replay, after.0, after.1
            );
            return u64::from(
                result != Outcome::Completed as u64
                    || replay != Outcome::Stale as u64
                    || before != after,
            );
        }
        if hold && status == Outcome::Stale as u64 {
            let result = outcome(request(endpoint, wire::COMMIT, id));
            println!("vfs consent: expired retry={}", result);
            return u64::from(result != Outcome::Stale as u64);
        }
        if (status != Outcome::Pending as u64 && !(hold && status == Outcome::Approved as u64))
            || monotonic_millis() >= deadline
        {
            if status == Outcome::SaveOrdinary as u64 {
                if let ["gui", path] = flags {
                    return save_copy(path, operation);
                }
                println!("vfs consent: choose a location your account can write to");
            } else {
                println!("vfs consent: ended ({})", status);
            }
            return 1;
        }
        let _ = sunlight_ipc::native_poll(&mut [], 200);
    }
}

#[cfg(feature = "uac-gui-lifecycle-test")]
fn interrupt(phase: &str) -> u64 {
    use sunlight_libc as libc;
    let delay = match phase {
        "queued" | "visible" => 1500,
        "armed" | "restart" | "revoke" | "gpu" => 4000,
        "apply" => 100,
        _ => return 2,
    };
    let Ok((reader, writer)) = libc::pipe() else {
        return 1;
    };
    let leaf: &[u8] = if phase == "apply" { b"z" } else { b"b" };
    let child = libc::spawn(
        b"/bin/runas",
        &[b"runas", b"--vfs-work", b"create", leaf, b"probe", b"gui"],
        Some(writer),
    );
    let _ = libc::close(writer);
    let Ok(pid) = child else { return 1 };
    let marker: &[u8] = if phase == "apply" {
        b"commit-start"
    } else {
        b"vfs consent: pending"
    };
    let mut bytes = [0; 256];
    let mut used = 0;
    while !bytes[..used]
        .windows(marker.len())
        .any(|part| part == marker)
    {
        match libc::read(reader, &mut bytes[used..]) {
            Ok(0) => return 1,
            Ok(n) => used += n,
            Err(libc::Errno::Again) => {
                let _ = sunlight_ipc::native_poll(&mut [], 10);
            }
            Err(_) => return 1,
        }
    }
    let _ = sunlight_ipc::native_poll(&mut [], delay);
    let ok = match phase {
        "restart" => restart_uac(),
        "gpu" => {
            libc::spawn(
                b"/bin/sunlightctl",
                &[b"sunlightctl", b"restart", b"sunlight-gpu-comp"],
                None,
            )
            .and_then(libc::waitpid)
                == Ok(0)
        }
        "revoke" => {
            libc::spawn(
                b"/bin/sunlight-sessionctl",
                &[b"sunlight-sessionctl", b"fixture-revoke", b"1"],
                None,
            )
            .and_then(libc::waitpid)
                == Ok(0)
        }
        _ => libc::kill(pid, 9).is_ok(),
    };
    sunlight_ipc::debug_log(&alloc::format!(
        "[GUI-01B] control={phase} pid={pid} ok={ok}\n"
    ));
    let status = libc::waitpid(pid);
    let _ = libc::close(reader);
    u64::from(!ok || status.is_err())
}

fn save_copy(path: &str, operation: Operation) -> u64 {
    use sunlight_libc as libc;
    let Ok(file) = libc::open_with_flags_mode(
        path.as_bytes(),
        libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW,
        0o600,
    ) else {
        println!("vfs consent: ordinary copy could not be created");
        return 1;
    };
    let (data, length) = operation.contents();
    let written = libc::write_all(file, &data[..length]).and_then(|_| libc::file_finish(file));
    let closed = libc::close(file);
    if written.is_ok() && closed.is_ok() {
        println!("vfs consent: saved an ordinary copy");
        sunlight_ipc::debug_log("[UAC-GUI-01] ordinary copy completed\n");
        0
    } else {
        println!("vfs consent: ordinary copy was incomplete");
        1
    }
}

pub(super) fn restart_uac() -> bool {
    sunlight_libc::spawn(
        b"/bin/sunlightctl",
        &[b"sunlightctl", b"restart", b"uac_service"],
        None,
    )
    .and_then(sunlight_libc::waitpid)
        == Ok(0)
}

fn review(endpoint: CapabilityToken, id: RequestId) -> u64 {
    let reply = request(endpoint, wire::REVIEW, id);
    let details = request(endpoint, wire::DETAILS, id);
    if reply.label != wire::REVIEW
        || reply.word_count != 4
        || details.label != wire::DETAILS
        || details.word_count != 4
    {
        println!("vfs consent: review unavailable");
        return 1;
    }
    let Some(operation) = Operation::decode(reply.words[0], reply.words[1]) else {
        return 1;
    };
    let mut login = [0; 32];
    for (chunk, word) in login.chunks_exact_mut(8).zip(details.words) {
        chunk.copy_from_slice(&word.to_le_bytes());
    }
    let length = login
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(login.len());
    let Ok(login) = core::str::from_utf8(&login[..length]) else {
        return 1;
    };
    println!("Application: {} ({})", wire::APP_NAME, wire::APP_EXECUTABLE);
    println!(
        "Publisher: {}",
        wire::VERIFIED_PUBLISHER.unwrap_or("not verified")
    );
    println!("Account: {} (UID {})", login, reply.words[2]);
    println!(
        "Action: {} at {}/{}",
        operation.action.description(),
        wire::DIRECTORY,
        char::from(operation.leaf)
    );
    println!(
        "Once within {} ms; review expires in {} ms",
        wire::AUTHORIZED_MS.min(reply.words[3]),
        reply.words[3]
    );
    println!("Cancel (c), save to an ordinary user location (s), authorize once (a):");
    sunlight_ipc::debug_log("[UAC-VFS-03] console review ready\n");
    let deadline = monotonic_millis().saturating_add(reply.words[3]);
    let mut choice = [0; 1];
    let mut input = [sunlight_ipc::NativePollFd {
        fd: sunlight_libc::STDIN.0 as i32,
        events: 1,
        revents: 0,
    }];
    let decision = loop {
        let remaining = deadline.saturating_sub(monotonic_millis());
        if remaining == 0
            || !matches!(
                sunlight_ipc::native_poll(&mut input, remaining as i32),
                Ok(1)
            )
        {
            break Decision::Cancel;
        }
        match sunlight_libc::read(sunlight_libc::STDIN, &mut choice) {
            Ok(1) if choice[0] == b'a' => break Decision::AuthorizeOnce,
            Ok(1) if choice[0] == b's' => break Decision::SaveOrdinary,
            Err(sunlight_libc::Errno::Again) if monotonic_millis() < deadline => {
                sunlight_libc::yield_now()
            }
            _ => break Decision::Cancel,
        }
    };
    let result = outcome(call(
        endpoint,
        IpcMsg::with_label(wire::DECIDE)
            .word(0, id.0)
            .word(1, id.1)
            .word(2, decision as u64),
    ));
    println!("vfs consent: decision {}", result);
    u64::from(!matches!(result, 2 | 4 | 5))
}
