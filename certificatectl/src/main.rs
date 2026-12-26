#![cfg_attr(feature = "sunlightos", no_std)]
#![cfg_attr(feature = "sunlightos", no_main)]
extern crate alloc;
#[cfg(any(test, feature = "sunlightos"))]
mod catalog;
#[cfg(feature = "sunlightos")]
mod manager;
#[cfg(not(feature = "sunlightos"))]
fn main() {}

#[cfg(feature = "sunlightos")]
#[no_mangle]
pub unsafe extern "C" fn _start(argc: u64, argv: *const *const u8, _env: *const *const u8) -> ! {
    use sunlight_libc::{exit, write_all};
    let args: alloc::vec::Vec<_> = (1..argc as usize)
        .map(|index| core::ffi::CStr::from_ptr((*argv.add(index)).cast()).to_bytes())
        .collect();
    match args.as_slice() {
        [] | [b"gui"] => manager::run(None),
        [b"gui", path] => manager::run(Some(path)),
        [path] if !path.starts_with(b"-") && (path.starts_with(b"/") || path.contains(&b'.')) => {
            manager::run(Some(path))
        }
        _ => {}
    }
    if let Err(message) = cli(&args, manager::load, |line| {
        write_all(sunlight_libc::Fd(1), line.as_bytes()).map_err(|_| "Output failed")
    }) {
        let _ = write_all(sunlight_libc::Fd(2), message.as_bytes());
        let _ = write_all(sunlight_libc::Fd(2), b"\n");
        exit(1)
    }
    exit(0)
}
#[cfg(feature = "sunlightos")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    sunlight_libc::exit(1)
}
#[cfg(any(test, feature = "sunlightos"))]
fn cli(
    args: &[&[u8]],
    load: impl Fn(&[u8]) -> Result<alloc::vec::Vec<catalog::Entry>, &'static str>,
    mut emit: impl FnMut(&str) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    const HELP:&str="certificatectl gui [FILE] | FILE\ncertificatectl list|show [--file FILE] [--filter TEXT] [--sort subject|issuer|expires|source|trust] [--reverse]\n";
    let (show, mut rest) = match args {
        [b"list", rest @ ..] => (false, rest),
        [b"show", rest @ ..] => (true, rest),
        [b"help" | b"-h" | b"--help"] => return emit(HELP),
        [b"install" | b"add" | b"remove", ..] => {
            return Err("Trust writes unavailable: no certificate authorization service.")
        }
        _ => return Err(HELP),
    };
    let (mut file, mut query, mut sort, mut reverse) = (None, "", None, false);
    while !rest.is_empty() {
        rest = match rest {
            [b"--file", path, tail @ ..] if file.is_none() => {
                file = Some(*path);
                tail
            }
            [b"--filter", value, tail @ ..] => {
                query = core::str::from_utf8(value).map_err(|_| "Invalid filter")?;
                tail
            }
            [b"--sort", key, tail @ ..] => {
                sort = Some(
                    catalog::HEADERS
                        .iter()
                        .position(|name| name.as_bytes().eq_ignore_ascii_case(key))
                        .ok_or(HELP)?,
                );
                tail
            }
            [b"--reverse", tail @ ..] => {
                reverse = true;
                tail
            }
            _ => return Err(HELP),
        }
    }
    let entries = file.map_or_else(catalog::roots, load)?;
    for index in catalog::rows(&entries, query, sort, reverse) {
        let entry = &entries[index];
        if !show {
            emit(&alloc::format!("{}\n", entry.fields[0]))?;
            continue;
        }
        emit(&alloc::format!("Certificate {}\n", index + 1))?;
        for (tab, title) in ["General", "Details", "Certification Path"]
            .iter()
            .enumerate()
        {
            emit(&alloc::format!("{title}:\n"))?;
            for line in catalog::details(entry, tab) {
                emit(&line)?;
                emit("\n")?;
            }
        }
    }
    Ok(())
}

#[test]
fn inspect_filtered_bundle() {
    let mut output = String::new();
    cli(
        &[
            b"show",
            b"--file",
            b"bundle",
            b"--filter",
            b"mozilla",
            b"--sort",
            b"issuer",
        ],
        |_| catalog::file(webpki_root_certs::TLS_SERVER_ROOT_CERTS[0].as_ref()),
        |line| {
            output.push_str(line);
            Ok(())
        },
    )
    .unwrap();
    assert!(output.contains("SHA-256:") && output.contains("Exact match:"));
}
