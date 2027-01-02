//! Native scope of a measured application. Render independently on both
//! sides of the syscall boundary. No path supplied by a caller selects identity.
use core::fmt::{self, Write};

// Longest root: "/state/users/" + u32 + "/" + four 16-digit words.
// Keep the shared IPC crate linkable in services without a global allocator.
struct Buffer {
    bytes: [u8; 88],
    len: usize,
}

impl Write for Buffer {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let dest = self.bytes[self.len..]
            .get_mut(..value.len())
            .ok_or(fmt::Error)?;
        dest.copy_from_slice(value.as_bytes());
        self.len += value.len();
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub struct Scope {
    pub uid: u32,
    pub package: [u64; 4],
    pub pid: u64,
}

impl Scope {
    pub fn write_root(self, out: &mut impl Write, temporary: bool) -> fmt::Result {
        let [a, b, c, d] = self.package;
        if temporary {
            write!(out, "/tmp/app-{}-{a:016x}{b:016x}-{}", self.uid, self.pid)
        } else {
            write!(
                out,
                "/state/users/{}/{a:016x}{b:016x}{c:016x}{d:016x}",
                self.uid
            )
        }
    }

    pub fn contains(self, path: &str) -> bool {
        let mut buf = Buffer {
            bytes: [0; 88],
            len: 0,
        };
        if self
            .write_root(&mut buf, path.starts_with("/tmp/"))
            .is_err()
        {
            return false;
        }
        let Ok(root) = core::str::from_utf8(&buf.bytes[..buf.len]) else {
            return false;
        };
        let Some(tail) = path.strip_prefix(root) else {
            return false;
        };
        tail.is_empty()
            || tail.strip_prefix('/').is_some_and(|rest| {
                rest.split('/').all(|part| {
                    !part.is_empty()
                        && part.len() <= 63
                        && !part.ends_with([' ', '.'])
                        && !part
                            .chars()
                            .any(|c| c.is_control() || r#"\:*?"<>|"#.contains(c))
                })
            })
    }
}

#[cfg(test)]
mod tests {
    extern crate alloc;
    use super::*;
    use alloc::{format, string::String};

    #[test]
    fn maximal_identity_fits_without_truncation() {
        let scope = Scope {
            uid: u32::MAX,
            package: [u64::MAX; 4],
            pid: u64::MAX,
        };
        for path in [
            format!("/state/users/4294967295/{}", "f".repeat(64)),
            format!(
                "/tmp/app-4294967295-{}-18446744073709551615",
                "f".repeat(32)
            ),
        ] {
            assert!(scope.contains(&path));
            assert!(!scope.contains(&path[..path.len() - 1]));
        }
    }
    #[test]
    fn exact_scope() {
        let app = Scope {
            uid: 1000,
            package: [4; 4],
            pid: 31,
        };
        for temp in [false, true] {
            let mut root = String::new();
            app.write_root(&mut root, temp).unwrap();
            let name = format!("{root}/Data/文.bin");
            assert!(app.contains(&name));
            assert!(!Scope { uid: 1, ..app }.contains(&name));
            assert!(!Scope {
                package: [5; 4],
                ..app
            }
            .contains(&name));
            assert_eq!(Scope { pid: 32, ..app }.contains(&name), !temp);
            for tail in [
                "2/file", "/../file", "/./file", "//file", "/file.", "/file ", "/a\\b", "/a:b",
            ] {
                assert!(!app.contains(&format!("{root}{tail}")));
            }
        }
    }
}
