//! Bounded opt-in boot capture; export the ELF symbol through the host monitor.
use core::sync::atomic::{AtomicU64, Ordering};

const CAPACITY: usize = 65_536;

#[repr(C)]
struct Trace {
    next: AtomicU64,
    rows: [[AtomicU64; 8]; CAPACITY],
}

#[used]
#[no_mangle]
static VFS_WAKE_TRACE: Trace = Trace {
    next: AtomicU64::new(0),
    rows: [const { [const { AtomicU64::new(0) }; 8] }; CAPACITY],
};

#[repr(u64)]
pub(crate) enum Stage {
    Submit = 1,
    Queued,
    ServiceReady,
    Pull,
    Reply,
    ClientReady,
    Consume,
    ReadReturn,
    Dispatch,
    BlockBegin,
    BlockEnd,
}

pub(crate) fn record(stage: Stage, id: u64, pid: u64, data: u64) {
    let index = VFS_WAKE_TRACE.next.fetch_add(1, Ordering::Relaxed) as usize;
    let Some(row) = VFS_WAKE_TRACE.rows.get(index) else {
        return;
    };
    let fields = [
        stage as u64,
        id,
        pid,
        crate::sched::current_cpu_id() as u64,
        crate::timekeeping::global_ticks(),
        crate::arch::x86_64::shadow_clock::monotonic_now_ns(),
        data,
    ];
    for (field, value) in row[1..].iter().zip(fields) {
        field.store(value, Ordering::Relaxed);
    }
    row[0].store(index as u64 + 1, Ordering::Release);
}
