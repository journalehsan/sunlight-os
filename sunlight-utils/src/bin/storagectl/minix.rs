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
