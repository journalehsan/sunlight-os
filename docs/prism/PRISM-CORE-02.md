# PRISM-CORE-02 — PARTIAL

Native package installation and loader diagnostics passed. Windows 7-Zip
execution remains blocked before entry. See the [gate ledger](PRISM-CORE-02-results.json).

## Baseline audit at 004ab319dee43afa4f34c2ec5d59dcde44ef95b0

* Terminal's Prism is a SunShell parser client with an injected ConsoleApi,
  brokered file operations and a string environment. Its commands, object
  pipelines and console methods provide no PE exports. Native envp is SysV
  UTF-8. There is no Windows environment block.
* services/sun-exec delegates to sunlight-libc/src/sun_exec.rs. A format 1
  windows terminal manifest identifies a bundled native Program/windows-loader
  and a Program/*.exe data path. Foreground Spawn inherits streams and rejects
  extra Windows arguments. Desktop console activation independently rechecks
  Helios entries. The catalog maps btop to its installed bundle.
* [Phase 1a](../compat-windows/README.md) admits only an exact six-byte
  return-42 body with no directories. No runtime DLL packages, IAT binding,
  TEB, Windows ABI calls, relocation or registry. Initial coverage 0 exports.
  NOREPLACE and mprotect separate headers and RX code. ThreadSpawn uses a
  64 KiB MAP_NATIVE_THREAD mapping, RX return trampoline and waitpid (8 bits).
  Wait failure defers cleanup to group exit. The kernel's demand_main_stack
  fault handler targets registered stack owners. It cannot be assumed to
  grow that separate thread mapping.
* The PE thread shares the native loader's address space and syscall rights.
  Native VFS checks credentials and retained descriptors. O_NOFOLLOW on the
  payload and lexical translation cannot confine raw syscalls. The gated
  [UAC fixture](../architecture/sunlight-uac-vfs-03.md) grants individual
  operations to runas only. No ordinary application grant follows from it.
* sunlight-kv/src/acl uses IPC sender credentials, service identity and
  namespace rules. A UID alone cannot distinguish two bundles. The
  [state SDK](../architecture/sunlight-state-policy-01-sdk.md) documents a
  hosted revisioned store and unavailable native object adapter. A manifest id is
  insufficient proof of registry ownership.

## Upstream

[7-Zip Extra 26.07](https://github.com/ip7z/7zip/releases/download/26.07/7z2607-extra.7z)
SHA-256 085ccc68e773f0ab98de0cd67460f1cc942c43302182e1c03f2b909de7886f4b.
x64/7za.exe SHA-256 b23235958aa072e60e5d380c0f5bd695541dd9f22b822f7b4d33d4b290ba19cd.
Extra's License.txt identifies LGPL 2.1 or later and BSD 2/3-clause
components. Retain the supplied notices and disclaimers and provide the
applicable license texts and corresponding source before redistribution.
[Upstream download and source](https://www.7-zip.org/download.html).

GNU objdump -p/-h shows AMD64 PE32+ CUI, six sections, entry RVA
0xe93e0, base 0x400000 (native loader collision), stack reserve 8 MiB,
initial commit 4 KiB, exception and relocation tables, no delay imports.
Static dependencies include OLEAUT32 by ordinal, USER32, ADVAPI32
(including registry open/query/close), msvcrt including data imports and
C++ exception support, and KERNEL32 including dynamic lookup. Static
presence does not establish actual execution or dynamic dependencies.
Priorities are confinement, section and relocation validation, import
binding, CRT startup and streams, then file, thread and registry behavior.

## Implementation and limits

[Import inventory](PRISM-CORE-02-imports.json) records every symbol and IAT
RVA. All 145 module/symbol pairs matched GNU objdump in order. KERNEL32
has 89, ADVAPI32 9, USER32 2, OLEAUT32 6 and msvcrt 39. The host inspector
copied headers and sections to zeroed scratch space and processed 2,387
DIR64 fixups at a simulated base of 0x140000000. No file patching, executable
mapping or invocation occurred. This bounded inspector rejects delay imports,
non-console images, overlapping sections and W+X. It requires ordered fixups
and 4 KiB/512-byte section/file alignment. It does not certify execution
safety, signatures, unwind tables, TLS or complete loader semantics.

The resolver matches DLL basenames without ASCII case and named exports
with exact case. The only provider is the built-in Prism msvcrt bridge.
No DLL search path, application DLL loading, external runtime or dynamic
GetProcAddress is enabled. Unknown modules and unknown exports fail
separately. No proprietary Windows components are included.

| Implemented export | Implementation and contract |
| --- | --- |
| memcpy, memmove | Rust pointer copies return the destination. Only memmove accepts overlap. |
| memset | Fill with the low byte, return destination. |
| memcmp | Compare unsigned bytes for a bounded count, return signed ordering. |
| strlen | Count bytes up to NUL. |
| strcmp, wcscmp | Compare unsigned byte or UTF-16 code units to NUL, without locale folding. |

All seven use the Win64 ABI with caller-owned valid pointers. No handle or
last-error state is involved. Host tests exercise memory and string semantics.
No live IAT is bound. **138 unresolved imports** include CRT data, thread
creation, exception handling, heap, stdio and all OS APIs. The diagnostic
walk reports the first unsupported dependency. Import order does not predict
the first function called.

### Managed launch

[Manifest](../../fixtures/windows/SevenZip.sunapp/Manifest.toml) extends
format 1 windows with a complete profile. The fixed environment is private,
permissions request bundle reads only and libraries are a bounded comma list.
GUI metadata requires matching gui kind and subsystem. Launch rejects it.
Legacy terminal fixtures keep their original argument and parser rules.

The shared catalog derives a terminal alias from `Program/<stem>.exe` for
managed Windows entries. It retains scope ordering and rejects ambiguous
aliases. SunShell checks PATH first and offers help for installed managed
commands. SunExec checks the installed scope against protected account Home
or /Applications, ownership, write modes and the two files. It passes
the payload, profile marker, dependency list and literal arguments to the
native loader with an empty environment and inherited streams. The loader
opens with O_NOFOLLOW, reads at most 16 MiB, checks import declarations and
returns loader error 76 on unsupported dependencies. No argv or stream has
yet been consumed by Windows code.

The native executable remains subject to ordinary Spawn authorization.
These metadata checks alone cannot prove loader integrity or prevent a raw
syscall from a shared-address-space guest. The managed route always stops
before PE execution. Loosening Phase 1a, faking exports, granting Home by path
or launching a substitute executable would invalidate the result.

### Paths and registry

The path library emits a root selector and relative UTF-8 components. It
performs no I/O. C maps to the bundle with initial cwd Program, D to private
data, T to private temp, H to a separately authorized Home. APPDATA and
LOCALAPPDATA select D, TEMP and TMP select T, USERPROFILE selects H.
It rejects traversal above a root, UNC, drive-relative names, alternate
streams, common device names and unknown expansions. No native mounts,
symlink resolution, Home grant, case-insensitive lookup or Win32 file bridge
is active. The future broker must use native retained directory authority,
canonical VFS resolution and separate app-scoped storage under /state and /tmp.

The portable registry core supports HKCU Software descendants, ASCII case
folding, default values, REG_SZ, DWORD, QWORD and binary. Keys and values
enumerate in sorted order. HKLM Software\\Prism exposes only the read-only
RegistryFormat DWORD 1. All other mappings are unsupported. No native
setting has been approved. No Win32 registry handles or ADVAPI32 calls are
bound. Static imports alone supply no evidence of registry use.

The native adapter in sunlight-state-storage/src/native.rs provides
SM-backed ensure_namespace. The SDK guide's description is stale. Native
revisioned object access and authenticated per-app scopes are still missing.
The Linux host adapter uses a StateFile named prism/registry-v1.json per
trusted service scope. A successful revision-checked replacement precedes
publication to readers of that session. Stale writers must reopen. Host
tests simulate two different registered services, close and reopen the
store, deny an unregistered caller, and check failed edits leave data intact.
These are neither native credentials nor evidence of reboot persistence.
No Registry Manager was built. A native UI needs the same authenticated
registry endpoint and cannot rely on simulated caller identities.

### Reproduce

From the repository root with GNU binutils, 7z, curl, OpenSSL and the
repository toolchain installed, run the following commands. The package
script prints the new local bundle directory. The fixture destination must
be new.

```sh
bash tools/build_prism_7za.sh
bash tools/prism_archive_fixtures.sh target/prism-fixtures
cargo test --lib --target x86_64-unknown-linux-gnu -p compat-windows -p sunlight-state-storage
cargo test --lib --target x86_64-unknown-linux-gnu -p sunlight-libc --features file-ops
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features sunlight-ui-terminal/hosted -p sunlight-terminal -p sunlight-tty -p sunlight-ui-chronos -p chronos-core
```

The suites above passed 16 + 6, 174 and 400 tests respectively, with eight
ignored in the last suite. A combined invocation with all three libraries
and file-ops failed nine allocator and dirent tests even serially. The
combined feature set enables native dynamic heap mapping in host libc tests.
Separate invocations avoid that configuration. No allocator changes made.

The deterministic corpus includes two 4 MiB files (zeroes and fixed
pseudorandom bytes), binary, empty, small, Persian and Japanese paths.
files.sha256 digest 562a07fddcc9d39be25268af3c11b1287bd8b02e83a1d64ff9e4051b1d4605dd.
For a host reference only, 7-Zip 26.06 on Linux created, listed, tested
and extracted 7z and zip archives with -mmt=1 and -mmt=2. All 28 file
hash checks passed. These switches do not measure actual thread counts.

```sh
cd target/prism-fixtures
export LC_ALL=C.UTF-8
for type in 7z zip; do
  for threads in 1 2; do
    archive="test-$threads.$type"
    dest="extract-$threads-$type"
    7z a -mmt="$threads" "$archive" input && 7z l "$archive" &&
      7z t "$archive" && 7z x -o"$dest" "$archive" &&
      (cd "$dest" && sha256sum -c ../files.sha256) || exit 1
  done
done
```

## Isolated native qualification

The dedicated VM is vm-prism-core-02/dev/disk.qcow2 (16 GiB QCOW2,
UEFI, TCG, two vCPUs, 4096 MiB, loopback SSH port 22372). It was
created empty using tools/vm.sh create dev with an explicit separate
SUNLIGHT_VM_DIR. The protected VM was never selected, copied or modified.
The ledger includes the VM and installation UUIDs, generation 0 initial
install ELF, generation 1 SSH check, and generation 2 source and live
payload identities. Generation 0 had no versioned build receipt. Generation 1
used a dirty audit checkout. Only generation 2 qualified the changed launch
path, with clean source 0a23e17ff and separate bundled loader c12c01f92.
The first boot with new private Home and Applications volumes exceeded
the 30-second listener deadline. Verification on the same boot then matched
staging and authenticated UID 1000. A cold boot matched the same payload
and authenticated after 18.67 s. Desktop readiness was false at both probes.

With this isolated VM stopped, copy the newly built directory and the
existing fixture from cargo run --target x86_64-unknown-linux-gnu -p
compat-windows --example build_fixture into Downloads on its private Home
volume. For this layout the mtools volume is home.raw@@1048576. Only stage
sources in Downloads. The guest installer owns publication. To reuse this
already populated installation, skip staging and the first install.

```sh
export SUNLIGHT_VM_DIR="$PWD/vm-prism-core-02"
test -f "$SUNLIGHT_VM_DIR/dev/installation.json" || exit 1
tools/vm/dev.sh start --headless
tools/vm/dev.sh verify
tools/vm/dev.sh ssh
```

In the interactive guest shell, run one command at a time.

```sh
sunpkg inspect Downloads/SevenZip.sunapp
sunpkg install Downloads/SevenZip.sunapp --user
help 7za
7za -h
echo $?
sun-exec 7za -h
echo $?
sunpkg install Downloads/hello-exit42.sunapp --user
/home/user/Applications/hello-exit42.sunapp
echo $?
btop --version
```

Inspection reported org.7-zip.7za, 26.07, windows, terminal, Program/7za.exe.
Help identified inspection-only availability. Both launch paths produced
the following stderr and status 76.

```text
Prism: Module: OLEAUT32.dll!Ordinal(7)
windows-loader: managed Windows runtime unavailable
```

Only the installed Phase 1a fixture reached PE entry and returned 42.
The Downloads fixture launch returned 126. btop reported 1.4.5. Git was
absent from command lookup, so no Git regression pass is claimed.
After SSH exit and tools/vm/dev.sh stop, readback of the installed payload
and loader matched the packaged digests. Repeat start, verify and ssh.

```sh
7za -h
sunpkg remove org.7-zip.7za --user
7za -h
sunpkg install Downloads/SevenZip.sunapp --user
7za -h
/home/user/Downloads/SevenZip.sunapp
```

The same dependency diagnostic survived reboot. Confirmed removal made
7za unknown. Reinstall restored the same diagnostic and 76. Direct launch
of the Downloads copy returned 126. After orderly stop, mtype readback of
both reinstalled files again matched SHA-256. The VM remains stopped with
its private state retained. There was no post-PE-execution hash to measure.
No repository submission or system install occurred. The repository
client's Helios-only validation also needs a Windows admission review.

## Acceptance gates

| Gate | Result |
| --- | --- |
| Existing architecture audit | PASS |
| Upstream executable identity | PASS |
| Windows SunApp manifest | PASS |
| Automatic sun-exec dispatch | PARTIAL |
| Console integration | PARTIAL |
| Generic Win32 API bridges | PARTIAL |
| DLL resolution | PARTIAL |
| Filesystem translation | PARTIAL |
| Application capability enforcement | BLOCKED |
| Unmodified 7-Zip execution | BLOCKED |
| Archive creation | NOT_RUN |
| Archive extraction | NOT_RUN |
| Archive integrity | NOT_RUN |
| Unicode filenames | NOT_RUN |
| Multithreaded compression | NOT_RUN |
| Registry private persistence | PARTIAL |
| Native registry mappings | NOT_RUN |
| Registry authorization | PARTIAL |
| Registry Manager | NOT_RUN |
| VM reboot persistence | PARTIAL |
| Resource settlement | NOT_RUN |
| Endurance | NOT_RUN |
| Regression qualification | PARTIAL |
| Protected VM preservation | PASS |

No native archive outputs, graphical screenshots, performance samples,
100-run execution series, thread cleanup evidence or endurance data exist.
Loader diagnostics cannot qualify any of them. Registry persistence is
host-only. VM persistence covers the installed bundle.

## Recommended next milestone

First establish a generic restricted process launch with an independently
authenticated broker, retained roots and an explicit syscall policy.
The current kernel sunapp_key is a path hash for busy checks. It is
unsuitable as a registry credential. Qualify confinement with native
denial tests before admitting arbitrary PE instructions. Then bind imports
in protected sections, provide Win64 startup, unwind, CRT and streams,
and qualify each layer using small PEs. Extend the same broker with native
revisioned registry objects before exposing them to a GUI. Repeat the
archive matrix and resource measurements only once entry and I/O work.
