//! Power management: shutdown / reboot via the kernel's `PowerCtl` syscall.
//!
//! Ordinary requests return on admission. Powerd completes the selected
//! transition after session settlement. Early init can still invoke S5 directly.

use crate::sys::syscall1;

/// `PowerCtl` syscall number (kernel/src/arch/x86_64/syscall.rs).
const SYS_POWERCTL: u64 = 80;
const POWERCTL_SHUTDOWN: u64 = 0;
const POWERCTL_REBOOT: u64 = 1;

pub fn take_shutdown_request() -> u64 {
    unsafe { syscall1(SYS_POWERCTL, 2) }
}

pub fn request_shutdown() -> i64 {
    unsafe { syscall1(SYS_POWERCTL, 3) as i64 }
}

pub fn finish_shutdown() -> i64 {
    unsafe { syscall1(SYS_POWERCTL, POWERCTL_SHUTDOWN) as i64 }
}

pub fn clear_shutdown_request() {
    unsafe { syscall1(SYS_POWERCTL, 4) };
}

/// Request an ACPI S5 shutdown. Does not return on success.
///
/// # Safety
/// Issues a raw `syscall` instruction; safe to call from any userland
/// context but, like `ProcessExit::exit`, never returns control to the
/// caller when the kernel accepts the request.
pub fn shutdown() -> ! {
    unsafe {
        syscall1(SYS_POWERCTL, POWERCTL_SHUTDOWN);
    }
    // Only reached if the kernel rejected the request (e.g. no ACPI support).
    loop {
        crate::yield_now();
    }
}

/// Queue a restart for the same coordinator as orderly shutdown.
pub fn request_reboot() -> i64 {
    unsafe { syscall1(SYS_POWERCTL, POWERCTL_REBOOT) as i64 }
}

/// Compatibility for non-returning callers. Interactive clients use request_reboot.
pub fn reboot() -> ! {
    let _ = request_reboot();
    loop {
        crate::yield_now();
    }
}
