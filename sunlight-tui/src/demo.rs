#![no_std]
#![no_main]
use core::fmt::{self, Write};
use sunlight_ipc::{debug_log, ProcessExit};
use sunlight_libc::{
    alloc::{heap_stats, SunlightAlloc},
    Fd,
};
use sunlight_tui::{
    formatting::{Bytes, Meter, Percent, Text},
    output::{writer, ColorMode, Output},
    theme::Role,
};

#[global_allocator]
static HEAP: SunlightAlloc = SunlightAlloc;
core::arch::global_asm!(".global _start","_start:","and rsp, -16","call {entry}","ud2",entry=sym entry);

fn render(out: &mut impl Write, profile: Output) -> fmt::Result {
    let newline = if profile.terminal { "\r\n" } else { "\n" };
    let narrow = profile.columns < 32;
    for (role, name, size) in [
        (Role::Directory, "docs/", 4096),
        (Role::Executable, "build", 131072),
        (Role::Link, "latest", 12),
        (Role::Archive, "logs.gz", 3145728),
        (Role::Source, "main.rs", 768),
    ] {
        let mut value = Text::<32>::new();
        write!(value, "{}", Bytes(Some(size)))?;
        if narrow {
            write!(
                out,
                "{} {}{newline}",
                profile.style(role, name),
                value.as_str()
            )?
        } else {
            write!(
                out,
                "{} {:>10}{newline}",
                profile.style(role, format_args!("{name:<16}")),
                value.as_str()
            )?
        }
    }
    for (role, label, used) in [
        (Role::Success, "OK", 4250),
        (Role::Warning, "Warning", 9210),
    ] {
        write!(out, "{}", profile.style(role, format_args!("{label:<7}")))?;
        if profile.terminal && !narrow {
            write!(out, " [{}]", profile.style(role, Meter(used, 14, false)))?
        }
        write!(out, " {}{newline}", Percent(Some(used)))?;
    }
    Ok(())
}
fn run(args: &[&str]) -> fmt::Result {
    let mut mode = ColorMode::Auto;
    let mut narrow = false;
    for arg in args.iter().skip(1) {
        if *arg == "--narrow" {
            narrow = true
        } else {
            mode = ColorMode::parse(arg).ok_or(fmt::Error)?
        }
    }
    let mut profile = Output::detect(1, mode);
    if narrow && profile.terminal {
        profile.columns = profile.columns.min(24)
    }
    let mut out = writer::<1024>(1);
    render(&mut out, profile)?;
    out.flush()?;
    let stats = heap_stats();
    let mut receipt = Text::<192>::new();
    writeln!(
        receipt,
        "TUI01 DEMO tty={} depth={:?} cols={} bytes={} writes={} allocs={} peak={}",
        profile.terminal,
        profile.depth,
        profile.columns,
        out.sent,
        out.writes,
        stats.allocation_count,
        stats.high_water_allocated_bytes
    )?;
    debug_log(receipt.as_str());
    Ok(())
}
extern "C" fn entry(argc: u64, argv: *const *const u8, envp: *const *const u8) -> ! {
    sunlight_libc::env::init(envp);
    let mut args = [""; 3];
    let count = unsafe { sunlight_libc::crt0::collect_utf8_args(argc, argv, &mut args, 64) };
    if count as u64 != argc || run(&args[..count]).is_err() {
        let _ = sunlight_libc::write_all(
            Fd(2),
            b"tui-demo: output failed or invalid --color=auto|always|never [--narrow]\n",
        );
        ProcessExit::exit(1)
    }
    ProcessExit::exit(0)
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    ProcessExit::exit(1)
}
