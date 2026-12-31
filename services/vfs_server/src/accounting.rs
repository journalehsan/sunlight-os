//! Single dispatcher observations after the operation has returned.
//! No allocator hook, payloads, addresses or changes to the IPC interface.
use super::State;
use core::fmt::Write;
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

pub(super) fn enabled() -> bool {
    option_env!("SUNLIGHT_VFS_LIFECYCLE_TEST") == Some("1")
        && option_env!("SUNLIGHT_MINIX_RW") == Some("1")
}

#[inline(never)]
pub(super) fn sample(state: &State, route: &str, op: u64, checkpoint: bool) {
    if !enabled() {
        return;
    }
    static LAST: AtomicUsize = AtomicUsize::new(0);
    static CHANGES: AtomicUsize = AtomicUsize::new(0);
    let heap = sunlight_libc::alloc::heap_stats().requested_user_bytes;
    let previous = LAST.swap(heap, Relaxed);
    if !checkpoint && (previous == heap || CHANGES.load(Relaxed) >= 512) {
        return;
    }
    if !checkpoint {
        CHANGES.fetch_add(1, Relaxed);
    }
    let (mounts, budget, names) = state.vfs.lock().resource_census();
    let (rows, descriptions) = state.retention.file_census();
    let sessions = state.session_runtimes.len();
    let reserve = state.session_runtimes.capacity() * core::mem::size_of::<(u64, u64, u32)>();
    let mut line = heapless::String::<256>::new();
    if write!(line, "[VFS-ACCT] {route}={op} heap={previous}->{heap} names={names} sessions={sessions}/{reserve} files={rows}/{descriptions} mounts={mounts} budget={budget}").is_ok() {
        sunlight_ipc::debug_log(line.as_str());
    }
}
