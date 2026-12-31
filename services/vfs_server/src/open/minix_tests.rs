extern crate std;
use super::*;
use alloc::{boxed::Box, vec::Vec};
use sunlight_fs::{mode, BlockError, RamEntry, Tmpfs};

// Measure the actual Arc request, including the strong and weak counters.
// Only this probe's allocation uses the forwarding allocator.
struct Requested<'a>(&'a core::cell::Cell<usize>);

// SAFETY: layouts and pointers are forwarded unchanged to Global. The cell
// outlives the one allocation and is only observed by this test thread.
unsafe impl alloc::alloc::Allocator for Requested<'_> {
    fn allocate(
        &self,
        layout: core::alloc::Layout,
    ) -> Result<core::ptr::NonNull<[u8]>, alloc::alloc::AllocError> {
        let ptr = alloc::alloc::Global.allocate(layout)?;
        self.0.set(self.0.get() + layout.size());
        Ok(ptr)
    }

    unsafe fn deallocate(&self, ptr: core::ptr::NonNull<u8>, layout: core::alloc::Layout) {
        self.0.set(self.0.get() - layout.size());
        unsafe { alloc::alloc::Global.deallocate(ptr, layout) }
    }
}

// Writable private memory copy. The fixture file is never opened for writing.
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
#[ignore = "uses the Linux MINIX fixture in tools/minix/rw.sh"]
fn independent_callers_append_dup_and_retirement() {
    const ROOT: &str = "/mnt/minix-test";
    const PATH: &str = "/mnt/minix-test/shared";
    static SEED: &[RamEntry] = &[
        RamEntry::dir("/mnt", 0, 0, mode::DIR_755),
        RamEntry::dir(ROOT, 0, 0, mode::DIR_755),
    ];
    let fixture =
        std::path::PathBuf::from(std::env::var_os("MINIX_FIXTURES").unwrap()).join("empty.img");
    let mut fs = Vfs::<NullDevice>::new();
    fs.mount_tmpfs("/", Tmpfs::new(SEED)).unwrap();
    let mount = fs
        .mount_minix_rw(
            ROOT,
            42,
            Box::new(Disk(std::fs::read(fixture).unwrap())),
            || 1_700_000_000_000_000_000,
        )
        .unwrap();
    let baseline = fs.minix_usage(mount).unwrap();
    let initial_opens = fs.minix_open_census(mount).unwrap();
    std::println!("census before usage={baseline:?} opens={initial_opens:?}");
    let first = fs.create_file_exclusive(PATH, 123, 456, 0o660).unwrap();
    let second = fs.open(PATH).unwrap();
    let shared = Arc::new(Mutex::new(fs));
    let a = Caller {
        pid: 1,
        incarnation: 2,
        address_space_generation: 3,
    };
    let b = Caller {
        pid: 4,
        incarnation: 5,
        address_space_generation: 6,
    };
    let mut table = Table::<3>::new();
    let x = table
        .insert(a, File::new(shared.clone(), first), Access::ReadWrite)
        .unwrap();
    let y = table
        .insert(b, File::new(shared.clone(), second), Access::ReadWrite)
        .unwrap();
    let alias = table.duplicate(a, x).unwrap();
    #[cfg(feature = "vfs-c1e2-test")]
    assert_eq!(table.census(), (3, 2));
    assert_eq!(table.capacity(), Err(FsError::TooManyOpenFiles));
    assert_eq!(table.read(b, x, &mut [0]), Err(FsError::BadHandle));
    assert_eq!(table.close(a, y), Err(FsError::BadHandle));
    assert_eq!(table.truncate(b, alias, 0), Err(FsError::BadHandle));
    assert_eq!(shared.lock().minix_usage(mount).unwrap().0, 2);
    let both_open = shared.lock().minix_open_census(mount).unwrap();
    assert_eq!((both_open.mount_handles, both_open.inode_references, both_open.distinct_inodes), (2, 2, 1));
    std::println!("census during opens={both_open:?}");
    const MOVED: &str = "/mnt/minix-test/moved";
    shared.lock().rename(PATH, MOVED).unwrap();
    assert_eq!(table.write_with_mode(a, x, b"before", false), Ok(6));
    assert_eq!(table.stat(b, y).unwrap().size, 6);
    table.truncate(b, y, 0).unwrap();
    assert_eq!(table.stat(a, alias).unwrap().size, 0);
    shared.lock().unlink(MOVED).unwrap();
    assert_eq!(shared.lock().unmount(mount), Err(FsError::Busy));
    let replacement = shared
        .lock()
        .create_file_exclusive(PATH, 123, 456, 0o600)
        .unwrap();
    assert_eq!(shared.lock().write(replacement, 0, b"new"), Ok(3));
    std::thread::scope(|s| {
        for (caller, token, byte) in [(a, x, 1), (b, y, 2)] {
            let table = &table;
            s.spawn(move || {
                for _ in 0..500 {
                    assert_eq!(
                        table.write_with_mode(caller, token, &[byte; 4], true),
                        Ok(4)
                    );
                }
            });
        }
    });
    table.seek(a, x, Seek::Start(0)).unwrap();
    table.seek(b, y, Seek::Start(0)).unwrap();
    let mut bytes = [0; 4000];
    assert_eq!(table.read(a, alias, &mut bytes), Ok(4000));
    assert_eq!(table.read(a, x, &mut [0]), Ok(0));
    assert_eq!(table.read(b, y, &mut [0]), Ok(1));
    let mut persisted = [0; 4];
    assert_eq!(shared.lock().read(replacement, 0, &mut persisted), Ok(3));
    assert_eq!(&persisted, b"new\0");
    shared.lock().close(replacement).unwrap();
    shared.lock().unlink(PATH).unwrap();
    for byte in [1, 2] {
        assert_eq!(
            bytes.chunks_exact(4).filter(|b| *b == [byte; 4]).count(),
            500
        );
    }
    table.close(a, x).unwrap();
    table.retire_caller(a);
    #[cfg(feature = "vfs-c1e2-test")]
    assert_eq!(table.census(), (1, 1));
    assert_eq!(table.stat(a, alias), Err(FsError::BadHandle));
    assert_eq!(table.stat(b, y).unwrap().nlinks, 0);
    assert_eq!(shared.lock().minix_usage(mount).unwrap().0, 1);
    let last_open = shared.lock().minix_open_census(mount).unwrap();
    assert_eq!((last_open.mount_handles, last_open.inode_references, last_open.distinct_inodes), (1, 1, 1));
    std::println!("census after first retirement opens={last_open:?}");
    assert_eq!(shared.lock().unmount(mount), Err(FsError::Busy));
    table.retire_caller(b);
    #[cfg(feature = "vfs-c1e2-test")]
    assert_eq!(table.census(), (0, 0));
    assert_eq!(table.entries.iter().flatten().count(), 0);
    assert_eq!(shared.lock().minix_usage(mount).unwrap(), baseline);
    assert_eq!(shared.lock().minix_open_census(mount).unwrap(), initial_opens);
    let settled = shared.lock().minix_diagnostics(mount).unwrap();
    assert_eq!((settled.orphans, settled.staged, settled.staged_payload_bytes), (0, 0, 0));
    assert!(settled.orphan_reclaim_barriers > 0);
    std::println!("census after final retirement usage={baseline:?} opens={initial_opens:?} {settled:?}");
    let handle = shared.lock().open(ROOT).unwrap();
    let requested = core::cell::Cell::new(0);
    let row = Arc::new_in(
        Mutex::new(Description {
            file: File::new(shared.clone(), handle),
            access: Access::ReadWrite,
            offset: 0,
        }),
        Requested(&requested),
    );
    std::println!("census description Arc requested_bytes={}", requested.get());
    assert!(requested.get() > 0);
    drop(row);
    assert_eq!(requested.get(), 0);
    assert_eq!(shared.lock().minix_usage(mount).unwrap(), baseline);
    shared.lock().unmount(mount).unwrap();
    assert_eq!(shared.lock().minix_open_census(mount), Err(FsError::NotFound));
}

#[test]
#[ignore = "uses the Linux MINIX fixture in tools/minix/rw.sh"]
fn failed_description_allocation_drops_provisional_pin() {
    const ROOT: &str = "/mnt/minix-test";
    static SEED: &[RamEntry] = &[
        RamEntry::dir("/mnt", 0, 0, mode::DIR_755),
        RamEntry::dir(ROOT, 0, 0, mode::DIR_755),
    ];
    let path = std::path::PathBuf::from(std::env::var_os("MINIX_FIXTURES").unwrap());
    let mut fs = Vfs::<NullDevice>::new();
    fs.mount_tmpfs("/", Tmpfs::new(SEED)).unwrap();
    let disk = Disk(std::fs::read(path.join("empty.img")).unwrap());
    let id = fs.mount_minix_rw(ROOT, 42, Box::new(disk), || 0).unwrap();
    let shared = Arc::new(Mutex::new(fs));
    let caller = Caller { pid: 1, incarnation: 2, address_space_generation: 3 };
    let mut table = Table::<1>::new();
    for _ in 0..200 {
        let handle = shared.lock().open(ROOT).unwrap();
        let file = File::new(shared.clone(), handle);
        assert_eq!(table.insert_with(caller, file, Access::Read, |_| Err(alloc::alloc::AllocError)),
            Err(FsError::NoMemory));
        table.capacity().unwrap();
        let census = shared.lock().minix_open_census(id).unwrap();
        assert_eq!((census.mount_handles, census.inode_references), (0, 0));
    }
    shared.lock().unmount(id).unwrap();
}
