//! Explicit disposable Live build only. Use normal process FDs throughout.
use super::{api, control, diagnostic, mount, word};
use sunlight_ipc::monotonic_millis as now;
use sunlight_libc::*;
const ROOT: &[u8] = b"/mnt/minix-test";
const TEMP: &[u8] = b"/mnt/minix-test/scratch";
const KEEP: &[u8] = b"/mnt/minix-test/keep.txt";
fn mounted(source: u64) -> Result<u64, i64> {
    let mut record = [0; api::MOUNT_RECORD_SIZE];
    for index in 0..8 {
        if control(api::LIST_MOUNTS, index, record.as_mut_ptr() as u64)? == 0 {
            break;
        }
        if word(&record, 1) == source
            && word(&record, 2) == 0
            && word(&record, 3) == ROOT.len() as u64
            && record[32..32 + ROOT.len()] == *ROOT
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
    let id = mounted(source)?;
    diagnostic(format_args!("[MINIX] begin mount={id} source={source}"));
    let result = match mode {
        b"check" => verify(),
        b"unicode" => unicode(),
        b"bench" => bench(),
        b"metadata" => metadata(),
        b"posix" => posix(1000),
        b"mixed" => {
            let start = now();
            let mut count = 0;
            while now() - start < 1_800_000 {
                posix(100).map_err(|_| -5i64)?;
                count += 100;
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
