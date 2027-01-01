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
    cwd: &'a str,
    args: &'a [&'a str],
}

pub fn launch(
    index: usize,
    [a, b, c, d]: [u64; 4],
    entry: usize,
    args: &[&str],
) -> Result<core::convert::Infallible, Failure> {
    let mut cwd = [0; libc::MAX_PATH];
    let n = libc::getcwd(&mut cwd).map_err(|_| Failure::Open)?;
    let kv = ipc::nameserver_lookup("sunlight-kv").ok_or(Failure::Open)?;
    let instance = Instance {
        kv,
        cwd: core::str::from_utf8(&cwd[..n]).map_err(|_| Failure::Parse)?,
        args,
    };
    let pid = libc::getpid();
    let seal = ipc::SunlightSyscall::SealComputation as u64;
    if unsafe { sys::syscall6(seal, a, b, c, d, index as u64, kv.0) } != pid {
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

fn now() -> u64 {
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
        let mut scratch = Scratch::default();
        if scratch.replace("%TEMP%/marker.bin", Some(value.to_le_bytes())) != Ok(None)
            || scratch.replace("T:/marker.bin", None) != Ok(Some(value.to_le_bytes()))
        {
            return Err(86);
        }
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
        let line=alloc::format!("PE {pid} ok {marker} data_new={created} reg_new={fresh} ns={},{},{} cwd={} args={:?} ✓\n",storage-start,registry-storage,console-registry,self.cwd,self.args);
        libc::write_all(libc::STDOUT, line.as_bytes()).map_err(|_| 93u32)
    }
}
