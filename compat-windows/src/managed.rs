//! Measured initializer and post-seal Win64 fixture callback.
use crate::Failure;
use compat_windows::{
    private::*,
    registry::{Error, Hive, Value},
};
use sunlight_ipc::{self as ipc, CapabilityToken, IpcMsg};
use sunlight_libc::{self as libc, sys};

struct Instance<'a> {
    kv: CapabilityToken,
    package: [u64; 4],
    cwd: &'a str,
    args: &'a [&'a str],
}

type Outcome = Result<core::convert::Infallible, Failure>;

pub fn handoff(elf: &str, index: usize, [a, b, c, d]: [u64; 4], args: &[&str]) -> Outcome {
    let kv = ipc::nameserver_lookup("sunlight-kv").ok_or(Failure::Open)?;
    let seal = ipc::SunlightSyscall::SealComputation as u64;
    let slot = alloc::format!("{index}");
    let token = alloc::format!("{}", kv.0);
    let mut argv = alloc::vec![
        elf.as_bytes(),
        b"--measured-worker",
        slot.as_bytes(),
        token.as_bytes()
    ];
    argv.extend(args.iter().map(|arg| arg.as_bytes()));
    let pid = libc::getpid();
    if unsafe { sys::syscall6(seal, a, b, c, d, index as u64, kv.0) } != pid {
        return Err(Failure::Unsupported);
    }
    // Only exec, yield and exit remain. A busy staging window can reject
    // acquisition. Each retry starts a fresh authenticated native exec.
    for _ in 0..32 {
        let _ = libc::exec(elf.as_bytes(), &argv);
        ipc::process_yield();
    }
    libc::exit(77)
}

pub fn worker(argv: &[&str]) -> Outcome {
    use sunlight_libc::mman::*;
    let index: usize = argv[2].parse().map_err(|_| Failure::Usage)?;
    let kv = CapabilityToken(argv[3].parse().map_err(|_| Failure::Usage)?);
    let args = &argv[4..];
    let package = compat_windows::computation::PACKAGES
        .get(index)
        .filter(|p| p.managed())
        .ok_or(Failure::Unsupported)?;
    // The initializer compared every input byte against this exact image.
    // Reconstruct from the remeasured ELF, never reopen a mutable PE.
    let image = package.image();
    let [a, b, c, d] = package
        .verify(package.manifest, &image)
        .ok_or(Failure::Parse)?;
    let entry = 0x140001000usize;
    let raw = unsafe {
        sys::syscall6(
            sys::SYS_MMAP,
            entry as u64,
            4096,
            (PROT_READ | PROT_WRITE) as u64,
            (MAP_PRIVATE | MAP_ANONYMOUS) as u64 | 0x100000,
            u64::MAX,
            0,
        )
    };
    if raw != entry as u64 {
        return Err(Failure::Base);
    }
    unsafe { core::ptr::copy_nonoverlapping(image[512..].as_ptr(), entry as *mut u8, 21) };
    crate::loader::protect(entry, PROT_READ | PROT_EXEC)?;
    let mut cwd = [0; libc::MAX_PATH];
    let n = libc::getcwd(&mut cwd).map_err(|_| Failure::Open)?;
    let instance = Instance {
        kv,
        package: [a, b, c, d],
        cwd: core::str::from_utf8(&cwd[..n]).map_err(|_| Failure::Parse)?,
        args,
    };
    let pid = libc::getpid();
    let seal = ipc::SunlightSyscall::SealComputation as u64;
    if unsafe { sys::syscall6(seal, a, b, c, d, index as u64 | (1 << 63), kv.0) } != pid {
        return Err(Failure::Unsupported);
    }
    for (number, fd, len) in [
        (sys::SYS_OPEN, 0, 0),
        (sys::SYS_WRITE, 3, 1),
        (sys::SYS_READ, 1, 1),
        (sys::SYS_WRITE, 1, 4097),
        (1, 0, 0),
        (22, 0, 0),
        (sys::SYS_MMAP, 0, 0),
        (seal, 0, 0),
    ] {
        if unsafe { sys::syscall6(number, fd, 0, len, 0, 0, 0) } != (-13i64) as u64 {
            libc::exit(81)
        }
    }
    // The verified entry calls back synchronously and never retains the context.
    let run: unsafe extern "win64" fn(Callback, &Instance) -> u32 =
        unsafe { core::mem::transmute(entry) };
    libc::exit(unsafe { run(callback, &instance) } as u64)
}

type Callback = extern "win64" fn(&Instance, u8) -> u32;
extern "win64" fn callback(instance: &Instance, marker: u8) -> u32 {
    match instance.exercise(marker) {
        Ok(()) => marker.into(),
        Err(code) => {
            let _ = libc::write_all(
                libc::STDERR,
                alloc::format!("managed failure {code}\n").as_bytes(),
            );
            code
        }
    }
}

pub(crate) fn now() -> u64 {
    let mut ts = [0u64; 2];
    if unsafe { sys::syscall2(sys::SYS_CLOCK_GETTIME, 1, ts.as_mut_ptr() as u64) } != 0 {
        libc::exit(82)
    }
    ts[0] * 1_000_000_000 + ts[1]
}

impl Instance<'_> {
    fn operation(
        &self,
        object: u64,
        op: u64,
        expected: u64,
        value: u64,
    ) -> Result<(Option<u64>, bool), u32> {
        let mut msg = IpcMsg::with_label(ipc::PRIVATE_OBJECT);
        msg.word_count = 4;
        msg.words[..4].copy_from_slice(&[object, op, expected, value]);
        let reply = ipc::ipc_call(self.kv, msg);
        if reply.label != ipc::PRIVATE_RESULT || reply.word_count != 3 {
            return Err(83);
        }
        Ok((
            (reply.words[0] == 1).then_some(reply.words[1]),
            reply.words[2] == 1,
        ))
    }

    fn initialize(&self, id: u64, value: u64) -> Result<bool, u32> {
        let (old, created) = self.operation(id, 1, 0, value)?;
        if old.is_some_and(|v| v != value) || self.operation(id, 0, 0, 0)?.0 != Some(value) {
            return Err(84);
        }
        Ok(created)
    }

    fn exercise(&self, marker: u8) -> Result<(), u32> {
        let start = now();
        let pid = libc::getpid();
        let value = u64::from(marker);
        if resolve("%APPDATA%/Data/marker.bin") != Some(Object::Data)
            || self.operation(5, 0, 0, 0).is_ok()
        {
            return Err(85);
        }
        let created = self.initialize(1, value)?;
        let scope = ipc::application_files::Scope {
            uid: libc::getuid() as u32,
            package: self.package,
            pid,
        };
        if !matches!(libc::stat(b"/home/user"), Err(libc::Errno::Access)) {
            return Err(86);
        }
        let (file_new, setup, io) =
            crate::managed_files::exercise(scope, marker, self.args == ["files"])?;
        let storage = now();
        let fresh = self.initialize(2, value)?;
        self.operation(3, 1, 0, 1)?;
        self.operation(3, 2, 1, 2)?;
        let number = self.operation(2, 0, 0, 0)?.0.ok_or(87u32)?;
        let sequence = self.operation(3, 0, 0, 0)?.0.ok_or(87u32)?;
        let mut r = registry_snapshot(number, sequence).map_err(|_| 88u32)?;
        if !check_snapshot(&r, marker.into(), 2)
            || r.set(
                Hive::LocalMachine,
                "Software\\Prism",
                "RegistryFormat",
                Value::Dword(0),
            ) != Err(Error::Denied)
        {
            return Err(89);
        }
        let registry = now();
        libc::write_all(
            libc::STDERR,
            alloc::format!("PE {pid} begin {marker}\n").as_bytes(),
        )
        .map_err(|_| 90u32)?;
        let console = now();
        match self.args {
            ["echo"] => {
                let mut buf = [0; 256];
                let n = libc::read(libc::STDIN, &mut buf).map_err(|_| 91u32)?;
                libc::write_all(libc::STDOUT, &buf[..n]).map_err(|_| 92u32)?;
            }
            ["hold"] => {
                while now().saturating_sub(console) < 1_500_000_000 {
                    ipc::process_yield()
                }
            }
            ["binary"] => libc::write_all(libc::STDOUT, b"a\0\xffb").map_err(|_| 92u32)?,
            _ => {}
        }
        let line=alloc::format!("PE {pid} ok {marker} data_new={created} reg_new={fresh} file_new={file_new} fs_ns={setup},{io} ns={},{},{} cwd={} args={:?} ✓\n",storage-start,registry-storage,console-registry,self.cwd,self.args);
        libc::write_all(libc::STDOUT, line.as_bytes()).map_err(|_| 93u32)
    }
}
