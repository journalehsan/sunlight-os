//! Byte-preserving `cat` behavior for the native libc utility.

use sunlight_libc::{Errno, Fd, STDERR, STDIN, STDOUT};

const BUFFER_SIZE: usize = 4096;

/// The small filesystem/output seam keeps command behavior testable without
/// linking target-only syscall instructions into host tests.
pub trait Io {
    fn open(&mut self, path: &[u8]) -> Result<Fd, Errno>;
    fn read(&mut self, fd: Fd, buf: &mut [u8]) -> Result<usize, Errno>;
    fn close(&mut self, fd: Fd) -> Result<(), Errno>;
    fn write_stdout(&mut self, bytes: &[u8]) -> Result<(), Errno>;
    fn write_stderr(&mut self, bytes: &[u8]) -> Result<(), Errno>;
    fn stdin_is_terminal(&self) -> bool;
}

pub fn run(args: &[&[u8]], io: &mut impl Io) -> i32 {
    let operands: &[&[u8]] = if args.is_empty() { &[b"-"] } else { args };
    let mut buf = [0; BUFFER_SIZE];
    for &path in operands {
        let stdin = path == b"-";
        let fd = if stdin {
            STDIN
        } else {
            match io.open(path) {
                Ok(fd) => fd,
                Err(_) => {
                    report_stderr(io, b"cat: cannot open ", path);
                    return 1;
                }
            }
        };
        let terminal = stdin && io.stdin_is_terminal();
        let result = copy(io, fd, terminal, &mut buf);
        let close_failed = !stdin && io.close(fd).is_err();
        if let Err(message) = result {
            report_stderr(io, message, path);
            return 1;
        }
        if close_failed {
            report_stderr(io, b"cat: close error on ", path);
            return 1;
        }
    }
    0
}

fn copy(io: &mut impl Io, fd: Fd, terminal: bool, buf: &mut [u8]) -> Result<(), &'static [u8]> {
    loop {
        let bytes = match io.read(fd, buf) {
            Ok(0) => return Ok(()),
            Ok(count) if count <= buf.len() => &buf[..count],
            _ => return Err(b"cat: read error on "),
        };
        let end = if terminal {
            bytes
                .iter()
                .position(|&byte| byte == 4)
                .unwrap_or(bytes.len())
        } else {
            bytes.len()
        };
        if end != 0 && io.write_stdout(&bytes[..end]).is_err() {
            return Err(b"cat: write error copying ");
        }
        if end < bytes.len() {
            return Ok(());
        }
    }
}

fn report_stderr(io: &mut impl Io, prefix: &[u8], path: &[u8]) {
    let _ = io.write_stderr(prefix);
    let _ = io.write_stderr(path);
    let _ = io.write_stderr(b"\n");
}

/// Remove argv[0] from the raw native argument vector.
pub fn user_args<'a>(argv: &'a [&'a [u8]]) -> &'a [&'a [u8]] {
    argv.get(1..).unwrap_or(&[])
}

pub struct NativeIo;

fn write_stream(fd: Fd, mut bytes: &[u8]) -> Result<(), Errno> {
    while !bytes.is_empty() {
        let count = sunlight_libc::write(fd, bytes)?;
        if count == 0 {
            return Err(Errno::Failed);
        }
        bytes = &bytes[count..];
    }
    Ok(())
}

impl Io for NativeIo {
    fn open(&mut self, path: &[u8]) -> Result<Fd, Errno> {
        sunlight_libc::open(path)
    }

    fn read(&mut self, fd: Fd, buf: &mut [u8]) -> Result<usize, Errno> {
        sunlight_libc::read(fd, buf)
    }

    fn close(&mut self, fd: Fd) -> Result<(), Errno> {
        sunlight_libc::close(fd)
    }

    fn write_stdout(&mut self, bytes: &[u8]) -> Result<(), Errno> {
        write_stream(STDOUT, bytes)
    }

    fn write_stderr(&mut self, bytes: &[u8]) -> Result<(), Errno> {
        write_stream(STDERR, bytes)
    }

    fn stdin_is_terminal(&self) -> bool {
        unsafe { sunlight_libc::fd::isatty(STDIN.0 as i32) != 0 }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::vec::Vec;

    static ONE_BYTE: [u8; 1] = [b'a'];
    static BELOW_BUFFER: [u8; 4095] = [b'b'; 4095];
    static EXACT_BUFFER: [u8; 4096] = [b'c'; 4096];
    static ONE_OVER_BUFFER: [u8; 4097] = [b'd'; 4097];
    static SEVERAL_BUFFERS: [u8; 12289] = [b'e'; 12289];

    struct Mock {
        files: Vec<(&'static [u8], &'static [u8])>,
        output: Vec<u8>,
        errors: Vec<u8>,
        opens: usize,
        closes: usize,
        reads: usize,
        terminal: bool,
        fail_write: bool,
        fail_read: bool,
        offsets: Vec<usize>,
    }

    impl Mock {
        fn new(files: Vec<(&'static [u8], &'static [u8])>) -> Self {
            let file_count = files.len();
            Self {
                files,
                output: Vec::new(),
                errors: Vec::new(),
                opens: 0,
                closes: 0,
                reads: 0,
                terminal: false,
                fail_write: false,
                fail_read: false,
                offsets: std::vec![0; file_count],
            }
        }
    }

    impl Io for Mock {
        fn open(&mut self, path: &[u8]) -> Result<Fd, Errno> {
            self.opens += 1;
            let Some(idx) = self.files.iter().position(|(name, _)| *name == path) else {
                return Err(Errno::NoEntry);
            };
            self.offsets[idx] = 0;
            Ok(Fd(idx as u32 + 3))
        }

        fn read(&mut self, fd: Fd, buf: &mut [u8]) -> Result<usize, Errno> {
            self.reads += 1;
            if self.fail_read {
                return Err(Errno::Failed);
            }
            let index = if fd == STDIN { 0 } else { (fd.0 - 3) as usize };
            let data = self.files[index].1;
            let offset = self.offsets[index];
            if offset >= data.len() {
                return Ok(0);
            }
            let n = (data.len() - offset).min(buf.len()).min(137);
            buf[..n].copy_from_slice(&data[offset..offset + n]);
            self.offsets[index] += n;
            Ok(n)
        }

        fn close(&mut self, _fd: Fd) -> Result<(), Errno> {
            self.closes += 1;
            Ok(())
        }

        fn write_stdout(&mut self, bytes: &[u8]) -> Result<(), Errno> {
            if !self.fail_write {
                self.output.extend_from_slice(bytes);
            }
            if self.fail_write {
                Err(Errno::Failed)
            } else {
                Ok(())
            }
        }

        fn write_stderr(&mut self, bytes: &[u8]) -> Result<(), Errno> {
            self.errors.extend_from_slice(bytes);
            Ok(())
        }

        fn stdin_is_terminal(&self) -> bool {
            self.terminal
        }
    }

    #[test]
    fn implicit_stdin_preserves_control_bytes() {
        let mut mock = Mock::new(std::vec![(b"-", b"\0\x04\xff")]);
        assert_eq!(run(&[], &mut mock), 0);
        assert_eq!(mock.output, b"\0\x04\xff");
        assert_eq!((mock.opens, mock.closes), (0, 0));
    }

    #[test]
    fn mixed_operands_share_stdin_offset() {
        let mut mock = Mock::new(std::vec![(b"-", b"B"), (b"x", b"A"), (b"y", b"C")]);
        assert_eq!(run(&[b"x", b"-", b"y", b"-"], &mut mock), 0);
        assert_eq!(mock.output, b"ABC");
        assert_eq!((mock.opens, mock.closes), (2, 2));
    }

    #[test]
    fn terminal_eof_keeps_prefix_and_file_bytes() {
        let mut mock = Mock::new(std::vec![(b"-", b"abc\x04"), (b"x", b"\x04")]);
        mock.terminal = true;
        assert_eq!(run(&[b"-", b"x"], &mut mock), 0);
        assert_eq!(mock.output, b"abc\x04");
    }

    #[test]
    fn streams_multiple_raw_files_without_adding_newlines() {
        let mut mock = Mock::new(std::vec![(b"a", b"A\0"), (b"b", b"B")]);
        assert_eq!(run(&[b"a", b"b", b"a"], &mut mock), 0);
        assert_eq!(mock.output, b"A\0BA\0".to_vec());
        assert_eq!(mock.closes, 3);
    }

    #[test]
    fn streams_files_larger_than_the_fixed_buffer() {
        let mut mock = Mock::new(std::vec![(b"large", &ONE_OVER_BUFFER)]);
        assert_eq!(run(&[b"large"], &mut mock), 0);
        assert_eq!(mock.output.len(), ONE_OVER_BUFFER.len());
        assert_eq!(mock.output.as_slice(), ONE_OVER_BUFFER);
        assert_eq!(mock.closes, 1);
    }

    #[test]
    fn preserves_empty_single_and_exact_boundary_sizes() {
        let cases = [
            (b"empty".as_slice(), b"".as_slice()),
            (b"one".as_slice(), ONE_BYTE.as_slice()),
            (b"below".as_slice(), BELOW_BUFFER.as_slice()),
            (b"exact".as_slice(), EXACT_BUFFER.as_slice()),
            (b"several".as_slice(), SEVERAL_BUFFERS.as_slice()),
        ];

        for (name, data) in cases {
            let mut mock = Mock::new(std::vec![(name, data)]);
            assert_eq!(run(&[name], &mut mock), 0);
            assert_eq!(mock.output.as_slice(), data);
            assert_eq!(mock.closes, 1);
        }
    }

    #[test]
    fn missing_file_stops_before_later_files() {
        let mut mock = Mock::new(std::vec![(b"ok", b"ok")]);
        assert_eq!(run(&[b"ok", b"missing"], &mut mock), 1);
        assert_eq!(mock.opens, 2);
        assert_eq!(mock.closes, 1);
        assert_eq!(mock.output, b"ok".to_vec());
        assert_eq!(mock.errors, b"cat: cannot open missing\n".to_vec());
    }

    #[test]
    fn read_failure_closes_the_file() {
        let mut mock = Mock::new(std::vec![(b"x", b"x")]);
        mock.fail_read = true;
        assert_eq!(run(&[b"x"], &mut mock), 1);
        assert_eq!(mock.closes, 1);
        assert_eq!(mock.output, b"".to_vec());
        assert_eq!(mock.errors, b"cat: read error on x\n".to_vec());
    }

    #[test]
    fn stdout_failure_stops_and_closes_input() {
        let mut mock = Mock::new(std::vec![(b"x", b"x")]);
        mock.fail_write = true;
        assert_eq!(run(&[b"x", b"x"], &mut mock), 1);
        assert_eq!(mock.closes, 1);
        assert_eq!(mock.errors, b"cat: write error copying x\n");
    }
}
