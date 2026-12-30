extern crate std;
use super::*;
use alloc::{boxed::Box, vec::Vec};
use sunlight_fs::{mode, BlockError, RamEntry, Tmpfs};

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
    shared.lock().unlink(PATH).unwrap();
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
    table.retire_caller(b);
    #[cfg(feature = "vfs-c1e2-test")]
    assert_eq!(table.census(), (0, 0));
    assert_eq!(table.entries.iter().flatten().count(), 0);
    assert_eq!(shared.lock().minix_usage(mount).unwrap(), baseline);
    shared.lock().unmount(mount).unwrap();
}
