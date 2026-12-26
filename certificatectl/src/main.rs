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
    let arg = if argc > 1 {
        core::ffi::CStr::from_ptr((*argv.add(1)).cast()).to_bytes()
    } else {
        b""
    };
    match arg {
        b"list" => {
            for root in webpki_root_certs::TLS_SERVER_ROOT_CERTS {
                if let Ok(entry) = catalog::Entry::parse(root.as_ref()) {
                    let _ = write_all(
                        sunlight_libc::Fd(1),
                        alloc::format!("{}\n", entry.fields[0]).as_bytes(),
                    );
                }
            }
        }
        b"install" | b"add" | b"remove" => {
            let _ = write_all(
                sunlight_libc::Fd(2),
                b"Trust writes unavailable: no certificate authorization service.\n",
            );
            exit(1)
        }
        b"" | b"gui" => manager::run(None),
        path if path.starts_with(b"/") || path.contains(&b'.') => manager::run(Some(path)),
        _ => {
            let _ = write_all(
                sunlight_libc::Fd(1),
                b"certificatectl [gui | list | FILE]\n",
            );
        }
    }
    exit(0)
}
#[cfg(feature = "sunlightos")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    sunlight_libc::exit(1)
}
