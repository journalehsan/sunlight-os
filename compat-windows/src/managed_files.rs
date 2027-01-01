//! Synthetic file workload. All operations go through ordinary native VFS.
use alloc::{ffi::CString, string::String};
use compat_windows::private::file_path;
use sunlight_ipc::application_files::Scope;
use sunlight_libc::{self as fs, Errno};

fn directory(path: &[u8]) -> Result<(), Errno> {
    match fs::stat(path) {
        Ok(meta) if meta.file_type == fs::FT_DIR => Ok(()),
        Ok(_) => Err(Errno::NotDir),
        Err(Errno::NoEntry) => fs::mkdir(path, 0o700),
        Err(e) => Err(e),
    }
}

fn create(path: &[u8], data: &[u8], durable: bool) -> Result<(), Errno> {
    let fd = fs::open_with_flags_mode(
        path,
        fs::O_WRONLY | fs::O_CREAT | fs::O_EXCL | fs::O_NOFOLLOW,
        0o600,
    )?;
    let result =
        fs::write_all(fd, data).and_then(|_| if durable { fs::file_sync(fd) } else { Ok(()) });
    result.and(fs::close(fd))
}

fn verify(path: &[u8], data: &[u8]) -> Result<(), Errno> {
    let stat = fs::stat(path)?;
    if stat.file_type != fs::FT_FILE || stat.size != data.len() as u64 {
        return Err(Errno::Failed);
    }
    let fd = fs::open_with_flags(path, fs::O_NOFOLLOW)?;
    let mut buf = [0; 32];
    let result = fs::read(fd, &mut buf).and_then(|n| {
        if &buf[..n] == data {
            Ok(())
        } else {
            Err(Errno::Failed)
        }
    });
    result.and(fs::close(fd))
}

fn list(path: &[u8], name: &[u8]) -> Result<(), Errno> {
    let mut entries = [fs::DirEntry::zeroed(); 8];
    let n = fs::read_dir(path, &mut entries)?;
    entries[..n]
        .iter()
        .any(|e| e.name_bytes() == name && e.file_type == fs::FT_FILE)
        .then_some(())
        .ok_or(Errno::Failed)
}

fn remove_dir(path: String) -> Result<(), Errno> {
    fs::rmdir_v1(&CString::new(path).map_err(|_| Errno::Inval)?)
}

pub fn exercise(scope: Scope, marker: u8, qualify: bool) -> Result<(bool, u64, u64), u32> {
    use crate::managed::now;
    let path = |name| file_path(scope, name).ok_or(100u32);
    let start = now();
    for (i, name) in ["D:/", "D:/Data", "D:/Data/nested", "D:/Config", "D:/Cache"]
        .into_iter()
        .enumerate()
    {
        directory(path(name)?.as_bytes()).map_err(|_| 101 + i as u32)?;
    }
    let tmp = path("%TEMP%")?;
    fs::mkdir(tmp.as_bytes(), 0o700).map_err(|_| 106u32)?;
    let ready = now();
    let data = [marker, 0, 255, 42];
    let saved = path("%APPDATA%/Data/nested/文.bin")?;
    let saved = saved.as_bytes();
    let fresh = match fs::stat(saved) {
        Ok(_) => false,
        Err(Errno::NoEntry) => {
            create(saved, &data, true).map_err(|_| 107u32)?;
            true
        }
        Err(_) => return Err(108),
    };
    verify(saved, &data).map_err(|_| 109u32)?;
    if qualify {
        list(path("D:/Data/nested")?.as_bytes(), "文.bin".as_bytes()).map_err(|_| 110u32)?;
        let empty = path("D:/Cache/empty")?;
        let moved = path("D:/Cache/moved")?;
        create(empty.as_bytes(), &[], true).map_err(|_| 111u32)?;
        fs::rename(empty.as_bytes(), moved.as_bytes()).map_err(|_| 112u32)?;
        verify(moved.as_bytes(), &[]).map_err(|_| 113u32)?;
        fs::unlink(moved.as_bytes()).map_err(|_| 114u32)?;
        let sub = path("D:/Cache/sub")?;
        fs::mkdir(sub.as_bytes(), 0o700).map_err(|_| 115u32)?;
        remove_dir(sub).map_err(|_| 116u32)?;
    }
    let scratch = path("T:/sample")?;
    let moved = path("%TMP%/done")?;
    let sample = scope.pid.to_le_bytes();
    create(scratch.as_bytes(), &sample, false).map_err(|_| 117u32)?;
    fs::rename(scratch.as_bytes(), moved.as_bytes()).map_err(|_| 118u32)?;
    verify(moved.as_bytes(), &sample).map_err(|_| 119u32)?;
    list(tmp.as_bytes(), b"done").map_err(|_| 120u32)?;
    fs::unlink(moved.as_bytes()).map_err(|_| 121u32)?;
    remove_dir(tmp).map_err(|_| 122u32)?;
    Ok((fresh, ready - start, now() - ready))
}
