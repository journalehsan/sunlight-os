//! Linux-only disposable qualification. Run with tools/minix/rw.sh.
use std::{
    fs::{self, File},
    os::unix::fs::FileExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::Instant,
};
use sunlight_fs::{minix::Volume, FsError::*, *};
const ROOT: &str = "/mnt/minix-test";
const FILE: &str = "/mnt/minix-test/new";

#[test]
fn private_mount_configuration() {
    let id = "PARTUUID=12345678-1234-5678-9abc-123456789abc";
    let row = format!("{id} {ROOT} minix3 rw,noauto,user-data=0");
    let table = fstab::parse_fstab(&row);
    if option_env!("SUNLIGHT_MINIX_RW") == Some("1") {
        let entry = table.unwrap()[0].unwrap();
        assert_eq!(fstab::user_data_uid(&entry), Some(0));
        assert!(!fstab::optional(&entry));
    } else {
        assert!(table.is_err());
    }
    for bad in [
        row.replace(ROOT, "/mnt/other"),
        row.replace("noauto,", ""),
        row.replace("user-data=0", "user-data=1000"),
        row.replace(id, "/dev/sda"),
        format!("{row}\n{id} /mnt/other fat32 rw"),
    ] {
        assert!(fstab::parse_fstab(&bad).is_err());
    }
}

fn clock() -> u64 {
    1700000100_000000000
}
fn scratch(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("MINIX_OUTPUT").unwrap()).join(name)
}
fn copy(name: &str, fixture: &str) -> PathBuf {
    let p = scratch(name);
    let src = PathBuf::from(std::env::var_os("MINIX_FIXTURES").unwrap()).join(fixture);
    let mut file = File::create_new(&p).unwrap();
    std::io::copy(&mut File::open(src).unwrap(), &mut file).unwrap();
    p
}
struct Disk(File);
impl BlockDevice for Disk {
    fn block_count(&self) -> u64 {
        self.0.metadata().unwrap().len() / 512
    }
    fn read_block(&mut self, l: u64, b: &mut [u8; 512]) -> Result<(), BlockError> {
        assert!(l < self.block_count());
        self.0.read_exact_at(b, 512 * l).map_err(|_| BlockError::Io)
    }
    fn write_block(&mut self, l: u64, b: &[u8; 512]) -> Result<(), BlockError> {
        assert!(l < self.block_count());
        self.0.write_all_at(b, 512 * l).map_err(|_| BlockError::Io)
    }
    fn flush(&mut self) -> Result<(), BlockError> {
        self.0.sync_all().map_err(|_| BlockError::Io)
    }
}
fn disk(p: &Path) -> Box<Disk> {
    let file = File::options().read(true).write(true).open(p).unwrap();
    file.try_lock().unwrap();
    Box::new(Disk(file))
}
fn check(p: &Path) {
    let o = Command::new("fsck.minix")
        .arg("-f")
        .arg(p)
        .output()
        .unwrap();
    println!(
        "fsck {:?} {} {}{}",
        p.file_name().unwrap(),
        o.status,
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(o.status.success())
}
fn namespace() -> Vfs<NullDevice> {
    static SEED: &[RamEntry] = &[
        RamEntry::dir("/mnt", 0, 0, mode::DIR_755),
        RamEntry::dir(ROOT, 0, 0, mode::DIR_755),
    ];
    let mut v = Vfs::new();
    v.mount_tmpfs("/", Tmpfs::new(SEED)).unwrap();
    v
}
#[test]
#[ignore]
fn reference() {
    let p = copy("interop.img", "reference.img");
    let mut v = namespace();
    let id = v.mount_minix_rw(ROOT, 42, disk(&p), clock).unwrap();
    let h = v.open("/mnt/minix-test/hard").unwrap();
    let mut b = [0; 17];
    assert_eq!(v.read(h, 0, &mut b), Ok(17));
    assert_eq!(&b, b"Hello, MINIX v3!\n");
    assert_eq!(v.unlink("/mnt/minix-test/nested/deep/hello.txt"), Err(Busy));
    assert_eq!(v.write(h, 7, b"SunOS"), Ok(5));
    v.close(h).unwrap();
    v.unlink("/mnt/minix-test/hard").unwrap();
    let stat = v.stat("/mnt/minix-test/nested/deep/hello.txt").unwrap();
    assert_eq!(
        (stat.uid, stat.gid, stat.nlinks, stat.mtime_ns),
        (123, 456, 1, clock())
    );
    let root = v.open("/").unwrap();
    let user = Credential { uid: 999, gid: 999 };
    assert_eq!(
        v.mkdir_beneath(root, root, FILE, user, 0o755, |_, _| Ok(())),
        Err(PermissionDenied)
    );
    v.close(root).unwrap();
    v.mkdir(FILE, 123, 456, 0o750).unwrap();
    let path = "/mnt/minix-test/new/سلام";
    let h = v.create_file_exclusive(path, 123, 456, 0o640).unwrap();
    assert_eq!(v.create_file_exclusive(path, 0, 0, 0), Err(AlreadyExists));
    assert_eq!(remove_dir(&mut v), Err(NotEmpty));
    let reader = v.open(path).unwrap();
    for i in [7, 263, 65799] {
        assert_eq!(v.write(h, i * 1024 - 2, b"abcdef"), Ok(6));
    }
    assert_eq!(
        v.metadata_handle(reader).unwrap().native.size,
        65799 * 1024 + 4
    );
    assert_eq!(v.stat(path).unwrap().atime_ns, clock());
    assert_eq!(v.unmount(id), Err(Busy));
    v.sync_file(h).unwrap();
    v.close(h).unwrap();
    v.close(reader).unwrap();
    v.sync_dir(FILE).unwrap();
    v.unmount(id).unwrap();
    check(&p);
    let mut fs = Volume::mount_rw(disk(&p), clock).unwrap();
    let n = fs.lookup("/new/سلام").unwrap();
    for i in [7, 263, 65799] {
        let mut b = [1; 8];
        assert_eq!(fs.read(n.number, i * 1024 - 4, &mut b), Ok(8));
        assert_eq!(&b, b"\0\0abcdef")
    }
}
#[test]
#[ignore]
fn workload() {
    let p = copy("workload.img", "empty.img");
    let before = fs::read(&p).unwrap();
    let mut v = namespace();
    let start = Instant::now();
    let mut times = [0u128; 5];
    for cycle in 0..100 {
        let id = v.mount_minix_rw(ROOT, 42, disk(&p), clock).unwrap();
        for _ in 0..10 {
            let t = Instant::now();
            let h = v.create_file_exclusive(FILE, 0, 0, 0o644).unwrap();
            times[0] += t.elapsed().as_nanos();
            let t = Instant::now();
            assert_eq!(v.write(h, 0, b"abc"), Ok(3));
            times[1] += t.elapsed().as_nanos();
            let t = Instant::now();
            v.sync_file(h).unwrap();
            times[2] += t.elapsed().as_nanos();
            v.close(h).unwrap();
            let t = Instant::now();
            let h = v.open(FILE).unwrap();
            let mut b = [0; 4];
            assert_eq!(v.read(h, 0, &mut b), Ok(3));
            assert_eq!(&b, b"abc\0");
            v.close(h).unwrap();
            times[3] += t.elapsed().as_nanos();
            let t = Instant::now();
            v.unlink(FILE).unwrap();
            times[4] += t.elapsed().as_nanos();
        }
        v.unmount(id).unwrap();
        assert_eq!(v.open_handle_count(), 0);
        if cycle % 25 == 24 {
            check(&p)
        }
    }
    println!("mounts=100 lifecycle=1000 elapsed={:?} create/write/sync/open-read-close/delete mean_ns={:?}",start.elapsed(),times.map(|n|n/1000));
    let id = v.mount_minix_rw(ROOT, 42, disk(&p), clock).unwrap();
    let h = v.create_file_exclusive(FILE, 0, 0, 0o600).unwrap();
    assert_eq!(v.write(h, usize::MAX, b"x"), Err(NoSpace));
    let mut model = Vec::new();
    let mut seed = 0x1435u32;
    let mut latency = [0u128; 2];
    let mut writes = 0;
    for i in 0..1000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let pos = seed as usize % 300000;
        if i % 7 == 0 {
            v.minix_truncate_to(h, pos).unwrap();
            model.resize(pos, 0)
        } else {
            let data = vec![seed as u8; 1 + seed as usize % 1600];
            let t = Instant::now();
            assert_eq!(v.write(h, pos, &data), Ok(data.len()));
            latency[0] += t.elapsed().as_nanos();
            writes += 1;
            model.resize(model.len().max(pos + data.len()), 0);
            model[pos..pos + data.len()].copy_from_slice(&data);
        }
        assert_eq!(v.stat(FILE).unwrap().size, model.len());
        let mut b = [0; 1024];
        let at = (seed >> 8) as usize % (model.len() + 1);
        let t = Instant::now();
        let n = v.read(h, at, &mut b).unwrap();
        latency[1] += t.elapsed().as_nanos();
        assert_eq!(&b[..n], &model[at..model.len().min(at + 1024)]);
        if i % 50 == 49 {
            let mut b = vec![1; model.len()];
            assert_eq!(v.read(h, 0, &mut b), Ok(model.len()));
            assert_eq!(model, b)
        }
    }
    println!(
        "random mutations=1000 writes={writes} mean_ns={} reads=1000 mean_ns={}",
        latency[0] / writes,
        latency[1] / 1000
    );
    v.truncate(h).unwrap();
    let data = vec![99; 1024 * 1024];
    let t = Instant::now();
    assert_eq!(v.write(h, 0, &data), Ok(data.len()));
    let write = t.elapsed();
    let mut b = vec![0; data.len()];
    let t = Instant::now();
    assert_eq!(v.read(h, 0, &mut b), Ok(data.len()));
    println!("sequential 1MiB write={write:?} read={:?}", t.elapsed());
    assert_eq!(data, b);
    for i in [7, 263, 65799] {
        let at = i * 1024;
        assert_eq!(v.write(h, at - 2, b"abcdef"), Ok(6));
        v.minix_truncate_to(h, at - 1).unwrap();
        v.minix_truncate_to(h, at + 5).unwrap();
        let mut b = [1; 7];
        assert_eq!(v.read(h, at - 2, &mut b), Ok(7));
        assert_eq!(&b, b"a\0\0\0\0\0\0");
        v.truncate(h).unwrap()
    }
    v.close(h).unwrap();
    v.unlink(FILE).unwrap();
    for _ in 0..3 {
        v.mkdir(FILE, 0, 0, 0o755).unwrap();
        for i in 0..140 {
            let path = format!("{FILE}/{i:060}");
            let h = v.create_file_exclusive(&path, 0, 0, 0o644).unwrap();
            v.close(h).unwrap()
        }
        assert_eq!(
            v.create_file_exclusive(&format!("{FILE}/{}", "x".repeat(61)), 0, 0, 0),
            Err(NameTooLong)
        );
        let mut names = vec![];
        let t = Instant::now();
        v.read_dir(FILE, &mut |e| {
            names.push(e.name_bytes().to_vec());
            true
        })
        .unwrap();
        println!("list 140 {:?}", t.elapsed());
        assert_eq!(
            names,
            (0..140)
                .map(|i| format!("{i:060}").into_bytes())
                .collect::<Vec<_>>()
        );
        for i in 0..140 {
            v.unlink(&format!("{FILE}/{i:060}")).unwrap()
        }
        remove_dir(&mut v).unwrap();
    }
    v.unmount(id).unwrap();
    check(&p);
    assert_eq!(before[2048..4096], fs::read(p).unwrap()[2048..4096]);
}
fn remove_dir(v: &mut Vfs<NullDevice>) -> Result<(), FsError> {
    let root = v.open("/")?;
    let result = v.rmdir_beneath(root, root, FILE, Credential { uid: 0, gid: 0 }, |_, _| {
        Ok(())
    });
    v.close(root)?;
    result
}
fn small(name: &str) -> PathBuf {
    let p = scratch(name);
    File::create_new(&p).unwrap().set_len(256 * 1024).unwrap();
    assert!(Command::new("mkfs.minix")
        .args(["-3", "-i", "16"])
        .arg(&p)
        .status()
        .unwrap()
        .success());
    p
}
#[test]
#[ignore]
fn exhaust() {
    let p = small("full.img");
    let mut f = Volume::mount_rw(disk(&p), clock).unwrap();
    for i in 2..=16 {
        assert_eq!(f.create(&format!("/{i}"), 123, 456, 0o700, false), Ok(i))
    }
    assert_eq!(f.create("/overflow", 0, 0, 0, false), Err(NoSpace));
    f.remove("/3", false, |_| false).unwrap();
    assert_eq!(f.create("/reuse", 0, 0, 0, false), Ok(3));
    let n = f.write(3, 0, &vec![0xab; 256 * 1024]).unwrap();
    assert!(n > 7 * 1024 && n < 256 * 1024);
    assert_eq!(f.write(3, n, b"x"), Err(NoSpace));
    assert_eq!(f.inode(3).unwrap().size, n as u32);
    f.truncate(3, n - 1024).unwrap();
    assert_eq!(f.write(4, 65799 * 1024, b"x"), Err(NoSpace));
    assert_eq!(f.write(4, 1, b"x"), Ok(1));
    let mut b = [1; 2];
    assert_eq!(f.read(4, 0, &mut b), Ok(2));
    assert_eq!(&b, b"\0x");
    println!("partial bytes={n}, inode reuse=3");
    drop(f);
    check(&p);
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fault {
    Read,
    Before,
    After,
    Short,
    Flush,
}
struct Point {
    kind: Fault,
    left: usize,
    hit: bool,
    lba: u64,
}
struct Inject<D> {
    inner: D,
    point: Arc<Mutex<Point>>,
}
impl<D> Inject<D> {
    fn hit(&self, kind: Fault, lba: u64) -> bool {
        let mut p = self.point.lock().unwrap();
        if p.kind != kind || p.left == 0 {
            return false;
        }
        p.left -= 1;
        if p.left == 0 {
            p.hit = true;
            p.lba = lba;
            return true;
        }
        false
    }
}
impl<D: BlockDevice> BlockDevice for Inject<D> {
    fn is_read_only(&self) -> bool {
        self.inner.is_read_only()
    }
    fn available(&self) -> bool {
        self.inner.available()
    }
    fn block_count(&self) -> u64 {
        self.inner.block_count()
    }
    fn read_block(&mut self, l: u64, b: &mut [u8; 512]) -> Result<(), BlockError> {
        if self.hit(Fault::Read, l) {
            return Err(BlockError::Io);
        }
        self.inner.read_block(l, b)
    }
    fn write_block(&mut self, l: u64, b: &[u8; 512]) -> Result<(), BlockError> {
        if self.hit(Fault::Before, l) {
            return Err(BlockError::Io);
        }
        if self.hit(Fault::Short, l) {
            let mut old = [0; 512];
            self.inner.read_block(l, &mut old)?;
            old[..256].copy_from_slice(&b[..256]);
            self.inner.write_block(l, &old)?;
            return Err(BlockError::Io);
        }
        self.inner.write_block(l, b)?;
        if self.hit(Fault::After, l) {
            return Err(BlockError::Uncertain);
        }
        Ok(())
    }
    fn flush(&mut self) -> Result<(), BlockError> {
        if self.hit(Fault::Flush, 0) {
            return Err(BlockError::Io);
        }
        self.inner.flush()
    }
}
#[test]
#[ignore]
fn faults() {
    use std::io::Write;
    let p = small("fault-base.img");
    let mut f = Volume::mount_rw(disk(&p), clock).unwrap();
    f.create("/file", 0, 0, 0o600, false).unwrap();
    f.create("/dir", 0, 0, 0o755, true).unwrap();
    f.write(2, 65799 * 1024, b"x").unwrap();
    drop(f);
    check(&p);
    let mut rows = File::create_new(scratch("faults.tsv")).unwrap();
    writeln!(
        rows,
        "operation\tfailure\tnth\tlba\tresult\tmount\tfsck\treopen\tdiagnostic"
    )
    .unwrap();
    let mut count = 0;
    for op in [
        "create", "mkdir", "direct", "indirect", "truncate", "unlink", "rmdir", "sync",
    ] {
        for kind in [
            Fault::Read,
            Fault::Before,
            Fault::After,
            Fault::Short,
            Fault::Flush,
        ] {
            for nth in 1..=64 {
                let trial = scratch(&format!("{op}-{kind:?}-{nth}.img"));
                fs::copy(&p, &trial).unwrap();
                let point = Arc::new(Mutex::new(Point {
                    kind,
                    left: 0,
                    hit: false,
                    lba: 0,
                }));
                let d = Inject {
                    inner: *disk(&trial),
                    point: point.clone(),
                };
                let mut f = Volume::mount_rw(Box::new(d), clock).unwrap();
                point.lock().unwrap().left = nth;
                let r = match op {
                    "create" => f.create("/new", 0, 0, 0o600, false).map(|_| ()),
                    "mkdir" => f.create("/new", 0, 0, 0o755, true).map(|_| ()),
                    "direct" => f.write(2, 0, b"x").map(|_| ()),
                    "indirect" => f
                        .write(2, 65799 * 1024 + 256 * 256 * 1024, b"x")
                        .map(|_| ()),
                    "truncate" => f.truncate(2, 0),
                    "unlink" => f.remove("/file", false, |_| false),
                    "rmdir" => f.remove("/dir", true, |_| false),
                    _ => f.sync(),
                };
                let state = point.lock().unwrap();
                if !state.hit {
                    r.unwrap();
                    break;
                }
                let lba = state.lba;
                drop(state);
                assert_eq!(r, Err(Io));
                let fenced = kind != Fault::Read;
                assert_eq!(f.sync().is_err(), fenced);
                if fenced {
                    assert_eq!(f.create("/barred", 0, 0, 0, false), Err(Io))
                }
                drop(f);
                let o = Command::new("fsck.minix")
                    .arg("-f")
                    .arg(&trial)
                    .output()
                    .unwrap();
                let msg = format!(
                    "{}{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                )
                .lines()
                .filter(|s| !s.starts_with("Forcing"))
                .collect::<Vec<_>>()
                .join(" ");
                let reopen = Volume::mount_rw(disk(&trial), clock).is_ok();
                if !fenced {
                    assert!(reopen && o.status.success())
                }
                writeln!(
                    rows,
                    "{op}\t{kind:?}\t{nth}\t{lba}\t{r:?}\t{}\t{}\t{reopen}\t{msg}",
                    if fenced { "fenced" } else { "unchanged" },
                    o.status.code().unwrap()
                )
                .unwrap();
                count += 1;
            }
        }
    }
    println!("injected={count}");
}

#[test]
#[ignore]
fn admission_and_teardown() {
    let p = small("lease.img");
    let mut v = namespace();
    let point = Arc::new(Mutex::new(Point {
        kind: Fault::Flush,
        left: 0,
        hit: false,
        lba: 0,
    }));
    let d = Inject {
        inner: *disk(&p),
        point: point.clone(),
    };
    let mut backend = Some(Vfs::<NullDevice>::prepare_minix_rw(Box::new(d), clock, None).unwrap());
    assert_eq!(
        v.publish_minix_rw("/state", 42, &mut backend, Some(0)),
        Err(OperationNotPermitted)
    );
    let id = v.publish_minix_rw(ROOT, 42, &mut backend, Some(0)).unwrap();
    assert_eq!(v.validate_runtime_target(ROOT, 42), Err(AlreadyExists));
    assert_eq!(v.minix_usage(id), Ok((0, 1, 1)));
    let root = v.open("/").unwrap();
    let guest = Credential {
        uid: 1000,
        gid: 1000,
    };
    assert!(v.stat_beneath(root, root, ROOT, guest).is_err());
    assert!(v
        .mkdir_beneath(root, root, FILE, guest, 0o777, |_, _| Ok(()))
        .is_err());
    let volume = v
        .attachment_volume_beneath(root, root, ROOT, Credential { uid: 0, gid: 0 })
        .unwrap();
    assert!(volume.minix && !volume.read_only && !volume.fat);
    assert_eq!(volume.capacity, Some((1024, 251, 250)));
    v.close(root).unwrap();
    point.lock().unwrap().left = 1;
    assert_eq!(v.unmount(id), Err(Io));
    assert!(v.is_minix_mount(id));
    assert_eq!(v.mkdir(FILE, 0, 0, 0o755), Err(Io));
    assert_eq!(v.unmount(id), Err(Io));
    drop(v);
    check(&p)
}

#[test]
#[ignore]
fn corrupt_ownership() {
    let p = small("malformed.img");
    let mut f = Volume::mount_rw(disk(&p), clock).unwrap();
    for path in ["/a", "/b"] {
        let id = f.create(path, 0, 0, 0o600, false).unwrap();
        f.write(id, 0, b"x").unwrap();
    }
    drop(f);
    let original = fs::read(&p).unwrap();
    // The two regular inodes follow root in block 4. Every case must
    // refuse admission without modifying any byte.
    for (i, (offset, value)) in [
        (4096 + 128 + 24, 6u32),
        (4096 + 128 + 24, 4),
        (4096 + 128 + 24, 256),
        (4096 + 128 + 2, 2),
        (2048, 0x1f),
        (3072, 0x1f),
        (5120 + 192 + 4, b'a' as u32),
        (5120 + 64, 2),
    ]
    .into_iter()
    .enumerate()
    {
        let mut b = original.clone();
        b[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        let p = scratch(&format!("malformed-{i}.img"));
        fs::write(&p, &b).unwrap();
        assert!(Volume::mount_rw(disk(&p), clock).is_err(), "case {i}");
        assert_eq!(fs::read(p).unwrap(), b);
    }
}
