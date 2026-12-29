use crate::{trampoline, Failure};
use compat_windows::pe::Image;
use sunlight_libc::{mman::*, sys, waitpid};

const THREAD_SPAWN: u64 = 22;
const MAP_FIXED_NOREPLACE: u64 = 0x100000;
const STACK: usize = 65536;

fn protect(addr: usize, flags: u32) -> Result<(), Failure> {
    let result = unsafe { sys::syscall3(sys::SYS_MPROTECT, addr as u64, 4096, flags as u64) };
    if result != 0 {
        return Err(Failure::Protect);
    }
    Ok(())
}

pub fn run(image: Image<'_>) -> Result<u8, Failure> {
    let stack = mmap(
        core::ptr::null_mut(),
        STACK,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS | MAP_NATIVE_THREAD,
        -1,
        0,
    )
    .map_err(|_| Failure::Stack)?;
    // The aligned pair is both the kernel startup record and the PE stack.
    let top = unsafe { stack.add(STACK - 16).cast::<usize>() };
    unsafe {
        top.write(trampoline::finish as *const () as usize);
        top.add(1).write(0);
    }
    let result = map_and_start(image, top);
    // If wait failed, the thread can still be running. Group exit owns
    // both mappings in that case, never unmap a live thread's stack.
    if !matches!(result, Err(Failure::Wait)) {
        munmap(stack, STACK).map_err(|_| Failure::Unmap)?;
    }
    result
}

fn map_and_start(image: Image<'_>, top: *mut usize) -> Result<u8, Failure> {
    // libc's public mmap wrapper gates NOREPLACE on a Display feature.
    // Reserve the entire image atomically via the same native ABI.
    let raw = unsafe {
        sys::syscall6(
            sys::SYS_MMAP,
            image.base as u64,
            image.size as u64,
            (PROT_READ | PROT_WRITE) as u64,
            (MAP_PRIVATE | MAP_ANONYMOUS) as u64 | MAP_FIXED_NOREPLACE,
            u64::MAX,
            0,
        )
    };
    let base = sys::check(raw).map_err(|_| Failure::Base)? as usize;
    let result = (|| {
        if base != image.base {
            return Err(Failure::Base);
        }
        let entry = base + image.rva;
        // parse bounds both slices to separate pages. Anonymous padding is zero.
        unsafe {
            core::ptr::copy_nonoverlapping(
                image.headers.as_ptr(),
                base as *mut u8,
                image.headers.len(),
            );
            core::ptr::copy_nonoverlapping(image.code.as_ptr(), entry as *mut u8, image.code.len());
        }
        protect(base, PROT_READ)?;
        protect(entry, PROT_READ | PROT_EXEC)?;
        let tid = sys::check(unsafe { sys::syscall3(THREAD_SPAWN, entry as u64, top as u64, 0) })
            .map_err(|_| Failure::Spawn)?;
        waitpid(tid)
            .map(|status| status as u8)
            .map_err(|_| Failure::Wait)
    })();
    if !matches!(result, Err(Failure::Wait)) {
        munmap(base as *mut u8, image.size).map_err(|_| Failure::Unmap)?;
    }
    result
}
