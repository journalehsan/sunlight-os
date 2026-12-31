extern crate std;

use super::*;
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicU8, Ordering};
use sunlight_fs::BlockError;

const READ: u8 = 1;
const WRITE: u8 = 2;
const FLUSH: u8 = 3;
const FIRED: u8 = 4;

struct Disk {
    bytes: Vec<u8>,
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
        self.check(WRITE)?;
        let offset = lba as usize * 512;
        self.bytes[offset..offset + 512].copy_from_slice(data);
        Ok(())
    }

    fn flush(&mut self) -> Result<(), BlockError> {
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
    ] {
        let fault = Arc::new(AtomicU8::new(0));
        let disk = Disk {
            bytes: image.clone(),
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
        let reply = send(match op {
            api::READ => read(),
            api::WRITE => write(),
            _ => sync(),
        });
        assert_eq!(fault.load(Ordering::SeqCst), FIRED);
        assert_eq!((reply.errno, reply.result0, reply.payload.len()), (5, 0, 0));
        // The device is healthy again. Only a failed read allows continuation.
        if failure == READ {
            assert_eq!(send(read()).payload, b"old");
            assert_eq!(send(sync()).errno, 0);
        } else {
            assert_ne!(send(write()).errno, 0);
            assert_ne!(send(sync()).errno, 0);
        }
        let close = || io(api::CLOSE, token, 0, 0, &[]);
        assert_eq!(send(close()).errno, 0);
        assert_eq!(send(close()).errno, 9);
    }
}
