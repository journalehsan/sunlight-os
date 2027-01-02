use super::{balance::Balance, ALLOCATOR};
use core::alloc::{GlobalAlloc, Layout};
use core::ptr::NonNull;
use core::sync::atomic::{AtomicBool, Ordering};
use spin::Mutex;

static COUNTS: Mutex<Balance> = Mutex::new(Balance::EMPTY);
static MISSED: AtomicBool = AtomicBool::new(false);

fn record(layout: Layout, allocating: bool, success: bool) {
    if let Some(mut counts) = COUNTS.try_lock() {
        counts.record(layout.size(), allocating, success);
    } else {
        MISSED.store(true, Ordering::Relaxed);
    }
}

struct Probe;
#[global_allocator]
static PROBE: Probe = Probe;

// SAFETY: identical first-fit allocator and Layout contract as LockedHeap.
// Hold the existing guard through recording. No extra blocking or logging.
unsafe impl GlobalAlloc for Probe {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mut heap = ALLOCATOR.lock();
        let result = heap.allocate_first_fit(layout);
        record(layout, true, result.is_ok());
        result.map_or(core::ptr::null_mut(), NonNull::as_ptr)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let mut heap = ALLOCATOR.lock();
        unsafe { heap.deallocate(NonNull::new_unchecked(ptr), layout) };
        record(layout, false, true);
    }
}

pub(crate) fn report(ticks: u64) {
    let (used, b) = {
        let heap = ALLOCATOR.lock();
        let Some(counts) = COUNTS.try_lock() else {
            MISSED.store(true, Ordering::Relaxed);
            return;
        };
        (heap.used(), *counts)
    };
    crate::serial_println!("[DEV-BALANCE] ticks={} seq={} alloc={} free={} fail={} blocks={} requested={} occupied={} invalid={}",
        ticks,b.sequence,b.allocations,b.frees,b.failures,b.blocks,b.requested,used,b.invalid || MISSED.load(Ordering::Relaxed));
    // Keep serial traffic bounded. Report exact counts at power-of-two
    // sizes and aggregate requested bytes across every layout above.
    crate::serial_println!(
        "[DEV-SIZES] ticks={} b16={} b32={} b64={} b128={} b256={} b512={} larger={}",
        ticks,
        b.live[16],
        b.live[32],
        b.live[64],
        b.live[128],
        b.live[256],
        b.live[512],
        b.live[513]
    );
}

pub(crate) fn bytes<T>(v: &alloc::vec::Vec<T>) -> usize {
    v.capacity() * core::mem::size_of::<T>()
}

pub(crate) fn queue<T>(v: &alloc::collections::VecDeque<T>) -> usize {
    v.capacity() * core::mem::size_of::<T>()
}

pub(crate) fn inventory(ticks: u64, sched: &crate::sched::Scheduler) {
    #[cfg(feature = "vfs_c2e_candidate")]
    {
        use crate::ipc::vfs_registration::executable::{BufferSlot, Input};
        crate::serial_println!(
            "[DEV-STAGING] ticks={} buffer={} window={}",
            ticks,
            u8::from(BufferSlot::occupied()),
            u8::from(Input::window_live())
        );
    }
    crate::process::address_space::report_ledgers(ticks, sched);
    if let Some((ordinary, service)) = crate::process::fd_table::pool_bytes() {
        crate::serial_println!(
            "[DEV-POOL] ticks={} ordinary={} service={}",
            ticks,
            ordinary,
            service
        );
    } else {
        crate::serial_println!("[DEV-GAP] ticks={} site=descriptions", ticks);
    }
    let mut ipc = 0;
    let mut deferred = 0;
    let mut owned = 0;
    let mut mapped = 0;
    let mut caps = 0;
    let mut args = 0;
    for p in &sched.processes {
        ipc += queue(&p.ipc_queue);
        deferred += queue(&p.deferred_reply_targets);
        owned += bytes(&p.owned_shared);
        mapped += bytes(&p.mapped_shared);
        caps += bytes(&p.capabilities);
        args += bytes(&p.proc_args);
    }
    crate::serial_println!("[DEV-CAPACITY] ticks={} tasks={} call={} recv={} ipc={} deferred={} owned={} mapped={} caps={} args={}",
        ticks, bytes(&sched.processes), bytes(&sched.ipc_call_deadline_slots), bytes(&sched.ipc_recv_deadline_slots),
        ipc, deferred, owned, mapped, caps, args);
    report(ticks);
}
