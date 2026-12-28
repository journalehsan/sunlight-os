//! Scoped SunApp retirement. The caller retains its VFS credentials throughout.
pub mod update;
pub mod version;
extern crate alloc;
use crate::{
    file_ops,
    sun_exec::RuntimeKind,
    sunapp_catalog::{self, ApplicationType, Scope},
    Errno, FT_DIR, FT_FILE,
};
use alloc::{format, string::String, vec, vec::Vec};
use sha2::{Digest, Sha256};
use sunlight_ipc::sunapp_install::{self as wire, CHANGED, CLEANUP_PENDING, SYNC_PENDING};

const LIMIT: usize = 512;
type Hash = [u8; 32];
#[derive(Debug)]
pub struct Target {
    pub name: String,
    pub version: String,
    pub path: String,
    pub digest: Hash,
    pub identity: Hash,
    owner: u32,
}

fn component(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && !name.ends_with(['.', ' '])
        && !name
            .bytes()
            .any(|c| c.is_ascii_control() || matches!(c, b'/' | b'\\' | b':'))
}

fn directory(path: &str, owner: u32) -> bool {
    io::stat(path.as_bytes()).is_ok_and(|s| s.uid == owner && s.file_type == FT_DIR)
}

fn account_home(uid: u32) -> Option<String> {
    let mut buf = [0; crate::MAX_PATH];
    let n = crate::account::home_path_for_uid(uid.into(), &mut buf).ok()?;
    let home = core::str::from_utf8(&buf[..n]).ok()?;
    (uid != 0 && home.strip_prefix("/home/").is_some_and(component)).then(|| home.into())
}

/// The service cannot traverse private Home. Only the authenticated account
/// and a single bundle component contribute to its runtime query.
pub fn user_key(uid: u32, id: &str, leaf: &[u8], identity: &[u8]) -> Option<u64> {
    let home = account_home(uid)?;
    scoped_key(&home, id, leaf, identity)
}

fn scoped_key(home: &str, id: &str, leaf: &[u8], identity: &[u8]) -> Option<u64> {
    let name = core::str::from_utf8(leaf).ok()?;
    if !wire::valid_id(id)
        || !component(name)
        || name.starts_with('.')
        || !name.ends_with(".sunapp")
        || name.len() >= wire::MAX_ID_BYTES
    {
        return None;
    }
    let path = format!("{home}/Applications/{name}");
    (Sha256::digest(format!("{id}\0{path}"))[..] == *identity)
        .then(|| wire::bundle_key(&format!("{path}/")))
}

pub fn resolve(uid: u32, system: bool, id: &str) -> Result<Target, &'static str> {
    if !wire::valid_id(id) {
        return Err("invalid application ID");
    }
    let (scope, owner, root) = if system {
        (Scope::System, 0, String::from("/Applications"))
    } else {
        let home = account_home(uid).ok_or("unknown home")?;
        if !directory(&home, uid) {
            return Err("untrusted home");
        }
        (Scope::User, uid, format!("{home}/Applications"))
    };
    if !directory(&root, owner) {
        return Err("application directory missing or wrong owner");
    }
    sunapp_catalog::snapshot(uid.into(), Some(scope), |entries| {
        let mut matches = entries.iter().filter(|e| e.id == id);
        let e = matches
            .next()
            .ok_or("application not installed in selected scope")?;
        if matches.next().is_some() {
            return Err("ambiguous application ID");
        }
        let (parent, leaf) = e.bundle_path.rsplit_once('/').ok_or("invalid path")?;
        if parent != root
            || !component(leaf)
            || leaf.starts_with('.')
            || leaf.len() >= wire::MAX_ID_BYTES
            || !directory(e.bundle_path, owner)
            || e.runtime == RuntimeKind::Chronos
            || !matches!(
                e.application_type,
                ApplicationType::Graphical | ApplicationType::Terminal
            )
            || !e.entrypoint.starts_with("Program/")
            || !e.entrypoint.split('/').all(component)
        {
            return Err("unsupported or image-owned application");
        }
        let nodes = inventory(e.bundle_path, owner).map_err(|_| "unsafe or unreadable bundle")?;
        Ok(Target {
            name: e.name.into(),
            version: e.version.unwrap_or("unversioned").into(),
            path: e.bundle_path.into(),
            owner,
            digest: tree_hash(&nodes),
            identity: Sha256::digest(format!("{id}\0{}", e.bundle_path)).into(),
        })
    })
    .ok_or("catalog unavailable")?
}

struct Node {
    relative: String,
    kind: u8,
    hash: Hash,
}
fn tree_hash(nodes: &[Node]) -> Hash {
    let mut h = Sha256::new();
    for n in nodes {
        h.update(n.hash);
    }
    h.finalize().into()
}

fn inventory(base: &str, owner: u32) -> Result<Vec<Node>, ()> {
    let mut nodes = Vec::new();
    let mut buf = vec![0; 32768];
    walk(base, "", owner, &mut nodes, &mut buf, 0)?;
    Ok(nodes)
}

fn walk(
    base: &str,
    relative: &str,
    owner: u32,
    nodes: &mut Vec<Node>,
    buf: &mut [u8],
    depth: usize,
) -> Result<(), ()> {
    if depth > 16 || nodes.len() >= LIMIT {
        return Err(());
    }
    let path = format!("{base}{relative}");
    let stat = io::stat(path.as_bytes()).map_err(|_| ())?;
    if stat.uid != owner || !matches!(stat.file_type, FT_DIR | FT_FILE) {
        return Err(());
    }
    let mut h = Sha256::new();
    h.update([stat.file_type]);
    h.update(relative.as_bytes());
    h.update([0]);
    if stat.file_type == FT_FILE {
        let fd = io::open_with_flags(path.as_bytes(), crate::O_NOFOLLOW).map_err(|_| ())?;
        let result = (|| {
            let mut left = stat.size;
            loop {
                let n = io::read(fd, buf).map_err(|_| ())?;
                if n == 0 {
                    return (left == 0).then_some(()).ok_or(());
                }
                left = left.checked_sub(n as u64).ok_or(())?;
                h.update(&buf[..n]);
            }
        })();
        io::close(fd).map_err(|_| ())?;
        result?;
    }
    nodes.push(Node {
        relative: relative.into(),
        kind: stat.file_type,
        hash: h.finalize().into(),
    });
    if stat.file_type == FT_DIR {
        let mut entries = file_ops::read_directory(&path, LIMIT - nodes.len()).map_err(|_| ())?;
        entries.sort_unstable_by(|a, b| a.name_bytes().cmp(b.name_bytes()));
        for e in entries {
            let name = core::str::from_utf8(e.name_bytes()).map_err(|_| ())?;
            if !component(name) || !matches!(e.file_type, FT_DIR | FT_FILE) {
                return Err(());
            }
            walk(
                base,
                &format!("{relative}/{name}"),
                owner,
                nodes,
                buf,
                depth + 1,
            )?;
        }
    }
    Ok(())
}

fn absent(path: &str) -> bool {
    matches!(io::stat(path.as_bytes()), Err(Errno::NoEntry))
}

fn paths(active: &str) -> Result<(&str, String, String), u64> {
    let (root, name) = active.rsplit_once('/').ok_or(CHANGED)?;
    if !component(name) || name.starts_with('.') || !name.ends_with(".sunapp") {
        return Err(CHANGED);
    }
    Ok((
        root,
        format!("{root}/.retired-{name}"),
        format!("{root}/.retirement-{name}.log"),
    ))
}

fn record(active: &str, nodes: &[Node]) -> Vec<u8> {
    let mut log = Vec::new();
    log.extend_from_slice(&Sha256::digest(active.as_bytes()));
    for node in nodes {
        log.extend_from_slice(&node.hash);
    }
    let checksum = Sha256::digest(&log);
    log.extend_from_slice(&checksum);
    log
}

fn authorized_prefix(active: &str, nodes: &[Node], log: &[u8]) -> bool {
    log.len() >= 96
        && log.len() % 32 == 0
        && log.len() <= (LIMIT + 2) * 32
        && Sha256::digest(&log[..log.len() - 32])[..] == log[log.len() - 32..]
        && log[..log.len() - 32].starts_with(&record(active, nodes)[..32 * (nodes.len() + 1)])
}

/// A FAT crash can leave two directory names for one chain. Never unlink
/// either name in that case. Delete in reverse preorder so a restart sees
/// an exact prefix of the original path/type/content hashes.
pub fn recover(active: &str, owner: u32) -> Result<(), u64> {
    let (root, hidden, journal) = paths(active)?;
    if absent(&journal) && absent(&hidden) {
        return Ok(());
    }
    if !absent(active) || !directory(root, owner) {
        return Err(CHANGED);
    }
    let fd = io::open_with_flags(journal.as_bytes(), crate::O_NOFOLLOW).map_err(|_| CHANGED)?;
    let mut log = vec![0; (LIMIT + 2) * 32 + 1];
    let mut used = 0;
    let read: Result<(), u64> = (|| {
        while used < log.len() {
            let n = io::read(fd, &mut log[used..]).map_err(|_| CHANGED)?;
            if n == 0 {
                break;
            }
            used += n;
        }
        Ok(())
    })();
    io::close(fd).map_err(|_| CHANGED)?;
    read?;
    let nodes = if absent(&hidden) {
        Vec::new()
    } else {
        if !directory(&hidden, owner) {
            return Err(CHANGED);
        }
        inventory(&hidden, owner).map_err(|_| CHANGED)?
    };
    if !authorized_prefix(active, &nodes, &log[..used]) || !absent(active) {
        return Err(CHANGED);
    }
    io::dir_sync(root.as_bytes()).map_err(|_| SYNC_PENDING)?;
    for node in nodes.iter().rev() {
        let path = format!("{hidden}{}", node.relative);
        if node.kind == FT_DIR {
            io::rmdir(path.as_bytes())
        } else {
            io::unlink(path.as_bytes())
        }
        .map_err(|_| CLEANUP_PENDING)?;
    }
    io::dir_sync(root.as_bytes()).map_err(|_| SYNC_PENDING)?;
    io::unlink(journal.as_bytes()).map_err(|_| CLEANUP_PENDING)?;
    io::dir_sync(root.as_bytes()).map_err(|_| SYNC_PENDING)
}

impl Target {
    pub fn key(&self) -> u64 {
        wire::bundle_key(&format!("{}/", self.path))
    }
    pub fn retire(&self, check: impl FnOnce() -> Result<(), u64>) -> Result<(), u64> {
        let (root, hidden, journal) = paths(&self.path)?;
        if !absent(&hidden) {
            return Err(CHANGED);
        }
        let nodes = inventory(&self.path, self.owner).map_err(|_| CHANGED)?;
        if tree_hash(&nodes) != self.digest {
            return Err(CHANGED);
        }
        let log = record(&self.path, &nodes);
        let fd = io::open_with_flags_mode(
            journal.as_bytes(),
            crate::O_CREAT | crate::O_EXCL | crate::O_WRONLY,
            0o644,
        )
        .map_err(|_| CHANGED)?;
        let result = io::write_all(fd, &log).and_then(|_| io::file_sync(fd));
        let close = io::close(fd);
        let prepared = result
            .and(close)
            .and_then(|_| io::dir_sync(root.as_bytes()))
            .map_err(|_| CHANGED)
            .and_then(|_| check());
        if let Err(code) = prepared {
            let _ = io::unlink(journal.as_bytes());
            return Err(code);
        }
        io::rename_no_replace(self.path.as_bytes(), hidden.as_bytes()).map_err(|_| CHANGED)?;
        recover(&self.path, self.owner).map_err(|code| {
            if code == SYNC_PENDING {
                code
            } else {
                CLEANUP_PENDING
            }
        })
    }
}

#[cfg(not(test))]
mod io {
    pub use crate::{
        close, dir_sync, file_sync, open_with_flags, open_with_flags_mode, read, rename_no_replace,
        stat, unlink, write_all,
    };
    pub fn rmdir(path: &[u8]) -> Result<(), crate::Errno> {
        crate::with_native_path(path, crate::rmdir_v1)
    }
}
#[cfg(test)]
mod io {
    extern crate std;
    pub use crate::file_ops::tests::backend::*;
    use crate::{Errno, Fd};
    use std::{fs::File, mem::ManuallyDrop, os::fd::FromRawFd};
    std::thread_local! {
        pub static FAIL_SYNC: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    }
    pub fn open_with_flags(path: &[u8], flags: u64) -> Result<Fd, Errno> {
        assert_eq!(flags & !crate::O_WRONLY, crate::O_NOFOLLOW);
        if stat(path)?.file_type != crate::FT_FILE {
            return Err(Errno::Access);
        }
        open(path)
    }
    pub fn file_sync(fd: Fd) -> Result<(), Errno> {
        let file = ManuallyDrop::new(unsafe { File::from_raw_fd(fd.0 as i32) });
        file.sync_all().map_err(|_| Errno::Failed)
    }
    pub fn dir_sync(path: &[u8]) -> Result<(), Errno> {
        let fail = FAIL_SYNC.with(|remaining| {
            let count = remaining.get();
            remaining.set(count.saturating_sub(1));
            count == 1
        });
        if fail {
            return Err(Errno::Failed);
        }
        let fd = open(path)?;
        let result = file_sync(fd);
        close(fd)?;
        result
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::fs;
    #[test]
    fn runtime_lookup_is_bound_to_account_and_scoped_bundle() {
        let id = "org.sunlight.helios.git";
        let leaf = b"Git.sunapp";
        let path = "/home/user/Applications/Git.sunapp";
        let digest = Sha256::digest(format!("{id}\0{path}"));
        let key = scoped_key("/home/user", id, leaf, &digest).unwrap();
        assert_eq!(key, wire::bundle_key(&format!("{path}/Program/git")));
        assert_ne!(
            key,
            wire::bundle_key("/Applications/Git.sunapp/Program/git")
        );
        assert_ne!(key, wire::bundle_key("/bin/git"));
        assert_eq!(scoped_key("/home/other", id, leaf, &digest), None);
        assert_eq!(scoped_key("/home/user", "alias", leaf, &digest), None);
        assert_eq!(
            scoped_key("/home/user", id, b"../Git.sunapp", &digest),
            None
        );
    }
    fn fixture(case: &str) -> (String, Target) {
        let root = format!(
            "{}/sunapp-remove-{}-{case}",
            std::env::temp_dir().display(),
            std::process::id()
        );
        fs::create_dir(&root).unwrap();
        let path = format!("{root}/Git.sunapp");
        fs::create_dir_all(format!("{path}/Program")).unwrap();
        fs::write(format!("{path}/Program/git"), [7; 4096]).unwrap();
        fs::write(
            format!("{path}/Manifest.toml"),
            include_bytes!("../../Git.sunapp/Manifest.toml"),
        )
        .unwrap();
        fs::write(format!("{root}/project"), "keep").unwrap();
        let nodes = inventory(&path, 0).unwrap();
        (
            root,
            Target {
                digest: tree_hash(&nodes),
                path,
                identity: [0; 32],
                name: "Git".into(),
                version: "1".into(),
                owner: 0,
            },
        )
    }

    #[test]
    fn sync_failure_before_and_after_retirement_preserves_one_outcome() {
        for boundary in 1..=4 {
            let (root, target) = fixture(&format!("sync-{boundary}"));
            io::FAIL_SYNC.with(|n| n.set(boundary));
            let result = target.retire(|| Ok(()));
            if boundary == 1 {
                assert_eq!(result, Err(CHANGED));
                assert_eq!(
                    tree_hash(&inventory(&target.path, 0).unwrap()),
                    target.digest
                );
                target.retire(|| Ok(())).unwrap();
            } else {
                assert_eq!(result, Err(SYNC_PENDING));
                assert!(absent(&target.path));
                recover(&target.path, 0).unwrap();
            }
            assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
            assert_eq!(fs::read(format!("{root}/project")).unwrap(), b"keep");
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn journal_write_failure_does_not_reach_publication() {
        let (root, target) = fixture("write");
        io::FAIL_WRITE.with(|flag| flag.set(true));
        assert_eq!(
            target.retire(|| panic!("unexpected publication")),
            Err(CHANGED)
        );
        io::FAIL_WRITE.with(|flag| flag.set(false));
        assert_eq!(
            tree_hash(&inventory(&target.path, 0).unwrap()),
            target.digest
        );
        target.retire(|| Ok(())).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancellation_running_and_concurrent_removal_preserve_data() {
        let (root, target) = fixture("busy");
        assert_eq!(target.retire(|| Err(wire::BUSY)), Err(wire::BUSY));
        assert_eq!(
            target.retire(|| {
                assert_eq!(target.retire(|| Ok(())), Err(CHANGED));
                Err(1)
            }),
            Err(1)
        );
        assert!(fs::exists(&target.path).unwrap());
        target.retire(|| Ok(())).unwrap();
        assert!(!fs::exists(&target.path).unwrap());
        assert_eq!(fs::read(format!("{root}/project")).unwrap(), b"keep");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn recovery_checks_remaining_nodes_and_rejects_dual_names() {
        let (root, target) = fixture("recovery");
        let (_, hidden, journal) = paths(&target.path).unwrap();
        let log = record(&target.path, &inventory(&target.path, 0).unwrap());
        fs::write(&journal, log).unwrap();
        fs::create_dir(&hidden).unwrap();
        assert_eq!(recover(&target.path, 0), Err(CHANGED));
        fs::remove_dir(&hidden).unwrap();
        fs::rename(&target.path, &hidden).unwrap();
        fs::remove_file(format!("{hidden}/Program/git")).unwrap();
        fs::write(format!("{hidden}/foreign"), "keep").unwrap();
        assert_eq!(recover(&target.path, 0), Err(CHANGED));
        fs::remove_file(format!("{hidden}/foreign")).unwrap();
        recover(&target.path, 0).unwrap();
        recover(&target.path, 0).unwrap();
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn stale_catalog_target_cannot_remove_a_replacement_or_sibling() {
        let (root, target) = fixture("stale");
        let sibling = format!("{root}/Other.sunapp");
        fs::rename(&target.path, &sibling).unwrap();
        fs::create_dir(&target.path).unwrap();
        fs::write(format!("{}/Manifest.toml", target.path), "replacement").unwrap();
        assert_eq!(target.retire(|| panic!("stale target submitted")), Err(CHANGED));
        assert_eq!(tree_hash(&inventory(&sibling, 0).unwrap()), target.digest);
        assert_eq!(
            fs::read(format!("{}/Manifest.toml", target.path)).unwrap(),
            b"replacement"
        );
        assert_eq!(fs::read(format!("{root}/project")).unwrap(), b"keep");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn wrong_owner_links_and_replacements_fail_closed() {
        let (root, target) = fixture("owner");
        assert!(inventory(&target.path, 1001).is_err());
        let binary = format!("{}/Program/git", target.path);
        fs::write(&binary, [9; 4096]).unwrap();
        assert_eq!(target.retire(|| Ok(())), Err(CHANGED));
        fs::remove_file(&binary).unwrap();
        std::os::unix::fs::symlink(&root, &binary).unwrap();
        assert_eq!(target.retire(|| Ok(())), Err(CHANGED));
        assert_eq!(fs::read(format!("{root}/project")).unwrap(), b"keep");
        fs::remove_dir_all(root).unwrap();
    }
}
