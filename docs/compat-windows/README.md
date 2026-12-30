# Windows compatibility — Phase 1a

Phase 1a runs a narrowly accepted AMD64 PE32+ fixture from a Windows `.sunapp`
bundle. Win32 compatibility code runs in ring 3. No kernel changes are part of
this phase. The PE payload runs as a thread created by the bundle's native ELF
loader, so both share the loader process's address space and native syscall
authority. Separate address-space ownership and a kernel-level Windows
personality belong to phase 2.

## Bundle format

The bundle uses the existing manifest format version 1. The format was not
modified for Windows runtime selection. Its relevant layout is:

```text
hello-exit42.sunapp/
├── Manifest.toml
└── Program/
    ├── hello.exe
    └── windows-loader
```

`Manifest.toml` declares `[bundle] format = 1`, `[runtime] type = "windows"`,
`loader = "Program/windows-loader"`, and
`[entry] executable = "Program/hello.exe"`. SunExec starts the native loader
and passes the resolved PE path as its first argument.

## Loader pipeline

The loader parses the PE before mapping it. The current parser admits one
strict fixture profile: AMD64 PE32+, a 512-byte header, an 8 KiB image, one
512-byte raw code section at RVA 4096, no nonempty data directories, and the
exact six-byte fixture code. It reserves the requested ImageBase with
`MAP_FIXED_NOREPLACE`, copies the headers and code into anonymous read/write
memory, then applies `mprotect`: the header page becomes read-only and the code
page becomes read/execute.

The native ELF loader's `.text` already contains the return trampoline and is
mapped RX before `_start`. The loader puts its address on the new thread's
startup stack. This keeps the trampoline out of a writable/executable stack
and respects W^X. The PE thread starts at the mapped PE entry point; when it
returns, the trampoline moves the PE result into the native process-exit
argument and invokes the existing process-exit syscall. The loader waits for
the thread and returns that status. The kernel marks the thread and then the
loader process finished through its existing `process_mark_finished` lifecycle.

## Exit status and errors

The PE thread's exit reaches the loader through `waitpid`. The kernel's
`sys_waitpid` truncates the child status to `u8`, so propagated program exit
codes are in the range 0…255. SunShell reports a foreground bundle completion
as `[TTY] exit: <path> -> <code>`; the following `echo $?` prints the same
status.

Malformed or unsupported PE input is reported to stderr with the exact line
`windows-loader: invalid or unsupported Phase 1a PE` followed by a newline.
The loader exits with status **68** for this parse failure. Status 68 is the
loader's error code; it is not a program exit code from the PE payload.

Current limitations:

- The PE parser accepts only the six-byte fixture code pattern; it is not a
  general PE loader.
- No FS base or TEB setup exists yet.
- File-backed copy-on-write mappings are not used.
- PE section attributes and flags are not translated into per-section memory
  protections.

## Verification

Phase 1a acceptance was recorded from an isolated live QEMU boot, with the TTY
authenticated as UID 1000. The accepted shell commands and results were:

```text
$ /tmp/hello-exit42.sunapp
[TTY] exit: /tmp/hello-exit42.sunapp -> 42
$ echo $?
[TTY] cmd: echo $? -> 42
42
```

Running the bundle with a corrupted PE produced stderr
`windows-loader: invalid or unsupported Phase 1a PE` and loader status 68.
This verifies the recorded isolated QEMU acceptance path.

The DevVM re-run is **PENDING**. DevVM stayed on generation 62 after a State
storage synchronization error; it was not a successful re-run.

## Build

The Phase 1a build commands recorded for the loader and fixture are:

```sh
RUSTFLAGS="-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone" cargo build --release -p compat-windows --bin windows-loader
cargo run --target x86_64-unknown-linux-gnu -p compat-windows --example build_fixture
```

The fixture builder copies the format-1 manifest and writes the generated PE
and loader under `target/windows/hello-exit42.sunapp/`.

## Roadmap pointer

Phase 1b adds minimal `kernel32` (`GetStdHandle`, `WriteFile`, `ExitProcess`),
a pipe to conhost, and a Windows tab on the shared terminal widget. TEB and
`SetFsBase` (101) are part of phase 1b.
