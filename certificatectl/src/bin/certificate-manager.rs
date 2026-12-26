#![cfg_attr(feature = "sunlightos", no_std)]
#![cfg_attr(feature = "sunlightos", no_main)]

extern crate alloc;

#[cfg(any(test, feature = "sunlightos"))]
fn document_argument(argc: u64, argv: *const *const u8) -> Option<&'static [u8]> {
    for index in 1..argc as usize {
        let argument = unsafe { core::ffi::CStr::from_ptr((*argv.add(index)).cast()).to_bytes() };
        if !argument.starts_with(b"--sunlight-launch=") {
            return Some(argument);
        }
    }
    None
}

#[cfg(feature = "sunlightos")]
#[path = "../catalog.rs"]
mod catalog;
#[cfg(feature = "sunlightos")]
#[path = "../manager.rs"]
mod manager;

#[cfg(feature = "sunlightos")]
#[no_mangle]
pub unsafe extern "C" fn _start(argc: u64, argv: *const *const u8, _env: *const *const u8) -> ! {
    let path = document_argument(argc, argv);
    manager::run(path);
    sunlight_libc::exit(0)
}

#[cfg(feature = "sunlightos")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    sunlight_libc::exit(1)
}

#[cfg(not(feature = "sunlightos"))]
fn main() {}

#[cfg(test)]
mod tests {
    use super::document_argument;

    #[test]
    fn ignores_launcher_trace_argument() {
        let args = [
            b"/bin/certificate-manager\0".as_ptr(),
            b"--sunlight-launch=7:dock:42\0".as_ptr(),
        ];
        assert!(document_argument(args.len() as u64, args.as_ptr()).is_none());
    }
}
