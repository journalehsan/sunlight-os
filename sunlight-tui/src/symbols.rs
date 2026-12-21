#![no_std]
#![no_main]
use core::fmt::{self, Write};
use sunlight_ipc::{debug_log, ProcessExit};
use sunlight_libc::{alloc::SunlightAlloc, Fd};
use sunlight_tui::{
    file_style::{classify, Kind},
    icons::{Icon, IconMode, SymbolProfile},
    output::{writer, ColorMode, Depth, Output},
    theme::Role,
};

#[global_allocator]
static HEAP: SunlightAlloc = SunlightAlloc;
core::arch::global_asm!(".global _start","_start:","and rsp, -16","call {entry}","ud2",entry=sym entry);

fn run(args: &[&str]) -> fmt::Result {
    let mut mode = IconMode::Auto;
    for arg in args.iter().skip(1) {
        mode = IconMode::parse(arg).ok_or(fmt::Error)?;
    }
    let symbols = mode.detect(1);
    let output = Output::detect(1, ColorMode::Auto);
    let mut out = writer::<1024>(1);
    let nl = if output.terminal { "\r\n" } else { "\n" };
    let mark = |icon: Icon| {
        symbols
            .as_ref()
            .and_then(|profile| profile.symbol(icon))
            .map_or_else(|| icon.ascii().as_bytes()[0] as char, |symbol| symbol.glyph)
    };
    let width = usize::from(output.columns.saturating_sub(1));
    let per_row = (width / 16).clamp(1, 7);
    for row in Icon::ALL.chunks(per_row) {
        for &(icon, name) in row {
            write!(
                out,
                "{} {:13} ",
                output.style(Role::Accent, mark(icon)),
                if name == "DirectorySeparator" {
                    "DirSeparator"
                } else {
                    name
                }
            )?;
        }
        out.write_str(nl)?;
    }
    for (kind, name) in [
        (Kind::Directory, "src/"),
        (Kind::File, "main.rs"),
        (Kind::File, "test.py"),
        (Kind::File, "sun.zip"),
        (Kind::Executable, "run"),
    ] {
        let (role, icon) = classify(kind, name);
        write!(
            out,
            "{}  ",
            output.style(role, format_args!("{} {name}", mark(icon)))
        )?;
    }
    write!(
        out,
        "{nl}{} SunlightOS   {} CPU 2   {} Memory 2 GiB   {} 12:00  [sample]{nl}",
        mark(Icon::Sunlight),
        mark(Icon::Cpu),
        mark(Icon::Memory),
        mark(Icon::Clock)
    )?;
    let folder = mark(Icon::Folder);
    let file = mark(Icon::File);
    write!(out,"123456789|123456789|123456789|{nl}{folder}{file}{folder}{file}{folder}{file}{folder}{file}.|{folder} {file} {folder} {file} .|123456789|{nl}")?;
    if output.depth != Depth::Plain {
        write!(out,"\x1b[30;47m {folder} café Ω \x1b[1m{file} bold \x1b[0m\x1b[7m {folder} selected \x1b[0m  ASCII: d f rs{nl}")?;
        write!(
            out,
            "\x1b[44;37m {} dev \x1b[34;42m{}\x1b[30m {} main \x1b[0;32m{}\x1b[0m {} {nl}",
            mark(Icon::Folder),
            mark(Icon::PowerlineRight),
            mark(Icon::Branch),
            mark(Icon::PowerlineRight),
            mark(Icon::Prompt)
        )?;
    }
    out.flush()?;
    debug_log(if symbols.is_some() {
        "[ICON01] material-v1\n"
    } else {
        "[ICON01] ascii\n"
    });
    Ok(())
}
extern "C" fn entry(argc: u64, argv: *const *const u8, envp: *const *const u8) -> ! {
    sunlight_libc::env::init(envp);
    let mut args = [""; 3];
    let count = unsafe { sunlight_libc::crt0::collect_utf8_args(argc, argv, &mut args, 64) };
    if count as u64 != argc || run(&args[..count]).is_err() {
        let _ = sunlight_libc::write_all(
            Fd(2),
            b"symbols: output failed or invalid --icons=auto|always|never\n",
        );
        ProcessExit::exit(1)
    }
    ProcessExit::exit(0)
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    ProcessExit::exit(1)
}
