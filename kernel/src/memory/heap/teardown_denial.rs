//! Installed lifecycle fixture only. Scheduler serialization excludes migration
//! and overlapping teardown. Other CPUs continue using the ordinary heap.
use core::alloc::{GlobalAlloc, Layout};
use core::sync::atomic::{AtomicUsize, Ordering};

const OFF: usize = usize::MAX;
static CPU: AtomicUsize = AtomicUsize::new(OFF);

struct Probe;

#[global_allocator]
static PROBE: Probe = Probe;

// SAFETY: forward unchanged layouts and pointers to the normal allocator.
// A selected allocation returns null without touching heap state.
unsafe impl GlobalAlloc for Probe {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let cpu = CPU.load(Ordering::Relaxed);
        if cpu != OFF && cpu == crate::sched::current_cpu_id() {
            return core::ptr::null_mut();
        }
        unsafe { super::ALLOCATOR.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { super::ALLOCATOR.dealloc(ptr, layout) }
    }
}

pub(crate) struct Guard {
    pid: usize,
    phase: &'static str,
    denied: bool,
}

pub(crate) fn begin(process: &crate::process::Process, phase: &'static str) -> Option<Guard> {
    if process.name_str() != "storagectl"
        || !(0..256).any(|fd| {
            process
                .fd_table
                .get(fd)
                .is_some_and(|d| d.handle.is_service())
        })
    {
        return None;
    }
    CPU.store(crate::sched::current_cpu_id(), Ordering::Relaxed);
    let denied = alloc::vec::Vec::<u8>::new().try_reserve(1).is_err();
    Some(Guard {
        pid: process.pid,
        phase,
        denied,
    })
}

impl Drop for Guard {
    fn drop(&mut self) {
        CPU.store(OFF, Ordering::Relaxed);
        let counts = crate::process::fd_table::FdTable::service_description_counts();
        crate::serial_println!(
            "[LC-B] {} pid={} denied={} service={:?}",
            self.phase,
            self.pid,
            self.denied,
            counts
        );
    }
}
