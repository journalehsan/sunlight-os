#![no_std]
#![no_main]

extern crate alloc;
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
    Unsupported,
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
            Self::Unsupported => "managed Windows runtime unavailable",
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
    let len = read_file(path, &mut buf)?;
    loader::run(pe::parse(&buf[..len]).map_err(|error| match error {
        pe::Error::LoaderConflict => Failure::Base,
        _ => Failure::Parse,
    })?)
}

fn read_file(path: &str, buf: &mut [u8]) -> Result<usize, Failure> {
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
    Ok(len)
}

#[no_mangle]
pub unsafe extern "C" fn _start(argc: u64, argv: *const *const u8) -> ! {
    let mut args = [""; libc::MAX_ARGS];
    if argc < 2
        || argc as usize > args.len()
        || libc::crt0::collect_utf8_args(argc, argv, &mut args, libc::MAX_PATH) != argc as usize
        || args[1].is_empty()
        || args[1].len() >= libc::MAX_PATH
    {
        Failure::Usage.exit()
    }
    let result = match argc {
        2 => run(args[1]),
        _ if args[2] == "--prism" && argc >= 4 => inspect(args[1], args[3]),
        _ => Err(Failure::Usage),
    };
    match result {
        Ok(code) => libc::exit(code.into()),
        Err(error) => error.exit(),
    }
}

// A managed request is inspection-only until process confinement exists.
// Keep the original fixture path entirely separate.
fn inspect(path: &str, libraries: &str) -> Result<u8, Failure> {
    use compat_windows::{bridge, preflight::Image};
    let size = libc::stat(path.as_bytes()).map_err(|_| Failure::Open)?.size as usize;
    if size == 0 || size > 16 * 1024 * 1024 {
        return Err(Failure::Read);
    }
    let mut data = alloc::vec::Vec::new();
    data.try_reserve_exact(size + 1)
        .map_err(|_| Failure::Read)?;
    data.resize(size + 1, 0);
    let len = read_file(path, &mut data)?;
    if len != size {
        return Err(Failure::Read);
    }
    let log = |msg: &str| {
        let _ = libc::write_all(libc::STDERR, msg.as_bytes());
    };
    let error = |msg: &str| {
        log("Prism: ");
        log(msg);
        log("\n");
        Failure::Unsupported
    };
    let image = Image::parse(&data[..len]).map_err(error)?;
    let mut failure = None;
    image
        .imports(|module, symbol, _| {
            if failure.is_some() {
                return;
            }
            if !libraries
                .split(',')
                .any(|lib| module.eq_ignore_ascii_case(lib))
            {
                failure = Some(alloc::format!("undeclared module {module}"));
            } else if let Err(reason) = bridge::resolve(module, symbol) {
                failure = Some(alloc::format!("{reason:?}: {module}!{symbol:?}"));
            }
        })
        .map_err(error)?;
    Err(error(failure.as_deref().unwrap_or(
        "managed PE execution requires process confinement",
    )))
}
