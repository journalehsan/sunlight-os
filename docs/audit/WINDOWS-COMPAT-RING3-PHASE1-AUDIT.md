# Ring-3 Windows Phase 1 Audit

**Audit date:** 2026-12-29
**Scope:** Read-only source audit of ring-3 reachability for a minimal x86-64 PE return-42 proof. No builds or code execution were performed.

## 1. Verdict table

| Capability | Reachable from ring 3? (yes / partial / no) | Evidence (path/symbol/syscall#) | If “no/partial”: smallest kernel change needed |
|---|---|---|---|
| 1. Chosen entry and stack for new task | partial | Native `ThreadSpawn` **22** dispatches to `thread_spawn`; `rdi=RIP`, `rsi=user stack pointer`, `rdx=FS/TLS base`. It creates a task sharing the caller’s address space. It validates these as user addresses and reads 16 bytes at the stack pointer; the first word is also checked as a user address. No check verifies that RIP or the first word is mapped executable. | None for a same-address-space thread. For a PE in a distinct address space, add a process-image spawn contract accepting validated image data/entry/stack, or extend spawn’s loader path. |
| 2. Exit and return capture | partial | `ProcessExit` **20** retires the current native thread; `ProcessExitGroup` **157** terminates the native process group. `sys_waitpid` **32** reads `Process::wait_exit_code()`. A returning thread has no kernel-installed return trampoline; its `ret` uses the word at caller-supplied RSP. | None for same-AS PE thread plus ring-3 trampoline. No kernel change is needed to pass status 42 to the shell through an ELF loader child. |
| 3. FS base/TLS | yes | Native `SetFsBase` **101**, `rdi=base`; `sys_set_fs_base` validates `UserAddress`, writes FS_BASE MSR `0xC0000100`, then updates `Process::fs_base`. `thread_spawn` sets child `fs_base=rdx`. Helios `arch_prctl` maps Linux syscall 158 to internal 1001; `rdi=ARCH_SET_FS (0x1002)`, `rsi=base`. | None for this proof. No TEB or Windows TLS-slot implementation exists, but the loader can set FS base for its own thread. |
| 4. Memory mapping/protection | partial | Native mmap **50**, munmap **51**, mprotect **52**, implemented in `kernel/src/process/mmap.rs`. Anonymous private maps and fixed addresses are supported. W+X is rejected; anonymous RW→RX is permitted. Ordinary VFS file-backed mmap is not generally exposed by the native path. | None if the loader reads PE bytes with file I/O and copies them into anonymous mappings. General file mapping would need kernel/VFS work, but is unnecessary here. |
| 5. Spawn/exec | partial | `Spawn` **39** takes a path and argv and creates a new address space in kernel code; `Exec` **31** takes a path/argv/envp and replaces the current image. `sys_exec` validates an ELF header; `spawn::exec_into_process` selects Native/Linux ELF personality and calls `load_elf`. Shell uses `sunlight_libc::sun_exec` and `spawn_with_stdio_env`. | None for spawning the native ELF loader. If the PE must itself be a fresh child process, add a ring-3-supplied-image/entry process launch path; current Spawn/Exec are path-based ELF routes. |
| 6. Thread startup flags and ABI | partial | `thread_spawn` accepts RIP, stack pointer and TLS base. No stack size, separate argument, or name parameter; the thread inherits the parent name. Kernel initializes the context with zeroed GPRs, RIP/RSP, ring-3 selectors and RFLAGS `0x202`, then sets RDI/RSI from the two stack words. | None for `mov eax,42; ret`, which ignores incoming argument registers. For broader PE startup conventions, a ring-3 trampoline can establish the required register/stack state. |
| 7. Security/stability boundaries | partial | `UserAddress` rejects non-user/canonical-invalid addresses; `mmap` validates range, alignment, flags and collisions; `mprotect` validates full region coverage/ownership and rejects W+X. No seccomp-like filter was found. `thread_spawn` rejects trusted service-manager callers and can fail on thread-slot/resource limits; no ordinary-user UID check was found there. | None for contained same-AS execution. Separate PE process isolation would need kernel support if its distinct address space is mandatory. |

## 2. Evidence and exact behavior

### Arbitrary entry and task creation

The native syscall enum and dispatcher identify `ThreadSpawn = 22` and route it to `thread_spawn` in `kernel/src/arch/x86_64/syscall.rs`.

Its documented arguments are:

```text
rdi = trampoline entry point
rsi = aligned top of thread user stack
rdx = TLS base pointer
```

The function checks `trampoline`, `user_stack_top`, and `tls_ptr` with `UserAddress::new`; copies 16 bytes from `user_stack_top`; treats the first two words as `func` and `arg`; and validates `func` as a user address. It creates the task with the parent’s `AddressSpace::shared_handle()`, calls `init_context(trampoline, user_stack_top)`, sets initial RDI/RSI from those stack words, and stores `tls_ptr` as `thread.fs_base`.

Those checks establish user-range validity and stack readability. They **do not verify that the entry address is mapped or executable**. The caller must provide valid executable mappings or the new thread will fault.

This syscall is callable by ring-3 native processes. The visible role restriction is an early rejection of `trusted_service_manager`; resource exhaustion and an expired account-membership allocation can also reject creation. The ordinary shell/launcher is not rejected by a general UID or capability check in `thread_spawn`.

Syscall **158** routes to `thread_spawn(frame, true)`, the shared-descriptor variant. It still creates a task sharing the current address space.

### New address spaces

There is no ring-3 syscall that takes an arbitrary entry point and stack and creates a new address space around them.

- **Spawn 39** is path based. `sys_spawn` creates a new `Process` using `Process::try_new`, obtains executable bytes from the path, then calls `spawn::exec_into_process`; that loader accepts ELF.
- **Exec 31** is also path based. `sys_exec` reads a user C-string path, argv and envp, obtains file bytes and rejects them unless `sunlight_elf::parse_elf_header` succeeds. On success it replaces the current process image/address space.
- **Fork 30** does not provide an arbitrary-image entry path.

The useful ring-3 composition is therefore: shell spawns a native ELF loader via Spawn 39; the kernel creates that loader’s fresh address space; the loader maps the PE there and starts a same-AS thread at the PE entry. The PE does not receive an address space separate from the loader.

### Exit, return address and wait status

Native `ProcessExit` **20** passes `rdi as i32` to `native_thread_exit`, which calls `process_exit_scoped(code, true)`. Native `ProcessExitGroup` **157** passes `rdi as i32` to `sys_native_exit_group`.

`Process::wait_exit_code()` returns an `i32`, but the native `sys_waitpid` **32** path converts it with:

```rust
let code = (code as u8) as u64;
```

So the parent receives only the low 8 bits. `42` is preserved; negative values are converted modulo 256 (for example, `-1` becomes `255`). The native wait ABI returns the exit code directly in the syscall result, not through a status pointer. `sunlight_libc::waitpid` wraps syscall 32.

`thread_spawn` does not install a default return address. Its initial RSP is the exact user stack pointer provided by the caller. Because the first stack word is also passed to the new thread in RDI, a loader can place the trampoline address there. A PE entry that returns with `ret` pops that address and enters the ring-3 trampoline with its EAX result still available.

### FS base and initial TLS

Native syscall **101** takes the base in `rdi`. `sys_set_fs_base` rejects non-user-range addresses, writes the FS_BASE MSR, and records the value in the current task. `UserAddress::new` checks the address range; the syscall does not require the address to be mapped.

For Helios, Linux syscall **158** is translated to internal dispatcher code **1001**. `sys_arch_prctl` supports `ARCH_SET_FS = 0x1002`, with the address in `rsi`; it delegates to `sys_set_fs_base`.

Thread creation accepts TLS at creation time in `rdx`. New task initialization sets `fs_base` to zero. ELF interpreter handoff can later set a thread pointer in `kernel/src/process/spawn.rs`; there is no kernel-provided TEB/TLS block for native processes.

### Mapping PE bytes from ring 3

Native mmap syscall **50** has:

```text
rdi = address (0 means kernel-selected)
rsi = length
rdx = protection
r10 = flags
r8  = fd
r9  = offset
```

The native path in `kernel/src/process/mmap.rs::sys_mmap` supports anonymous private mapping. For a nonzero address, the caller must use fixed mapping flags; the region must be in the user range, page aligned, and satisfy region collision/replacement rules. `MAP_FIXED_NOREPLACE` refuses collisions. `MAP_FIXED` can replace eligible anonymous mappings, but protected regions such as stacks and ELF segments are not generally replaceable.

The standard native file-backed path is limited: `MAP_SHARED` accepts only the shared-page or memfd handle kinds; the native private file-backed case without a page-population provider is rejected. Linux file-backed mmap can be routed through feature-gated VFS service machinery, but that is not a general native ring-3 file mapping contract. A loader can instead open/read the PE file through existing file I/O, then copy the bytes into anonymous mappings.

`normalize_protection` rejects `PROT_WRITE | PROT_EXEC`. Anonymous private mappings carry `MAY_CHANGE_PROTECTION`, and `MappingRegion::permits_protection` permits valid protection changes for `MappingKind::Anonymous`. Therefore:

- RW anonymous mapping is reachable.
- RX anonymous mapping is also allowed directly.
- RW→RX via mprotect is allowed.
- W+X mapping/protection is rejected.
- Munmap is available through syscall **51**.

The protection transition checks are enforced in the kernel: `sys_mprotect` validates alignment/range and protection, checks ledger coverage and mapping policy, preflights leaves, then commits updates.

### Shell and SunApp launch path

The ring-3 shell uses `sunlight_libc::sun_exec::launch_with_environment` for registered/GUI launch paths and `sunlight_libc::spawn_with_stdio_env` for ordinary child commands. `sunlight_libc::spawn`/`spawn_with_stdio_env` issues syscall **39**, and `sunlight_libc::waitpid` issues syscall **32**.

For SunApps, `sun_exec::launch_bundle` tries Helios, Native and Chronos handling. Helios and Native entries resolve to executable paths and call `spawn_environment`; the Native path requires `RuntimeKind::Native` from `Manifest.toml`. The kernel’s `sys_spawn` then reads executable bytes from that path and loads an ELF. Chronos is a separate DOS path. No Windows runtime or PE process-load route was found.

## 3. Ring-3-only path feasibility

A minimal proof can use existing syscalls like this:

1. Shell launches a small native ELF loader with Spawn 39. This gives the loader a fresh address space separate from the shell.
2. The loader reads the PE file through ordinary file I/O, validates PE32+ structure in ring 3, and maps its image sections into its own address space with mmap 50.
3. It creates RW anonymous mappings, copies section bytes, then applies RX/RO/RW protections with mprotect 52. The PE’s chosen base is possible when the range is free; fixed mapping is subject to the existing region rules.
4. It maps or includes a ring-3 return trampoline. It prepares a thread stack whose first word is the trampoline address and whose second word is an unused argument.
5. It calls ThreadSpawn 22 with `rdi=PE entry`, `rsi=stack pointer`, and `rdx=TLS base` (zero is acceptable for this fixture). The kernel starts the thread at the PE entry in the loader’s address space.
6. The PE’s `mov eax,42; ret` returns to the supplied ring-3 trampoline. The trampoline captures EAX and exits the thread through ProcessExit 20.
7. The loader waits for the thread with WaitPid 32, receives 42, and exits its own process group with status 42 through syscall 157. The shell’s existing foreground child lifecycle can observe/report that exit code.

**Required kernel edits for this exact same-AS proof: none.** The PE thread shares the fresh loader process’s address space; the kernel does not recognize it as a Windows process.

If acceptance requires a distinct address space for the PE itself, the smallest kernel addition is a new or extended process-spawn path that creates a child `AddressSpace`, installs a validated image and initial entry/stack state, and returns a waitable child PID. Current `Spawn 39` cannot do this because it takes a path and follows ELF loading. A Windows personality/ABI dispatch selector would also be required if acceptance requires kernel-visible Windows ABI identity; neither is necessary for the import-free return-42 behavior described here.

## 4. Risk notes

- `ThreadSpawn` lets an ordinary process choose a user-space RIP without checking that it points to executable memory. A bad or malicious entry can fault its own task; it cannot thereby cross into another address space.
- The PE thread shares its loader’s address space and process resources. It can alter loader memory, trampoline code/data, and other mappings. This is adequate for a controlled proof but is not isolation between a Windows application and its loader.
- The loader process inherits the ordinary spawn context, including process capabilities and session restrictions. Keep the loader’s exposed handles and privileges minimal; close descriptors it does not need before starting the PE thread.
- Use `MAP_FIXED_NOREPLACE` where possible, validate all PE offsets and section spans before mapping, and apply final W^X permissions after copying bytes. Those checks can live in the ring-3 loader for this proof.
- Thread slots, physical memory and mapping-ledger capacity are finite. The loader should check all syscall results and let normal process teardown reclaim mappings after completion.

## Registry and Windows service state (roadmap: Phase 1b / Phase 2)

### Governing principle

Sanlight settings are the single source of truth. The Windows registry is a read view generated from Sanlight settings, not an independent database. System keys such as user name, locale, timezone, hostname, display information, and Windows version identity are produced dynamically and are never stored as duplicated state.

No binary hive format is needed. Sanlight's own DLLs (advapi32 and above) translate `RegOpenKey`, `RegQueryValue`, `RegEnumKey`, and `RegSetValue` calls directly into requests to the registry service. Nothing outside this stack reads a hive layout.

### Layering and read precedence

Read precedence, lowest to highest:

1. Generated system values: a read-only view over Sanlight settings.
2. `/etc/win-compat`: bundle-provided customisation, read-only.
3. Per-bundle write overlay: writable and stored under `/state` or the user profile.

`/etc/win-compat` holds custom values a bundle wants for applications that read them. It is declared in the bundle manifest so the broker can turn it into capabilities. Application writes never modify `/etc/win-compat`; they go to that bundle's overlay. Bundles do not pollute each other or the shared root.

The file format is plain text (TOML or JSON): a key tree with typed values supporting `REG_SZ`, `REG_EXPAND_SZ`, `REG_DWORD`, `REG_QWORD`, `REG_BINARY`, and `REG_MULTI_SZ`.

HKLM and HKCR are system namespaces and are read-only from a bundle's point of view. A write to either is redirected into that bundle's overlay.

### Capability mode

The whole root filesystem, including `/etc/win-compat`, is read-only for every bundle. Neither the loader nor any DLL writes there directly. Every mutation goes through the broker. The registry service and lightweight SCM are brokers; they read `/` and write only through the broker path.

The bundle manifest declares which registry keys and values a bundle may read and, separately, which it may write. At load time the broker converts those declarations into capabilities and rejects every request outside the granted set. Registry access is namespaced per bundle: a bundle cannot read or write another bundle's keys or service state unless explicitly granted.

### Registry service

The registry service is a ring-3 service with the working name `wregd`, plus a broker-mediated endpoint. It requires no kernel changes. IPC is local, through a session-scoped endpoint (a Unix socket on the Sanlight socket transport or a pre-authorised pipe). At launch, the broker gives the endpoint and a session token to the loader. The PE thread has no direct access and reaches the service only through the DLL bridge.

In Phase 1, the PE runs as a thread inside the native ELF loader, so the loader holds the handle on behalf of the image. When Phase 2 introduces a separate address space per image, the same contract and capabilities apply; only handle delivery changes.

### Windows service state (lightweight SCM)

The lightweight SCM has the working name `wscmd`. It manages lifecycle and state for "Windows services"; in this scope, a Windows service means a process started with the Windows personality in a Sanlight sandbox or tab. It is not a Windows service host.

Service state is stored under `/state` like every other Sanlight app and is written only through the broker:

```text
/state/win-services/<name>/state       (STOPPED | START_PENDING | RUNNING | ...)
/state/win-services/<name>/pid
/state/win-services/<name>/exit-code    (0..255; the native wait path truncates status to u8)
/state/win-services/<name>/start-type   (boot | system | auto | manual | disabled)
```

Start type, dependencies, and display name come from the bundle manifest and `/etc/win-compat`.

### Scope placement in the roadmap

The registry is not needed for the Phase 1a fixture (`mov eax,42; ret`, with no imports), so registry dependencies do not belong in Phase 1a acceptance criteria. Add the service skeletons in Phase 1b / Phase 2, when the first real DLLs that need the registry (kernel32/advapi32) appear, so the contract is right from the first call. Keep the initial key map minimal and data-driven; extend it only as DLLs require.

## 5. Open questions

- **Not found:** A general ring-3 API to create an address space and supply arbitrary mapped image bytes, entry and stack for a new child.
- **Not found:** A Windows process personality or Windows syscall dispatch table.
- **Not found:** A kernel check that the `ThreadSpawn` RIP is mapped executable; the inspected code checks user-address validity only.
- **Not found:** A general native file-backed private mmap implementation for ordinary VFS files. The native mmap path handles anonymous memory and constrained shared-page/memfd cases; loader file I/O plus anonymous mmap is available.
- **Not found:** A documented native Windows entry-register or stack ABI. The existing thread primitive supplies RDI/RSI from the two words at the initial stack pointer and zeros the other initial GPRs.
- **Not found:** A repository-wide seccomp-like syscall filter in the inspected dispatcher/process paths.
- **Resolved for Phase 1a by the roadmap above:** The import-free fixture runs as a same-address-space thread of a native ELF loader. A separate address space per image is a later Phase 2 contract.
- **Unknown:** Whether the planned bundle manifest will add a Windows variant to existing `Manifest.toml` or use `Info.sunapp`. Current launch code recognizes Native/Helios/Chronos; Windows metadata is not present.

The source audit was read-only. The roadmap contract above and its docs index link are documentation-only additions; no code or builds were run.
