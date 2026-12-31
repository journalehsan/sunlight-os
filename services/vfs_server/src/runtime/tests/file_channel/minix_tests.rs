extern crate std;

use super::*;
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicU8, Ordering};
use sunlight_fs::BlockError;

const READ: u8 = 1;
const WRITE: u8 = 2;
const FLUSH: u8 = 3;
const FIRED: u8 = 4;
// An overwrite of an existing zone stages data, then inode, per half-zone.
const SECOND_DATA: u8 = 5;
const SECOND_DATA_FLUSH: u8 = 6;

struct Disk {
    bytes: Vec<u8>,
    writes: usize,
    fault: Arc<AtomicU8>,
}

impl Disk {
    fn check(&self, op: u8) -> Result<(), BlockError> {
        if self
            .fault
            .compare_exchange(op, FIRED, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            Err(BlockError::Io)
        } else {
            Ok(())
        }
    }
}

impl BlockDevice for Disk {
    fn block_count(&self) -> u64 {
        (self.bytes.len() / 512) as u64
    }

    fn read_block(&mut self, lba: u64, out: &mut [u8; 512]) -> Result<(), BlockError> {
        self.check(READ)?;
        let offset = lba as usize * 512;
        out.copy_from_slice(&self.bytes[offset..offset + 512]);
        Ok(())
    }

    fn write_block(&mut self, lba: u64, data: &[u8; 512]) -> Result<(), BlockError> {
        if matches!(self.fault.load(Ordering::SeqCst), SECOND_DATA | SECOND_DATA_FLUSH) {
            self.writes += 1;
            if self.writes == 3 {
                self.check(SECOND_DATA)?;
            }
        }
        self.check(WRITE)?;
        let offset = lba as usize * 512;
        self.bytes[offset..offset + 512].copy_from_slice(data);
        Ok(())
    }

    fn flush(&mut self) -> Result<(), BlockError> {
        if self.writes == 3 {
            self.check(SECOND_DATA_FLUSH)?;
        }
        self.check(FLUSH)
    }
}

#[test]
#[ignore = "uses the Linux MINIX fixture in tools/minix/rw.sh"]
fn storage_errors_survive_file_reply_encoding() {
    let path = std::path::PathBuf::from(std::env::var_os("MINIX_FIXTURES").unwrap());
    let image = std::fs::read(path.join("empty.img")).unwrap();
    for (failure, op) in [
        (READ, api::READ),
        (WRITE, api::WRITE),
        (FLUSH, api::WRITE),
        (FLUSH, api::SYNC),
        (SECOND_DATA, api::WRITE),
        (SECOND_DATA_FLUSH, api::WRITE),
    ] {
        let fault = Arc::new(AtomicU8::new(0));
        let disk = Disk {
            bytes: image.clone(),
            writes: 0,
            fault: fault.clone(),
        };
        let mut fs = sunlight_fs::Vfs::new();
        fs.mount_tmpfs("/", Tmpfs::new(&[])).unwrap();
        fs.mkdir("/mnt", 0, 0, 0o755).unwrap();
        fs.mkdir("/mnt/minix-test", 0, 0, 0o755).unwrap();
        fs.mount_minix_rw("/mnt/minix-test", 42, Box::new(disk), || 0)
            .unwrap();
        let h = fs
            .create_file_exclusive("/mnt/minix-test/data", 42, 43, 0o600)
            .unwrap();
        fs.write(h, 0, b"old").unwrap();
        fs.close(h).unwrap();
        let namespace = DirectoryNamespace::mounted(fs).unwrap();
        let mut rt = Runtime::<2, 2, 2>::new();
        rt.bind(registration()).unwrap();
        rt.install(registration(), scope(), &namespace, "/", "/mnt/minix-test")
            .unwrap();
        acquire(&mut rt, registration(), scope(), 1);
        let mut channel = Channel {
            current: None,
            replies: 0,
        };
        let mut send = |req| drive(&mut rt, &mut channel, req);
        let opened = send(request(
            api::OPEN,
            0,
            api::ACCESS_READ | api::ACCESS_WRITE,
            0,
            b"data",
        ));
        assert_eq!(opened.errno, 0);
        let token = opened.result0;
        fault.store(failure, Ordering::SeqCst);
        let write = || io(api::WRITE, token, 0, 0, b"new");
        let read = || io(api::READ, token, 0, 3, &[]);
        let sync = || io(api::SYNC, token, 0, 0, &[]);
        let partial = matches!(failure, SECOND_DATA | SECOND_DATA_FLUSH);
        let reply = send(match op {
            api::WRITE if partial => io(api::WRITE, token, 0, 0, &[7; 513]),
            api::READ => read(),
            api::WRITE => write(),
            _ => sync(),
        });
        assert_eq!(fault.load(Ordering::SeqCst), FIRED);
        let expected = if partial { (0, 512, 0) } else { (5, 0, 0) };
        assert_eq!((reply.errno, reply.result0, reply.payload.len()), expected);
        let position = send(io(api::SEEK, token, api::SEEK_CURRENT, 0, &[]));
        assert_eq!((position.errno, position.result0), (0, expected.1));
        // The device is healthy again. Only a failed read allows continuation.
        if failure == READ {
            assert_eq!(send(read()).payload, b"old");
            assert_eq!(send(sync()).errno, 0);
        } else {
            assert_eq!(send(write()).errno, 5);
            assert_eq!(send(sync()).errno, 5);
        }
        let close = || io(api::CLOSE, token, 0, 0, &[]);
        assert_eq!(send(close()).errno, 0);
        assert_eq!(send(close()).errno, 9);
    }
}
