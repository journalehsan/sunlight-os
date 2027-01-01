# PRISM-CORE-02A — PARTIAL

**The upstream executable never entered Windows code.** The installed
loader reached USER32 after resolving the six Automation ordinals.
130 static imports remain unavailable. A separate process confinement
gate prevents execution even with a complete import table.

The [37-gate ledger](PRISM-CORE-02A-results.json) records source and build
identities, hashes, guest observations and the per-format archive matrix.
[Initial](PRISM-CORE-02-imports.json) and [candidate](PRISM-CORE-02A-imports.json)
inspections have identical module, symbol and IAT RVA sequences, 145 slots
and 2,387 staged DIR64 relocations. The [family inventory](PRISM-CORE-02A-bridges.md)
covers each slot once. Static coverage is complete. Individual contract
verification is incomplete for outstanding exports.

## Native results

Reviewed the eight changes from 9fcc65e36 through f3e4909f0 against
[CORE-02](PRISM-CORE-02.md). The first boot verified the existing generation 2
against staging and authenticated UID 1000. No system deployment or reinstall.
Only the user SunApp was replaced. The kernel and resource image remain
0a23e17ff, build 18103c44d89ed36f9b42fed015dfcd7ac7ce21974f80e09ee9cbb80f9276c863.
The recorded Home and Applications IDs, VM UUID, installation UUID and
private SSH state are unchanged. The protected VM was never selected.
Its disk and SSH state inode/mtime pairs remained 46644713/1798666699
and 46644714/1798666703. This check covers metadata only.

| Installed loader | 7za -h | sun-exec 7za -h | Installed Windows fixture |
|---|---|---|---|
| c12c01f92 baseline | 76 | 76 | 42 |
| 5e771a01b candidate | 76 | 76 | 42 |
| Candidate after orderly stop and cold boot | 76 | 76 | 42 |

Baseline stderr

```text
Prism: Module: OLEAUT32.dll!Ordinal(7)
windows-loader: managed Windows runtime unavailable
```

Candidate stderr on both boots

```text
Prism: Module: USER32.dll!Name("CharUpperW")
windows-loader: managed Windows runtime unavailable
```

The first candidate listener probe expired. Verification on that same
boot succeeded. Cold boot verified generation 2 and authenticated in
28.92 s. Desktop readiness was false at verification. These are boot
observations only. SunShell discovery and automatic dispatch work through
inspection. No Windows console output, exit code or successful execution
screenshot exists. The Downloads copy returned 126 on the baseline.
Removal made 7za unknown. The guest installer restored discovery.
The original Downloads source remains available alongside the candidate
under Downloads/Prism02A. The installed PE before and after the checks
and both local builds matched
b23235958aa072e60e5d380c0f5bd695541dd9f22b822f7b4d33d4b290ba19cd.
The final stopped Home readback matched the packaged loader
1dc7a37a0f2a0c6cbde5b68edb4253c9bf070d81425ff41899d6efe7f5f3c265.
The later registry view rebuild gave the same loader digest. The state
feature change affects hosted selection and was tested separately.
The guest remains stopped with its persistent volumes retained.

## DLLs and Win64 contracts

SunExec passes the declared library list to the native loader. The loader
checks each DLL basename without ASCII case and matches exact export names
or verified module-specific ordinals. Only built-in Prism providers are
available. Undeclared modules, absent providers and absent exports are
distinct errors. There is no filesystem DLL search, redistributable loader,
external runtime selection, live IAT, dynamic lookup or proprietary DLL.
The inspector reports provider addresses symbolically. It never calls them.

The [Wine export table](https://raw.githubusercontent.com/wine-mirror/wine/master/dlls/oleaut32/oleaut32.spec)
identifies the ordinals. Microsoft documents the corresponding contracts.

| OLEAUT32 ordinal | Built-in behavior |
|---|---|
| [2 SysAllocString](https://learn.microsoft.com/en-us/windows/win32/api/oleauto/nf-oleauto-sysallocstring) | Copy through the first terminator. Null input returns null. |
| [4 SysAllocStringLen](https://learn.microsoft.com/en-us/windows/win32/api/oleauto/nf-oleauto-sysallocstringlen) | Allocate a byte-counted UTF-16 string with trailing NUL. Preserve embedded zeros and reject count overflow. |
| [6 SysFreeString](https://learn.microsoft.com/en-us/windows/win32/api/oleauto/nf-oleauto-sysfreestring) | Release the process allocation. Null is allowed. |
| [7 SysStringLen](https://learn.microsoft.com/en-us/windows/win32/api/oleauto/nf-oleauto-sysstringlen) | Return the stored UTF-16 unit count, zero for null. |
| [9 VariantClear](https://learn.microsoft.com/en-us/windows/win32/api/oleauto/nf-oleauto-variantclear) | Release owned BSTR and reset supported values to EMPTY. |
| [10 VariantCopy](https://learn.microsoft.com/en-us/windows/win32/api/oleauto/nf-oleauto-variantcopy) | Release destination, duplicate owned strings, preserve scalar payloads and support self-copy. |

The 24-byte x64 VARIANT has its data union at offset 8. VariantInit
(ordinal 8, outside this import set) sets VT_EMPTY. Automation uses the
process allocator and requires valid pointers and initialized variants.
Unsupported types return DISP_E_BADVARTYPE within this subset. Invalid null
variant arguments return E_INVALIDARG for copy/clear. Failed string
duplication returns E_OUTOFMEMORY. Tests include 128 ownership cycles.
These are trusted ABI tests only. Arbitrary pointers cannot cross this
boundary safely today.

The existing seven CRT exports plus [wcsstr](https://learn.microsoft.com/en-us/cpp/c-runtime-library/reference/strstr-wcsstr-mbsstr-mbsstr-l)
provide eight msvcrt matches. The latter returns a borrowed first match,
the original pointer for an empty needle or null on miss.
[CompareFileTime](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-comparefiletime)
provides the single KERNEL32 match using unsigned 64-bit ordering and
DWORD alignment. All exports use Win64. No PE exercised them.
The next USER32 dependency requires both packed-character and string
case conversion. CharPrevExA also requires code-page-aware traversal.
Neither has a verified generic backend. Further startup work includes
[argument initialization](https://learn.microsoft.com/en-us/cpp/c-runtime-library/getmainargs-wgetmainargs),
CRT data imports, streams, exception handling, thread state and termination.

## Process and authorization boundary

SunShell catalog lookup leads through sunlight-libc/src/sun_exec.rs to the
bundled loader. The managed route only reads into bounded NX scratch,
walks imports and unmaps. Its check now returns Result with an uninhabited
success type. Hosted fixtures verify rejection of undeclared modules,
wrong-module ordinals and even a valid import-free image. The separate
Phase 1a parser still admits only the exact exit fixture. Its loader uses
NOREPLACE, read-only headers, RX code, a 64 KiB native thread mapping
and waitpid. Group exit owns cleanup if waiting fails. No stack, guard,
page protection, kernel or syscall policy was relaxed.

ThreadSpawn shares the loader address space and native authority. The
kernel sets sunapp_key from bundle_key(path) and propagates it to children
for busy checks. It is not an authenticated app credential. VFS enforces
native credentials and descriptor rights. Prism path selectors alone
cannot restrict a thread's native operations. The Downloads denial
qualifies launch scope only. Neither arbitrary PE confinement nor native
denial fixtures for restricted processes are qualified. Before enabling
entry, a separately restricted execution context needs authenticated
launch identity, limited inherited descriptors and syscall authority,
retained bundle, temp and private roots, brokered I/O, thread and memory
accounting and verified teardown. Windows policy stays in userspace.

## Registry and management

The snapshot now exposes borrowed key views, mapping class, ordered typed
entries and [wide query](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regqueryvalueexw)
size negotiation. Short buffers remain intact. REG_SZ includes a UTF-16
terminator. DWORD and QWORD use little endian. Views end with their
snapshot borrow. These are service-side models, with no guest HKEYs.
Hosted edits retain revision checks and the service-scoped
prism/registry-v1.json object. HKCU Software descendants remain private.
HKLM Software\\Prism exposes only virtual read-only RegistryFormat.
No native setting is approved.

The native state adapter provides SM namespace provisioning. Its service
entry still declines unauthenticated access. A UID, path hash or supplied
manifest ID cannot select an authenticated per-app object. No native
registry location, persistence, reboot claim or observed 7-Zip registry
call exists. Registry Manager still needs authenticated app selection,
revisioned service reads and edits, handle retirement, storage destination
display and native toolkit integration. No GUI was built.

## Allocator and regression evidence

The ordinary file-ops combination passed even before the fix. Explicit
dynamic-heap reproduced seven failures. Adding global-alloc reproduced
nine serially. Hosted syscall6 returns EOPNOTSUPP_RAW, so the first
anonymous mapping failed, allocation returned null and later lock users
also encountered poisoning. Linux unit tests now use the existing Display
test mapping ABI for anonymous RW heap backing and matching release.
Production mmap and hosted public syscall behavior are unchanged. The
new test checks alignment, exact extent, repeated initialization and
release. Independent file-ops, dynamic, adaptive and adaptive-display
runs passed 174, 173, 174 and 175 tests respectively (global-alloc on
both adaptive runs). Combined serial and parallel runs passed 22 Prism,
175 libc and six storage tests.

Enabling the native storage feature alongside host separately suppressed
the std prelude and selected conflicting entry points. The combined
host build now keeps std and host main while compiling the native adapter.
The native-only configuration retains no_std and its original entry.
Both hosted Unix socket tests passed with socket access after sandbox
EPERM. Native-only cargo check passed.

Terminal, TTY and Chronos hosted regressions passed 400 with eight ignored.
Native btop reported 1.4.5 on baseline and cold boot. No separate GNU
pthread, stack, Qt, full native Chronos, VFS or memory protection suite
was run. The seven original files in each of four preserved Linux
reference extraction directories passed all 28 hash checks. No Windows
archives were created, listed, tested, extracted or independently verified.
Performance, resource settlement, 100 launches, 20 cycles and sustained
testing await safe entry and correctness.

## Reproduction

Use the [baseline workflow](PRISM-CORE-02.md) for generation 2 and the
original Downloads source. The candidate is already installed. No staging
or installation is needed for repeat probes. Always select the isolated
directory before running VM commands.

```sh
export SUNLIGHT_VM_DIR="$PWD/vm-prism-core-02"
test -f "$SUNLIGHT_VM_DIR/dev/installation.json" || exit 1
tools/vm/dev.sh status
tools/vm/dev.sh version
tools/vm/dev.sh start --headless
tools/vm/dev.sh verify
tools/vm/dev.sh ssh
```

Run help 7za, 7za -h, sun-exec 7za -h and
/home/user/Applications/hello-exit42.sunapp individually with echo $?
after each launch. Exit SSH and run tools/vm/dev.sh stop. For the recorded
transition only, the baseline stopped-Home Downloads staging procedure
used a new Prism02A subdirectory. Inside the guest, inspect the candidate,
remove org.7-zip.7za with sunpkg remove --user, confirm the target, check
lookup and run sunpkg install Downloads/Prism02A/SevenZip.sunapp --user.
Never edit installed files directly.

```sh
bash tools/build_prism_7za.sh
host=x86_64-unknown-linux-gnu
cargo test --lib --target "$host" -p compat-windows -p sunlight-state-storage
cargo test --lib --target "$host" -p sunlight-libc --features file-ops
cargo test --lib --target "$host" -p compat-windows -p sunlight-state-storage -p sunlight-libc --features file-ops,dynamic-heap,global-alloc -- --test-threads=1
cargo test --lib --target "$host" -p compat-windows -p sunlight-state-storage -p sunlight-libc --features sunlight-libc/file-ops,sunlight-state-storage/sunlightos
cargo test --target "$host" -p sunlight-state-storage --all-features
cargo check -p sunlight-state-storage --no-default-features --features sunlightos
cargo test --target "$host" -p sunlight-ui-terminal --features sunlight-ui-terminal/hosted -p sunlight-terminal -p sunlight-tty -p sunlight-ui-chronos -p chronos-core
```
