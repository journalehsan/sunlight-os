//! Test-only adapter over a private disposable directory. Never shipped.
use chronos_core::*;
use std::{
    cell::Cell,
    fs,
    io::{Read, Seek, SeekFrom, Write},
    path::PathBuf,
    rc::Rc,
    time::Instant,
};
use DosError::AccessDenied as Denied;

#[derive(Debug)]
struct Fixture(PathBuf, Cell<usize>);
impl Fixture {
    fn new(label: &str) -> Rc<Self> {
        let dir = std::env::temp_dir().join(format!("chronos-{}-{label}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Rc::new(Self(dir, Cell::new(0)))
    }
    fn path(&self, name: &str) -> Result<PathBuf, DosError> {
        self.1.set(self.1.get() + 1);
        let mut path = self.0.clone();
        for part in name.split('/') {
            assert_ne!(part, "..");
            path.push(part);
            if path.is_symlink() {
                return Err(Denied);
            }
        }
        Ok(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
impl DirectoryBackend for Fixture {
    fn owner(&self) -> u64 {
        1000
    }
    fn entries(&self, parent: &str) -> Result<Vec<DirectoryEntry>, DosError> {
        fs::read_dir(self.path(parent)?)
            .map_err(|_| Denied)?
            .map(|e| {
                let e = e.unwrap();
                let m = e.metadata().unwrap();
                Ok(DirectoryEntry {
                    name: e.file_name().into_string().unwrap(),
                    size: m.len() as u32,
                    attributes: if m.is_dir() {
                        ATTR_DIRECTORY
                    } else {
                        ATTR_ARCHIVE
                    },
                    modified: 0,
                })
            })
            .collect()
    }
    fn read(&self, file: &str, offset: usize, limit: usize) -> Result<Vec<u8>, DosError> {
        let mut f = fs::File::open(self.path(file)?).unwrap();
        f.seek(SeekFrom::Start(offset as u64)).unwrap();
        let mut data = Vec::new();
        f.take(limit as u64).read_to_end(&mut data).unwrap();
        Ok(data)
    }
    fn write(&self, file: &str, offset: usize, bytes: &[u8]) -> Result<usize, DosError> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .open(self.path(file)?)
            .unwrap();
        f.seek(SeekFrom::Start(offset as u64)).unwrap();
        f.write_all(bytes).unwrap();
        Ok(bytes.len())
    }
    fn create(&self, name: &str, dir: bool) -> Result<(), DosError> {
        let p = self.path(name)?;
        if dir {
            fs::create_dir(p)
        } else {
            fs::File::create_new(p).map(drop)
        }
        .map_err(|_| Denied)
    }
    fn remove(&self, file: &str) -> Result<(), DosError> {
        fs::remove_file(self.path(file)?).map_err(|_| Denied)
    }
    fn rename(&self, file: &str, target: &str) -> Result<(), DosError> {
        fs::hard_link(self.path(file)?, self.path(target)?).map_err(|_| Denied)?;
        self.remove(file)
    }
}
fn guest() -> Runtime {
    Runtime::from_com(&[0xcd, 0x20]).unwrap()
}

#[test]
fn isolation() {
    let root = Fixture::new("negative");
    let mut r = guest();
    assert!(r.drives_mut().select(DosDrive::H).is_err());
    assert!(r
        .mount_directory(DosDrive::C, DriveAccess::ReadWrite, root.clone())
        .is_err());
    r.mount_directory(DosDrive::S, DriveAccess::ReadWrite, root.clone())
        .unwrap();
    let d = r.drives_mut();
    d.add_base_file(DosDrive::C, "TEST.COM", vec![42]).unwrap();
    d.mount_resources().unwrap();
    let file = d.parse_path(br"R:\TEST.COM").unwrap();
    assert_eq!(d.write_file(&file, 0, &[2], false), Err(Denied));
    assert_eq!(d.delete_file(&file), Err(Denied));
    assert_eq!(d.read_file(&file).unwrap().as_ref(), [42]);
    for name in [
        "..",
        "../outside",
        "NUL.txt",
        "CON",
        "COM1",
        "LPT9",
        "AUX",
        "PRN",
        ".config",
        "*.TXT",
        "a?",
        "LONGNAME9",
        "C:/etc",
        "A..B",
        "/root",
        "/home/other",
        "A.",
    ] {
        assert!(
            d.create_file(
                &DosPath {
                    drive: DosDrive::S,
                    relative: name.into()
                },
                0
            )
            .is_err(),
            "{name}"
        );
    }
    assert!(d.parse_path(br"S:\..\x").is_err());
    for name in ["a.TxT", "A.TXT", "too-long-name", "CON.txt"] {
        fs::write(root.0.join(name), name).unwrap();
    }
    let a = d.parse_path(br"S:\A.TXT").unwrap();
    assert!(d.read_file(&a).is_err());
    assert!(d.create_file(&a, 0).is_err());
    assert!(d.delete_file(&a).is_err());
    assert!(d
        .list(&d.parse_path(br"S:\").unwrap(), b"*.*", 0)
        .unwrap()
        .is_empty());
    assert_eq!(fs::read(root.0.join("a.TxT")).unwrap(), b"a.TxT");
    fs::remove_file(root.0.join("A.TXT")).unwrap();
    assert_eq!(d.read_file(&a).unwrap().as_ref(), b"a.TxT");
    fs::rename(root.0.join("a.TxT"), root.0.join("old")).unwrap();
    std::os::unix::fs::symlink("old", root.0.join("a.TxT")).unwrap();
    assert!(d.write_file(&a, 0, b"bad", false).is_err());
    assert_eq!(fs::read(root.0.join("old")).unwrap(), b"a.TxT");
    assert_eq!(DirectoryEntry::dos_timestamp(315532803), 0x00210001);
}

#[test]
fn shared_workload() {
    let root = Fixture::new("stress");
    let mut r = guest();
    let mut reader = guest();
    reader
        .mount_directory(DosDrive::S, DriveAccess::ReadOnly, root.clone())
        .unwrap();
    let start = Instant::now();
    for _ in 0..100 {
        r.mount_directory(DosDrive::S, DriveAccess::ReadWrite, root.clone())
            .unwrap();
        r.unmount_directory(DosDrive::S).unwrap();
    }
    println!("100 mount/unmount pairs {:?}", start.elapsed());
    r.mount_directory(DosDrive::S, DriveAccess::ReadWrite, root.clone())
        .unwrap();
    let d = r.drives_mut();
    let dir = d.parse_path(br"S:\TEST").unwrap();
    d.mkdir(&dir).unwrap();
    d.change_directory(&dir).unwrap();
    assert_eq!(reader.drives().current_directory(DosDrive::S), Ok(""));
    let a = d.parse_path(b"S:A.TXT").unwrap();
    let b = d.parse_path(b"S:B.TXT").unwrap();
    assert_eq!(reader.drives_mut().create_file(&a, 0), Err(Denied));
    let start = Instant::now();
    for i in 0u32..200 {
        let data = i.to_le_bytes();
        d.create_file(&a, 0).unwrap();
        d.write_file(&a, 0, &data[..2], false).unwrap();
        d.write_file(&a, 2, &data[2..], false).unwrap();
        d.rename(&a, &b).unwrap();
        assert_eq!(reader.drives().read_file(&b).unwrap().as_ref(), data);
        assert_eq!(fs::read(root.0.join("TEST/B.TXT")).unwrap(), data);
        d.delete_file(&b).unwrap();
        assert!(!root.0.join("TEST/B.TXT").exists());
    }
    println!("1200 calls with host comparisons {:?}", start.elapsed());
    let data: Vec<_> = (0..1048576).map(|i| (i % 251) as u8).collect();
    d.create_file(&a, 0).unwrap();
    let start = Instant::now();
    for (i, chunk) in data.chunks(32768).enumerate() {
        d.write_file(&a, i * 32768, chunk, false).unwrap();
    }
    let write = start.elapsed();
    let start = Instant::now();
    for (i, chunk) in data.chunks(32768).enumerate() {
        assert_eq!(
            reader
                .drives()
                .read_range(&a, i * 32768, 32768)
                .unwrap()
                .as_ref(),
            chunk
        );
    }
    println!("1MiB write {:?} read {:?}", write, start.elapsed());
    let start = Instant::now();
    for _ in 0..100 {
        assert_eq!(d.list(&dir, b"*.TXT", 0).unwrap()[0].size, 1048576);
    }
    println!(
        "100 lists {:?}, total adapter path requests {}",
        start.elapsed(),
        root.1.get()
    );
    drop(r);
    assert_eq!(reader.drives().read_file(&a).unwrap().as_ref(), data);
    drop(reader);
    assert_eq!(Rc::strong_count(&root), 1);
}

#[test]
fn int21_open_busy_and_exit() {
    let root = Fixture::new("handles");
    fs::write(root.0.join("Host.txt"), b"abc").unwrap();
    // mov dx,0109h / mov ax,3d00h / int 21h / hlt / filename
    let mut image = vec![0xba, 9, 1, 0xb8, 0, 0x3d, 0xcd, 0x21, 0xf4];
    image.extend_from_slice(b"S:\\HOST.TXT\0");
    for _ in 0..100 {
        let mut r = Runtime::from_com(&image).unwrap();
        r.mount_directory(DosDrive::S, DriveAccess::ReadOnly, root.clone())
            .unwrap();
        r.run_slice(4);
        assert_eq!(r.unmount_directory(DosDrive::S), Err(Denied));
    }
    assert_eq!(Rc::strong_count(&root), 1);
}

#[test]
fn shell_copies_both_directions() {
    let root = Fixture::new("shell");
    let image = fs::read("../ChronosDosShell.sunapp/Program/SUNSH.EXE").unwrap();
    let mut r = Runtime::from_program(&image, b"").unwrap();
    r.mount_directory(DosDrive::S, DriveAccess::ReadWrite, root.clone())
        .unwrap();
    r.run_slice(10_000_000);
    let bytes = b"Chronos payload\r\n";
    fs::write(root.0.join("Host.txt"), bytes).unwrap();
    for line in [
        "COPY S:\\HOST.TXT C:\\BACK.TXT",
        "MD S:\\SUB",
        "COPY C:\\BACK.TXT S:\\SUB\\DOS.TXT",
        "S:",
        "CD SUB",
        "REN DOS.TXT MOVED.TXT",
        "DIR",
    ] {
        for c in line.bytes().chain([13]) {
            r.inject_ascii(c);
            r.run_slice(10_000_000);
        }
        assert_eq!(r.state(), &GuestState::WaitingForInput);
    }
    let listing: String = (0..25)
        .flat_map(|y| (0..80).map(move |x| (x, y)))
        .map(|(x, y)| r.cell(x, y).character as char)
        .collect();
    assert!(listing.contains(r"CMD S:\SUB>DIR"), "{listing}");
    assert!(listing.contains("MOVED.TXT 17"));
    assert_eq!(fs::read(root.0.join("SUB/MOVED.TXT")).unwrap(), bytes);
}
#[test]
fn navigator_switches_to_share_and_creates_directory() {
    let root = Fixture::new("nav");
    let base = std::path::Path::new("../ChronosDosShell.sunapp/Program");
    let mut r = Runtime::from_program(&fs::read(base.join("DN.COM")).unwrap(), b"").unwrap();
    r.set_cpu_profile(CpuProfile::I80386RealMode);
    r.set_executable_path(br"C:\DN.COM");
    let mut last = "";
    for line in include_str!("../../docs/audit/chronos-dn/dn-23/program.sha256").lines() {
        let name = line.split_once("  ").unwrap().1;
        if let Some((dir, _)) = name.split_once('/') {
            if dir != last {
                r.drives_mut().add_base_directory(DosDrive::C, dir).unwrap();
                last = dir;
            }
        }
        r.drives_mut()
            .add_base_file(DosDrive::C, name, fs::read(base.join(name)).unwrap())
            .unwrap();
    }
    r.drives_mut().mount_resources().unwrap();
    r.mount_directory(DosDrive::S, DriveAccess::ReadWrite, root.clone())
        .unwrap();
    fs::write(root.0.join("Host.txt"), b"Hello").unwrap();
    // Alt+F1, select S, focus the left pane, then F7 and enter T.
    for (ascii, scan_code) in [
        (0, 0),
        (0, 0x68),
        (b's', 0x1f),
        (9, 15),
        (0, 0x41),
        (b't', 0x14),
        (13, 28),
    ] {
        if scan_code != 0 {
            r.inject_key(BiosKey { ascii, scan_code });
        }
        for _ in 0..500 {
            r.wake_from_timer();
            r.run_slice(16384);
        }
    }
    let row = |y| {
        (0..80)
            .map(|x| display_char(r.cell(x, y).character))
            .collect::<String>()
    };
    assert!(row(0).contains("S:\\"));
    assert!(row(3).contains("host     txt"));
    assert!(row(22).contains("C D R S T"));
    assert!(root.0.join("T").is_dir());
    for (ascii, scan_code) in [
        (9, 15),
        (0, 80),
        (0, 80),
        (0, 80),
        (0, 80),
        (0, 80),
        (0, 80),
        (0, 80),
        (0, 63),
        (13, 28),
    ] {
        r.inject_key(BiosKey { ascii, scan_code });
        for _ in 0..500 {
            r.wake_from_timer();
            r.run_slice(16384);
        }
    }
    assert_eq!(r.take_recovered_child_trap(), None);
    assert_eq!(
        fs::read(root.0.join("FILES.BBS")).unwrap(),
        fs::read(base.join("FILES.BBS")).unwrap()
    );
}
