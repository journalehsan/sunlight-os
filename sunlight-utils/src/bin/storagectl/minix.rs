//! Explicit disposable qualification build only. Use normal process FDs throughout.
use super::{api, control, diagnostic, mount, word};
use sunlight_ipc::monotonic_millis as now;
use sunlight_libc::*;
const ROOT: &[u8] = b"/mnt/minix-test";
const TEMP: &[u8] = b"/mnt/minix-test/scratch";
const KEEP: &[u8] = b"/mnt/minix-test/keep.txt";
fn mounted(source: u64) -> Result<u64, i64> {
    mounted_at(source, ROOT)
}

fn mounted_at(source: u64, root: &[u8]) -> Result<u64, i64> {
    let mut record = [0; api::MOUNT_RECORD_SIZE];
    for index in 0..8 {
        if control(api::LIST_MOUNTS, index, record.as_mut_ptr() as u64)? == 0 {
            break;
        }
        if word(&record, 1) == source
            && word(&record, 2) == 0
            && word(&record, 3) == root.len() as u64
            && record[32..32 + root.len()] == *root
        {
            return Ok(word(&record, 0));
        }
    }
    Err(-2)
}
fn verify() -> Result<(), Errno> {
    let f = open(KEEP)?;
    let mut b = [0; 32];
    let n = read(f, &mut b)?;
    let stat = fstat(f)?;
    close(f)?;
    if &b[..n] != b"Sunlight MINIX 02\n" || stat.size != n as u64 {
        return Err(Errno::Failed);
    }
    diagnostic(format_args!(
        "[MINIX] verified keep bytes={n} uid={} gid={} mode={:o}",
        stat.uid, stat.gid, stat.mode
    ));
    Ok(())
}
fn lifecycle() -> Result<(), Errno> {
    let f = open_with_flags_mode(TEMP, O_RDWR | O_CREAT | O_EXCL, 0o600)?;
    write_all(f, b"abc")?;
    lseek(f, 0, 0)?;
    let mut b = [0; 3];
    if read(f, &mut b)? != 3 || &b != b"abc" {
        return Err(Errno::Failed);
    }
    close(f)?;
    unlink(TEMP)
}
fn exercise(count: usize) -> Result<(), Errno> {
    mkdir(b"/mnt/minix-test/dir", 0o755)?;
    mkdir(b"/mnt/minix-test/dir/sub", 0o700)?;
    let path = b"/mnt/minix-test/dir/sub/file";
    let f = open_with_flags_mode(path, O_RDWR | O_CREAT | O_EXCL, 0o640)?;
    if fstat(f)?.size != 0 {
        return Err(Errno::Failed);
    }
    for i in [7, 263, 65799] {
        lseek(f, i * 1024 - 2, 0)?;
        write_all(f, b"\0\xffabcd")?;
        lseek(f, i * 1024 - 4, 0)?;
        let mut b = [1; 8];
        if read(f, &mut b)? != 8 || b != *b"\0\0\0\xffabcd" {
            return Err(Errno::Failed);
        }
    }
    file_sync(f)?;
    close(f)?;
    diagnostic(format_args!(
        "[MINIX] sparse direct through triple and file sync passed"
    ));
    let f = open_with_flags(path, O_RDWR | O_TRUNC)?;
    if fstat(f)?.size != 0 {
        return Err(Errno::Failed);
    }
    let mut model = [0u8; 1024];
    write_all(f, &model)?;
    let mut seed = 42u32;
    let start = now();
    for _ in 0..count {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let at = seed as usize % 1024;
        model[at] = (seed >> 20) as u8;
        lseek(f, at as i64, 0)?;
        write_all(f, &model[at..at + 1])?;
        lseek(f, 0, 0)?;
        let mut data = [0; 1024];
        if read(f, &mut data)? != 1024 || data != model {
            return Err(Errno::Failed);
        }
    }
    diagnostic(format_args!(
        "[MINIX] random pairs={count} ms={}",
        now() - start
    ));
    close(f)?;
    unlink(path)?;
    rmdir_v1(c"/mnt/minix-test/dir/sub")?;
    rmdir_v1(c"/mnt/minix-test/dir")?;
    let start = now();
    for i in 0..count * 2 {
        lifecycle()?;
        if i % 100 == 99 {
            diagnostic(format_args!(
                "[MINIX] lifecycles={} ms={}",
                i + 1,
                now() - start
            ))
        }
    }
    let f = open_with_flags_mode(KEEP, O_WRONLY | O_CREAT | O_EXCL, 0o644)?;
    write_all(f, b"Sunlight MINIX 01")?;
    lseek(f, 16, 0)?;
    write_all(f, b"2")?;
    close(f)?;
    let f = open_with_flags(KEEP, O_WRONLY | O_APPEND)?;
    write_all(f, b"\n")?;
    file_sync(f)?;
    close(f)?;
    dir_sync(ROOT)?;
    verify()
}
pub(super) fn run(source: u64, mode: &[u8]) -> Result<(), i64> {
    if mode == b"fatcycles" && option_env!("SUNLIGHT_VFS_MOUNT_ID_TEST") == Some("1") {
        return fat_cycles(source);
    }
    if mode == b"denied" {
        return denied(source);
    }
    let id = mounted(source)?;
    diagnostic(format_args!("[MINIX] begin mount={id} source={source}"));
    let result = match mode {
        b"check" => verify(),
        b"contract" if option_env!("SUNLIGHT_STORAGE_TRACE") == Some("1") => contract(source),
        b"contractpeer" if option_env!("SUNLIGHT_STORAGE_TRACE") == Some("1") => contract_file(1),
        b"teardown" if option_env!("SUNLIGHT_VFS_LIFECYCLE_TEST") == Some("1") => teardown(source),
        b"retire" if option_env!("SUNLIGHT_VFS_LIFECYCLE_TEST") == Some("1") => {
            open(TEAR).map(|_| ())
        }
        b"terminal" if option_env!("SUNLIGHT_VFS_LIFECYCLE_TEST") == Some("1") => terminal(),
        b"release" if option_env!("SUNLIGHT_VFS_LIFECYCLE_TEST") == Some("1") => releases(source),
        b"leave" if option_env!("SUNLIGHT_VFS_LIFECYCLE_TEST") == Some("1") => open(KEEP).map(|_| ()),
        b"errread" | b"errwrite" | b"errpartial" | b"errsync" | b"errdir" | b"errcreate"
            if option_env!("SUNLIGHT_STORAGE_TRACE") == Some("1") => storage_error(mode),
        b"readerror" => read_errors(),
        b"isolation" => isolation(source),
        b"childfd" => {
            if getuid() == 0 && close(Fd(199)) == Err(Errno::BadFd) {
                Ok(())
            } else {
                Err(Errno::Failed)
            }
        }
        b"unicode" => unicode(),
        b"bench" => bench(),
        b"metadata" => metadata(),
        b"multi" => multi(source),
        b"syncpeer" => sync_peer(),
        b"killone" => interrupt_sync(source),
        b"kills" => {
            let start = now();
            for count in 1..=500 {
                interrupt_sync(source).map_err(|_| -5i64)?;
                if count % 100 == 0 {
                    diagnostic(format_args!("[MINIX] killed_children={count} ms={}", now() - start));
                }
            }
            Ok(())
        }
        b"processes" => {
            let start = now();
            for count in 1..=1000 {
                overlap(source, id).map_err(|_| -5i64)?;
                if count % 100 == 0 {
                    diagnostic(format_args!("[MINIX] process_lifecycles={count} ms={}", now() - start));
                }
            }
            Ok(())
        }
        b"peer" => peer(),
        b"overlap" => overlap(source, id),
        b"holder" => holder(),
        b"links" => links(),
        b"transfers" => transfers(),
        b"names" => names(),
        b"namecopy" => copy_names(),
        b"namecheck" => check_names("/mnt/minix-test/names03a"),
        b"posix" => posix(1000),
        b"mixed" => {
            let start = now();
            let mut count = 0;
            while now() - start < 1_800_000 {
                posix(100).map_err(|_| -5i64)?;
                overlap(source, id).map_err(|_| -5i64)?;
                count += 100;
                if count % 1000 == 0 {
                    multi(source).map_err(|_| -5i64)?;
                    interrupt_sync(source).map_err(|_| -5i64)?;
                    metadata().map_err(|_| -5i64)?;
                    transfers().map_err(|_| -5i64)?;
                }
                diagnostic(format_args!("[MINIX] mixed={count} ms={}", now() - start));
            }
            Ok(())
        }
        b"namespace" => namespace(),
        b"quick" => exercise(1),
        b"stress" => exercise(1000),
        b"long" => {
            let start = now();
            let mut count = 0;
            while now() - start < 900000 {
                lifecycle().map_err(|_| -5i64)?;
                count += 1;
                if count % 1000 == 0 {
                    diagnostic(format_args!(
                        "[MINIX] sustained cycles={count} ms={}",
                        now() - start
                    ))
                }
            }
            verify()
        }
        b"mountids" | b"mountlong" if option_env!("SUNLIGHT_VFS_LIFECYCLE_TEST") == Some("1") => {
            mount_workload(source, mode == b"mountlong")?;
            verify()
        }
        b"cycles" => {
            let start = now();
            for i in 0..100 {
                control(api::UNMOUNT, mounted(source)?, 0)?;
                mount(source, ROOT)?;
                if i % 10 == 9 {
                    diagnostic(format_args!(
                        "[MINIX] remounts={} ms={}",
                        i + 1,
                        now() - start
                    ))
                }
            }
            verify()
        }
        b"detach" => {
            control(api::UNMOUNT, id, 0)?;
            Ok(())
        }
        _ => return Err(-22),
    };
    diagnostic(format_args!("[MINIX] result={result:?}"));
    result.map_err(|_| -5)
}
fn unicode() -> Result<(), Errno> {
    let path = "/mnt/minix-test/خورشید.txt".as_bytes();
    let f = open_with_flags_mode(path, O_WRONLY | O_CREAT | O_EXCL, 0o644)?;
    write_all(f, b"Unicode\n")?;
    file_sync(f)?;
    close(f)?;
    let f = open(path)?;
    let mut b = [0; 8];
    if read(f, &mut b)? != 8 || &b != b"Unicode\n" {
        return Err(Errno::Failed);
    }
    close(f)?;
    dir_sync(ROOT)
}
fn bench() -> Result<(), Errno> {
    let mut totals = [0; 7];
    let start = now();
    let f = open_with_flags_mode(TEMP, O_RDWR | O_CREAT | O_EXCL, 0o600)?;
    let mut b = [0; 1024];
    for i in 0..512 {
        b.fill(i as u8);
        write_all(f, &b)?
    }
    let write = now() - start;
    let start = now();
    lseek(f, 0, 0)?;
    for i in 0..512 {
        if read(f, &mut b)? != 1024 || b != [i as u8; 1024] {
            return Err(Errno::Failed);
        }
    }
    let sequential = now() - start;
    let mut seed = 42u32;
    for _ in 0..256 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let offset = (seed % 512) as i64 * 1024;
        let start = now();
        lseek(f, offset, 0)?;
        if read(f, &mut b)? != 1024 {
            return Err(Errno::Failed);
        }
        totals[0] += now() - start;
        let start = now();
        lseek(f, offset, 0)?;
        write_all(f, &b)?;
        totals[1] += now() - start;
        let start = now();
        file_sync(f)?;
        totals[2] += now() - start;
    }
    close(f)?;
    unlink(TEMP)?;
    let mut first = None;
    for _ in 0..256 {
        let start = now();
        let f = open_with_flags_mode(TEMP, O_WRONLY | O_CREAT | O_EXCL, 0o600)?;
        totals[3] += now() - start;
        if *first.get_or_insert(f.0) != f.0 {
            return Err(Errno::Failed);
        }
        write_all(f, b"x")?;
        close(f)?;
        let start = now();
        let f = open(TEMP)?;
        if read(f, &mut b)? != 1 || b[0] != b'x' {
            return Err(Errno::Failed);
        }
        close(f)?;
        totals[4] += now() - start;
        let start = now();
        unlink(TEMP)?;
        totals[5] += now() - start;
        let start = now();
        let mut page = [0; 1024];
        read_dir_v1(c"/mnt/minix-test", 0, &mut page)?;
        totals[6] += now() - start;
    }
    diagnostic(format_args!("[MINIX] seqKiB=512 write_ms={write} read_ms={sequential} n=256 fd={first:?} random_read,random_write,sync,create,open_read_close,delete,list_ms={totals:?}"));
    dir_sync(ROOT)
}

fn posix(count: usize) -> Result<(), Errno> {
    const OTHER: &[u8] = b"/mnt/minix-test/other";
    let start = now();
    for i in 0..count {
        let f = open_with_flags_mode(TEMP, O_RDWR | O_CREAT | O_EXCL, 0o600)?;
        write_all(f, b"old")?;
        let reader = open(TEMP)?;
        let alias = dup(f)?;
        let atime = stat_v2(TEMP)?.atime_ns;
        if atime == 0 || fstat_v2(reader)?.atime_ns != atime {
            return Err(Errno::Failed);
        }
        if i == 0 {
            diagnostic(format_args!("[MINIX] starting link"));
        }
        link(TEMP, OTHER)?;
        if fstat(reader)?.nlinks != 2 {
            return Err(Errno::Failed);
        }
        unlink(OTHER)?;
        if i == 0 {
            diagnostic(format_args!("[MINIX] starting symlink"));
        }
        symlink(b"scratch", OTHER)?;
        if stat(OTHER)?.size != 3 {
            return Err(Errno::Failed);
        }
        unlink(OTHER)?;
        if i == 0 {
            diagnostic(format_args!("[MINIX] starting rename"));
        }
        rename(TEMP, OTHER)?;
        unlink(OTHER)?;
        let fresh = open_with_flags_mode(TEMP, O_RDWR | O_CREAT | O_EXCL, 0o600)?;
        write_all(fresh, b"new")?;
        close(f)?;
        write_all(alias, b"!")?;
        let mut bytes = [0; 4];
        if read(reader, &mut bytes)? != 4 || &bytes != b"old!" || fstat(reader)?.nlinks != 0 {
            return Err(Errno::Failed);
        }
        close(reader)?;
        close(alias)?;
        if i == 0 {
            diagnostic(format_args!("[MINIX] starting ftruncate"));
        }
        ftruncate(fresh, 2)?;
        truncate(TEMP, 4)?;
        lseek(fresh, 0, 0)?;
        if read(fresh, &mut bytes)? != 4 || bytes != *b"ne\0\0" {
            return Err(Errno::Failed);
        }
        close(fresh)?;
        unlink(TEMP)?;
        if i == 0 || i % 100 == 99 {
            diagnostic(format_args!(
                "[MINIX] posix={} atime={atime} ms={}",
                i + 1,
                now() - start
            ));
        }
    }
    dir_sync(ROOT)
}

fn namespace() -> Result<(), Errno> {
    let a = b"/mnt/minix-test/a";
    let b = b"/mnt/minix-test/b";
    let src = b"/mnt/minix-test/a/src";
    let dst = b"/mnt/minix-test/b/dst";
    mkdir(a, 0o755)?;
    mkdir(b, 0o755)?;
    mkdir(src, 0o755)?;
    mkdir(dst, 0o755)?;
    if rename(a, b"/mnt/minix-test/a/src/cycle").is_ok() {
        return Err(Errno::Failed);
    }
    rename(src, dst)?;
    if stat(a)?.nlinks != 2 || stat(b)?.nlinks != 3 {
        return Err(Errno::Failed);
    }
    let h = open_with_flags_mode(src, O_CREAT | O_EXCL | O_RDWR, 0o600)?;
    write_all(h, b"native")?;
    let file = b"/mnt/minix-test/b/dst/file";
    let old = open_with_flags_mode(file, O_CREAT | O_EXCL | O_RDWR, 0o600)?;
    rename(src, file)?;
    if fstat(old)?.nlinks != 0 || fstat(h)?.size != 6 {
        return Err(Errno::Failed);
    }
    close(old)?;
    close(h)?;
    chmod(file, 0o640)?;
    link(file, b"/mnt/minix-test/alias")?;
    symlink(b"b/dst/file", b"/mnt/minix-test/ref")?;
    symlink(b"loop", b"/mnt/minix-test/loop")?;
    if open(b"/mnt/minix-test/loop").is_ok()
        || open_with_flags(b"/mnt/minix-test/ref", O_NOFOLLOW).is_ok()
    {
        return Err(Errno::Failed);
    }
    unlink(b"/mnt/minix-test/loop")?;
    let s = stat(b"/mnt/minix-test/ref")?;
    if s.size != 6 || s.nlinks != 2 || s.mode & 0o777 != 0o640 {
        return Err(Errno::Failed);
    }
    dir_sync(ROOT)
}

fn metadata() -> Result<(), Errno> {
    const REF: &[u8] = b"/mnt/minix-test/metadata-ref";
    let fd = open_with_flags_mode(TEMP, O_RDWR | O_CREAT | O_EXCL, 0o600)?;
    symlink(b"scratch", REF)?;
    let mut target = [0xff; 8];
    let leaf = lstat(REF)?.timed.stat;
    if leaf.file_type != 3
        || leaf.size != 7
        || leaf.nlinks != 1
        || readlink(REF, &mut target)? != 7
        || &target != b"scratch\xff"
        || readlink(REF, &mut target[..3])? != 3
    {
        return Err(Errno::Failed);
    }
    diagnostic(format_args!("[MINIX] lstat readlink short-buffer passed"));
    let start = now();
    let mut seed = 0x03au32;
    for _ in 0..1000 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let mode = 0o600 | ((seed >> 16) as u16 & 0o177);
        chmod(TEMP, mode)?;
        let a = stat(REF)?;
        let b = fstat(fd)?;
        if a.mode & 0o777 != mode
            || a.mode != b.mode
            || a.uid != b.uid
            || a.gid != b.gid
            || a.nlinks != 1
            || b.nlinks != 1
            || a.size != b.size
        {
            return Err(Errno::Failed);
        }
    }
    close(fd)?;
    unlink(REF)?;
    unlink(TEMP)?;
    dir_sync(ROOT)?;
    diagnostic(format_args!(
        "[MINIX] metadata=1000 symlink_stats=1000 seed=58 ms={}",
        now() - start
    ));
    Ok(())
}

const SHARED: &[u8] = b"/mnt/minix-test/shared03a";
const ALIAS: &[u8] = b"/mnt/minix-test/alias03a";

// The parent waits for a completed data write. Only the exact kernel retirement
// and reply receipts can establish whether a SYNC was actually interrupted.
fn sync_peer() -> Result<(), Errno> {
    let fd = open_with_flags(SHARED, O_RDWR | O_NOFOLLOW)?;
    write_all(fd, b"x")?;
    let start = now();
    while now() - start < 5000 {
        file_sync(fd)?;
    }
    Err(Errno::Failed)
}

fn interrupt_sync(source: u64) -> Result<(), Errno> {
    let fd = open_with_flags_mode(SHARED, O_CREAT | O_EXCL | O_RDWR, 0o600)?;
    let source = ::alloc::format!("{source}");
    let child = spawn(
        b"/bin/storagectl",
        &[b"storagectl", b"minix", source.as_bytes(), b"syncpeer"],
        None,
    )?;
    let start = now();
    while fstat(fd)?.size == 0 {
        if now() - start >= 5000 {
            return Err(Errno::Failed);
        }
        yield_now();
    }
    sunlight_ipc::sleep_for_ns(10_000_000).map_err(|_| Errno::Failed)?;
    kill(child, 9)?;
    if waitpid(child)? != 137 {
        return Err(Errno::Failed);
    }
    file_sync(fd)?;
    close(fd)?;
    let check = open(SHARED)?;
    let mut bytes = [0; 2];
    if read(check, &mut bytes)? != 1 || bytes[0] != b'x' {
        return Err(Errno::Failed);
    }
    close(check)?;
    unlink(SHARED)?;
    dir_sync(ROOT)?;
    diagnostic(format_args!("[MINIX] interrupted child={child} status=137 data_verified"));
    Ok(())
}

// This probe must run before the privileged LIST_MOUNTS check. Do not grant
// a test caller any rights. The owner verifies the same extent afterwards.
fn denied(source: u64) -> Result<(), i64> {
    if getuid() != 1000 {
        return Err(-1);
    }
    let mut buf = [0; 32];
    let link = b"/mnt/minix-test/ref";
    for attempt in 1..=32 {
        let negative = [
            open(KEEP).and_then(close),
            open_with_flags(KEEP, O_WRONLY).and_then(close),
            open(link).and_then(close),
            lstat(link).map(|_| ()),
            readlink(link, &mut buf).map(|_| ()),
            chmod(KEEP, 0o600),
            mkdir(b"/mnt/minix-test/denied", 0o700),
        ];
        let owner = chown(KEEP, 1000, 1000);
        let attach = mount(source, ROOT);
        let detach = control(api::UNMOUNT, source, 0);
        if attempt == 1 {
            diagnostic(format_args!(
                "[MINIX] uid={} read write follow lstat readlink chmod mkdir={negative:?} chown={owner:?} mount={attach:?} unmount={detach:?}",
                getuid()
            ));
        }
        if negative.iter().any(|r| *r != Err(Errno::Access))
            || owner != Err(Errno::Unsupported)
            || attach != Err(-1)
            || detach != Err(-1)
        {
            return Err(-5);
        }
    }
    diagnostic(format_args!("[MINIX] uid={} verified_denial_rounds=32", getuid()));
    Ok(())
}

fn links() -> Result<(), Errno> {
    const LINK: &[u8] = b"/mnt/minix-test/link03a";
    const DIR: &[u8] = b"/mnt/minix-test/dir03a";
    const NESTED: &[u8] = b"/mnt/minix-test/dir03a/alias03a";
    let fd = open_with_flags_mode(SHARED, O_CREAT | O_EXCL | O_RDWR, 0o600)?;
    write_all(fd, b"old")?;
    close(fd)?;
    symlink(SHARED, LINK)?;
    symlink(b"link03a", ALIAS)?;
    symlink(b".", DIR)?;
    let mut text = [0; 64];
    if stat(NESTED)?.size != 3
        || readlink(NESTED, &mut text)? != 7
        || &text[..7] != b"link03a"
        || open_with_flags(ALIAS, O_NOFOLLOW).is_ok()
    {
        return Err(Errno::Failed);
    }
    let collision = rename_no_replace(SHARED, LINK);
    diagnostic(format_args!("[MINIX] no-replace live={collision:?}"));
    if collision != Err(Errno::Exists) {
        return Err(Errno::Failed);
    }
    unlink(DIR)?;
    unlink(LINK)?;
    let dangling = rename_no_replace(SHARED, ALIAS);
    diagnostic(format_args!("[MINIX] no-replace dangling={dangling:?}"));
    if stat(ALIAS).is_ok()
        || lstat(ALIAS)?.timed.stat.file_type != 3
        || dangling != Err(Errno::Exists)
    {
        return Err(Errno::Failed);
    }
    rename_no_replace(ALIAS, LINK)?;
    if stat(LINK).is_ok() || open(LINK).is_ok() {
        return Err(Errno::Failed);
    }
    unlink(LINK)?;
    symlink(b"/tmp", LINK)?;
    if stat(LINK).is_ok() {
        return Err(Errno::Failed);
    }
    unlink(LINK)?;
    if stat(SHARED)?.size != 3 {
        return Err(Errno::Failed);
    }
    unlink(SHARED)?;
    diagnostic(format_args!(
        "[MINIX] absolute nested directory nofollow dangling collision loop escape unlink passed"
    ));
    dir_sync(ROOT)
}

// The fourth byte signals that the child holds the original description.
// A three-byte replacement is published only after the parent's last close.
fn holder() -> Result<(), Errno> {
    let fd = open_with_flags(ALIAS, O_RDWR | O_NOFOLLOW)?;
    let mut buf = [0; 4];
    if read(fd, &mut buf)? != 3 || &buf[..3] != b"old" || fstat(fd)?.nlinks != 2 {
        return Err(Errno::Failed);
    }
    write_all(fd, b"!")?;
    let start = now();
    while now() - start < 15000 {
        let old = fstat(fd)?;
        if old.size == 2 && old.nlinks == 0 && stat(SHARED).is_ok_and(|s| s.size == 3) {
            lseek(fd, 0, 0)?;
            if read(fd, &mut buf)? != 2 || &buf[..2] != b"ol" {
                return Err(Errno::Failed);
            }
            write_all(fd, b"x")?;
            diagnostic(format_args!(
                "[MINIX] holder={} retiring sole orphan reference",
                getpid()
            ));
            return Ok(());
        }
        yield_now();
    }
    Err(Errno::Failed)
}

fn overlap(source: u64, mount_id: u64) -> Result<(), Errno> {
    let fd = open_with_flags_mode(SHARED, O_CREAT | O_EXCL | O_RDWR, 0o600)?;
    write_all(fd, b"old")?;
    link(SHARED, ALIAS)?;
    let source = ::alloc::format!("{source}");
    let child = spawn(
        b"/bin/storagectl",
        &[b"storagectl", b"minix", source.as_bytes(), b"holder"],
        None,
    )?;
    let start = now();
    while fstat(fd)?.size != 4 {
        if now() - start >= 15000 {
            return Err(Errno::Failed);
        }
        yield_now();
    }
    rename_no_replace(SHARED, TEMP)?;
    unlink(ALIAS)?;
    unlink(TEMP)?;
    ftruncate(fd, 2)?;
    close(fd)?;
    if control(api::UNMOUNT, mount_id, 0) != Err(-16) {
        return Err(Errno::Failed);
    }
    let replacement = open_with_flags_mode(SHARED, O_CREAT | O_EXCL | O_RDWR, 0o600)?;
    write_all(replacement, b"new")?;
    let code = waitpid(child)?;
    lseek(replacement, 0, 0)?;
    let mut buf = [0; 4];
    if code != 0 || read(replacement, &mut buf)? != 3 || &buf[..3] != b"new" {
        return Err(Errno::Failed);
    }
    close(replacement)?;
    unlink(SHARED)?;
    diagnostic(format_args!(
        "[MINIX] child={child} rename unlink truncate busy replacement passed ms={}",
        now() - start
    ));
    dir_sync(ROOT)
}

fn append_records(fd: Fd, writer: u8) -> Result<(), Errno> {
    for i in 0..500u16 {
        let [a, b] = i.to_le_bytes();
        if write(fd, &[writer, a, b, 0xff])? != 4 {
            return Err(Errno::Failed);
        }
    }
    Ok(())
}

fn peer() -> Result<(), Errno> {
    let fd = open_with_flags(ALIAS, O_RDWR | O_NOFOLLOW | O_APPEND)?;
    let mut marker = [0; 4];
    if read(fd, &mut marker)? != 4 || &marker != b"M03A" || fstat(fd)?.nlinks != 2 {
        return Err(Errno::Failed);
    }
    append_records(fd, 1)?;
    diagnostic(format_args!(
        "[MINIX] peer={} records=500 exiting with open fd",
        getpid()
    ));
    // Exercise process retirement of this description.
    Ok(())
}

fn multi(source: u64) -> Result<(), Errno> {
    let start = now();
    let h = open_with_flags_mode(SHARED, O_RDWR | O_CREAT | O_EXCL | O_APPEND, 0o600)?;
    write_all(h, b"M03A")?;
    link(SHARED, ALIAS)?;
    let reader = open(SHARED)?;
    let alias = dup(reader)?;
    let id = ::alloc::format!("{source}");
    let child = spawn(
        b"/bin/storagectl",
        &[b"storagectl", b"minix", id.as_bytes(), b"peer"],
        None,
    )?;
    let written = append_records(h, 0);
    let code = waitpid(child)?;
    written?;
    if code != 0 || fstat(reader)?.size != 4004 {
        return Err(Errno::Failed);
    }
    unlink(ALIAS)?;
    unlink(SHARED)?;
    if fstat(reader)?.nlinks != 0 {
        return Err(Errno::Failed);
    }
    let mut row = [0; 4];
    if read(reader, &mut row)? != 4 || &row != b"M03A" {
        return Err(Errno::Failed);
    }
    let mut next = [0u16; 2];
    for _ in 0..1000 {
        if read(alias, &mut row)? != 4 || row[0] > 1 || row[3] != 0xff {
            return Err(Errno::Failed);
        }
        let seq = &mut next[row[0] as usize];
        if u16::from_le_bytes([row[1], row[2]]) != *seq {
            return Err(Errno::Failed);
        }
        *seq += 1;
    }
    if next != [500, 500] {
        return Err(Errno::Failed);
    }
    close(reader)?;
    close(alias)?;
    close(h)?;
    dir_sync(ROOT)?;
    diagnostic(format_args!(
        "[MINIX] parent={} child={child} verified=1000 ms={}",
        getpid(),
        now() - start
    ));
    Ok(())
}

fn transfers() -> Result<(), Errno> {
    use sha2::{Digest, Sha256};
    let start = now();
    let flags = 0x1_0000 | O_NOFOLLOW | O_CLOEXEC;
    let tmp = open_v1(c"/tmp", flags, 0)?;
    let mx = open_v1(c"/mnt/minix-test", flags, 0)?;
    let ram = &b"/tmp/copy03a"[..];
    let disk = &b"/mnt/minix-test/copy03a"[..];
    let mut data = [0u8; 1536];
    let mut buf = [0u8; 1536];
    for i in 0..1100usize {
        let (src, parent, stage, dest) = if i % 2 == 0 {
            (ram, mx, &b"/mnt/minix-test/stage03a"[..], disk)
        } else {
            (disk, tmp, &b"/tmp/stage03a"[..], ram)
        };
        let len = [0, 3, 1536][i % 3];
        for (j, byte) in data.iter_mut().enumerate() {
            *byte = (i + j * 31) as u8;
        }
        let source = open_with_flags_mode(src, O_CREAT | O_EXCL | O_RDWR, 0o600)?;
        write_all(source, &data[..len])?;
        file_finish(source)?;
        lseek(source, 0, 0)?;
        if read(source, &mut buf)? != len || buf[..len] != data[..len] {
            return Err(Errno::Failed);
        }
        let digest = Sha256::digest(&buf[..len]);
        let out = guarded_file_create(parent, stage, 0o600, false)?;
        if i % 11 == 0 {
            write_all(out, &buf[..len / 2])?;
            guarded_file_mutation(out, stage, None)?;
            close(out)?;
            if stat(dest).is_ok() {
                return Err(Errno::Failed);
            }
        } else {
            write_all(out, &buf[..len])?;
            file_finish(out)?;
            guarded_file_mutation(out, stage, Some((parent, dest)))?;
            close(out)?;
            let published = open_with_flags(dest, O_NOFOLLOW)?;
            buf.fill(0);
            if read(published, &mut buf)? != len
                || buf[..len] != data[..len]
                || Sha256::digest(&buf[..len]) != digest
            {
                return Err(Errno::Failed);
            }
            guarded_file_mutation(published, dest, None)?;
            close(published)?;
        }
        if stat(stage).is_ok() || fstat(source)?.size != len as u64 {
            return Err(Errno::Failed);
        }
        guarded_file_mutation(source, src, None)?;
        close(source)?;
    }
    close(tmp)?;
    close(mx)?;
    dir_sync(ROOT)?;
    diagnostic(format_args!(
        "[MINIX] copied=1000 cancelled=100 ms={}",
        now() - start
    ));
    Ok(())
}

const NAMES: [&str; 5] = [
    "سلام.txt",
    "العربية.txt",
    "متن English ۱۲۳.txt",
    "سَلام.txt",
    "می‌روم (۱).txt",
];

fn check_names(dir: &str) -> Result<(), Errno> {
    let mut seen = [0; NAMES.len()];
    let mut page = [0; DIRECTORY_PAGE_BYTES];
    visit_directory_v1(dir.as_bytes(), &mut page, |record| {
        if let Some(i) = NAMES.iter().position(|name| name.as_bytes() == record.name) {
            seen[i] += 1;
        }
        true
    })?;
    if seen != [1; NAMES.len()] {
        return Err(Errno::Failed);
    }
    for name in NAMES {
        let path = ::alloc::format!("{dir}/{name}");
        let fd = open_with_flags(path.as_bytes(), O_NOFOLLOW)?;
        let mut bytes = [0; 60];
        let n = read(fd, &mut bytes)?;
        close(fd)?;
        if &bytes[..n] != name.as_bytes() {
            return Err(Errno::Failed);
        }
    }
    diagnostic(format_args!(
        "[MINIX] enumerated and reopened 5 UTF-8 names in {dir}"
    ));
    Ok(())
}

fn copy_names() -> Result<(), Errno> {
    use sha2::{Digest, Sha256};
    for (from, to) in [("/tmp", "/mnt/minix-test"), ("/mnt/minix-test", "/tmp")] {
        let original = ::alloc::format!("{from}/names03a");
        check_names(&original)?;
        let target = ::alloc::format!("{to}/copy03b");
        mkdir(target.as_bytes(), 0o700)?;
        let parent = open_with_flags(target.as_bytes(), 0x1_0000 | O_NOFOLLOW | O_CLOEXEC)?;
        let stage = ::alloc::format!("{target}/.stage");
        for name in NAMES {
            let src = ::alloc::format!("{original}/{name}");
            let dest = ::alloc::format!("{target}/{name}");
            let fd = open_with_flags(src.as_bytes(), O_NOFOLLOW)?;
            let mut bytes = [0; 60];
            let n = read(fd, &mut bytes)?;
            close(fd)?;
            let hash = Sha256::digest(&bytes[..n]);
            let out = guarded_file_create(parent, stage.as_bytes(), 0o600, false)?;
            write_all(out, &bytes[..n])?;
            file_finish(out)?;
            guarded_file_mutation(out, stage.as_bytes(), Some((parent, dest.as_bytes())))?;
            close(out)?;
            let fd = open_with_flags(dest.as_bytes(), O_NOFOLLOW)?;
            bytes.fill(0);
            let n = read(fd, &mut bytes)?;
            close(fd)?;
            if hash != Sha256::digest(&bytes[..n]) {
                return Err(Errno::Failed);
            }
        }
        close(parent)?;
        check_names(&target)?;
        for name in NAMES {
            let path = ::alloc::format!("{target}/{name}");
            let moved = ::alloc::format!("{to}/{name}");
            rename_no_replace(path.as_bytes(), moved.as_bytes())?;
            let fd = open_with_flags(moved.as_bytes(), O_NOFOLLOW)?;
            let mut bytes = [0; 60];
            let n = read(fd, &mut bytes)?;
            close(fd)?;
            if &bytes[..n] != name.as_bytes() {
                return Err(Errno::Failed);
            }
            unlink(moved.as_bytes())?;
        }
        let path = ::alloc::ffi::CString::new(target).map_err(|_| Errno::Failed)?;
        rmdir_v1(&path)?;
        check_names(&original)?;
    }
    dir_sync(ROOT)
}

fn names() -> Result<(), Errno> {
    for base in ["/mnt/minix-test", "/tmp"] {
        let dir = ::alloc::format!("{base}/names03a");
        mkdir(dir.as_bytes(), 0o700)?;
        let temp = ::alloc::format!("{dir}/temp");
        for name in NAMES {
            let path = ::alloc::format!("{dir}/{name}");
            let fd = open_with_flags_mode(temp.as_bytes(), O_CREAT | O_EXCL | O_WRONLY, 0o600)?;
            write_all(fd, name.as_bytes())?;
            file_finish(fd)?;
            close(fd)?;
            rename_no_replace(temp.as_bytes(), path.as_bytes())?;
            let fd = open_with_flags(path.as_bytes(), O_NOFOLLOW)?;
            let mut contents = [0; 60];
            let n = read(fd, &mut contents)?;
            close(fd)?;
            if &contents[..n] != name.as_bytes() {
                return Err(Errno::Failed);
            }
        }
        diagnostic(format_args!(
            "[MINIX] {base} renamed and reopened {} UTF-8 names",
            NAMES.len()
        ));
    }
    dir_sync(ROOT)
}

// External blkdebug only. Run once per disposable mount. No fault controls.
fn storage_error(mode: &[u8]) -> Result<(), Errno> {
    let fd = open_with_flags(KEEP, O_RDWR)?;
    let mut bytes = [0xa5u8; 513];
    let raw = unsafe {
        match mode {
            b"errread" => sys::syscall3(sys::SYS_READ, fd.0 as u64, bytes.as_mut_ptr() as u64, 18),
            b"errsync" => sys::syscall1(sys::SYS_FILE_SYNC, fd.0 as u64),
            b"errdir" => sys::syscall1(sys::SYS_DIR_SYNC, c"/mnt/minix-test".as_ptr() as u64),
            b"errcreate" => sys::syscall3(
                sys::SYS_OPEN,
                c"/mnt/minix-test/error-probe".as_ptr() as u64,
                O_WRONLY | O_CREAT | O_EXCL,
                0o600,
            ),
            _ => sys::syscall3(
                sys::SYS_WRITE,
                fd.0 as u64,
                bytes.as_ptr() as u64,
                if mode == b"errpartial" { 513 } else { 1 },
            ),
        }
    };
    let expected = if mode == b"errpartial" { 512 } else { sys::EIO_RAW };
    let unchanged = bytes == [0xa5; 513];
    diagnostic(format_args!("[SE] raw={} unchanged={unchanged}", raw as i64));
    if raw != expected || !unchanged {
        close(fd)?;
        return Err(Errno::Failed);
    }
    let healthy = if mode == b"errread" {
        read(fd, &mut bytes) == Ok(18) && bytes[..18] == *b"Sunlight MINIX 02\n"
            && file_sync(fd).is_ok()
    } else {
        let next = write(fd, &[0]);
        let sync = file_sync(fd);
        diagnostic(format_args!("[SE] next={next:?} sync={sync:?}"));
        next.is_err() && sync.is_err()
    };
    close(fd)?;
    if !healthy {
        return Err(Errno::Failed);
    }
    diagnostic(format_args!("[SE] followup and close passed"));
    Ok(())
}

// Requires an external fault on the data sector of keep.txt. This client
// has no means of selecting devices or enabling faults in the controller.
fn read_errors() -> Result<(), Errno> {
    let fd = open(KEEP)?;
    for _ in 0..200 {
        let mut bytes = [0xa5u8; 18];
        let raw = unsafe {
            sys::syscall3(sys::SYS_READ, fd.0 as u64, bytes.as_mut_ptr() as u64, 18)
        };
        if raw != sys::EIO_RAW || bytes != [0xa5; 18] {
            close(fd)?;
            return Err(Errno::Failed);
        }
    }
    close(fd)?;
    diagnostic(format_args!("[MINIX] read EIO unchanged buffers=200"));
    Ok(())
}

fn isolation(source: u64) -> Result<(), Errno> {
    let source = ::alloc::format!("{source}");
    let file = open(KEEP)?;
    if fstat(Fd(199)).is_ok() {
        return Err(Errno::Failed);
    }
    let alias = dup2(file, Fd(199))?;
    close(file)?;
    for _ in 0..100 {
        let child = spawn(
            b"/bin/storagectl",
            &[b"storagectl", b"minix", source.as_bytes(), b"childfd"],
            None,
        )?;
        let mut bytes = [0; 18];
        if waitpid(child)? != 0 || lseek(alias, 0, 0)? != 0
            || read(alias, &mut bytes)? != 18 || bytes != *b"Sunlight MINIX 02\n"
        {
            return Err(Errno::Failed);
        }
    }
    close(alias)?;
    diagnostic(format_args!("[MINIX] independent children rejected fd=199 rounds=100"));
    Ok(())
}

// Dedicated installed guest with pre-existing, independently verified KEEP.
// Hard links avoid copying data and isolate the four controlled failure sites.
fn releases(source: u64) -> Result<(), Errno> {
    let source = ::alloc::format!("{source}");
    let paths: [&[u8]; 6] = [
        b"/mnt/minix-test/lcreq",
        b"/mnt/minix-test/lcpath",
        b"/mnt/minix-test/lcarc",
        b"/mnt/minix-test/lcfd",
        b"/mnt/minix-test/lca",
        b"/mnt/minix-test/lcb",
    ];
    for path in paths {
        link(KEEP, path)?;
    }
    for i in 0..200 {
        for (index, expected) in [Errno::Failed, Errno::NoMemory, Errno::NoMemory, Errno::Failed]
            .into_iter().enumerate()
        {
            let actual = open(paths[index]);
            if actual.as_ref().err() != Some(&expected) {
                diagnostic(format_args!("[LC-A] round={i} site={index} actual={actual:?}"));
                return Err(Errno::Failed);
            }
        }
        let a = open(paths[4])?;
        let b = open(paths[5])?;
        let alias = dup(a)?;
        close(a)?;
        if fstat(alias)?.size != 18 {
            return Err(Errno::Failed);
        }
        close(alias)?;
        close(b)?;
        for _ in 0..5 {
            let fd = open(KEEP)?;
            close(fd)?;
        }
        if i % 4 == 0 {
            let child = spawn(
                b"/bin/storagectl",
                &[b"storagectl", b"minix", source.as_bytes(), b"leave"],
                None,
            )?;
            if waitpid(child)? != 0 {
                return Err(Errno::Failed);
            }
        }
    }
    for path in paths {
        unlink(path)?;
    }
    diagnostic(format_args!("[LC-A] rounds=200 faults=800 pairs=200 ordinary=1000 exits=50"));
    verify()
}

const TEAR: &[u8] = b"/mnt/minix-test/lctear";

fn teardown(source: u64) -> Result<(), Errno> {
    let source = ::alloc::format!("{source}");
    link(KEEP, TEAR)?;
    for _ in 0..200 {
        let child = spawn(
            b"/bin/storagectl",
            &[b"storagectl", b"minix", source.as_bytes(), b"retire"],
            None,
        )?;
        if waitpid(child)? != 0 {
            return Err(Errno::Failed);
        }
        // Serialize with the service before admitting another child.
        verify()?;
    }
    unlink(TEAR)?;
    dir_sync(ROOT)
}

fn terminal() -> Result<(), Errno> {
    const STOP: &[u8] = b"/mnt/minix-test/lcstop";
    let survivor = open(KEEP)?;
    link(KEEP, STOP)?;
    let victim = open(STOP)?;
    unlink(STOP)?;
    dir_sync(ROOT)?;
    let accepted = close(victim);
    let readback = read(survivor, &mut [0; 18]);
    let stale = close(survivor);
    let reopen = open_with_flags(KEEP, O_WRONLY);
    sunlight_ipc::debug_log(&::alloc::format!(
        "[LC-B] close={accepted:?} read={readback:?} stale={stale:?} writable={reopen:?}"
    ));
    if accepted.is_err() || readback.is_ok() || reopen.is_ok() {
        return Err(Errno::Failed);
    }
    Ok(())
}

// Two independent open descriptions and names. No cancellation, sleeps or
// privileged operations. Each child has its own sequence and readback.
fn contract_file(writer: u8) -> Result<(), Errno> {
    let path: &[u8] = if writer == 0 {
        b"/mnt/minix-test/storage-a"
    } else {
        b"/mnt/minix-test/storage-b"
    };
    let fd = open_with_flags_mode(path, O_CREAT | O_EXCL | O_RDWR, 0o600)?;
    dir_sync(ROOT)?;
    for i in 0..500u16 {
        let [lo, hi] = i.to_le_bytes();
        let data = [writer, lo, hi, 0xa5];
        lseek(fd, 0, 0)?;
        if write(fd, &data)? != data.len() {
            return Err(Errno::Failed);
        }
        file_sync(fd)?;
        lseek(fd, 0, 0)?;
        let mut readback = [0; 4];
        if read(fd, &mut readback)? != data.len() || readback != data {
            return Err(Errno::Failed);
        }
        if i % 5 == 0 {
            chmod(path, 0o600 | (i & 1) * 0o040)?;
            dir_sync(ROOT)?;
        }
    }
    close(fd)?;
    unlink(path)?;
    dir_sync(ROOT)?;
    diagnostic(format_args!(
        "[MINIX] writer={writer} writes=500 verified=500 sync=500 chmod=100 dirsync=102"
    ));
    Ok(())
}

fn contract(source: u64) -> Result<(), Errno> {
    let id = ::alloc::format!("{source}");
    let start = now();
    let child = spawn(
        b"/bin/storagectl",
        &[b"storagectl", b"minix", id.as_bytes(), b"contractpeer"],
        None,
    )?;
    let result = contract_file(0);
    let status = waitpid(child)?;
    result?;
    if status != 0 {
        return Err(Errno::Failed);
    }
    diagnostic(format_args!(
        "[MINIX] paired child={child} ms={}",
        now() - start
    ));
    verify()
}

// Disposable lifecycle build only. Exercise the same public operations as
// cycles and overlap, without adding any service or kernel test controls.
fn mount_workload(source: u64, endurance: bool) -> Result<(), i64> {
    let start = now();
    let mut count = 0u64;
    let mut id = mounted(source)?;
    loop {
        if endurance || count < 100 {
            overlap(source, id).map_err(|_| -5i64)?;
            for i in 0..10 {
                let fd = open(KEEP).map_err(|_| -5i64)?;
                let valid = fstat(fd).is_ok_and(|s| s.size == 18)
                    && (i != 0 || control(api::UNMOUNT, id, 0) == Err(-16));
                close(fd).map_err(|_| -5i64)?;
                if !valid {
                    return Err(-5);
                }
            }
        }
        control(api::UNMOUNT, id, 0)?;
        mount(source, ROOT)?;
        let next = mounted(source)?;
        if next == id {
            return Err(-5);
        }
        id = next;
        count += 1;
        let elapsed = now() - start;
        let done = if endurance {
            elapsed >= 1_800_000
        } else {
            count == 500
        };
        if done || count % 25 == 0 {
            verify().map_err(|_| -5i64)?;
            diagnostic(format_args!(
                "[MINIX] mountids={count} mount={id} ms={elapsed}"
            ));
        }
        if done {
            return Ok(());
        }
    }
}

fn fat_cycles(source: u64) -> Result<(), i64> {
    let path = b"/mnt/fat";
    let mut id = mounted_at(source, path)?;
    let start = now();
    for count in 1..=200 {
        let mut entries = [DirEntry::zeroed(); 8];
        let n = read_dir(path, &mut entries).map_err(|_| -5i64)?;
        if !entries[..n]
            .iter()
            .any(|e| e.name_bytes().eq_ignore_ascii_case(b"KEEP.TXT"))
        {
            return Err(-2);
        }
        let fd = open(b"/mnt/fat/KEEP.TXT").map_err(|_| -5i64)?;
        let mut data = [0; 32];
        let expected = b"mount-id-fixture\n";
        let valid = read(fd, &mut data) == Ok(expected.len())
            && &data[..expected.len()] == expected
            && fstat(fd).is_ok_and(|s| s.size == expected.len() as u64)
            && control(api::UNMOUNT, id, 0) == Err(-16);
        close(fd).map_err(|_| -5i64)?;
        if !valid {
            return Err(-5);
        }
        control(api::UNMOUNT, id, 0)?;
        mount(source, path)?;
        let next = mounted_at(source, path)?;
        if id == next {
            return Err(-5);
        }
        id = next;
        if count % 25 == 0 {
            diagnostic(format_args!(
                "[MOUNT-ID] fat={count} mount={id} ms={}",
                now() - start
            ));
        }
    }
    control(api::UNMOUNT, id, 0)?;
    Ok(())
}
