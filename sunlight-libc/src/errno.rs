//! POSIX-compatible errno support for SunlightOS.
//!
//! Uses TLS via the FS segment once `tls::init_tls()` has been called.
//! Falls back to a global AtomicI32 before that (early _start only).

#[cfg(not(target_os = "linux"))]
use core::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use crate::sys::Errno;

pub const EPERM: i32 = 1;
pub const ENOENT: i32 = 2;
pub const EIO: i32 = 5;
pub const E2BIG: i32 = 7;
pub const EOVERFLOW: i32 = 75;
pub const EBADF: i32 = 9;
pub const EAGAIN: i32 = 11;
pub const EPIPE: i32 = 32;
pub const ENOMEM: i32 = 12;
pub const ENOSPC: i32 = 28;
pub const EACCES: i32 = 13;
pub const EFAULT: i32 = 14;
pub const EILSEQ: i32 = 84;
pub const EINVAL: i32 = 22;
pub const ENOSYS: i32 = 38;
pub const ENOTTY: i32 = 25;
pub const EOPNOTSUPP: i32 = 95;
pub const ENOTCONN: i32 = 107;
pub const EAFNOSUPPORT: i32 = 97;
pub const EADDRINUSE: i32 = 98;
pub const ENETUNREACH: i32 = 101;
pub const ECONNABORTED: i32 = 103;
pub const ECONNRESET: i32 = 104;
pub const EISCONN: i32 = 106;
pub const ETIMEDOUT: i32 = 110;
pub const ECONNREFUSED: i32 = 111;
pub const EHOSTUNREACH: i32 = 113;
pub const EALREADY: i32 = 114;
pub const EINPROGRESS: i32 = 115;
pub const EISDIR: i32 = 21;
pub const ENOTDIR: i32 = 20;

#[cfg(not(target_os = "linux"))]
static ERRNO_FALLBACK: AtomicI32 = AtomicI32::new(0);
#[cfg(not(target_os = "linux"))]
static TLS_READY: AtomicBool = AtomicBool::new(false);

/// Called by `tls::init_tls()` after FS_BASE is set up.
pub(crate) fn mark_tls_ready() {
    #[cfg(not(target_os = "linux"))]
    TLS_READY.store(true, Ordering::Release);
}

#[cfg(target_os = "linux")]
pub unsafe extern "C" fn __errno_location() -> *mut i32 {
    extern "C" {
        #[link_name = "__errno_location"]
        fn host_errno() -> *mut i32;
    }
    host_errno()
}

/// C ABI entry point: `int *__errno_location(void)`.
///
/// Returns the per-thread errno cell via `fs:8` when TLS is ready,
/// or the global fallback before that.
#[cfg_attr(
    all(not(test), any(target_os = "none", target_os = "sunlightos")),
    no_mangle
)]
#[cfg(not(target_os = "linux"))]
pub unsafe extern "C" fn __errno_location() -> *mut i32 {
    if !TLS_READY.load(Ordering::Acquire) {
        return ERRNO_FALLBACK.as_ptr() as *mut i32;
    }
    // Read the TCB self-pointer from fs:0, then return the errno cell at +8.
    let tcb_ptr: usize;
    core::arch::asm!(
        "mov {}, fs:0",
        out(reg) tcb_ptr,
        options(readonly, nostack, preserves_flags)
    );
    (tcb_ptr + 8) as *mut i32
}

pub fn set_errno(e: i32) {
    unsafe {
        *__errno_location() = e;
    }
}

pub fn get_errno() -> i32 {
    unsafe { *__errno_location() }
}

#[cfg(all(test, target_os = "linux"))]
#[test]
fn hosted_errno_is_thread_local() {
    extern crate std;
    let parent = unsafe { __errno_location() } as usize;
    let child = std::thread::spawn(|| unsafe { __errno_location() } as usize);
    assert_ne!(parent, child.join().unwrap());
}

pub fn set_from_errno(e: Errno) {
    let code = match e {
        Errno::Failed => EIO,
        Errno::Again => EAGAIN,
        Errno::Inval => EINVAL,
        Errno::TooBig => E2BIG,
        Errno::NoEntry => ENOENT,
        Errno::Access => EACCES,
        Errno::BadFd => EBADF,
        Errno::IsDir => EISDIR,
        Errno::NotDir => ENOTDIR,
        Errno::BrokenPipe => EPIPE,
        Errno::NoSpace => ENOSPC,
        Errno::NoMemory => ENOMEM,
        Errno::Busy => 16,
        Errno::Exists => 17,
        Errno::Unsupported => 95,
        Errno::BufferTooSmall => 34,
        Errno::ReadOnly => 30,
        Errno::NotEmpty => 39,
        Errno::NotConnected => ENOTCONN,
    };
    set_errno(code);
}
