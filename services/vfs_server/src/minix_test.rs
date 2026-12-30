//! Isolated Live qualification only. No raw device discovery or mount RPC.
use super::{debug_log, StorageDevice};
use alloc::{boxed::Box, format};
use sunlight_fs::{BlockDevice, BlockError, FsError, Vfs};
use sunlight_ipc::monotonic_millis;

const IMAGE: &[u8] = include_bytes!(env!("SUNLIGHT_MINIX_TEST_IMAGE"));
const ROOT: &str = "/mnt/minix-test";
const SOURCE: u64 = 0x4d5a0001;
use core::sync::atomic::{AtomicUsize, Ordering};
static READS: AtomicUsize = AtomicUsize::new(0);
struct Disk(bool);
impl BlockDevice for Disk {
    fn is_read_only(&self) -> bool {
        true
    }
    fn block_count(&self) -> u64 {
        (IMAGE.len() / 512) as u64
    }
    fn read_block(&mut self, lba: u64, b: &mut [u8; 512]) -> Result<(), BlockError> {
        if lba >= self.block_count() {
            return Err(BlockError::OutOfRange);
        }
        READS.fetch_add(1, Ordering::Relaxed);
        let pos = lba as usize * 512;
        b.copy_from_slice(&IMAGE[pos..pos + 512]);
        if self.0 && lba == 2 {
            b[24] = 0
        }
        Ok(())
    }
    fn flush(&mut self) -> Result<(), BlockError> {
        panic!("unexpected flush")
    }
    fn write_block(&mut self, _: u64, _: &[u8; 512]) -> Result<(), BlockError> {
        panic!("unexpected write")
    }
}

pub(super) fn qualify(vfs: &mut Vfs<StorageDevice>) {
    debug_log("[MINIX] starting read-only VFS qualification");
    vfs.mkdir(ROOT, 0, 0, 0o755).unwrap();
    let heap = || sunlight_libc::alloc::heap_stats().requested_user_bytes;
    let initial = heap();
    let handles = vfs.open_handle_count();
    assert_eq!(
        vfs.mount_minix(ROOT, SOURCE, Box::new(Disk(true))),
        Err(FsError::Unsupported)
    );
    let start = monotonic_millis();
    for _ in 0..100 {
        vfs.mount_minix(ROOT, SOURCE, Box::new(Disk(false)))
            .unwrap();
        let id = vfs.metadata(ROOT).unwrap().mount_id;
        for _ in 0..10 {
            let h = vfs.open("/mnt/minix-test/link").unwrap();
            assert_eq!(vfs.unmount(id), Err(FsError::Busy));
            let mut buf = [0; 32];
            assert_eq!(vfs.read(h, 0, &mut buf).unwrap(), 17);
            assert_eq!(&buf[..17], b"Hello, MINIX v3!\n");
            assert_eq!(vfs.write(h, 0, b"x"), Err(FsError::ReadOnlyFilesystem));
            vfs.close(h).unwrap();
        }
        vfs.unmount(id).unwrap();
    }
    let elapsed = monotonic_millis() - start;
    let end = heap();
    assert_eq!(handles, vfs.open_handle_count());
    debug_log(&format!(
        "[MINIX] cycles=100 opens=1000 ms={elapsed} handles={handles}->{} heap={initial}->{end}",
        vfs.open_handle_count()
    ));
    vfs.mount_minix(ROOT, SOURCE, Box::new(Disk(false)))
        .unwrap();
    let start = monotonic_millis();
    for _ in 0..1000 {
        let h = vfs.open("/mnt/minix-test/hard").unwrap();
        assert_eq!(vfs.read(h, 0, &mut [0; 17]).unwrap(), 17);
        vfs.close(h).unwrap();
    }
    debug_log(&format!(
        "[MINIX] small_open_read_close=1000 ms={}",
        monotonic_millis() - start
    ));
    for _ in 0..10 {
        let mut count = 0;
        vfs.read_dir("/mnt/minix-test/many", &mut |_| {
            count += 1;
            true
        })
        .unwrap();
        assert_eq!(count, 320);
    }
    let meta = vfs
        .metadata("/mnt/minix-test/nested/deep/hello.txt")
        .unwrap();
    assert_eq!(
        meta.object_id,
        vfs.metadata("/mnt/minix-test/hard").unwrap().object_id
    );
    assert_eq!(
        (meta.native.uid, meta.native.gid, meta.native.nlinks),
        (123, 456, 2)
    );
    assert!(vfs.open("/mnt/minix-test/loop").is_err());
    assert!(vfs.open("/mnt/minix-test/escape").is_err());
    let h = vfs.open("/mnt/minix-test/sparse").unwrap();
    let mut b = [0; 1024];
    assert_eq!(vfs.read(h, 65799 * 1024 - 5, &mut b[..10]).unwrap(), 10);
    assert_eq!(&b[..10], b"\0\0\0\0\0MINIX");
    vfs.close(h).unwrap();
    let h = vfs.open("/mnt/minix-test/binary").unwrap();
    let start = monotonic_millis();
    let before = READS.load(Ordering::Relaxed);
    for _ in 0..100 {
        for i in 0..300 {
            assert_eq!(vfs.read(h, i * 1024, &mut b).unwrap(), 1024);
            for (j, &value) in b.iter().enumerate() {
                assert_eq!(value, (17 * i + 31 * j) as u8)
            }
        }
    }
    vfs.close(h).unwrap();
    debug_log(&format!(
        "[MINIX] binary=30720000 ms={} sectors={} listings=10 sparse links metadata denial OK mounted {ROOT}",
        monotonic_millis() - start, READS.load(Ordering::Relaxed)-before
    ));
}
