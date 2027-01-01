#![no_std]
#![no_main]

use sunlight_ipc::{debug_log, launch_trace::LaunchSource, process_yield, ProcessExit};
use sunlight_libc::{crt0, sun_exec};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    debug_log("[sun-exec] panic\n");
    loop {
        process_yield();
    }
}

#[no_mangle]
pub extern "C" fn _start(argc: u64, argv: *const *const u8) -> ! {
    let mut raw = [core::ptr::null::<u8>(); sunlight_libc::MAX_ARGS];
    let count = unsafe { crt0::collect_raw_args(argc, argv, &mut raw) };
    if count < 2 {
        debug_log("sun-exec: usage: sun-exec <app-id-or-command> [args...]\n");
        ProcessExit::exit(2);
    }

    let mut words = [&[][..]; sunlight_libc::MAX_ARGS - 1];
    let mut word_count = 0usize;
    for ptr in raw.iter().take(count).skip(1) {
        let len = unsafe { crt0::cstr_len(*ptr, 96) };
        words[word_count] = unsafe { core::slice::from_raw_parts(*ptr, len) };
        word_count += 1;
    }

    if words[0] == b"--catalog" && word_count <= 2 {
        ProcessExit::exit(if print_catalog(&words[1..word_count]).is_some() {
            0
        } else {
            1
        });
    }
    // A terminal command runs on the invoking PTY and owns its exit status.
    match sun_exec::resolve_terminal_application(words[0]) {
        Ok(Some((path, len))) => {
            words[0] = &path[..len];
            let code = sunlight_libc::spawn(&path[..len], &words[..word_count], None)
                .and_then(sunlight_libc::waitpid)
                .unwrap_or(126);
            ProcessExit::exit(code as _);
        }
        Err(_) => ProcessExit::exit(126),
        Ok(None) => {}
    }
    let trace = sun_exec::next_cli_trace(LaunchSource::Unknown);
    match sun_exec::launch_cli(sun_exec::LaunchRequest {
        trace,
        source: LaunchSource::Unknown,
        command: words[0],
        args: &words[1..word_count],
        require_display: true,
    }) {
        Ok(result) if result.foreground => {
            ProcessExit::exit(sunlight_libc::waitpid(result.pid).unwrap_or(126) as _);
        }
        Ok(result) => {
            debug_log("sun-exec: spawned pid=");
            debug_log_u64(result.pid);
            debug_log("\n");
            ProcessExit::exit(0);
        }
        Err(err) => {
            debug_log("sun-exec: launch failed: ");
            debug_log_error(err);
            debug_log("\n");
            ProcessExit::exit(1);
        }
    }
}

fn debug_log_error(err: sun_exec::LaunchError) {
    match err {
        sun_exec::LaunchError::AppNotFound => debug_log("app not found"),
        sun_exec::LaunchError::InvalidCommand => debug_log("invalid command"),
        sun_exec::LaunchError::SpawnFailed(_) => debug_log("spawn failed"),
        sun_exec::LaunchError::PermissionDenied => debug_log("permission denied"),
        sun_exec::LaunchError::DisplayUnavailable => debug_log("display/session unavailable"),
        sun_exec::LaunchError::TooManyArgs => debug_log("too many arguments"),
        sun_exec::LaunchError::ArgTooLong => debug_log("argument too long"),
        sun_exec::LaunchError::InvalidBundle => debug_log("invalid application bundle"),
        sun_exec::LaunchError::UnsupportedBundleFormat => {
            debug_log("unsupported application bundle format")
        }
        sun_exec::LaunchError::UnsupportedRuntime => debug_log("unsupported application runtime"),
        sun_exec::LaunchError::MissingEntry => debug_log("application entry is missing"),
    }
}

fn debug_log_u64(mut value: u64) {
    let mut buf = [0u8; 20];
    let mut idx = buf.len();
    if value == 0 {
        debug_log("0");
        return;
    }
    while value != 0 {
        idx -= 1;
        buf[idx] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    debug_log(core::str::from_utf8(&buf[idx..]).unwrap_or("0"));
}

fn print_catalog(args: &[&[u8]]) -> Option<()> {
    use sunlight_ipc::{self as ipc, sunapp_catalog as api, IpcMsg};
    use sunlight_libc::{sunapp_catalog::MAX_CATALOG_BYTES, write_all, STDOUT};
    let (operation, hash) = match args {
        [] => (api::Operation::List, 0),
        [id] => (
            api::Operation::Query,
            ipc::name_to_u64(core::str::from_utf8(id).ok()?),
        ),
        _ => return None,
    };
    let ep = ipc::nameserver_lookup_timeout(api::ENDPOINT, 500)?;
    let (ptr, cap) = ipc::shm_create(MAX_CATALOG_BYTES, 0).ok()?;
    let result = (|| {
        let request = IpcMsg::with_label(api::REQUEST)
            .word(0, u64::from(api::VERSION))
            .word(1, operation as u64)
            .word(2, hash)
            .with_cap(0, cap);
        let reply = ipc::ipc_call_timeout(ep, request, 5000).ok()?;
        let len = reply.words[2] as usize;
        if reply.label != api::REPLY
            || reply.word_count != 3
            || reply.words[0] != 0
            || len == 0
            || len > MAX_CATALOG_BYTES
        {
            return None;
        }
        write_all(STDOUT, unsafe { core::slice::from_raw_parts(ptr, len) }).ok()?;
        write_all(STDOUT, b"\n").ok()
    })();
    let _ = ipc::shm_free(cap);
    result
}
