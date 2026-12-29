#![no_std]
#![no_main]

mod loader;
mod trampoline;
use compat_windows::{fixture, pe};
use sunlight_libc as libc;

#[repr(u8)]
enum Failure {
    Usage = 64,
    Open,
    Read,
    Close,
    Parse,
    Stack,
    Base,
    Protect,
    Spawn,
    Wait,
    Unmap,
    Panic,
}

impl Failure {
    fn exit(self) -> ! {
        let message = match self {
            Self::Usage => "expected a PE path",
            Self::Open => "cannot open PE",
            Self::Read => "cannot read PE or file too large",
            Self::Close => "cannot close PE",
            Self::Parse => "invalid or unsupported Phase 1a PE",
            Self::Stack => "stack mmap failed",
            Self::Base => "ImageBase unavailable (collision or mmap failure), relocation disabled",
            Self::Protect => "mprotect failed",
            Self::Spawn => "ThreadSpawn failed",
            Self::Wait => "WaitPid failed",
            Self::Unmap => "munmap failed",
            Self::Panic => "loader panic",
        };
        for part in ["windows-loader: ", message, "\n"] {
            if libc::write_all(libc::STDERR, part.as_bytes()).is_err() {
                libc::exit(76)
            }
        }
        libc::exit(self as u64)
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    Failure::Panic.exit()
}

fn run(path: &str) -> Result<u8, Failure> {
    let mut buf = [0; fixture::SIZE + 1];
    let fd = libc::open_with_flags(path.as_bytes(), libc::O_NOFOLLOW).map_err(|_| Failure::Open)?;
    let mut len = 0;
    let result = loop {
        match libc::read(fd, &mut buf[len..]) {
            Ok(0) => break Ok(()),
            Ok(n) if n < buf.len() - len => len += n,
            _ => break Err(Failure::Read),
        }
    };
    libc::close(fd).map_err(|_| Failure::Close)?;
    result?;
    loader::run(pe::parse(&buf[..len]).map_err(|error| match error {
        pe::Error::LoaderConflict => Failure::Base,
        _ => Failure::Parse,
    })?)
}

#[no_mangle]
pub unsafe extern "C" fn _start(argc: u64, argv: *const *const u8) -> ! {
    let mut args = [""; 2];
    if argc != 2
        || libc::crt0::collect_utf8_args(argc, argv, &mut args, libc::MAX_PATH) != 2
        || args[1].is_empty()
        || args[1].len() >= libc::MAX_PATH
    {
        Failure::Usage.exit()
    }
    match run(args[1]) {
        Ok(code) => libc::exit(code.into()),
        Err(error) => error.exit(),
    }
}
