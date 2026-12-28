//! Version slots share the Applications parent with the live bundle.
//! Never unlink a directory after a rename: FAT can expose two names for
//! the same chain. Only complete, independently rehashed slots can move.
use super::*;
use crate::sun_exec::bundle_inspection::{metadata, MANIFEST_LIMIT};
use core::{cmp::Ordering, fmt::Write};

type Result<T> = core::result::Result<T, u64>;
fn sync(root: &str) -> Result<()> {
    io::dir_sync(root.as_bytes()).map_err(|_| SYNC_PENDING)
}

fn read(path: &str, limit: usize) -> Result<Vec<u8>> {
    let fd = io::open_with_flags(path.as_bytes(), crate::O_NOFOLLOW).map_err(|_| CHANGED)?;
    let mut buf = vec![0; limit];
    let mut used = 0;
    let result: Result<()> = (|| {
        while used < limit {
            let n = io::read(fd, &mut buf[used..]).map_err(|_| CHANGED)?;
            if n == 0 {
                break;
            }
            used += n;
        }
        Ok(())
    })();
    io::close(fd).map_err(|_| CHANGED)?;
    result?;
    buf.truncate(used);
    Ok(buf)
}

fn create(path: &str, data: &[u8]) -> Result<()> {
    let fd = io::open_with_flags_mode(
        path.as_bytes(),
        crate::O_CREAT | crate::O_EXCL | crate::O_WRONLY,
        0o644,
    )
    .map_err(|_| CHANGED)?;
    let result = io::write_all(fd, data).and_then(|_| io::file_sync(fd));
    if result.and(io::close(fd)).is_err() {
        let _ = io::unlink(path.as_bytes());
        return Err(SYNC_PENDING);
    }
    Ok(())
}

pub fn digest(path: &str, owner: u32) -> Result<Hash> {
    Ok(tree_hash(&inventory(path, owner).map_err(|_| CHANGED)?))
}

fn slot(root: &str, prefix: &str, hash: &Hash) -> String {
    let mut path = format!("{root}/.{prefix}-");
    for b in hash {
        let _ = write!(path, "{b:02x}");
    }
    path
}

fn version_at(path: &str, id: &str) -> Result<String> {
    let buf = read(&format!("{path}/Manifest.toml"), MANIFEST_LIMIT + 1)?;
    let m = metadata(&buf).map_err(|_| CHANGED)?;
    if m.id != id
        || m.runtime != RuntimeKind::Helios
        || !matches!(m.kind, "terminal" | "gui")
        || !m.entry.starts_with("Program/")
        || !m.entry.split('/').all(component)
    {
        return Err(CHANGED);
    }
    let h = read(&format!("{path}/{}", m.entry), 64)?;
    if h.len() != 64
        || !h.starts_with(b"\x7fELF\x02\x01\x01")
        || h[9..15] != sunlight_elf::HELIOS_LINUX_MARKER
        || h[18..20] != sunlight_elf::EM_X86_64.to_le_bytes()
    {
        return Err(CHANGED);
    }
    Ok(m.version.ok_or(CHANGED)?.into())
}

fn record_for(path: &str, old: Hash, new: Hash) -> Vec<u8> {
    let mut bytes = Sha256::digest(path.as_bytes()).to_vec();
    bytes.extend_from_slice(&old);
    bytes.extend_from_slice(&new);
    bytes.extend_from_slice(&Sha256::digest(&bytes));
    bytes
}

fn decode(path: &str, file: &str, owner: u32) -> Result<(Hash, Hash)> {
    if !io::stat(file.as_bytes()).is_ok_and(|s| s.uid == owner && s.file_type == FT_FILE) {
        return Err(CHANGED);
    }
    let bytes = read(file, 129)?;
    if bytes.len() != 128 {
        return Err(CHANGED);
    }
    let old = bytes[32..64].try_into().unwrap();
    let new = bytes[64..96].try_into().unwrap();
    if old == new || record_for(path, old, new) != bytes {
        return Err(CHANGED);
    }
    Ok((old, new))
}

pub fn destination(target: &Target) -> Hash {
    let mut h = Sha256::new();
    h.update(target.identity);
    h.update(target.digest);
    h.finalize().into()
}

pub fn previous(target: &Target, id: &str) -> Result<(Hash, String)> {
    let (root, _, _) = paths(&target.path)?;
    let (old, new) = decode(
        &target.path,
        &slot(root, "undo", &target.digest),
        target.owner,
    )?;
    let path = slot(root, "version", &old);
    if new != target.digest || digest(&path, target.owner)? != old {
        return Err(CHANGED);
    }
    Ok((old, version_at(&path, id)?))
}

fn durable_tree(path: &str, owner: u32, expected: Hash) -> Result<()> {
    let nodes = inventory(path, owner).map_err(|_| CHANGED)?;
    if tree_hash(&nodes) != expected {
        return Err(CHANGED);
    }
    for n in nodes.iter().rev() {
        let p = format!("{path}{}", n.relative);
        if n.kind == FT_DIR {
            sync(&p)?;
        } else {
            let fd = io::open_with_flags(p.as_bytes(), crate::O_NOFOLLOW | crate::O_WRONLY)
                .map_err(|_| CHANGED)?;
            io::file_sync(fd)
                .and(io::close(fd))
                .map_err(|_| SYNC_PENDING)?;
        }
    }
    Ok(())
}

fn finish(root: &str, log: &str) -> Result<()> {
    sync(root)?;
    io::unlink(log.as_bytes()).map_err(|_| CLEANUP_PENDING)?;
    sync(root)
}

// Only materialized nodes from this exact copy plan may be reclaimed.
// A short file or an unexpected node needs inspection. Never follow an
// untrusted name out of the Applications parent or delete an unknown tree.
fn abandon(root: &str, name: &str, owner: u32) -> Result<()> {
    let log = format!("{root}/{name}");
    let bytes = read(&log, (LIMIT + 2) * 32 + 1)?;
    if bytes.len() < 96 || !bytes.len().is_multiple_of(32) || bytes.len() > (LIMIT + 2) * 32 {
        return Err(CHANGED);
    }
    let hashes = &bytes[32..bytes.len() - 32];
    let expected = Sha256::digest(hashes).into();
    let incoming = slot(root, "version", &expected);
    if slot(root, "copy", &expected) != log || !authorized_prefix(&incoming, &[], &bytes) {
        return Err(CHANGED);
    }
    if !absent(&incoming) {
        let nodes = inventory(&incoming, owner).map_err(|_| CHANGED)?;
        if nodes
            .iter()
            .any(|n| !hashes.chunks_exact(32).any(|h| h == n.hash))
        {
            return Err(CHANGED);
        }
        for n in nodes.iter().rev() {
            let p = format!("{incoming}{}", n.relative);
            if n.kind == FT_DIR {
                io::rmdir(p.as_bytes())
            } else {
                io::unlink(p.as_bytes())
            }
            .map_err(|_| CLEANUP_PENDING)?;
        }
    }
    finish(root, &log)
}

/// At restart, an intact pre-commit name wins. In the gap publish the
/// verified incoming slot, or restore the preserved original if damaged.
pub fn recover(root: &str, owner: u32) -> Result<()> {
    if !directory(root, owner) {
        return Err(CHANGED);
    }
    for e in file_ops::read_directory(root, 1024).map_err(|_| CHANGED)? {
        let Ok(name) = core::str::from_utf8(e.name_bytes()) else {
            continue;
        };
        if name.starts_with(".copy-") && name.len() == 70 {
            abandon(root, name, owner)?;
            continue;
        }
        let Some(leaf) = name.strip_prefix(".switch-") else {
            continue;
        };
        let active = format!("{root}/{leaf}");
        if !component(leaf) || paths(&active)?.0 != root {
            return Err(CHANGED);
        }
        let log = format!("{root}/{name}");
        let (old, new) = decode(&active, &log, owner)?;
        let saved = slot(root, "version", &old);
        let incoming = slot(root, "version", &new);
        if absent(&active) {
            if digest(&saved, owner)? != old {
                return Err(CHANGED);
            }
            let source = if digest(&incoming, owner) == Ok(new) {
                &incoming
            } else {
                &saved
            };
            io::rename_no_replace(source.as_bytes(), active.as_bytes()).map_err(|_| CHANGED)?;
            sync(root)?;
        }
        let live = digest(&active, owner)?;
        if !(live == old && absent(&saved)
            || live == new && absent(&incoming) && digest(&saved, owner)? == old)
        {
            return Err(CHANGED);
        }
        finish(root, &log)?;
    }
    Ok(())
}

/// None selects the retained, locally sealed predecessor. The caller
/// holds the scope guard (SM dispatch is serial for system transactions).
pub fn replace(
    target: &Target,
    id: &str,
    new: Hash,
    source: Option<&str>,
    expose: impl FnOnce(&str) -> Result<()>,
    check: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let active = &target.path;
    let (root, retired, retirement) = paths(active)?;
    let leaf = active.rsplit('/').next().ok_or(CHANGED)?;
    let log = format!("{root}/.switch-{leaf}");
    let saved = slot(root, "version", &target.digest);
    let incoming = slot(root, "version", &new);
    if !absent(&log)
        || !absent(&retired)
        || !absent(&retirement)
        || !absent(&saved)
        || new == target.digest
        || version_at(active, id)? != target.version
    {
        return Err(CHANGED);
    }
    sync(root)?;
    if let Some(src) = source {
        if absent(&incoming) {
            let uid = io::stat(src.as_bytes()).map_err(|_| CHANGED)?.uid;
            let plan = inventory(src, uid).map_err(|_| CHANGED)?;
            if tree_hash(&plan) != new {
                return Err(CHANGED);
            }
            let journal = slot(root, "copy", &new);
            create(&journal, &record(&incoming, &plan))?;
            sync(root)?;
            let staged = file_ops::copy_tree_no_replace(src, &incoming)
                .map_err(|_| CHANGED)
                .and_then(|_| expose(&incoming))
                .and_then(|_| durable_tree(&incoming, target.owner, new));
            if let Err(code) = staged {
                abandon(root, journal.rsplit('/').next().unwrap(), target.owner)?;
                return Err(code);
            }
            finish(root, &journal)?;
        } else {
            durable_tree(&incoming, target.owner, new)?;
        }
    } else if previous(target, id)?.0 != new {
        return Err(CHANGED);
    } else {
        durable_tree(&incoming, target.owner, new)?;
    }
    let next = version_at(&incoming, id)?;
    let direction = if source.is_some() {
        Ordering::Greater
    } else {
        Ordering::Less
    };
    if version::compare(&next, &target.version) != Some(direction)
        || digest(active, target.owner)? != target.digest
    {
        return Err(CHANGED);
    }
    let record = record_for(active, target.digest, new);
    if source.is_some() {
        let receipt = slot(root, "undo", &new);
        if absent(&receipt) {
            create(&receipt, &record)?;
        }
        if decode(active, &receipt, target.owner)? != (target.digest, new) {
            return Err(CHANGED);
        }
    }
    create(&log, &record)?;
    sync(root)?;
    if let Err(code) = check() {
        finish(root, &log)?;
        return Err(code);
    }
    io::rename_no_replace(active.as_bytes(), saved.as_bytes()).map_err(|_| CHANGED)?;
    sync(root)?;
    if !absent(active) || !directory(&saved, target.owner) {
        return Err(CHANGED);
    }
    if io::rename_no_replace(incoming.as_bytes(), active.as_bytes()).is_err() {
        recover(root, target.owner)?;
        if digest(active, target.owner)? != new {
            return Err(CHANGED);
        }
        return Ok(());
    }
    if !absent(&incoming) || !directory(active, target.owner) {
        return Err(CHANGED);
    }
    finish(root, &log)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::fs;

    const ID: &str = "org.sunlight.helios.git";
    fn bundle(path: &str, revision: u8) {
        fs::create_dir_all(format!("{path}/Program")).unwrap();
        let mut h = [revision; 64];
        h[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        h[9..15].copy_from_slice(b"HLNX01");
        h[18..20].copy_from_slice(&62u16.to_le_bytes());
        fs::write(format!("{path}/Program/git"), h).unwrap();
        fs::write(
            format!("{path}/Manifest.toml"),
            include_str!("../../../Git.sunapp/Manifest.toml")
                .replace("2.56.1", &format!("2.56.1+sunlight.{revision}")),
        )
        .unwrap();
    }
    fn target(path: &str) -> Target {
        Target {
            name: "Git".into(),
            path: path.into(),
            owner: 0,
            digest: digest(path, 0).unwrap(),
            version: version_at(path, ID).unwrap(),
            identity: [1; 32],
        }
    }
    #[test]
    fn interrupted_switches_and_offline_rollback() {
        for rollback in [false, true] {
            for cut in 0..=14 {
                let root = format!(
                    "{}/switch-{}-{rollback}-{cut}",
                    std::env::temp_dir().display(),
                    std::process::id()
                );
                let live = format!("{root}/Git.sunapp");
                let src = format!("{root}/source");
                bundle(&live, 1);
                bundle(&src, 2);
                fs::write(format!("{root}/config"), "preserved").unwrap();
                let a = target(&live);
                let b = target(&src);
                let update = || replace(&a, ID, b.digest, Some(&src), |_| Ok(()), || Ok(()));
                if rollback {
                    update().unwrap();
                    fs::remove_dir_all(&src).unwrap();
                }
                io::FAIL_SYNC.with(|n| n.set(cut));
                let result = if rollback {
                    replace(&target(&live), ID, a.digest, None, |_| Ok(()), || Ok(()))
                } else {
                    update()
                };
                io::FAIL_SYNC.with(|n| n.set(0));
                recover(&root, 0).unwrap();
                recover(&root, 0).unwrap();
                let current = target(&live);
                assert!(current.digest == a.digest || current.digest == b.digest);
                if cut == 0 {
                    result.unwrap();
                    assert_eq!(current.digest, if rollback { a.digest } else { b.digest });
                }
                if current.digest == b.digest {
                    assert_eq!(previous(&current, ID).unwrap().0, a.digest);
                }
                assert_eq!(
                    fs::read_to_string(format!("{root}/config")).unwrap(),
                    "preserved"
                );
                fs::remove_dir_all(root).unwrap();
            }
        }
    }

    #[test]
    fn reserve_failure_and_partial_copy_preserve_live_tree() {
        let root = format!(
            "{}/reserve-{}",
            std::env::temp_dir().display(),
            std::process::id()
        );
        let live = format!("{root}/Git.sunapp");
        let src = format!("{root}/source");
        bundle(&live, 1);
        bundle(&src, 2);
        let a = target(&live);
        let b = target(&src);
        let incoming = slot(&root, "version", &b.digest);
        let log = slot(&root, "copy", &b.digest);
        io::FAIL_RESERVE.with(|flag| flag.set(true));
        let result = replace(
            &a,
            ID,
            b.digest,
            Some(&src),
            |_| Ok(()),
            || panic!("publication reached"),
        );
        io::FAIL_RESERVE.with(|flag| flag.set(false));
        assert_eq!(result, Err(CHANGED));
        assert!(absent(&log) && absent(&incoming));
        assert_eq!(target(&live).digest, a.digest);

        create(&log, &record(&incoming, &inventory(&src, 0).unwrap())).unwrap();
        fs::create_dir_all(format!("{incoming}/Program")).unwrap();
        let file = format!("{incoming}/Program/git");
        fs::write(&file, b"unexpected").unwrap();
        assert_eq!(recover(&root, 0), Err(CHANGED));
        assert_eq!(fs::read(&file).unwrap(), b"unexpected");
        fs::remove_file(file).unwrap();
        recover(&root, 0).unwrap();
        assert!(absent(&log) && absent(&incoming));
        assert_eq!(target(&live).digest, a.digest);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn denial_tampering_and_dual_names_fail_closed() {
        let root = format!(
            "{}/denied-{}",
            std::env::temp_dir().display(),
            std::process::id()
        );
        let live = format!("{root}/Git.sunapp");
        let src = format!("{root}/source");
        bundle(&live, 1);
        bundle(&src, 2);
        let a = target(&live);
        let b = target(&src);
        assert_eq!(
            replace(&a, ID, b.digest, Some(&src), |_| Ok(()), || Err(wire::BUSY)),
            Err(wire::BUSY)
        );
        assert_eq!(target(&live).digest, a.digest);
        let log = format!("{root}/.switch-Git.sunapp");
        create(&log, &record_for(&live, a.digest, b.digest)).unwrap();
        let saved = slot(&root, "version", &a.digest);
        bundle(&saved, 1);
        assert_eq!(recover(&root, 0), Err(CHANGED));
        assert_eq!(target(&saved).digest, a.digest);
        fs::remove_dir_all(&saved).unwrap();
        recover(&root, 0).unwrap();
        replace(&a, ID, b.digest, Some(&src), |_| Ok(()), || Ok(())).unwrap();
        fs::write(format!("{saved}/Program/git"), "changed").unwrap();
        assert_eq!(previous(&target(&live), ID), Err(CHANGED));
        fs::remove_dir_all(root).unwrap();
    }
}
