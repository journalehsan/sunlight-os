#![no_std]
#![no_main]

extern crate alloc;
mod loader;
#[cfg(feature = "process-fixtures")]
mod managed;
#[cfg(feature = "process-fixtures")]
mod managed_files;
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
        let end = buf.len().min(len + 65536);
        match libc::read(fd, &mut buf[len..end]) {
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
    #[cfg(feature = "process-fixtures")]
    if argc >= 4 && args[1] == "--measured-worker" {
        match managed::worker(&args[..argc as usize]) {
            Err(error) => error.exit(),
            Ok(never) => match never {},
        }
    }
    #[cfg(feature = "process-fixtures")]
    if argc >= 4 && args[2] == "--prism" && args[3] == "kernel32.dll" {
        match loader::compute(args[0], args[1], &args[4..argc as usize]) {
            Err(error) => error.exit(),
            Ok(never) => match never {},
        }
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
    let size = libc::stat(path.as_bytes()).map_err(|_| Failure::Open)?.size as usize;
    if size == 0 || size > 16 * 1024 * 1024 {
        return Err(Failure::Read);
    }
    use libc::mman::*;
    // The guest file may exceed the loader heap. Keep scratch bytes NX.
    let capacity = size + 1;
    let ptr = mmap(
        core::ptr::null_mut(),
        capacity,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        -1,
        0,
    )
    .map_err(|_| Failure::Read)?;
    // The private mapping stays live for this call and no borrow escapes.
    let result = inspect_bytes(path, libraries, unsafe {
        core::slice::from_raw_parts_mut(ptr, capacity)
    });
    munmap(ptr, capacity).map_err(|_| Failure::Unmap)?;
    result
}

fn inspect_bytes(path: &str, libraries: &str, data: &mut [u8]) -> Result<u8, Failure> {
    use compat_windows::preflight::Image;
    let len = read_file(path, data)?;
    if len + 1 != data.len() {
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
    match compat_windows::bridge::check_managed(&image, libraries) {
        Err(reason) => Err(error(&reason)),
        Ok(never) => match never {},
    }
}
