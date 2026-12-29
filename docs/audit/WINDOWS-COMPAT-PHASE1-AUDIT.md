# Phase 1 Windows Compatibility Audit

**Audit date:** 2026-12-29
**Scope:** Read-only source audit of the SanlightOS repository for the minimal Windows compatibility proof described in the project brief. No builds or tests were run.

## 1. Executive summary

- Phase 1 is feasible on the current x86-64 base, but the Windows path itself is absent: there is no PE loader, Windows process personality, Windows ABI dispatch table, `kernel32` bridge, or Windows terminal profile.
- The smallest proof can avoid broad Win32 emulation: load an intentionally tiny, import-free PE into a new user address space, give its entry point a return sentinel, capture returned `EAX`, and publish process exit status 42.
- Existing process creation, virtual-memory mapping, scheduler, process exit receipts, and shell wait/report paths can support that proof. The ELF loader is the closest implementation to mirror.
- Helios routing is a Linux-specific branch inside `kernel/src/arch/x86_64/syscall.rs::syscall_dispatch`; there is no pluggable ABI registry. A Windows route can be added adjacent to it while retaining the existing Linux translation path, but it needs an explicit process identity/personality and dispatcher hook.
- The worktree already contains unrelated audio changes and artifacts. This audit did not modify them.

## 2. Capability inventory

| Area | Capability | Status (exists/partial/missing) | Evidence (path/symbol) | Notes |
|---|---|---|---|---|
| Architecture | Supported kernel architecture | exists | `kernel/src/arch/x86_64/`, `.cargo/config.toml`, `rust-toolchain.toml` | The kernel implementation and configured bare-metal target are x86-64. No arm64 kernel target or architecture tree was found. |
| Process model | User task/process creation and scheduling | exists | `kernel/src/process/mod.rs::Process`; `kernel/src/process/spawn.rs`; `kernel/src/sched/mod.rs` | A scheduled `Process` owns an address space, entry point, user stack, register context, and exit code. New executable launch is a process/task path, not code inserted into the shell thread. |
| Process model | Separate ABI personality | partial | `ProcessPersonality` in `kernel/src/process/mod.rs` | Only `Native` and `Linux(LinuxProcessState)` exist. No Windows variant or general ABI registry. |
| Helios dispatch | Linux syscall routing | exists | `kernel/src/arch/x86_64/syscall.rs::syscall_dispatch`; `compat-linux/src/lib.rs::translate_syscall`; `compat-linux/src/abi.rs` | Linux processes are detected with `process.is_linux_compat()`. Linux numbers are translated and dispatched through the same native syscall match. |
| Helios dispatch | Independent second ABI table | missing | Same dispatcher and `ProcessPersonality` above | There is no registration API or table collection. A Windows personality and an early dispatcher branch would be needed. This can be adjacent to Helios while preserving its translation logic, but still changes the shared dispatcher. |
| Executable loading | ELF parsing and loading | exists | `sunlight-elf/src/lib.rs`; `kernel/src/process/elf_loader.rs`; `kernel/src/process/spawn.rs::build_exec_image` | Static ELF loading exists, with feature-gated dynamic interpreter/handoff machinery. It is the best loader scaffold to mirror. |
| Executable loading | PE parsing/loading | missing | Searched `sunlight-elf`, `kernel/src/process`, `compat-linux`, and workspace manifests | `sunlight-elf` is ELF-specific. No PE/COFF parser or loader was found. |
| Address space | New isolated address space | exists | `kernel/src/process/address_space.rs::AddressSpace::try_new`; `kernel/src/process/spawn.rs::exec_into_process_inner` | Executable replacement allocates a new address space and handles rollback/activation. |
| Memory protection | User read/write/execute and NX | exists | `kernel/src/process/region.rs`; `kernel/src/process/address_space.rs::protection_to_pte_flags`; `kernel/src/process/mmap.rs` | `RegionProtection` and PTE conversion support no-access, read-only, read-write, and read-execute. W+X is rejected by protection validation. |
| Stack | User stack setup and guard mappings | exists | `kernel/src/process/spawn.rs::map_main_stack`, `map_user_stack`; `kernel/src/process/layout.rs` | Stack setup maps a 2 MiB region; demand-stack path has `UserStackGuard` regions. ELF startup stack construction handles argv/env/auxv. |
| Thread state | Per-task FS base/TLS register | partial | `Process::fs_base`; `kernel/src/sched/mod.rs` context switch; `kernel/src/arch/x86_64/syscall.rs::thread_spawn` | FS base is saved/restored per scheduled task and native/Linux TLS startup exists. There is no Windows TEB allocation or Windows TLS slot model. |
| Windows context | TEB/PEB and `GetLastError` | missing | Searched process/thread structs, syscall code, and runtime crates | No TEB/PEB structures or Windows last-error state found. `fs_base` can point to a future TEB, but that layout and lifecycle must be implemented. |
| Exceptions | Helios/Linux signals | partial | `kernel/src/arch/x86_64/linux_signal.rs`; `kernel/src/process/signal.rs`; syscall `rt_sigaction`, `rt_sigreturn` shims | Linux signal state and Linux signal-return flow exist. No Windows SEH dispatch, exception directory processing, or Windows unwind registration found. |
| Rust panic/FFI | Panic handling | partial | `kernel/src/panic.rs`; crate-local `#[panic_handler]`; workspace panic profiles | Workspace dev/release profiles use `panic = "abort"`. No general in-kernel `catch_unwind` boundary is available for a Rust Win32 DLL bridge. |
| VM primitives | Map/unmap/protect | exists | `kernel/src/process/mmap.rs::{sys_mmap,sys_munmap,sys_mprotect}`; `kernel/src/arch/x86_64/syscall.rs` native dispatch | Ring-3 native syscall numbers 50/51/52 route to mapping, unmapping, and protection. Helios has Linux ABI shims for mmap/brk and uses the same lower-level region/address-space machinery. |
| VM primitives | Query arbitrary virtual regions | partial | `kernel/src/process/address_space.rs`; `kernel/src/process/region.rs`; syscall mapping code | Kernel-side region ledger and PTE inspection exist. No Win32 `VirtualQuery`-style ring-3 API or Windows-shaped region result was found. |
| VM primitives | File-backed mapping | partial | `kernel/src/process/mmap.rs`; `kernel/src/process/mmap/service.rs` | Linux mmap/private mapping exists, including VFS-backed population paths. No Windows section/object API or Windows file-mapping contract exists. |
| VM primitives | TLS and guard pages | partial | `Process::fs_base`; `map_main_stack`; `MappingKind::UserStackGuard` | TLS register and stack guards exist. General Windows TLS slots and arbitrary guard-page semantics are not present. |
| Handles/synchronization | Process descriptors and wait | partial | `kernel/src/process/fd_table.rs`; `kernel/src/arch/x86_64/syscall.rs::sys_waitpid`; `Process::wait_exit_code` | Native descriptor handles, pipes, events/futex-like waits, and parent-child exit collection exist. No Windows handle namespace/object type system. |
| VFS | Namespace, mounts, path handling | partial | `sunlight-fs/src/vfs.rs`; `sunlight-fs/src/vfs/lookup.rs`; `sunlight-fs/src/vfs/attachment.rs` | VFS has path resolution, mounts, backend capabilities and filesystem policy. No Windows drive letters, per-process root/overlay contract, or Win32 path normalization layer. |
| Bundles | SunApp install/discovery/launch | partial | `sunlight-libc/src/sun_exec/bundle_inspection.rs`; `ipc/src/sunapp_catalog.rs`; `services/sunapp-installer/src/discovery.rs`; `services/sun-exec` | Format-1 SunApps use `Manifest.toml`, catalog metadata, and current Native/Helios/Chronos runtime types. No `Info.sunapp` parser or Windows variant selection. |
| DLL search | Bundle library search | missing | Searched ELF handoff and SunApp inspection/search code | Helios has ELF interpreter/library handoff and some bundle tooling, but no general Win32 DLL search order, bundle `Frameworks` convention, or system proxy lookup. Phase 1 can defer DLL search if the test PE has no imports. |
| Terminal | Tab and terminal model | partial | `services/sunlight-terminal/src/main.rs::{TerminalApp,TerminalTab,SpawnStep}` | Terminal is a multi-tab app; each current tab owns a PTY session, shell PID, terminal grid and UI state. No `TerminalSession` trait or profile/backend abstraction was found. |
| Console | PTY and geometry | partial | `services/pty_server/src/main.rs::PtySession`; `sunlight-tty/src`; `ipc/src/lib.rs::TerminalWinsize` | PTY service, byte streams, resize publication and UTF-8 terminal rendering exist. This is not the requested Windows pipe-plus-console-host path. |
| Console | Windows conhost, screen buffer, modes, input queue | missing | Searched terminal, PTY, TTY, IPC contracts and services | No conhost, pseudo-console handles, Windows console mode API, code-page contract, or CTRL event model was found. |
| Build | Workspace/crate convention | exists | Root `Cargo.toml`; crate manifests throughout tree | Cargo workspace, Rust 2021 crates, shared `ipc` contracts and kernel-owned privileged operations are established conventions. |
| License | License metadata/policy | partial | Crate `Cargo.toml` files; `docs/packages/SUNAPP-FIRST-DISTRIBUTION.md`; no `deny.toml` or `.github` workflow found | Many crates declare MIT; some declare `MIT OR Apache-2.0`. No repository-wide Cargo license gate was found in the inspected locations. New Windows components must use MIT-only code and dependency selection. |
| Helios reuse | Generic scheduler/address-space/VFS/pipe primitives | partial | `kernel/src/sched`; `kernel/src/process/address_space.rs`; `kernel/src/process/pipe.rs`; `sunlight-fs/src/vfs.rs` | Underlying mechanisms are reusable. The Linux ABI conversion, Linux process fields, Linux syscall shims and Linux-specific state are not reusable as-is. |

### Helios syscall translation and closest Windows/NT operations

This summarizes the live compatibility boundary; it does not claim Helios implements all Linux syscalls. Linux number conversion is in `compat-linux/src/lib.rs::translate_syscall`; dispatch and shim behavior are in `kernel/src/arch/x86_64/syscall.rs`.

| NT-like operation | Existing Sanlight primitive | Status |
|---|---|---|
| `NtCreateFile` | Linux `open/openat` translation to native open plus VFS-backed file descriptions; `sys_linux_openat`, `fd_table`, VFS RPC | partial: file open exists; NT object attributes, sharing, dispositions and handle semantics do not |
| `NtAllocateVirtualMemory` | `sys_mmap` / `sys_linux_mmap`, `sys_munmap`, `sys_mprotect`; `AddressSpace` region ledger | partial: mapping primitives exist; reserve/commit split and NT allocation flags do not |
| `NtCreateThreadEx` | Native `ThreadSpawn` syscall and `thread_spawn`; Linux `clone` shim; scheduler task records | partial: thread creation exists, but NT startup/context/TEB contract does not |
| `NtWaitForSingleObject` | `WaitPid`, scheduler sleep/IPC waits, native and Linux futex paths | partial: waits exist for specific objects; no generic waitable Windows handle |
| `NtCreateEvent` | Native IPC endpoints/notifications, eventfd shim, futex | partial: event-like primitives exist, no Windows event object or manual/auto-reset semantics |
| `NtCreateMutant` | Futex and existing lock/synchronization mechanisms | partial: no Windows mutant object, owner-abandonment semantics, or named object namespace |
| `NtQueryInformationProcess` | Process records, `ProcessIsAlive`, process generation, wait exit code | partial: selected process facts exist; no NT process-information-class API |
| `NtTerminateProcess` | Process exit/kill/wait paths | partial: process termination exists through native/Linux contracts, not NT handles/status conventions |
| `NtReadFile` / `NtWriteFile` | Native file descriptors, VFS operations, pipes; Linux read/write translation | partial: byte I/O exists; NT `IO_STATUS_BLOCK`, overlapped I/O and object semantics do not |
| `NtProtectVirtualMemory` | `sys_mprotect` and `RegionProtection` | partial: protection transition exists; NT status/rounding contract does not |
| `NtQueryVirtualMemory` | Address-space region ledger/PTE inspection | partial: kernel has mapping metadata; no NT query classes or ring-3 API |
| `NtClose` | Native descriptor close and handle table | partial: descriptor lifecycle exists; no Windows handle table/types |
| `NtCreateSection` / `NtMapViewOfSection` | mmap and VFS-backed mapping mechanisms | partial: mappings exist; section object/lifetime semantics are missing |
| `NtCreatePipeFile` | Native `pipe`, Linux `pipe2`, `kernel/src/process/pipe.rs` | partial: byte pipes exist; no Windows named-pipe/security/object contract |
| `NtCreateEventPair` | IPC/futex/notification mechanisms | missing as NT object type | A Windows object wrapper and wait semantics would be needed; no new kernel primitive is needed for the Phase 1 leaf executable. |

Relevant Linux translations include read/write/open/close; process exit/exec/fork/clone/wait; mmap/munmap/mprotect/brk; signal operations; file metadata and directory operations; pipe/eventfd; poll/epoll; socket operations; futex; clocks, random, credentials and affinity. Some translate directly to native syscalls, while others are handled by Linux-specific shims or explicitly return ENOSYS. Exact cases and shim constants are documented in `compat-linux/src/abi.rs` and `translate_syscall`.

## 3. Gap list

Ordered by Phase 1 criticality. Size estimates are for a minimal proof, not a production Win32 implementation.

| Priority | Gap and need | Why / deferral | Size | Smallest implementation that unblocks Phase 1 |
|---:|---|---|---:|---|
| 1 | Windows process identity and dispatch route | Required to prove execution went through the Windows ABI stack. | M | Add `Windows` to `ProcessPersonality`; select it in a dedicated early branch in `syscall_dispatch`. Keep Linux translation and state untouched behind its existing predicate. |
| 2 | Minimal PE32+ parser and image mapper | No PE loader exists; a return-42 executable must be admitted and mapped. | M | Support only x86-64 PE32+, bounded headers, loadable sections, image base/relocations only if required by the fixture, executable entry validation, and strict page protections. Reject imports and unsupported features. |
| 3 | Entry/return/exit handoff | Existing ELF startup builds an ELF stack, but PE return behavior and exit result must be defined. | S | Put a kernel-owned return trampoline address on the initial stack; start at PE entry; trampoline captures `EAX` and calls existing process exit completion with that value. Acceptance needs a shell-visible wait receipt. |
| 4 | Windows bundle variant selection | Current SunApp metadata has Native/Helios/Chronos, not a Windows variant. | S | Extend the existing manifest parser/launch selection to recognize a `windows` runtime and resolve a bundle-relative Windows executable. Do not introduce a parallel installer/catalog. |
| 5 | Terminal launch and exit reporting | Current tab starts a shell under a PTY; there is no ABI profile launch or app completion display contract. | M | Add a Windows launch action from the existing shell/terminal path, bind child process to tab/session identity, and display its collected exit code. |
| 6 | Minimal console host connection | The fixed design requires Windows tabs to connect to a Sanlight conhost over pipes. Current terminal input/output is PTY-based. | M | For Phase 1, implement a small user-space conhost with two pipe endpoints, a byte stream, minimal input queue, and one screen buffer; connect the tab to it. Full console modes and control events can wait if the return-42 PE does not use console APIs. |
| 7 | Windows context storage (TEB/PEB) | No TEB/PEB exists. Not needed by a leaf PE that imports and calls no Windows APIs. | M | Defer for the no-import proof. If the test requires `kernel32` startup, allocate a minimal TEB and initialize FS base plus a minimal PEB pointer. |
| 8 | Windows DLL bridge and imports | No Rust `kernel32` bridge or import resolver exists. A no-import entry-point test can avoid this. | L | Defer imports for the leaf PE. If required by test definition, implement only the needed import table resolver and a minimal Rust `kernel32` entry/exit function. |
| 9 | DLL search order / bundle Frameworks | No Windows search mechanism exists. Not needed by an import-free PE. | M | Defer until the first imported DLL; later define bundle-local-first and explicit system proxy paths in the existing bundle resolver. |
| 10 | NT syscall forwarding convention | The design says `ntdll/Nt*/Rtl*` should pass through a Helios-style translation path, but the repository has no Windows syscall-number or calling-convention adapter. | L | Defer for a no-import PE. Before API-using binaries, decide whether a Windows ABI adapter translates NT service IDs into existing Sanlight primitives without changing `ntdll` source. |
| 11 | General Windows object/VM semantics | Reserve/commit, sections, events, mutants, generic wait handles and NT information classes are absent. | L | Defer; none is needed for one mapped image with direct entry return and process wait. |
| 12 | SEH and Windows unwinding | Linux signal handling is not SEH; no Windows unwind registration was found. | L | Defer. The Phase 1 image must not raise an exception or require unwind metadata. |
| 13 | General TLS slots and last-error state | FS base exists, but no Windows TEB/slot semantics. | M | Defer for the leaf proof; later put `LastErrorValue` in TEB and define slot allocation. |
| 14 | License gate | No repository-wide forbidden-license check was found. | S | Set new manifests to `license = "MIT"` and review every direct/transitive dependency’s license before admission. Keep Wine/MSYS2 only as external oracle sources. |

## 4. Exact Phase 1 requirement list

To load an import-free x86-64 PE whose entry code returns `42`, then read exit code `42` from the Sanlight shell/terminal tab, Sanlight needs exactly these **8** things:

1. **A Windows process personality and dispatch selector.** Acceptance: launching the fixture marks the process Windows and existing Helios Linux probes continue through their current route.
2. **A bounded PE32+ parser.** Acceptance: it validates architecture, headers, section bounds, entry-point bounds and rejects malformed/truncated input.
3. **An image mapper using existing address-space primitives.** Acceptance: image sections are mapped into a new address space with writable, executable and read-only permissions applied without W+X.
4. **A defined PE entry ABI and return convention.** Acceptance: a fixture whose entry executes `mov eax, 42; ret` reaches a Sanlight-owned return trampoline safely.
5. **Process exit receipt propagation.** Acceptance: the trampoline records `42`, the scheduler marks the task finished, and the parent’s wait path retrieves `42`.
6. **A Windows bundle launch binding.** Acceptance: a Windows variant in an installed/discoverable SunApp resolves to the PE path and launches as a Windows-personality child.
7. **A terminal tab launch/wait/report path.** Acceptance: the user launches the bundle from the Sanlight shell in a terminal tab and sees exit status `42`.
8. **The minimal pipe-connected conhost session required by the fixed design.** Acceptance: the Windows tab creates/attaches a conhost byte-stream session over pipes, even if the Phase 1 fixture writes no console output.

Not required for this exact test: DLL imports, `kernel32` calls, TEB/PEB, `GetLastError`, additional threads, general NT objects, SEH, full Windows path translation, DLL search order, graphical APIs, drivers, or broad Win32 coverage. If the required fixture instead calls `ExitProcess(42)` or imports `kernel32`, requirements 4 and 8 expand to require a minimal PE import resolver and `kernel32` exit bridge.

## 5. Open questions and assumptions

- **Unknown:** Does “entry point simply returns 42” mean the PE entry directly returns with `EAX=42`, or does it call `ExitProcess(42)`? These are different contracts; the first can be implemented without DLL imports.
- **Unknown:** Is the Phase 1 fixture PE32+ with no imports, relocations, TLS directory, or exception directory? This report assumes an intentionally constrained, import-free x86-64 image.
- **Unknown:** Which existing owner should own Windows personality and PE image admission: kernel `spawn`/`exec`, a Ring-3 launcher service, or a split where Ring 3 validates bundles and kernel maps admitted images? Existing ELF image mapping is kernel-side.
- **Unknown:** How should `Info.sunapp` coexist with the current format-1 `Manifest.toml`? Current SunApp parsing is in `sunlight-libc/src/sun_exec/bundle_inspection.rs`; a new manifest format should extend that owner if the design intends to replace it.
- **Unknown:** Does conhost need only output for Phase 1, or also input, mode flags and resize from the first milestone? The fixed architecture requires conhost and pipes; full Win32 console behavior can be staged.
- **Unknown:** What is meant by “ntdll/Nt*/Rtl* pass through existing Helios-style translation path” at the call boundary? Helios translates Linux syscall numbers after Linux personality selection; no Windows syscall-number mapping or `ntdll` entry ABI was found.
- **Unknown:** Is the MIT constraint about authored code only or every dependency? Existing workspace manifests include some `MIT OR Apache-2.0` crates, so the owner should define whether dual-licensed MIT-available components are permitted. No repo-wide license enforcement was found in the inspected tree.

## 6. Proposed crate/file layout for Phase 1

Reuse existing owners for process creation, VFS/SunApp discovery, and terminal tabs. Add only the Windows-specific boundaries needed:

```text
compat-windows/
  Cargo.toml
  src/
    lib.rs                 # Windows ABI constants, PE/Win32 wire types
    abi.rs                  # Windows process ABI definitions; no Linux-number reuse
    pe.rs                   # bounded PE32+ validation and section plan
    status.rs               # Windows/NT status mapping, only when needed

kernel/src/
  process/
    windows.rs              # Windows personality state and image-load handoff
    pe_loader.rs            # map validated PE plan using AddressSpace/Region APIs
  arch/x86_64/
    syscall.rs              # adjacent Windows personality dispatch selector
    windows_abi.rs           # Windows transition/return trampoline if architecture-specific

sunlight-libc/src/
  sun_exec/
    bundle_inspection.rs    # extend existing manifest parsing for `windows` variant

services/
  sunlight-terminal/
    src/main.rs             # profile/tab launch and exit receipt display
  conhost/
    Cargo.toml
    src/main.rs             # Ring-3 console host over existing pipe IPC
```

Layering notes:

- `compat-windows` should describe Windows ABI/PE data and stay free of kernel state. The current Linux ABI owner is the separate `compat-linux` crate.
- `kernel/src/process/pe_loader.rs` should reuse `AddressSpace`, `MappingRegion`, `RegionProtection`, process spawn/exit lifecycle and existing user-copy validation. It should not introduce a second general memory manager.
- Add the Windows bundle variant to the existing SunApp inspection/catalog/launch path rather than building a second installer or catalog.
- Keep terminal integration in the existing `sunlight-terminal` tab owner. A generic backend trait is absent today; add one only if conhost integration needs it beyond a focused launch path.
- Keep `kernel32` and higher Rust bridges out of the kernel. They are user-space components and can be added after the import-free loader proof.
- New crate manifests should use MIT-only license declarations and dependencies. No new third-party compatibility implementation is needed for the Phase 1 proof.
