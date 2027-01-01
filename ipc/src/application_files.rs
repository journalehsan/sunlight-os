//! Native scope of a measured application. Render independently on both
//! sides of the syscall boundary. No path supplied by a caller selects identity.
extern crate alloc;
use alloc::{format, string::String};

#[derive(Clone, Copy)]
pub struct Scope {
    pub uid: u32,
    pub package: [u64; 4],
    pub pid: u64,
}

impl Scope {
    pub fn root(self, temporary: bool) -> String {
        let [a, b, c, d] = self.package;
        let key = format!("{a:016x}{b:016x}{c:016x}{d:016x}");
        if temporary {
            format!("/tmp/app-{}-{:.32}-{}", self.uid, key, self.pid)
        } else {
            format!("/state/users/{}/{key}", self.uid)
        }
    }

    pub fn contains(self, path: &str) -> bool {
        let Some(tail) = path.strip_prefix(&self.root(path.starts_with("/tmp/"))) else {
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
    use super::*;
    #[test]
    fn exact_scope() {
        let app = Scope {
            uid: 1000,
            package: [4; 4],
            pid: 31,
        };
        for temp in [false, true] {
            let root = app.root(temp);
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
