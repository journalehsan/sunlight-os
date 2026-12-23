//! RunAs frontend for local command authorization and typed account operations.

#![no_std]
#![no_main]

extern crate alloc;

mod account_prompt;
#[global_allocator]
static ALLOCATOR: linked_list_allocator::LockedHeap = linked_list_allocator::LockedHeap::empty();
static mut HEAP: [u8; 4 * 1024 * 1024] = [0; 4 * 1024 * 1024];

fn stdout_write(s: &str) {
    let mut data = s.as_bytes();
    while !data.is_empty() {
        match sunlight_libc::write(sunlight_libc::STDOUT, data) {
            Ok(n) if n > 0 => data = &data[n..],
            _ => break,
        }
    }
}

macro_rules! println {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let mut buf = heapless::String::<256>::new();
        let _ = write!(&mut buf, $($arg)*);
        $crate::stdout_write(&buf);
        $crate::stdout_write("\n");
    }};
}

mod runas_command;
#[cfg(feature = "vfs-consent")]
mod runas_vfs_consent;

/// Maximum argv entries we forward to the executed command.
const MAX_ARGS: usize = 16;

/// Borrow argv strings out of the exec-time stack arena.
/// SAFETY: argc/argv come from the kernel's SysV stack marshalling.
unsafe fn collect_args<'a>(argc: u64, argv: *const *const u8, out: &mut [&'a str]) -> usize {
    if argv.is_null() {
        return 0;
    }
    let mut count = 0;
    for i in 0..(argc as usize).min(out.len()) {
        let ptr = *argv.add(i);
        if ptr.is_null() {
            break;
        }
        let mut len = 0;
        while len < 256 && *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = core::slice::from_raw_parts(ptr, len);
        out[count] = core::str::from_utf8(slice).unwrap_or("");
        count += 1;
    }
    count
}

#[no_mangle]
pub extern "C" fn _start(argc: u64, argv: *const *const u8) -> ! {
    unsafe {
        ALLOCATOR
            .lock()
            .init(core::ptr::addr_of_mut!(HEAP).cast::<u8>(), 4 * 1024 * 1024);
    }
    if argc > MAX_ARGS as u64 {
        sunlight_libc::exit(2);
    }
    let mut storage = [""; MAX_ARGS];
    let count = unsafe { collect_args(argc, argv, &mut storage) };

    #[cfg(feature = "vfs-consent")]
    if matches!(storage[1], "--vfs-work" | "--vfs-review") {
        sunlight_libc::exit(runas_vfs_consent::run(&storage[1..count]));
    }
    #[cfg(feature = "vfs-consent")]
    if storage[1] == "--vfs-runas-probe" {
        sunlight_libc::exit(runas_command::probe(&storage[1..count]));
    }

    if count > 1 && storage[1].starts_with("--group-") {
        sunlight_libc::exit(account_prompt::run(&storage[..count]));
    }
    if count < 2 {
        println!("usage: runas --group-<operation> [args...]");
        println!("       runas --user LOGIN /bin/COMMAND [absolute operands]");
        sunlight_libc::exit(2);
    }
    if storage[1] == "--user" {
        sunlight_libc::exit(runas_command::run(&storage[..count]));
    }
    println!("runas: command elevation is unavailable");
    sunlight_libc::exit(1);
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("runas: PANIC: {}", info);
    sunlight_libc::exit(1);
}
