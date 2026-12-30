use super::*;
use broker::{Broker, Operation::*, Request};
use std::{fs, os::unix::fs::symlink, path::PathBuf};
use WriteMode::*;

struct Tree(PathBuf);
impl Tree {
    fn new() -> Self {
        let p = PathBuf::from(platform::session_root().unwrap());
        for name in ["one", "two"] {
            fs::create_dir(p.join(name)).unwrap();
            fs::write(p.join(name).join("file"), name).unwrap();
        }
        Self(p)
    }
    fn grant(&self, name: &str, access: DriveAccess) -> Broker {
        Broker::grant(name, self.0.join(name).to_str().unwrap(), access).unwrap()
    }
    fn intact(&self) {
        for name in ["one", "two"] {
            assert_eq!(
                fs::read(self.0.join(name).join("file")).unwrap(),
                name.as_bytes()
            );
        }
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn scoped_round_trip() {
    let tree = Tree::new();
    let b = tree.grant("one", DriveAccess::ReadWrite);
    let h = b.handle();
    let call = |path, op| b.dispatch(&h, Request { path, op });
    call("new", Write(b"a", Create)).unwrap();
    call("new", Write(b"b", Replace)).unwrap();
    call("new", Rename("moved", false)).unwrap();
    let mut bytes = Vec::new();
    call("moved", Read(&mut bytes)).unwrap();
    assert_eq!(bytes, b"b");
    call("moved", Remove(false)).unwrap();
    assert!(!tree.0.join("one/moved").exists());
    tree.intact();
}

#[test]
fn outside_and_links() {
    let tree = Tree::new();
    symlink("../two", tree.0.join("one/link")).unwrap();
    symlink("../two/file", tree.0.join("one/leaf")).unwrap();
    let b = tree.grant("one", DriveAccess::ReadWrite);
    let h = b.handle();
    for path in [
        "../two/file",
        "/two/file",
        "link/file",
        "leaf",
        "dir/../../two/file",
    ] {
        let mut bytes = Vec::new();
        for op in [
            Read(&mut bytes),
            Write(b"x", Replace),
            Write(b"x", Create),
            Rename("other", true),
            Remove(true),
            Mkdir,
        ] {
            assert!(matches!(
                b.dispatch(&h, Request { path, op }),
                Err(Failure::Denied)
            ));
        }
        assert!(bytes.is_empty());
        assert!(matches!(
            b.dispatch(
                &h,
                Request {
                    path: "file",
                    op: Rename(path, true)
                }
            ),
            Err(Failure::Denied)
        ));
    }
    tree.intact();
}

#[test]
fn readonly_before_resolution() {
    let tree = Tree::new();
    let b = tree.grant("one", DriveAccess::ReadOnly);
    let h = b.handle();
    for op in [
        Write(b"x", Replace),
        Write(b"x", Append),
        Write(b"x", Create),
        Rename("dest", true),
        Remove(true),
        Mkdir,
    ] {
        assert!(matches!(
            b.dispatch(
                &h,
                Request {
                    path: "missing/file",
                    op
                }
            ),
            Err(Failure::ReadOnly)
        ));
    }
    tree.intact();
}

#[test]
fn invalid_handoffs_never_write() {
    let tree = Tree::new();
    let b = tree.grant("one", DriveAccess::ReadWrite);
    let other = tree.grant("two", DriveAccess::ReadWrite);
    let h = b.handle();
    let write = || Request {
        path: "file",
        op: Write(b"bad", Replace),
    };
    assert!(matches!(
        Namespace::connect(None, "one", Some(h.clone())),
        Err(Failure::Unavailable)
    ));
    assert!(matches!(
        Namespace::connect(Some(&b), "unknown", Some(h.clone())),
        Err(Failure::UnknownBundle)
    ));
    assert!(matches!(
        Namespace::connect(Some(&b), "one", None),
        Err(Failure::Malformed)
    ));
    assert!(matches!(other.dispatch(&h, write()), Err(Failure::Stale)));
    let ns = Namespace::connect(Some(&b), "one", Some(h.clone())).unwrap();
    b.close();
    assert!(matches!(
        ns.write("/file", b"bad", Replace),
        Err(Failure::Stale)
    ));
    assert!(matches!(
        tree.grant("one", DriveAccess::ReadWrite)
            .dispatch(&h, write()),
        Err(Failure::Stale)
    ));
    tree.intact();
}
