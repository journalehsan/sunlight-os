#![cfg_attr(feature = "sunlightos", no_std)]
#![cfg_attr(feature = "sunlightos", no_main)]
extern crate alloc;
#[cfg(any(test, feature = "sunlightos"))]
mod catalog;
#[cfg(not(feature = "sunlightos"))]
fn main() {}

#[cfg(feature = "sunlightos")]
#[no_mangle]
pub unsafe extern "C" fn _start(argc: u64, argv: *const *const u8, _env: *const *const u8) -> ! {
    use sunlight_libc::{exit, write_all};
    let args: alloc::vec::Vec<_> = (1..argc as usize)
        .map(|index| core::ffi::CStr::from_ptr((*argv.add(index)).cast()).to_bytes())
        .collect();
    if let Err(message) = cli(
        &args,
        |path| {
            let fd = sunlight_libc::open(path).map_err(|_| "Cannot open certificate file")?;
            let mut bytes = alloc::vec![0; catalog::LIMIT + 1];
            let result = (|| {
                let mut used = 0;
                while used < bytes.len() {
                    let count = sunlight_libc::read(fd, &mut bytes[used..])
                        .map_err(|_| "Cannot read certificate file")?;
                    if count == 0 {
                        break;
                    }
                    used += count;
                }
                catalog::file(&bytes[..used])
            })();
            let _ = sunlight_libc::close(fd);
            result
        },
        |line| write_all(sunlight_libc::Fd(1), line.as_bytes()).map_err(|_| "Output failed"),
    ) {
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
    const HELP:&str="certificatectrl list [--file FILE] [--filter TEXT] [--sort subject|issuer|expires|source|trust] [--reverse]\ncertificatectrl show [--file FILE] [--filter TEXT] [--sort subject|issuer|expires|source|trust] [--reverse]\ncertificatectrl --help\nCertificate Manager GUI: launch `certificate-manager` from the graphical session.\n";
    let (show, mut rest) = match args {
        [b"list", rest @ ..] => (false, rest),
        [b"show", rest @ ..] => (true, rest),
        [b"help" | b"-h" | b"--help"] => return emit(HELP),
        [b"install" | b"add" | b"remove" | b"update", ..] => {
            return Err("Trust writes unavailable: the approved certificate authorization/update service is not installed; refusing to modify trust.")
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

#[test]
fn help_and_mutation_fail_closed() {
    let mut output = String::new();
    cli(
        &[b"--help"],
        |_| unreachable!(),
        |line| {
            output.push_str(line);
            Ok(())
        },
    )
    .unwrap();
    assert!(output.contains("certificatectrl list"));
    assert!(cli(&[b"install", b"root.der"], |_| unreachable!(), |_| Ok(())).is_err());
}
