//! Isolated allocator probe. Keep this binary single-test so unrelated allocators
//! cannot contribute to a measured interval. The Linux fixture is read only.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    collections::BTreeSet,
    hint::black_box,
    path::PathBuf,
    sync::atomic::{AtomicIsize, Ordering::Relaxed},
};
use sunlight_fs::{mode, BlockDevice, BlockError, NullDevice, RamEntry, Tmpfs, Vfs};

static ALLOW: AtomicIsize = AtomicIsize::new(-1);
struct Counting;
#[global_allocator]
static ALLOCATOR: Counting = Counting;
static REQUESTED: AtomicIsize = AtomicIsize::new(0);

// SAFETY: all pointers and layouts are forwarded unchanged to System.
// Counter updates do not allocate. The default realloc uses these same hooks.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ALLOW.load(Relaxed) >= 0 && ALLOW.fetch_sub(1, Relaxed) == 0 {
            return std::ptr::null_mut();
        }
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            REQUESTED.fetch_add(layout.size() as isize, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) };
        REQUESTED.fetch_sub(layout.size() as isize, Relaxed);
    }
}

struct Disk(Vec<u8>);
impl BlockDevice for Disk {
    fn block_count(&self) -> u64 {
        (self.0.len() / 512) as u64
    }
    fn read_block(&mut self, lba: u64, out: &mut [u8; 512]) -> Result<(), BlockError> {
        let offset = lba as usize * 512;
        out.copy_from_slice(&self.0[offset..offset + 512]);
        Ok(())
    }
    fn write_block(&mut self, lba: u64, data: &[u8; 512]) -> Result<(), BlockError> {
        let offset = lba as usize * 512;
        self.0[offset..offset + 512].copy_from_slice(data);
        Ok(())
    }
    fn flush(&mut self) -> Result<(), BlockError> {
        Ok(())
    }
}

#[test]
#[ignore = "requires MINIX_FIXTURES and a dedicated test process"]
fn orphan_set_retains_one_empty_node_until_unmount() {
    const ROOT: &str = "/mnt/minix-test";
    const PATH: &str = "/mnt/minix-test/alias03a";
    static SEED: &[RamEntry] = &[
        RamEntry::dir("/mnt", 0, 0, mode::DIR_755),
        RamEntry::dir(ROOT, 0, 0, mode::DIR_755),
    ];
    let bytes = || REQUESTED.load(Relaxed);
    let initial = bytes();
    let mut set = BTreeSet::new();
    set.insert(black_box(2u32));
    assert!(set.remove(&2));
    black_box(&set);
    let node = bytes() - initial;
    drop(set);
    assert_eq!(bytes(), initial);

    let mut fs = Vfs::<NullDevice>::new();
    fs.mount_tmpfs("/", Tmpfs::new(SEED)).unwrap();
    let path = PathBuf::from(std::env::var_os("MINIX_FIXTURES").unwrap()).join("empty.img");
    let fixture = std::fs::read(path).unwrap();
    let before = bytes();
    let mount = fs
        .mount_minix_rw(ROOT, 42, Box::new(Disk(fixture.clone())), || {
            1_700_000_000_000_000_000
        })
        .unwrap();
    let baseline = fs.minix_usage(mount).unwrap();
    let mounted = bytes();
    let file = fs.create_file_exclusive(PATH, 0, 0, 0o600).unwrap();
    fs.close(file).unwrap();
    fs.unlink(PATH).unwrap();
    assert_eq!(bytes(), mounted);
    let mut pinned = 0;
    for _ in 0..1000 {
        let file = fs.create_file_exclusive(PATH, 0, 0, 0o600).unwrap();
        fs.unlink(PATH).unwrap();
        pinned = bytes() - mounted;
        let paths = fs.minix_open_census(mount).unwrap().path_capacity_bytes;
        assert_eq!(pinned, node + paths as isize);
        fs.close(file).unwrap();
        assert_eq!(fs.minix_usage(mount).unwrap(), baseline);
        assert_eq!(fs.minix_diagnostics(mount).unwrap().orphans, 0);
        assert_eq!(bytes() - mounted, node);
    }
    fs.unmount(mount).unwrap();
    assert_eq!(bytes(), before);
    // Fresh in-memory mounts isolate each terminal fence. Deny the zone
    // list, pending vector and first sector in turn.
    for allowance in 0..3 {
        let mount = fs.mount_minix_rw(ROOT, 42, Box::new(Disk(fixture.clone())), || 0).unwrap();
        let file = fs.create_file_exclusive(PATH, 0, 0, 0o600).unwrap();
        fs.write(file, 0, b"x").unwrap();
        fs.unlink(PATH).unwrap();
        ALLOW.store(allowance, Relaxed);
        let result = fs.close(file);
        assert_eq!(ALLOW.swap(-1, Relaxed), -1);
        assert_eq!(result, Err(sunlight_fs::FsError::Io));
        assert_eq!(fs.close(file), Err(sunlight_fs::FsError::BadHandle));
        let pins = fs.minix_open_census(mount).unwrap();
        assert_eq!((pins.mount_handles, pins.inode_references), (0, 0));
        let state = fs.minix_diagnostics(mount).unwrap();
        assert!(state.fenced);
        assert_eq!((state.orphans, state.staged), (1, 0));
        assert_eq!(fs.unmount(mount), Err(sunlight_fs::FsError::Io));
        fs = Vfs::<NullDevice>::new();
        fs.mount_tmpfs("/", Tmpfs::new(SEED)).unwrap();
    }
    println!("orphan cycles=1000 empty_set_node={node} pinned_delta={pinned} settled_delta={node} post_unmount_delta=0");
}
