//! Run with MINIX_FIXTURES set to the directory printed by tools/minix/fixtures.sh.
use std::{
    fs::{read, read_to_string, File},
    io::Write,
    os::unix::fs::FileExt,
    path::PathBuf,
    process::{Command, Stdio},
};
use sunlight_fs::{
    minix::{Kind, Volume},
    *,
};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("MINIX_FIXTURES").unwrap()).join(name)
}
enum Disk {
    Image(File),
    Memory(Vec<u8>),
}
impl BlockDevice for Disk {
    fn block_count(&self) -> u64 {
        (match self {
            Disk::Image(f) => f.metadata().unwrap().len(),
            Disk::Memory(b) => b.len() as u64,
        }) / 512
    }
    fn is_read_only(&self) -> bool {
        true
    }
    fn read_block(&mut self, lba: u64, b: &mut [u8; 512]) -> Result<(), BlockError> {
        assert!(lba < self.block_count());
        match self {
            Disk::Image(f) => f.read_exact_at(b, lba * 512).unwrap(),
            Disk::Memory(bytes) => b.copy_from_slice(&bytes[lba as usize * 512..][..512]),
        }
        Ok(())
    }
    fn write_block(&mut self, _: u64, _: &[u8; 512]) -> Result<(), BlockError> {
        panic!("write")
    }
    fn flush(&mut self) -> Result<(), BlockError> {
        panic!("flush")
    }
}
fn image() -> Box<Disk> {
    Box::new(Disk::Image(File::open(fixture("reference.img")).unwrap()))
}
fn hash(data: &[u8]) -> String {
    let mut p = Command::new("sha256sum")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    p.stdin.take().unwrap().write_all(data).unwrap();
    let output = p.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()[..64].into()
}
#[test]
#[ignore = "requires Linux reference"]
fn linux_reference() {
    let mut empty =
        Volume::mount(Box::new(Disk::Memory(read(fixture("empty.img")).unwrap()))).unwrap();
    empty.list("/", &mut |_, _| panic!()).unwrap();
    let mut fs = Volume::mount(image()).unwrap();
    let mut actual = Vec::new();
    for dir in ["/", "/nested", "/nested/deep", "/many"] {
        fs.list(dir, &mut |name, i| {
            actual.push(format!(
                "entry .{}/{name} {} {:o} {} {} {} {} {} {} {}",
                dir.trim_end_matches('/'),
                i.number,
                i.mode,
                i.uid,
                i.gid,
                i.links,
                i.size,
                i.atime,
                i.mtime,
                i.ctime
            ));
            true
        })
        .unwrap();
    }
    let mut expected: Vec<_> = read_to_string(fixture("entries"))
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    actual.sort();
    expected.sort();
    assert_eq!(actual.len(), 333);
    assert_eq!(actual, expected);
    assert_eq!(fs.lookup("/empty").unwrap().size, 0);
    assert_eq!(fs.lookup("/خورشید").unwrap().number, 10);
    assert_eq!(
        fs.lookup(&format!("/{}", "1234567890".repeat(6)))
            .unwrap()
            .number,
        11
    );
    assert_eq!(fs.lookup("/link").unwrap().number, 6);
    assert_eq!(fs.inode(7).unwrap().kind, Kind::Symlink);
    let mut target = [0; 4];
    fs.read_link(7, &mut target).unwrap();
    assert_eq!(&target, b"hard");
    let binary = fs.lookup("/binary").unwrap();
    let data: Vec<_> = (0..300 * 1024)
        .map(|p| ((p / 1024) * 17 + (p % 1024) * 31) as u8)
        .collect();
    let mut out = vec![0; data.len()];
    assert_eq!(fs.read(binary.number, 0, &mut out).unwrap(), data.len());
    assert_eq!(out, data);
    assert_eq!(
        hash(&out),
        "461df2a9bfa373d5bf946e5c2120ef861b7fef1da940ddb41c481f9b2619a351"
    );
    println!("binary SHA256 {}", hash(&out));
    let mut seed = 0x5eedu32;
    for _ in 0..1000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let offset = seed as usize % (data.len() + 100);
        let len = seed as usize % 4097;
        let n = fs.read(binary.number, offset, &mut out[..len]).unwrap();
        assert_eq!(n, len.min(data.len().saturating_sub(offset)));
        assert_eq!(&out[..n], &data[offset.min(data.len())..][..n]);
    }
    let sparse = fs.lookup("/sparse").unwrap();
    let mut data = vec![0; sparse.size as usize];
    for z in [0, 6, 7, 262, 263, 65798, 65799, 65800] {
        data[z * 1024..][..5].copy_from_slice(b"MINIX")
    }
    let mut out = vec![0xff; data.len()];
    assert_eq!(fs.read(sparse.number, 0, &mut out).unwrap(), data.len());
    assert_eq!(out, data);
    assert_eq!(
        hash(&out),
        "69a0caaac175287170c7ec9e445d441c624f1ef6fad8d14783452f22e9cbb980"
    );
    println!("sparse SHA256 {}", hash(&out));
    for z in [7, 263, 65799] {
        assert_eq!(
            fs.read(sparse.number, z * 1024 - 7, &mut out[..14])
                .unwrap(),
            14
        );
        assert_eq!(&out[..14], &data[z * 1024 - 7..][..14]);
    }
    assert_eq!(fs.read(sparse.number, usize::MAX, &mut out).unwrap(), 0);
}
#[test]
#[ignore = "requires Linux reference"]
fn malformed() {
    let original = read(fixture("reference.img")).unwrap();
    let corrupt = |at: usize, bytes: &[u8]| {
        let mut b = original.clone();
        b[at..][..bytes.len()].copy_from_slice(bytes);
        Volume::mount(Box::new(Disk::Memory(b)))
    };
    for (at, b) in [
        (1048, 0),
        (1053, 2),
        (1036, 1),
        (1024 + 6, 0),
        (1032, 0),
        (1034, 1),
        (1047, 255),
        (2048, 0),
        (3072, 0),
        (4097, 0),
        (4104, 1),
        (4120, 1),
        (68 * 1024, 2),
        (68 * 1024 + 130, 255),
        (68 * 1024 + 132, b'/'),
        (4096 + 64 + 1, 0),
    ] {
        assert!(corrupt(at, &[b]).is_err(), "accepted {at}");
    }
    assert!(Volume::mount(Box::new(Disk::Memory(
        original[..original.len() - 1].to_vec()
    )))
    .is_err());
    for z in [424u32, 8192, 1, u32::MAX] {
        let mut fs = corrupt(424 * 1024, &z.to_le_bytes()).unwrap();
        assert!(fs.read(332, 7168, &mut [0]).is_err());
    }
    let mut fs = corrupt(4096 + 4 * 64 + 1, &[0x20]).unwrap();
    assert!(fs.read(5, 0, &mut [0]).is_err());
    assert!(fs.inode(0).is_err());
    assert!(fs.inode(1025).is_err());
}
#[test]
#[ignore = "requires Linux reference"]
fn namespace() {
    const ROOT: &str = "/mnt/minix-test";
    const HARD: &str = "/mnt/minix-test/hard";
    static SEED: &[RamEntry] = &[
        RamEntry::dir("/mnt", 0, 0, mode::DIR_755),
        RamEntry::dir(ROOT, 0, 0, mode::DIR_755),
    ];
    let mut vfs = Vfs::<NullDevice>::new();
    vfs.mount_tmpfs("/", Tmpfs::new(SEED)).unwrap();
    assert_eq!(
        vfs.mount_minix("/state", 42, image()),
        Err(FsError::OperationNotPermitted)
    );
    for _ in 0..100 {
        vfs.mount_minix(ROOT, 42, image()).unwrap();
        let meta = vfs.metadata(HARD).unwrap();
        assert_eq!(meta.object_id, Some(6));
        assert!(vfs.is_minix_mount(meta.mount_id));
        assert!(!vfs.is_minix_mount(1));
        assert_eq!(meta.native.nlinks, 2);
        let h = vfs.open("/mnt/minix-test/link").unwrap();
        assert_eq!(vfs.metadata_handle(h).unwrap(), meta);
        let mut b = [0; 17];
        assert_eq!(vfs.read(h, 0, &mut b), Ok(17));
        assert_eq!(&b, b"Hello, MINIX v3!\n");
        assert_eq!(vfs.unmount(meta.mount_id), Err(FsError::Busy));
        let root = vfs.open("/").unwrap();
        let rows = vfs
            .attachment_rows(root, Credential { uid: 0, gid: 0 })
            .unwrap();
        assert!(Vfs::<NullDevice>::attachment_mountinfo(&rows, Some, 2048)
            .unwrap()
            .contains("/mnt/minix-test ro - minix minix ro"));
        let user = Credential { uid: 999, gid: 999 };
        assert_eq!(
            vfs.open_file_beneath(root, root, HARD, user, true, false),
            Err(FsError::PermissionDenied)
        );
        let owner = Credential { uid: 123, gid: 456 };
        let nested = vfs
            .open_file_beneath(
                root,
                root,
                "/mnt/minix-test/nested/./deep/../deep/hello.txt",
                owner,
                true,
                false,
            )
            .unwrap();
        vfs.close(nested).unwrap();
        assert_eq!(
            vfs.open_file_beneath(root, root, HARD, owner, false, true),
            Err(FsError::ReadOnlyFilesystem)
        );
        let dir = vfs.open(ROOT).unwrap();
        let stage = "/mnt/minix-test/.stage";
        for directory in [false, true] {
            assert_eq!(
                vfs.guarded_transfer_create(
                    (root, root),
                    (dir, stage),
                    Credential { uid: 0, gid: 0 },
                    0o600,
                    directory,
                    |_, _| Ok(()),
                ),
                Err(FsError::ReadOnlyFilesystem)
            );
            assert_eq!(vfs.stat(stage), Err(FsError::NotFound));
        }
        vfs.close(dir).unwrap();
        vfs.close(root).unwrap();
        for r in [
            vfs.write(h, 0, b"x").map(|_| ()),
            vfs.truncate(h),
            vfs.reserve(h, 12),
            vfs.unlink(HARD),
            vfs.chmod(HARD, 0),
            vfs.chown(HARD, 0, 0),
            vfs.rename(HARD, "/mnt/minix-test/new"),
            vfs.mkdir("/mnt/minix-test/new", 0, 0, 0),
            vfs.create_file_exclusive("/mnt/minix-test/new", 0, 0, 0)
                .map(|_| ()),
            vfs.create_file("/mnt/minix-test/new", 0, 0, 0).map(|_| ()),
        ] {
            assert_eq!(r, Err(FsError::ReadOnlyFilesystem))
        }
        assert_eq!(
            vfs.open("/mnt/minix-test/escape"),
            Err(FsError::PermissionDenied)
        );
        assert_eq!(vfs.open("/mnt/minix-test/loop"), Err(FsError::InvalidPath));
        let mut count = 0;
        vfs.read_dir("/mnt/minix-test/many", &mut |_| {
            count += 1;
            true
        })
        .unwrap();
        assert_eq!(count, 320);
        vfs.close(h).unwrap();
        vfs.unmount(meta.mount_id).unwrap();
        assert!(!vfs.is_minix_mount(meta.mount_id));
        assert_eq!(vfs.open_handle_count(), 0);
        assert_eq!(vfs.read(h, 0, &mut b), Err(FsError::BadHandle));
    }
}

#[test]
fn short_and_random_media_never_escapes_sector_bounds() {
    let mut seed = 0x9e3779b9u32;
    for len in (0..4096).step_by(7) {
        let mut bytes = vec![0; len];
        for byte in &mut bytes {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            *byte = seed as u8;
        }
        // Exercise geometry checks independently of the signature.
        if len >= 2048 {
            for i in [4, 5, 12, 13, 14, 15, 26, 27, 30] {
                bytes[1024 + i] = 0;
            }
            bytes[1048..1050].copy_from_slice(&0x4d5au16.to_le_bytes());
            bytes[1052..1054].copy_from_slice(&1024u16.to_le_bytes());
        }
        assert!(Volume::mount(Box::new(Disk::Memory(bytes))).is_err());
    }
}
