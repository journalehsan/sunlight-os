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

/// Opt-in service self-test before admitting callers. Exercise the live
/// namespace without exposing a tmpfs mutation operation to clients.
pub(super) fn mount_lifecycle(state: &State) {
    use sunlight_fs::{FsError, Tmpfs};
    use sunlight_vfs_server::directory::attachment::Error;
    let paths = [
        "/mnt/fat", "/mnt/b", "/mnt/c", "/mnt/d", "/mnt/e", "/mnt/f", "/mnt/g",
    ];
    let owner = &state.namespace;
    let heap = || sunlight_libc::alloc::heap_stats().requested_user_bytes;
    for path in paths {
        state.vfs.lock().mkdir(path, 0, 0, 0o755).unwrap();
    }
    let initial = state.vfs.lock().resource_census();
    let handles = state.vfs.lock().open_handle_count();
    let baseline = heap();
    let attach = |path| owner.publish_attachment(owner.stage_attachment(path, Tmpfs::new(&[]))?);
    let start = sunlight_ipc::monotonic_millis();
    for i in 0..10_000 {
        let id = attach(paths[0]).unwrap();
        assert_eq!(id, 3 + i * 8);
        let h = state.vfs.lock().open(paths[0]).unwrap();
        assert_eq!(
            owner.withdraw_attachment(id),
            Err(Error::Filesystem(FsError::Busy))
        );
        state.vfs.lock().close(h).unwrap();
        owner.withdraw_attachment(id).unwrap();
        assert_eq!(heap(), baseline);
    }
    let ms = sunlight_ipc::monotonic_millis() - start;
    let mut ids = [0; 6];
    for (id, path) in ids.iter_mut().zip(paths) {
        *id = attach(path).unwrap();
    }
    let peak = heap();
    assert_eq!(state.vfs.lock().resource_census().0, 8);
    assert_eq!(
        attach(paths[6]),
        Err(Error::Filesystem(FsError::TooManyOpenFiles))
    );
    owner.withdraw_attachment(ids[0]).unwrap();
    ids[0] = attach(paths[6]).unwrap();
    for id in ids {
        owner.withdraw_attachment(id).unwrap();
    }
    for id in [1, 2] {
        assert_eq!(
            owner.withdraw_attachment(id),
            Err(Error::Filesystem(FsError::OperationNotPermitted))
        );
    }
    assert_eq!(state.vfs.lock().open_handle_count(), handles);
    assert_eq!(
        state.vfs.lock().resource_census(),
        (2, initial.1 - 10007, initial.2)
    );
    assert_eq!(heap(), baseline);
    sunlight_ipc::debug_log(&alloc::format!(
        "[MOUNT-ID] tmpfs=10000 ms={ms} busy=10000 peak=8 full=refused reclaimed=1 retired=10007 heap={baseline}/{peak}/{baseline} handles={handles}"
    ));
}
