//! Linux-only disposable qualification. Run with tools/minix/rw.sh.
use std::{
    fs::{self, File},
    os::unix::fs::FileExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::Instant,
};
use sunlight_fs::{minix::{Purpose, Volume}, FsError::*, *};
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
    v.unlink("/mnt/minix-test/hard").unwrap();
    assert_eq!(v.metadata_handle(h).unwrap().native.nlinks, 1);
    assert_eq!(v.write(h, 7, b"SunOS"), Ok(5));
    v.close(h).unwrap();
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
        "operation\tfailure\tnth\tlba\tresult\tmount\tfsck\treopen\tdiagnostic\tpending_inode2\toffline\tinode2_mode_links_size\tallocated_inode_bits\tallocated_zone_bits\troot_entries"
    )
    .unwrap();
    let mut count = 0;
    for op in [
        "create",
        "mkdir",
        "direct",
        "indirect",
        "truncate",
        "unlink",
        "rmdir",
        "sync",
        "rename",
        "move_dir",
        "replace",
        "link",
        "symlink",
        "open_unlink",
        "last_close",
        "chmod",
        "chown",
        "resize",
        "rename_link",
        "unlink_link",
        "publish_temp",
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
                match op {
                    "rename_link" | "unlink_link" => f.symlink("file", "/ref", 0, 0).unwrap(),
                    "publish_temp" => {
                        let id = f.create("/temp", 0, 0, 0o600, false).unwrap();
                        f.write(id, 0, b"verified").unwrap();
                        f.sync().unwrap();
                    }
                    "last_close" => f.remove("/file", false, |_| true).unwrap(),
                    "replace" => {
                        f.create("/new", 0, 0, 0o600, false).unwrap();
                    }
                    "move_dir" => {
                        f.create("/new", 0, 0, 0o755, true).unwrap();
                    }
                    _ => {}
                }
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
                    "rename" => f.rename("/file", "/dir/new", |_| false).map(|_| ()),
                    "replace" => f.rename("/new", "/file", |_| false).map(|_| ()),
                    "move_dir" => f.rename("/dir", "/new/child", |_| false).map(|_| ()),
                    "link" => f.link("/file", "/new"),
                    "symlink" => f.symlink("file", "/new", 0, 0),
                    "open_unlink" => f.remove("/file", false, |_| true),
                    "last_close" => f.last_close(2),
                    "chmod" => f.chmod("/file", 0o644),
                    "chown" => f.chown("/file", 123, 456),
                    "rename_link" => f.rename("/ref", "/dir/ref", |_| false).map(|_| ()),
                    "unlink_link" => f.remove("/ref", false, |_| false),
                    "publish_temp" => f.rename("/temp", "/final", |_| false).map(|_| ()),
                    "resize" => f.truncate(2, 513),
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
                let fenced = kind != Fault::Read || op == "last_close";
                assert_eq!(f.diagnostics().unwrap().fenced, fenced);
                assert_eq!(f.sync().is_err(), fenced);
                if fenced {
                    assert_eq!(f.create("/barred", 0, 0, 0, false), Err(Io))
                }
                let pending = f.pending_unlink(2);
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
                // Independent byte oracle for the 16-inode, 256-zone mkfs fixture.
                let raw = fs::read(&trial).unwrap();
                let inode = &raw[4096 + 64..];
                let info = (
                    u16::from_le_bytes(inode[..2].try_into().unwrap()),
                    u16::from_le_bytes(inode[2..4].try_into().unwrap()),
                    u32::from_le_bytes(inode[8..12].try_into().unwrap()),
                );
                let used = |at: usize, end: usize| {
                    (1..=end)
                        .filter(|i| raw[at + i / 8] & (1 << (i % 8)) != 0)
                        .count()
                };
                let entries = raw[5120..6144]
                    .chunks_exact(64)
                    .filter(|e| e[0] != 0)
                    .map(|e| {
                        format!(
                            "{}={}",
                            String::from_utf8_lossy(e[4..].split(|b| *b == 0).next().unwrap()),
                            e[0]
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                let offline = !reopen || !o.status.success();
                writeln!(
                    rows,
                    "{op}\t{kind:?}\t{nth}\t{lba}\t{r:?}\t{}\t{}\t{reopen}\t{msg}\t{pending}\t{offline}\t{info:?}\t{}\t{}\t{entries}",
                    if fenced { "fenced" } else { "unchanged" },
                    o.status.code().unwrap(),used(2048,16),used(3072,251)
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

#[test]
#[ignore]
fn names_and_references() {
    let p = small("posix.img");
    let mut v = namespace();
    let id = v.mount_minix_rw(ROOT, 42, disk(&p), clock).unwrap();
    let root = v.open("/").unwrap();
    let admin = Credential { uid: 0, gid: 0 };
    let path = |name: &str| format!("{ROOT}/{name}");
    for dir in ["a", "b", "a/c", "b/d"] {
        v.mkdir(&path(dir), 0, 0, 0o755).unwrap()
    }
    let anchor = v.open(&path("a/c")).unwrap();
    assert_eq!(v.rename(&path("a"), &path("a/c/sub")), Err(InvalidPath));
    assert_eq!(v.rename(&path("a/c"), &path("b")), Err(NotEmpty));
    v.rename(&path("a/c"), &path("b/d")).unwrap();
    assert_eq!(v.stat(&path("a")).unwrap().nlinks, 2);
    assert_eq!(v.stat(&path("b")).unwrap().nlinks, 3);
    assert_eq!(
        v.canonical_path_beneath(root, anchor, ".", admin, true)
            .unwrap(),
        path("b/d").as_bytes()
    );
    v.close(anchor).unwrap();
    let base = v.minix_usage(id).unwrap();
    let v_root = v.open(ROOT).unwrap();
    let (guard, _) = v
        .guarded_transfer_create(
            (root, root),
            (v_root, &path("stage")),
            admin,
            0o700,
            true,
            |_, _| Ok(()),
        )
        .unwrap();
    v.guard_file_mutation(
        (root, root),
        (guard, &path("stage")),
        None,
        admin,
        |_, _, _| Ok(()),
    )
    .unwrap();
    v.close(guard).unwrap();
    v.close(v_root).unwrap();
    assert_eq!(v.minix_usage(id).unwrap(), base);
    let mut seed = 42u32;
    let start = Instant::now();
    for i in 0..1000u32 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let source = path(&format!(
            "{}/{}",
            if seed & 128 == 0 { "a" } else { "b" },
            seed
        ));
        let target = path("b/d/سلام");
        let alias = path("b/link");
        let h = v.create_file_exclusive(&source, 123, 456, 0o640).unwrap();
        let other = v.open(&source).unwrap();
        let inode = v.metadata_handle(h).unwrap().object_id;
        v.write(h, 0, &i.to_le_bytes()).unwrap();
        v.link_beneath(root, root, &source, &alias, admin, |_, _, _| Ok(()))
            .unwrap();
        assert_eq!(v.stat(&alias).unwrap().nlinks, 2);
        v.rename(&source, &alias).unwrap();
        assert_eq!(v.metadata(&source).unwrap().object_id, inode);
        let victim = v.create_file_exclusive(&target, 0, 0, 0o644).unwrap();
        v.rename(&source, &target).unwrap();
        assert_eq!(v.metadata_handle(victim).unwrap().native.nlinks, 0);
        v.close(victim).unwrap();
        assert_eq!(v.metadata(&target).unwrap().object_id, inode);
        v.unlink(&alias).unwrap();
        v.unlink(&target).unwrap();
        assert_eq!(v.stat(&target), Err(NotFound));
        let fresh = v.create_file_exclusive(&target, 0, 0, 0o644).unwrap();
        assert_ne!(v.metadata_handle(fresh).unwrap().object_id, inode);
        v.write(h, 4, b"x").unwrap();
        v.close(h).unwrap();
        assert_eq!(v.read(h, 0, &mut [0]), Err(BadHandle));
        let mut bytes = [0; 5];
        assert_eq!(v.read(other, 0, &mut bytes), Ok(5));
        assert_eq!(&bytes[..4], &i.to_le_bytes());
        assert_eq!(bytes[4], b'x');
        assert_eq!(v.stat(&target).unwrap().size, 0);
        assert_eq!(v.unmount(id), Err(Busy));
        v.close(other).unwrap();
        v.close(fresh).unwrap();
        v.unlink(&target).unwrap();
        assert_eq!(v.minix_usage(id).unwrap(), base);
    }
    println!(
        "seed=42 rename/link/open-unlink cycles=1000 baseline=final {base:?} elapsed={:?}",
        start.elapsed()
    );
    let file = path("b/d/file");
    let h = v.create_file_exclusive(&file, 123, 456, 0o640).unwrap();
    assert_eq!(v.rename(&file, "/outside"), Err(Unsupported));
    assert_eq!(v.chown(&file, 65536, 1), Err(Unsupported));
    assert_eq!(v.chmod(&file, 0o4755), Err(OperationNotPermitted));
    v.chown(&file, 101, 102).unwrap();
    v.chmod(&file, 0o640).unwrap();
    for (uid, gid, read, write) in [
        (101, 8, true, true),
        (8, 102, true, false),
        (8, 8, false, false),
    ] {
        let user = Credential { uid, gid };
        for writable in [false, true] {
            let result = v.open_file_beneath(root, root, &file, user, !writable, writable);
            if if writable { write } else { read } {
                v.close(result.unwrap()).unwrap()
            } else {
                assert_eq!(result, Err(PermissionDenied))
            }
        }
        if uid != 101 {
            assert_eq!(
                v.chmod_beneath(root, root, &file, user, 0o777, |_, _| Ok(())),
                Err(OperationNotPermitted)
            )
        }
    }
    for block in [7, 263, 65799] {
        let n = block * 1024;
        v.write(h, n - 2, b"abcdef").unwrap();
        v.truncate_to(h, n - 1).unwrap();
        v.truncate_to(h, n + 4).unwrap();
        let mut b = [9; 6];
        assert_eq!(v.read(h, n - 2, &mut b), Ok(6));
        assert_eq!(&b, b"a\0\0\0\0\0");
    }
    v.truncate_to(h, 0).unwrap();
    v.write(h, 0, b"linked").unwrap();
    v.close(h).unwrap();
    v.link_beneath(root, root, &file, &path("hard"), admin, |_, _, _| Ok(()))
        .unwrap();
    for (name, target) in [
        ("s", "b/d"),
        ("chain", "s/file"),
        ("abs", &file),
        ("loop", "loop"),
        ("escape", "/mnt"),
        ("gone", "missing"),
        ("a/rel", "../chain"),
    ] {
        v.symlink_beneath(root, root, target, &path(name), admin, |_, _| Ok(()))
            .unwrap();
    }
    assert_eq!(
        v.open_file_options_beneath(
            root,
            root,
            &path("chain"),
            admin,
            vfs::OpenOptions {
                read: true,
                nofollow: true,
                ..Default::default()
            },
            |_, _| Ok(())
        ),
        Err(OperationNotPermitted)
    );
    let expected = v.stat_beneath(root, root, &file, admin).unwrap();
    for n in 0..1000 {
        assert_eq!(
            v.stat_beneath(
                root,
                root,
                &path(["chain", "abs", "s/file", "a/rel"][n % 4]),
                admin
            )
            .unwrap(),
            expected
        );
    }
    for (name, e) in [
        ("loop", InvalidPath),
        ("escape", PermissionDenied),
        ("gone", NotFound),
    ] {
        assert_eq!(v.stat_beneath(root, root, &path(name), admin), Err(e));
    }
    v.rename_beneath(
        root,
        root,
        &path("gone"),
        &path("gone2"),
        admin,
        false,
        |_, _, _| Ok(()),
    )
    .unwrap();
    v.unlink_beneath(root, root, &path("gone2"), admin, |_, _| Ok(()))
        .unwrap();
    v.close(root).unwrap();
    v.unmount(id).unwrap();
    check(&p);
    Volume::mount_rw(disk(&p), clock).unwrap();
}

#[test]
#[ignore]
fn unicode_bytes() {
    let p = small("unicode.img");
    let mut f = Volume::mount_rw(disk(&p), clock).unwrap();
    let long = "ش".repeat(30);
    let names = [
        "ascii",
        "خورشید.txt",
        "العربية",
        "متن 1.txt",
        "two words",
        "e\u{301}",
        "a—b",
        "🐇",
        &long,
    ];
    for name in names {
        f.create(&format!("/{name}"), 1, 1, 0o600, false).unwrap();
    }
    assert_eq!(
        f.create(&format!("/{long}a"), 1, 1, 0o600, false),
        Err(NameTooLong)
    );
    drop(f);
    check(&p);
    let mut f = Volume::mount_rw(disk(&p), clock).unwrap();
    let mut actual = vec![];
    f.list("/", &mut |name, _| {
        actual.push(name.as_bytes().to_vec());
        true
    })
    .unwrap();
    assert_eq!(actual, names.map(str::as_bytes));
}

#[test]
#[ignore]
fn serialized_namespace_model() {
    // All clients use the same namespace lock, as in the service. Readers
    // must always see one complete generation at the publication name.
    let p = small("serialized.img");
    let mut v = namespace();
    let id = v.mount_minix_rw(ROOT, 42, disk(&p), clock).unwrap();
    let baseline = v.minix_usage(id).unwrap();
    let init = v.create_file_exclusive(FILE, 0, 0, 0o644).unwrap();
    v.write(init, 0, &[0; 32]).unwrap();
    v.close(init).unwrap();
    let shared = Mutex::new(v);
    let barrier = std::sync::Barrier::new(3);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                barrier.wait();
                for _ in 0..1000 {
                    let h = shared.lock().unwrap().open(FILE).unwrap();
                    std::thread::yield_now();
                    let mut fs = shared.lock().unwrap();
                    let mut bytes = [0; 32];
                    assert_eq!(fs.read(h, 0, &mut bytes), Ok(32));
                    assert_eq!(bytes, [bytes[0]; 32]);
                    fs.close(h).unwrap();
                }
            });
        }
        barrier.wait();
        for i in 1..=100 {
            let mut fs = shared.lock().unwrap();
            let temp = "/mnt/minix-test/.next";
            let h = fs.create_file_exclusive(temp, 0, 0, 0o644).unwrap();
            fs.write(h, 0, &[i; 32]).unwrap();
            fs.close(h).unwrap();
            fs.rename(temp, FILE).unwrap();
        }
    });
    let mut v = shared.into_inner().unwrap();
    v.unlink(FILE).unwrap();
    assert_eq!(v.minix_usage(id).unwrap(), baseline);
    let mut model = std::collections::BTreeMap::new();
    let mut seed = 42u32;
    for i in 0..1000u32 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let a = format!("{ROOT}/{}", seed >> 29);
        let b = format!("{ROOT}/{}", (seed >> 26) & 7);
        if !model.contains_key(&a) {
            let h = v.create_file_exclusive(&a, 0, 0, 0o644).unwrap();
            v.write(h, 0, &i.to_le_bytes()).unwrap();
            v.close(h).unwrap();
            model.insert(a, i);
        } else if seed & 1 == 0 {
            v.unlink(&a).unwrap();
            model.remove(&a);
        } else {
            v.rename(&a, &b).unwrap();
            let value = model.remove(&a).unwrap();
            model.insert(b, value);
        }
        for n in 0..8 {
            let path = format!("{ROOT}/{n}");
            if let Some(value) = model.get(&path) {
                let h = v.open(&path).unwrap();
                let mut bytes = [0; 4];
                assert_eq!(v.read(h, 0, &mut bytes), Ok(4));
                assert_eq!(u32::from_le_bytes(bytes), *value);
                v.close(h).unwrap();
            } else {
                assert_eq!(v.open(&path), Err(NotFound));
            }
        }
    }
    for path in model.keys() {
        v.unlink(path).unwrap()
    }
    assert_eq!(v.minix_usage(id).unwrap(), baseline);
    v.unmount(id).unwrap();
    check(&p);
}

#[derive(Default, Clone, Copy)]
struct Metrics {
    writes: u64,
    flushes: u64,
    latency_us: [u64; 6],
    wait_ns: u128,
    io_ns: u128,
}
struct Metered(Box<Disk>, Arc<Mutex<Metrics>>);
impl BlockDevice for Metered {
    fn block_count(&self) -> u64 {
        self.0.block_count()
    }
    fn read_block(&mut self, l: u64, b: &mut [u8; 512]) -> Result<(), BlockError> {
        let start = Instant::now();
        let result = self.0.read_block(l, b);
        self.1.lock().unwrap().io_ns += start.elapsed().as_nanos();
        result
    }
    fn write_block(&mut self, l: u64, b: &[u8; 512]) -> Result<(), BlockError> {
        let start = Instant::now();
        let result = self.0.write_block(l, b);
        let mut m = self.1.lock().unwrap();
        m.writes += 1;
        m.io_ns += start.elapsed().as_nanos();
        result
    }
    fn flush(&mut self) -> Result<(), BlockError> {
        let start = Instant::now();
        let result = self.0.flush();
        let mut m = self.1.lock().unwrap();
        m.flushes += 1;
        let elapsed = start.elapsed();
        m.wait_ns += elapsed.as_nanos();
        m.latency_us[[10, 100, 1000, 10000, 100000]
            .partition_point(|&limit| elapsed.as_micros() >= limit)] += 1;
        result
    }
}
#[test]
#[ignore]
fn barriers() {
    let p = small("barriers.img");
    let mut v = namespace();
    let counts = Arc::new(Mutex::new(Metrics::default()));
    let device = Box::new(Metered(disk(&p), counts.clone()));
    let mut start = Instant::now();
    let mut sample = |name: &str| {
        let elapsed = start.elapsed().as_nanos();
        let m = std::mem::take(&mut *counts.lock().unwrap());
        println!(
            "barrier {name} writes={} flushes={} wait_ns={} io_ns={} total_ns={elapsed}",
            m.writes, m.flushes, m.wait_ns, m.io_ns
        );
        println!(
            "distribution {name} bytes={} buckets={:?}",
            m.writes * 512,
            m.latency_us
        );
        assert_eq!(
            m.flushes,
            m.writes + u64::from(matches!(name, "mount" | "sync" | "unmount" | "shutdown"))
        );
        start = Instant::now();
    };
    let id = v.mount_minix_rw(ROOT, 42, device, clock).unwrap();
    sample("mount");
    let h = v.create_file_exclusive(FILE, 0, 0, 0o644).unwrap();
    sample("create");
    v.write(h, 0, b"abc").unwrap();
    sample("write3");
    v.rename(FILE, "/mnt/minix-test/b").unwrap();
    sample("rename");
    v.truncate_to(h, 1).unwrap();
    sample("truncate1");
    v.sync_file(h).unwrap();
    sample("sync");
    v.close(h).unwrap();
    v.unlink("/mnt/minix-test/b").unwrap();
    sample("unlink");
    let snapshot = v.minix_diagnostics(id).unwrap();
    println!("attribution {snapshot:?}");
    assert_eq!(snapshot.barriers.iter().sum::<u64>(), 20);
    assert_eq!((snapshot.staged, snapshot.orphans), (0, 0));
    let detached = v.unmount_minix(id, false).unwrap().unwrap();
    sample("unmount");
    assert_eq!(detached.barriers[Purpose::Unmount as usize], 1);
    assert_eq!(detached.barriers[Purpose::Shutdown as usize], 0);
    assert_eq!(detached.barriers.iter().sum::<u64>(), 21);
    assert_eq!(v.minix_open_census(id), Err(NotFound));

    let device = Box::new(Metered(disk(&p), counts.clone()));
    let remount = v.mount_minix_rw(ROOT, 42, device, clock).unwrap();
    sample("mount");
    assert_ne!(id, remount);
    let reopened = v.minix_open_census(remount).unwrap();
    assert_eq!((reopened.mount_handles, reopened.inode_references, reopened.path_capacity_bytes), (0, 0, 0));
    let shutdown = v.unmount_minix(remount, true).unwrap().unwrap();
    sample("shutdown");
    assert_eq!(shutdown.barriers[Purpose::Shutdown as usize], 1);
    assert_eq!(shutdown.barriers[Purpose::Unmount as usize], 0);
    check(&p);
}

#[test]
#[ignore]
fn directory_access() {
    let image = small("access.img");
    let mut v = namespace();
    let mount = v.mount_minix_rw(ROOT, 42, disk(&image), clock).unwrap();
    let root = v.open("/").unwrap();
    let owner = Credential { uid: 101, gid: 103 };
    let member = Credential { uid: 102, gid: 103 };
    let other = Credential { uid: 104, gid: 105 };
    let dir = format!("{ROOT}/shared");
    let file = format!("{dir}/owned");
    let target = format!("{dir}/new");
    let private = format!("{ROOT}/private");
    let locked = format!("{private}/new");
    v.mkdir(&dir, owner.uid, owner.gid, 0o770).unwrap();
    v.mkdir(&private, owner.uid, owner.gid, 0o700).unwrap();
    let h = v
        .create_file_exclusive(&file, owner.uid, owner.gid, 0o644)
        .unwrap();
    v.close(h).unwrap();
    // Independently vary each class and bit. Unselected classes have full access.
    for (user, shift) in [(owner, 6), (member, 3), (other, 0)] {
        for bits in 0..8 {
            v.chmod(&dir, (0o777 & !(7 << shift)) | bits << shift)
                .unwrap();
            let list = v.read_dir_beneath(root, root, &dir, user, &mut |_| true);
            assert_eq!(
                list,
                if bits & 4 != 0 {
                    Ok(())
                } else {
                    Err(PermissionDenied)
                }
            );
            let search = v.stat_beneath(root, root, &file, user).map(|_| ());
            assert_eq!(
                search,
                if bits & 1 != 0 {
                    Ok(())
                } else {
                    Err(PermissionDenied)
                }
            );
            let create = v.mkdir_beneath(root, root, &target, user, 0o700, |_, _| Ok(()));
            if bits & 3 == 3 {
                create.unwrap();
                let stat = v.stat(&target).unwrap();
                assert_eq!((stat.uid, stat.gid), (user.uid, user.gid));
                v.rmdir_beneath(root, root, &target, user, |_, _| Ok(()))
                    .unwrap();
            } else {
                assert_eq!(create, Err(PermissionDenied));
                assert!(matches!(v.stat(&target), Err(NotFound)));
            }
        }
    }
    v.chmod(&dir, 0o770).unwrap();
    assert_eq!(
        v.link_beneath(root, root, &file, &target, member, |_, _, _| Ok(())),
        Err(OperationNotPermitted)
    );
    assert_eq!(
        v.rename_beneath(root, root, &file, &locked, member, false, |_, _, _| Ok(())),
        Err(PermissionDenied)
    );
    assert_eq!(
        v.rename_beneath(root, root, &file, &target, other, false, |_, _, _| Ok(())),
        Err(PermissionDenied)
    );
    assert_eq!(
        v.unlink_beneath(root, root, &file, other, |_, _| Ok(())),
        Err(PermissionDenied)
    );
    assert_eq!(v.stat(&file).unwrap().nlinks, 1);
    v.link_beneath(root, root, &file, &target, owner, |_, _, _| Ok(()))
        .unwrap();
    v.unlink_beneath(root, root, &target, member, |_, _| Ok(()))
        .unwrap();
    v.rename_beneath(root, root, &file, &target, member, false, |_, _, _| Ok(()))
        .unwrap();
    v.close(root).unwrap();
    v.unmount(mount).unwrap();
    check(&image);
}

#[test]
#[ignore]
fn redirection_limits() {
    let image = small("links.img");
    let second = small("second.img");
    let mut v = namespace();
    let admin = Credential { uid: 0, gid: 0 };
    let user = Credential { uid: 101, gid: 102 };
    v.mkdir("/mnt/second", 0, 0, 0o755).unwrap();
    let first = v.mount_minix_rw(ROOT, 42, disk(&image), clock).unwrap();
    assert_eq!(
        v.mount_minix_rw("/mnt/second", 43, disk(&second), clock),
        Err(OperationNotPermitted)
    );
    // The destination stays on the root tmpfs after rejected admission.
    let root = v.open("/").unwrap();
    let path = |name: &str| format!("{ROOT}/{name}");
    v.mkdir(&path("locked"), 0, 0, 0o700).unwrap();
    for file in [path("locked/file"), "/mnt/second/file".into(), path("file")] {
        let h = v.create_file_exclusive(&file, 0, 0, 0o644).unwrap();
        v.close(h).unwrap();
    }
    let mut prev = String::from("file");
    for i in 1..=9 {
        let leaf = format!("link{i}");
        v.symlink_beneath(root, root, &prev, &path(&leaf), admin, |_, _| Ok(()))
            .unwrap();
        let result = v
            .stat_beneath(root, root, &path(&leaf), user)
            .map(|s| s.stat.size);
        assert_eq!(result, if i <= 8 { Ok(0) } else { Err(InvalidPath) });
        prev = leaf;
    }
    for target in ["locked/file", "/mnt/second/file", "../second/file", "/"] {
        let link = path("redirect");
        v.symlink_beneath(root, root, target, &link, admin, |_, _| Ok(()))
            .unwrap();
        assert_eq!(
            v.open_file_beneath(root, root, &link, user, true, false),
            Err(PermissionDenied)
        );
        v.unlink_beneath(root, root, &link, admin, |_, _| Ok(()))
            .unwrap();
    }
    let source = path("file");
    assert_eq!(
        v.link_beneath(
            root,
            root,
            &source,
            "/mnt/second/link",
            admin,
            |_, _, _| Ok(())
        ),
        Err(Unsupported)
    );
    assert_eq!(
        v.rename_beneath(
            root,
            root,
            &source,
            "/mnt/second/file",
            admin,
            false,
            |_, _, _| Ok(())
        ),
        Err(Unsupported)
    );
    for name in [&source[..], "/mnt/second/file"] {
        assert_eq!(
            v.stat_beneath(root, root, name, user).unwrap().stat.nlinks,
            1
        );
    }
    v.close(root).unwrap();
    v.unmount(first).unwrap();
    check(&image);
    check(&second);
}

#[test]
#[ignore = "requires mkfs.minix, fsck.minix and disposable MINIX_OUTPUT"]
fn persian_filename_round_trip() {
    let p = small("ui-text.img");
    let mut volume = Volume::mount_rw(disk(&p), clock).unwrap();
    let name = "/خورشید.txt";
    let ino = volume.create(name, 1, 1, 0o600, false).unwrap();
    assert_eq!(volume.write(ino, 0, b"sun"), Ok(3));
    let mut names = Vec::new();
    volume
        .list("/", &mut |entry, _| {
            names.push(entry.as_bytes().to_vec());
            true
        })
        .unwrap();
    assert_eq!(names, [name.as_bytes()[1..].to_vec()]);
    volume.rename(name, "/نور.txt", |_| false).unwrap();
    drop(volume);
    check(&p);
    let mut reopened = Volume::mount(disk(&p)).unwrap();
    assert_eq!(reopened.lookup("/نور.txt").unwrap().number, ino);
    let mut bytes = [0; 3];
    assert_eq!(reopened.read(ino, 0, &mut bytes), Ok(3));
    assert_eq!(&bytes, b"sun");
}

#[test]
#[ignore]
fn inspect_links_without_following() {
    let image = small("leaf.img");
    let mut v = namespace();
    let admin = Credential { uid: 0, gid: 0 };
    let user = Credential { uid: 101, gid: 102 };
    let mount = v.mount_minix_rw(ROOT, 42, disk(&image), clock).unwrap();
    let root = v.open("/").unwrap();
    let path = |name: &str| format!("{ROOT}/{name}");
    v.mkdir(&path("dir"), 0, 0, 0o755).unwrap();
    let h = v.create_file_exclusive(FILE, 0, 0, 0o600).unwrap();
    v.close(h).unwrap();
    for (target, name) in [
        ("dir", "alias"),
        ("../new", "dir/item"),
        ("missing", "dangling"),
        ("new/", "slash"),
        ("loop", "loop"),
    ] {
        v.symlink_beneath(root, root, target, &path(name), admin, |_, _| Ok(()))
            .unwrap();
        let m = v.lstat_beneath(root, root, &path(name), user).unwrap();
        assert_eq!(m.stat.mode, 0o120777);
        assert_eq!(m.stat.size, target.len());
        let mut buf = [0xff; 64];
        assert_eq!(
            v.readlink_beneath(root, root, &path(name), user, &mut buf),
            Ok(target.len())
        );
        assert_eq!(&buf[..target.len()], target.as_bytes());
        assert_eq!(buf[target.len()], 0xff);
    }
    let mut buf = [0; 3];
    assert_eq!(
        v.readlink_beneath(root, root, &path("alias/item"), user, &mut buf),
        Ok(3)
    );
    assert_eq!(&buf, b"../");
    assert_eq!(
        v.stat_beneath(root, root, &path("slash"), user),
        Err(NotDir)
    );
    assert_eq!(
        v.stat_beneath(root, root, &path("dangling"), user),
        Err(NotFound)
    );
    assert_eq!(
        v.stat_beneath(root, root, &path("loop"), user),
        Err(InvalidPath)
    );
    assert_eq!(
        v.open_file_options_beneath(
            root,
            root,
            &path("loop"),
            admin,
            vfs::OpenOptions {
                write: true,
                exclusive: true,
                create_mode: Some(0o600),
                ..Default::default()
            },
            |_, _| Ok(())
        ),
        Err(AlreadyExists)
    );
    v.chmod(&path("dir"), 0o700).unwrap();
    assert_eq!(
        v.readlink_beneath(root, root, &path("alias/item"), user, &mut buf),
        Err(PermissionDenied)
    );
    let before = v.lstat_beneath(root, root, FILE, admin).unwrap();
    v.rename_beneath(
        root,
        root,
        &path("alias/item"),
        &path("dangling"),
        admin,
        false,
        |_, _, _| Ok(()),
    )
    .unwrap();
    v.unlink_beneath(root, root, &path("dangling"), admin, |_, _| Ok(()))
        .unwrap();
    assert_eq!(v.stat_beneath(root, root, FILE, admin), Ok(before));
    v.close(root).unwrap();
    v.unmount(mount).unwrap();
    check(&image);
}

#[test]
#[ignore]
fn guarded_transfer_and_cancel() {
    let image = small("transfer.img");
    let mut v = namespace();
    let admin = Credential { uid: 0, gid: 0 };
    let mount = v.mount_minix_rw(ROOT, 42, disk(&image), clock).unwrap();
    let root = v.open("/").unwrap();
    let dir = v.open(ROOT).unwrap();
    let baseline = v.minix_usage(mount).unwrap();
    for (src, stage, dest, parent) in [
        (FILE, "/temp", "/target", root),
        ("/source", "/mnt/minix-test/temp", FILE, dir),
    ] {
        for size in [0, 3, 8193] {
            let data: Vec<u8> = (0..size).map(|i| (i * 31) as u8).collect();
            let source = v.create_file_exclusive(src, 0, 0, 0o600).unwrap();
            if size > 0 {
                assert_eq!(v.write(source, 0, &data), Ok(size));
            }
            let mut readback = vec![0; size];
            assert_eq!(v.read(source, 0, &mut readback), Ok(size));
            assert_eq!(readback, data);
            for cancel in [true, false] {
                let (h, _) = v
                    .guarded_transfer_create(
                        (root, root),
                        (parent, stage),
                        admin,
                        0o600,
                        false,
                        |_, _| Ok(()),
                    )
                    .unwrap();
                let len = if cancel { size / 2 } else { size };
                if len > 0 {
                    assert_eq!(v.write(h, 0, &readback[..len]), Ok(len));
                }
                if parent == dir {
                    v.sync_file(h).unwrap();
                }
                let target = (!cancel).then_some((dest, parent));
                v.guard_file_mutation((root, root), (h, stage), target, admin, |_, _, _| Ok(()))
                    .unwrap();
                v.close(h).unwrap();
                assert_eq!(v.stat(stage), Err(NotFound));
                if cancel {
                    assert_eq!(v.stat(dest), Err(NotFound));
                } else {
                    let published = v.open(dest).unwrap();
                    let mut bytes = vec![0; size];
                    assert_eq!(v.read(published, 0, &mut bytes), Ok(size));
                    assert_eq!(bytes, data);
                    fs::write(
                        scratch(&format!(
                            "transfer-{}-{size}",
                            if parent == dir { "minix" } else { "tmpfs" }
                        )),
                        bytes,
                    )
                    .unwrap();
                    v.close(published).unwrap();
                    v.unlink(dest).unwrap();
                }
                assert_eq!(v.stat(src).unwrap().size, size);
            }
            v.close(source).unwrap();
            v.unlink(src).unwrap();
            assert_eq!(v.minix_usage(mount).unwrap(), baseline);
        }
    }
    v.close(dir).unwrap();
    v.close(root).unwrap();
    v.unmount(mount).unwrap();
    check(&image);
}

#[test]
#[ignore]
fn guarded_fat_refusal_preserves_both_volumes() {
    let path = small("fat-guard.img");
    let mut image = sunlight_fat::testimg::FatImageBuilder::new(1);
    image.add_file(image.root(), "ORIGINAL.TXT", b"fat original");
    let mut fat_bytes = image.build();
    let fat_before = fat_bytes.clone();
    let minix_before;
    {
        let mut vfs = Vfs::new();
        vfs.mount_tmpfs("/", Tmpfs::new(&[])).unwrap();
        vfs.mkdir("/mnt", 0, 0, 0o755).unwrap();
        vfs.mkdir(ROOT, 0, 0, 0o755).unwrap();
        vfs.mkdir("/mnt/fat", 0, 0, 0o755).unwrap();
        let mount = vfs.mount_minix_rw(ROOT, 42, disk(&path), clock).unwrap();
        let fat = sunlight_fat::Fat32::mount(sunlight_block::MemDisk::new(&mut fat_bytes)).unwrap();
        vfs.publish_prepared_device("/mnt/fat", FatFs::new_attachment(fat)).unwrap();
        let root = vfs.open("/").unwrap();
        let fat_root = vfs.open("/mnt/fat").unwrap();
        let minix_root = vfs.open(ROOT).unwrap();
        let fat_source = vfs.open("/mnt/fat/ORIGINAL.TXT").unwrap();
        let minix_source = vfs.create_file_exclusive(FILE, 0, 0, 0o600).unwrap();
        vfs.write(minix_source, 0, b"minix original").unwrap();
        minix_before = fs::read(&path).unwrap();
        let admin = Credential { uid: 0, gid: 0 };
        let scope = (root, root);
        let baseline = vfs.open_handle_count();

        assert_eq!(
            vfs.guarded_transfer_create(
                scope, (fat_root, "/mnt/fat/STAGE.TXT"), admin, 0o600, false, |_, _| Ok(())
            ),
            Err(Unsupported)
        );
        assert_eq!(
            vfs.guard_file_mutation(
                scope, (minix_source, FILE), Some(("/mnt/fat/ORIGINAL.TXT", fat_root)),
                admin, |_, _, _| Ok(())
            ),
            Err(AlreadyExists)
        );
        assert_eq!(
            vfs.guard_file_mutation(
                scope, (minix_source, FILE), Some(("/mnt/fat/ABSENT.TXT", fat_root)),
                admin, |_, _, _| Ok(())
            ),
            Err(Unsupported)
        );
        assert_eq!(
            vfs.guard_file_mutation(
                scope, (fat_source, "/mnt/fat/ORIGINAL.TXT"), Some((FILE, minix_root)),
                admin, |_, _, _| Ok(())
            ),
            Err(Unsupported)
        );
        assert_eq!(
            vfs.guard_file_mutation(scope, (fat_source, "/mnt/fat/ORIGINAL.TXT"), None, admin, |_, _, _| Ok(())),
            Err(Unsupported)
        );
        assert_eq!(vfs.stat("/mnt/fat/STAGE.TXT"), Err(NotFound));
        assert_eq!(vfs.stat("/mnt/fat/ABSENT.TXT"), Err(NotFound));
        assert_eq!(vfs.open_handle_count(), baseline);
        for handle in [minix_source, fat_source, minix_root, fat_root, root] {
            vfs.close(handle).unwrap();
        }
        vfs.unmount(mount).unwrap();
    }
    assert_eq!(fat_bytes, fat_before);
    assert_eq!(fs::read(&path).unwrap(), minix_before);
    check(&path);
}

#[test]
#[ignore]
fn rejected_publication_preserves_the_whole_volume() {
    let image = small("rejected.img");
    let mut v = namespace();
    let admin = Credential { uid: 0, gid: 0 };
    let other = Credential { uid: 101, gid: 102 };
    let mount = v.mount_minix_rw(ROOT, 42, disk(&image), clock).unwrap();
    let root = v.open("/").unwrap();
    let parent = v.open(ROOT).unwrap();
    let scope = (root, root);
    let existing = v.create_file_exclusive(FILE, 0, 0, 0o600).unwrap();
    v.write(existing, 0, b"original").unwrap();
    v.close(existing).unwrap();
    let link = "/mnt/minix-test/abs";
    v.symlink_beneath(root, root, FILE, link, admin, |_, _| Ok(()))
        .unwrap();
    let dangling = "/mnt/minix-test/dangling";
    v.symlink_beneath(root, root, "absent", dangling, admin, |_, _| Ok(()))
        .unwrap();
    let stage = "/mnt/minix-test/.stage";
    let (pin, _) = v
        .guarded_transfer_create(scope, (parent, stage), admin, 0o600, false, |_, _| Ok(()))
        .unwrap();
    v.write(pin, 0, b"replacement").unwrap();
    v.sync_file(pin).unwrap();
    let before = fs::read(&image).unwrap();
    let baseline = v.minix_usage(mount).unwrap();
    assert_eq!(v.rename_no_replace(stage, dangling), Err(AlreadyExists));
    assert_eq!(
        v.chmod_beneath(root, root, link, other, 0o777, |_, _| Ok(())),
        Err(OperationNotPermitted)
    );
    assert_eq!(
        v.guard_file_mutation(
            scope,
            (pin, stage),
            Some((FILE, parent)),
            admin,
            |_, _, _| Ok(())
        ),
        Err(AlreadyExists)
    );
    assert_eq!(
        v.guard_file_mutation(
            scope,
            (pin, stage),
            Some((link, parent)),
            admin,
            |_, _, _| Ok(())
        ),
        Err(AlreadyExists)
    );
    assert_eq!(
        v.guard_file_mutation(
            scope,
            (pin, stage),
            Some(("/mnt/minix-test/dest", parent)),
            admin,
            |_, _, dest| if dest { Err(PermissionDenied) } else { Ok(()) }
        ),
        Err(PermissionDenied)
    );
    assert_eq!(
        v.guard_file_mutation(
            scope,
            (pin, stage),
            Some(("/cross", root)),
            admin,
            |_, _, _| Ok(())
        ),
        Err(Unsupported)
    );
    assert_eq!(v.stat("/cross"), Err(NotFound));
    assert_eq!(v.minix_usage(mount).unwrap(), baseline);
    assert!(before == fs::read(&image).unwrap());
    v.guard_file_mutation(scope, (pin, stage), None, admin, |_, _, _| Ok(()))
        .unwrap();
    for h in [pin, parent, root] {
        v.close(h).unwrap();
    }
    v.unmount(mount).unwrap();
    check(&image);
}

#[test]
#[ignore]
fn guarded_full_destination_releases_staging_and_keeps_source() {
    let image = small("transfer-full.img");
    let mut v = namespace();
    let admin = Credential { uid: 0, gid: 0 };
    let mount = v.mount_minix_rw(ROOT, 42, disk(&image), clock).unwrap();
    let root = v.open("/").unwrap();
    let dir = v.open(ROOT).unwrap();
    let baseline = v.minix_usage(mount).unwrap();
    let source = v.create_file_exclusive("/source", 0, 0, 0o600).unwrap();
    let data: Vec<u8> = (0..256 * 1024).map(|i| (i * 31) as u8).collect();
    assert_eq!(v.write(source, 0, &data), Ok(data.len()));
    let stage = "/mnt/minix-test/.partial";
    let (pin, _) = v
        .guarded_transfer_create((root, root), (dir, stage), admin, 0o600, false, |_, _| {
            Ok(())
        })
        .unwrap();
    let mut bytes = vec![0; data.len()];
    assert_eq!(v.read(source, 0, &mut bytes), Ok(data.len()));
    let n = v.write(pin, 0, &bytes).unwrap();
    assert!(n > 7 * 1024 && n < data.len());
    assert_eq!(v.write(pin, n, &bytes[n..]), Err(NoSpace));
    v.guard_file_mutation((root, root), (pin, stage), None, admin, |_, _, _| Ok(()))
        .unwrap();
    v.close(pin).unwrap();
    assert_eq!(v.stat(stage), Err(NotFound));
    assert_eq!(v.stat(FILE), Err(NotFound));
    assert_eq!(v.minix_usage(mount).unwrap(), baseline);
    v.close(source).unwrap();
    let reopened = v.open("/source").unwrap();
    bytes.fill(0);
    assert_eq!(v.read(reopened, 0, &mut bytes), Ok(data.len()));
    assert_eq!(bytes, data);
    fs::write(scratch("source-after-enospc"), bytes).unwrap();
    for h in [reopened, dir, root] {
        v.close(h).unwrap();
    }
    v.unmount(mount).unwrap();
    check(&image);
}

#[test]
#[ignore]
fn guarded_nested_utf8_roundtrip_and_move() {
    let image = small("transfer-names.img");
    let mut v = namespace();
    let admin = Credential { uid: 0, gid: 0 };
    let mount = v.mount_minix_rw(ROOT, 42, disk(&image), clock).unwrap();
    let root = v.open("/").unwrap();
    let nested = "/mnt/minix-test/a/b";
    let moved = "/mnt/minix-test/moved";
    for path in ["/from", "/to", "/mnt/minix-test/a", nested, moved] {
        v.mkdir(path, 0, 0, 0o700).unwrap();
    }
    let dir = v.open(nested).unwrap();
    let tmp = v.open("/to").unwrap();
    let names = [
        "سلام.txt",
        "العربية.txt",
        "متن English ۱۲۳.txt",
        "سَلام.txt",
        "می‌روم (۱).txt",
    ];
    for name in names {
        let input = format!("/from/{name}");
        let source = v.create_file_exclusive(&input, 0, 0, 0o600).unwrap();
        assert_eq!(v.write(source, 0, name.as_bytes()), Ok(name.len()));
        v.close(source).unwrap();
        for (src, base, parent) in [("/from", nested, dir), (nested, "/to", tmp)] {
            let source = v.open(&format!("{src}/{name}")).unwrap();
            let mut data = [0; 60];
            let size = v.read(source, 0, &mut data).unwrap();
            assert_eq!(&data[..size], name.as_bytes());
            let stage = format!("{base}/.stage");
            let dest = format!("{base}/{name}");
            let (pin, _) = v
                .guarded_transfer_create(
                    (root, root),
                    (parent, &stage),
                    admin,
                    0o600,
                    false,
                    |_, _| Ok(()),
                )
                .unwrap();
            assert_eq!(v.write(pin, 0, &data[..size]), Ok(size));
            if parent == dir {
                v.sync_file(pin).unwrap();
            }
            v.guard_file_mutation(
                (root, root),
                (pin, &stage),
                Some((&dest, parent)),
                admin,
                |_, _, _| Ok(()),
            )
            .unwrap();
            v.close(pin).unwrap();
            v.close(source).unwrap();
            assert_eq!(v.stat(&stage), Err(NotFound));
            let out = v.open(&dest).unwrap();
            data.fill(0);
            assert_eq!(v.read(out, 0, &mut data), Ok(size));
            assert_eq!(&data[..size], name.as_bytes());
            v.close(out).unwrap();
        }
        let old = format!("{nested}/{name}");
        v.rename_no_replace(&old, &format!("{moved}/{name}"))
            .unwrap();
        assert_eq!(v.stat(&old), Err(NotFound));
    }
    for h in [dir, tmp, root] {
        v.close(h).unwrap();
    }
    v.unmount(mount).unwrap();
    let mount = v.mount_minix_rw(ROOT, 42, disk(&image), clock).unwrap();
    for base in ["/from", "/to", moved] {
        let mut actual = vec![];
        v.read_dir(base, &mut |entry| {
            actual.push(entry.name[..entry.name_len as usize].to_vec());
            true
        })
        .unwrap();
        actual.sort();
        let mut expected = names.map(str::as_bytes);
        expected.sort();
        assert_eq!(actual, expected);
        for name in names {
            let file = v.open(&format!("{base}/{name}")).unwrap();
            let mut bytes = [0; 60];
            let n = v.read(file, 0, &mut bytes).unwrap();
            assert_eq!(&bytes[..n], name.as_bytes());
            v.close(file).unwrap();
        }
    }
    v.unmount(mount).unwrap();
    check(&image);
}

#[test]
#[ignore]
fn lost_lease_after_barrier_fences_without_replaying_settlement() {
    let path = small("lost-lease.img");
    let mut v = namespace();
    let mut called = false;
    let settle = Box::new(move || {
        assert!(!called);
        called = true;
        Err(Io)
    });
    let mut backend = Some(Vfs::<NullDevice>::prepare_minix_rw(disk(&path), clock, Some(settle)).unwrap());
    let id = v.publish_minix_rw(ROOT, 42, &mut backend, Some(0)).unwrap();
    let before = fs::read(&path).unwrap();
    assert!(!v.minix_diagnostics(id).unwrap().fenced);
    assert_eq!(v.unmount(id), Err(Io));
    let state = v.minix_diagnostics(id).unwrap();
    assert!(state.fenced);
    assert_eq!(state.barriers[Purpose::Unmount as usize], 1);
    assert_eq!(v.mkdir(FILE, 0, 0, 0o755), Err(Io));
    assert_eq!(v.unmount(id), Err(Io));
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
#[ignore]
fn failed_orphan_close_consumes_one_handle_and_fences() {
    let path = small("orphan-close.img");
    let point = Arc::new(Mutex::new(Point {
        kind: Fault::Flush,
        left: 0,
        hit: false,
        lba: 0,
    }));
    let device = Inject { inner: *disk(&path), point: point.clone() };
    let mut v = namespace();
    let id = v.mount_minix_rw(ROOT, 42, Box::new(device), clock).unwrap();
    let h = v.create_file_exclusive(FILE, 0, 0, 0o600).unwrap();
    let other = v.open(FILE).unwrap();
    v.unlink(FILE).unwrap();
    point.lock().unwrap().left = 1;
    v.close(h).unwrap();
    assert!(!point.lock().unwrap().hit);
    assert_eq!(v.unmount(id), Err(Busy));
    assert_eq!(v.close(other), Err(Io));
    assert!(point.lock().unwrap().hit);
    assert_eq!(v.close(other), Err(BadHandle));
    let census = v.minix_open_census(id).unwrap();
    assert_eq!((census.mount_handles, census.inode_references), (0, 0));
    let state = v.minix_diagnostics(id).unwrap();
    assert!(state.fenced);
    assert_eq!((state.orphans, state.staged), (1, 0));
    assert_eq!(v.unmount(id), Err(Io));
}

#[test]
#[ignore = "uses disposable mkfs.minix images in tools/minix/rw.sh"]
fn failed_directory_and_teardown_barriers_retain_the_mount() {
    for purpose in [Purpose::Explicit, Purpose::Unmount, Purpose::Shutdown] {
        let path = small(&format!("barrier-{}.img", purpose as usize));
        let point = Arc::new(Mutex::new(Point {
            kind: Fault::Flush,
            left: 0,
            hit: false,
            lba: 0,
        }));
        let device = Inject {
            inner: *disk(&path),
            point: point.clone(),
        };
        let mut v = namespace();
        let id = v.mount_minix_rw(ROOT, 42, Box::new(device), clock).unwrap();
        let before = v.minix_diagnostics(id).unwrap().barriers;
        let bytes = fs::read(&path).unwrap();
        point.lock().unwrap().left = 1;
        let result = match purpose {
            Purpose::Explicit => v.sync_dir(ROOT),
            Purpose::Unmount => v.unmount(id),
            Purpose::Shutdown => v.unmount_minix(id, true).map(|_| ()),
            _ => unreachable!(),
        };
        assert_eq!(result, Err(Io));
        assert!(point.lock().unwrap().hit);
        // The one-shot fault has cleared. No new mutation or sync may succeed.
        assert_eq!(v.mkdir(FILE, 0, 0, 0o755), Err(Io));
        assert_eq!(v.sync_dir(ROOT), Err(Io));
        assert_eq!(v.unmount(id), Err(Io));
        let state = v.minix_diagnostics(id).unwrap();
        assert!(state.fenced);
        assert_eq!(state.barriers, before);
        assert_eq!((state.orphans, state.staged), (0, 0));
        let census = v.minix_open_census(id).unwrap();
        assert_eq!((census.mount_handles, census.inode_references), (0, 0));
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

#[test]
#[ignore = "uses disposable mkfs.minix images in tools/minix/rw.sh"]
fn explicit_barriers_after_synchronous_write() {
    for directory in [false, true] {
        let path = small(&format!("explicit-{directory}.img"));
        let point = Arc::new(Mutex::new(Point {
            kind: Fault::Flush,
            left: 0,
            hit: false,
            lba: 0,
        }));
        let device = Inject {
            inner: *disk(&path),
            point: point.clone(),
        };
        let mut v = namespace();
        let id = v.mount_minix_rw(ROOT, 42, Box::new(device), clock).unwrap();
        let h = v.create_file_exclusive(FILE, 0, 0, 0o644).unwrap();
        assert_eq!(v.write(h, 0, b"x"), Ok(1));
        let written = v.minix_diagnostics(id).unwrap();
        assert_eq!(written.staged, 0);
        for purpose in [Purpose::Directory, Purpose::Data, Purpose::Inode] {
            assert!(written.barriers[purpose as usize] > 0);
        }
        let bytes = fs::read(&path).unwrap();
        assert_eq!(v.unmount(id), Err(Busy));
        assert_eq!(v.sync_dir(FILE), Err(NotDir));
        let mut expected = written.barriers;
        for _ in 0..2 {
            v.sync_file(h).unwrap();
            v.sync_dir(ROOT).unwrap();
            expected[Purpose::Explicit as usize] += 2;
            assert_eq!(v.minix_diagnostics(id).unwrap().barriers, expected);
        }
        point.lock().unwrap().left = 1;
        let result = if directory { v.sync_dir(ROOT) } else { v.sync_file(h) };
        assert_eq!(result, Err(Io));
        assert!(point.lock().unwrap().hit);
        assert_eq!(v.sync_file(h), Err(Io));
        assert_eq!(v.sync_dir(ROOT), Err(Io));
        assert_eq!(v.write(h, 0, b"y"), Err(Io));
        v.close(h).unwrap();
        assert_eq!(v.unmount(id), Err(Io));
        let state = v.minix_diagnostics(id).unwrap();
        assert!(state.fenced);
        assert_eq!(state.barriers, expected);
        assert_eq!((state.staged, state.orphans), (0, 0));
        let pins = v.minix_open_census(id).unwrap();
        assert_eq!((pins.mount_handles, pins.inode_references), (0, 0));
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}
