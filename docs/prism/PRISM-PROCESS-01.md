# PRISM-PROCESS-01

## Decision before implementation at 07bf10bff

[CORE-02](PRISM-CORE-02.md) and [02A](PRISM-CORE-02A.md) and their ledgers
separate import inspection from execution. The original managed path must
continue to reject even import-free images outside an independently approved
test set.

* Installer discovery uses sender UID and a catalog snapshot. SunShell and
  sun-exec in sunlight-libc resolve the entry and check scope, owner, mode
  and Windows profile. The empty environment limits disclosure. Neither
  command discovery nor the bundled ELF name proves code identity.
* Native Spawn in kernel/src/arch/x86_64/syscall.rs consumes executable
  backing, builds a fresh image via process/spawn and elf_loader, assigns
  credentials, capabilities, account membership where applicable, cwd,
  descriptors and TTY generation. The copied VFS build authenticates the
  source and supports a separate GNU interpreter. Linux translation and the
  tagged native bridge precede ordinary dispatch. Bundle busy keys survive
  children but carry no permission. Native threads share memory and rights.
* Ring 3 VFS owns namespace and permission checks. Retained descriptors
  convey authority. An ordinary user Home directory is no private boundary
  between same-UID applications. IPC service registration and authenticated
  sender credentials, session generation and operation-specific UAC consent
  must remain authoritative. No general delegation follows from installation.
* Prism's built-in providers resolve symbolically. Its exact legacy fixture
  maps R and RX pages and waits for a native thread. Registry views and
  revisioned hosted objects lack a native application-authenticated owner.
  Neither lexical drive translation nor a per-user KV ACL supplies one.

A loader-only filter cannot constrain native syscalls. A new Windows kernel
personality would duplicate userspace policy. Select a generic, irreversible
native computation-only transition in a fresh Spawn image. Pin the runtime
by digest of actual ELF input in the qualification build. Have that measured
runtime verify a closed local package set including exact manifest and PE
bytes, then bind the package digest to the task before invoking any fixture.
Require a non-root session context. Deny all operations except identity
and exit in the restricted phase. Use the existing process lifetime for
mapping release. No guest threads or writable shared objects are needed.
This limited profile grants no storage, IPC, or ambient console authority.
A later broker with authenticated per-operation grants is necessary for
stateful applications. Keep the existing diagnostic and legacy routes intact.
