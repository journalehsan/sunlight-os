use crate::ls::{safe_name, Options};
use core::fmt::{self, Write};
use sunlight_libc::{self as libc, Errno, FT_DIR};
use sunlight_tui::{
    file_style::{Kind, Marks},
    glyphs::Glyph,
    icons::IconMode,
    output::{self, Output},
    theme::Role,
};

const LEVELS: usize = 32;

struct Tree<Read, Out, Diagnostic> {
    read: Read,
    out: Out,
    diagnostic: Diagnostic,
    output: Output,
    marks: Marks,
    unicode: bool,
    hidden: bool,
    dirs_only: bool,
    limit: usize,
    more: [bool; LEVELS],
    dirs: usize,
    files: usize,
    failed: bool,
}

impl<Read, Out, Diagnostic> Tree<Read, Out, Diagnostic>
where
    Read: FnMut(&[u8], usize, &mut [u8]) -> Result<usize, Errno>,
    Out: Write,
    Diagnostic: Write,
{
    fn error(&mut self, path: &[u8], reason: &str) -> fmt::Result {
        self.failed = true;
        writeln!(
            self.diagnostic,
            "tree: {}: {reason}",
            safe_name(core::str::from_utf8(path).map_err(|_| fmt::Error)?)
        )
    }

    fn child(
        &mut self,
        path: &mut [u8],
        len: usize,
        depth: usize,
        name: &str,
        dir: bool,
        more: bool,
    ) -> fmt::Result {
        self.more[depth] = more;
        for &stem in &self.more[..depth] {
            if stem {
                write!(
                    self.out,
                    "{}",
                    self.output
                        .style(Role::Muted, Glyph::TreeStem.get(self.unicode))
                )?;
            } else {
                self.out.write_str("    ")?;
            }
        }
        let branch = if more {
            Glyph::TreeFork
        } else {
            Glyph::TreeEnd
        };
        write!(
            self.out,
            "{}",
            self.output.style(Role::Muted, branch.get(self.unicode))
        )?;
        let kind = if dir {
            self.dirs += 1;
            Kind::Directory
        } else {
            self.files += 1;
            Kind::File
        };
        self.marks
            .label(self.output, kind, name, safe_name(name), &mut self.out)?;
        writeln!(self.out)?;
        if dir && depth + 1 < self.limit {
            let start = len + usize::from(!path[..len].ends_with(b"/"));
            let end = start + name.len();
            if end >= path.len() {
                return self.error(&path[..len], "child path too long");
            }
            if start > len {
                path[len] = b'/';
            }
            path[start..end].copy_from_slice(name.as_bytes());
            self.walk(path, end, depth + 1)?;
        }
        Ok(())
    }

    fn walk(&mut self, path: &mut [u8], len: usize, depth: usize) -> fmt::Result {
        let mut page = [0; libc::DIRECTORY_PAGE_BYTES];
        let mut pending = [0; libc::NATIVE_NAME_MAX];
        let (mut used, mut directory, mut offset) = (0, false, 0usize);
        let problem = 'pages: loop {
            let size = match (self.read)(&path[..len], offset, &mut page) {
                Ok(0) => break None,
                Ok(size) if size <= page.len() => size,
                _ => break Some("cannot read directory"),
            };
            for row in libc::directory_v1_records(&page[..size]) {
                let Some(row) = row else {
                    break 'pages Some("invalid directory record");
                };
                offset = offset.checked_add(1).ok_or(fmt::Error)?;
                if matches!(row.name, b"." | b"..")
                    || (!self.hidden && row.name.starts_with(b"."))
                    || (self.dirs_only && row.kind != FT_DIR)
                {
                    continue;
                }
                if used != 0 {
                    self.child(
                        path,
                        len,
                        depth,
                        core::str::from_utf8(&pending[..used]).map_err(|_| fmt::Error)?,
                        directory,
                        true,
                    )?;
                }
                used = row.name.len();
                pending[..used].copy_from_slice(row.name);
                directory = row.kind == FT_DIR;
            }
        };
        if used != 0 {
            self.child(
                path,
                len,
                depth,
                core::str::from_utf8(&pending[..used]).map_err(|_| fmt::Error)?,
                directory,
                false,
            )?;
        }
        if let Some(reason) = problem {
            self.error(&path[..len], reason)?;
        }
        Ok(())
    }

    fn print(&mut self, root: &str) -> fmt::Result {
        let mut path = [0; libc::NATIVE_PATH_MAX];
        if root.len() >= path.len() {
            return self.error(root.as_bytes(), "path too long");
        }
        path[..root.len()].copy_from_slice(root.as_bytes());
        self.marks.label(
            self.output,
            Kind::Directory,
            root,
            safe_name(root),
            &mut self.out,
        )?;
        writeln!(self.out)?;
        self.walk(&mut path, root.len(), 0)?;
        write!(
            self.out,
            "\n{} director{}",
            self.dirs,
            if self.dirs == 1 { "y" } else { "ies" }
        )?;
        if !self.dirs_only {
            write!(
                self.out,
                ", {} file{}",
                self.files,
                if self.files == 1 { "" } else { "s" }
            )?;
        }
        writeln!(self.out)
    }
}

pub fn run(args: &[&str]) -> i32 {
    let mut stderr = output::writer::<256>(2);
    let mut stdout = output::writer::<1024>(1);
    let (options, _) = Options::parse(args);
    let mut limit = LEVELS;
    let mut root = ".";
    let mut iter = args.iter().copied();
    let mut hidden = false;
    let mut dirs_only = false;
    let mut icons = IconMode::Auto;
    while let Some(arg) = iter.next() {
        if arg == "-L" {
            let Some(level) = iter
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|n| (1..=LEVELS).contains(n))
            else {
                let _ = writeln!(stderr, "tree: -L requires 1..={LEVELS}");
                let _ = stderr.flush();
                return 1;
            };
            limit = level;
        } else if let Some(mode) = IconMode::parse(arg) {
            icons = mode;
        } else if arg.starts_with("--") {
            continue;
        } else if arg.starts_with('-') {
            hidden |= arg.contains('a');
            dirs_only |= arg.contains('d');
        } else {
            root = arg;
        }
    }
    let output = Output::detect(1, options.color);
    let term = libc::env::getenv(b"TERM");
    let profile = libc::env::getenv(b"SUNLIGHT_SYMBOLS");
    let marks = Marks::resolve(
        if options.plain {
            IconMode::Never
        } else {
            icons
        },
        output.terminal,
        term,
        profile,
    );
    let mut tree = Tree {
        read: |path: &[u8], offset, page: &mut [u8]| {
            libc::with_native_path(path, |path| libc::read_dir_v1(path, offset, page))
        },
        out: &mut stdout,
        diagnostic: &mut stderr,
        output,
        marks,
        unicode: output.terminal
            && !options.plain
            && term != Some("dumb")
            && profile == Some("material-v1"),
        hidden,
        dirs_only,
        limit,
        more: [false; LEVELS],
        dirs: 0,
        files: 0,
        failed: false,
    };
    let failed = tree.print(root).is_err() || tree.failed;
    let flushed = stdout.flush().and_then(|_| stderr.flush());
    i32::from(failed || flushed.is_err())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::String;
    use sunlight_tui::output::{ColorMode, Depth};

    #[test]
    fn lookahead_crosses_pages_and_preserves_parent_after_failure() {
        let read = |path: &[u8], offset: usize, page: &mut [u8]| {
            let (name, kind) = match (path, offset) {
                (b".", 0) => ("..", FT_DIR),
                (b".", 1) => ("a", FT_DIR),
                (b"./a", 0) => ("界", libc::FT_FILE),
                (b"./a", 1) => return Err(Errno::Access),
                (b".", 2) => ("z", libc::FT_FILE),
                (b".", 3) => (".x", FT_DIR),
                (b".", 4) => return Ok(0),
                _ => panic!("unexpected traversal"),
            };
            page[..24].fill(0);
            page[8] = 24;
            page[10] = kind;
            page[11] = name.len() as u8;
            page[16..16 + name.len()].copy_from_slice(name.as_bytes());
            Ok(24)
        };
        let mut tree = Tree {
            read,
            out: String::new(),
            diagnostic: String::new(),
            output: Output::resolve(ColorMode::Never, true, 80, Depth::Plain, false),
            marks: Marks::resolve(IconMode::Never, true, None, None),
            unicode: true,
            hidden: false,
            dirs_only: false,
            limit: LEVELS,
            more: [false; LEVELS],
            dirs: 0,
            files: 0,
            failed: false,
        };
        tree.print(".").unwrap();
        assert!(tree.failed);
        assert_eq!(tree.diagnostic, "tree: ./a: cannot read directory\n");
        assert_eq!(
            tree.out,
            ".\n├── a\n│   └── 界\n└── z\n\n1 directory, 2 files\n"
        );
    }
}
