# Windows Phase 1a

This proof runs one import-free AMD64 PE32+ console fixture under the
[native ring-3 contract](../docs/audit/WINDOWS-COMPAT-RING3-PHASE1-AUDIT.md).
The loader accepts the six-byte return-42 entry in a single RX section,
one header page, 512-byte file alignment and no nonempty data directories.
The native ELF and PE share an address space and native syscall authority.
There is no isolation between them, Windows API, TLS or relocation support.
Treat the bundle's ELF as native executable code.

## Build from the repository root

```sh
cargo test --target x86_64-unknown-linux-gnu -p compat-windows
cargo test --target x86_64-unknown-linux-gnu -p sunlight-libc --lib sun_exec
RUSTFLAGS="-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone" \
  cargo build --release --target x86_64-unknown-none -p compat-windows --bin windows-loader
cargo run --target x86_64-unknown-linux-gnu -p compat-windows --example build_fixture
```

The example copies the format-1 manifest from
`fixtures/windows/hello-exit42.sunapp` and generates this directory.

```text
target/windows/hello-exit42.sunapp/
├── Manifest.toml
└── Program/
    ├── hello.exe
    └── windows-loader
```

The terminal variant uses `[runtime] type = "windows"` with
`loader = "Program/windows-loader"` and `[entry] executable = "Program/hello.exe"`.
SunExec passes the resolved PE path as argv[1]. The native loader reserves
the requested ImageBase with NOREPLACE, copies into anonymous RW memory,
and protects the two pages R and RX. The initial thread stack ends with
the return stub address and a zero word. The ELF contains the RX stub.
Thread exit passes EAX to syscall 20. The parent waits and propagates the
low byte through group exit. Loader errors use statuses 64 through 76.

## Shell check

Use the installed development VM with the updated shell and libc. With the
VM stopped and the standard FAT Home disk, stage a fresh copy only if the
destination does not exist. Keep generated files out of the system image.

```sh
mcopy -s -i vm/dev/home.raw@@1048576 target/windows/hello-exit42.sunapp ::/Downloads/
./tools/vm/dev.sh update --headless
./tools/vm/dev.sh ssh
```

In the guest, use the regular user TTY or SSH shell and a fresh temporary directory.
Grant execute permission only to the native loader.

```sh
mkdir /tmp/hello-exit42.sunapp
mkdir /tmp/hello-exit42.sunapp/Program
cd /home/user/Downloads/hello-exit42.sunapp
cp Manifest.toml /tmp/hello-exit42.sunapp/Manifest.toml
cp Program/hello.exe /tmp/hello-exit42.sunapp/Program/hello.exe
cp Program/windows-loader /tmp/hello-exit42.sunapp/Program/windows-loader
chmod 755 /tmp/hello-exit42.sunapp/Program/windows-loader
/tmp/hello-exit42.sunapp
echo $?
```

Expect `42` at the next prompt. The PE intentionally writes no output.

## Qualification

The installed VM reported a State storage synchronization failure before
the shell permission fix could be deployed. The acceptance run used an
isolated QEMU live boot of the updated staging ELF and resources with a
disposable FAT volume containing only the fixture. The TTY authenticated
as uid 1000. The first run produced the following serial evidence.

```text
[EXEC] /tmp/hello-exit42.sunapp fg pid=50
[SYSCALL] mmap(0x140000000, 0x2000) -> 0x140000000
[SCHED] process_mark_finished pid=51 name='windows-loader' reason=exit code=42
[SCHED] process_mark_finished pid=50 name='windows-loader' reason=exit code=42
[TTY]  exit: /tmp/hello-exit42.sunapp -> 42
[TTY]  cmd: echo $? -> 42\n
```

Replacing the temporary PE with Manifest.toml produced
`windows-loader: invalid or unsupported Phase 1a PE` and status 68.
Restoring the PE produced 42 again. The live guest shut down normally.
