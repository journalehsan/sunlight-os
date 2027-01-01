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

## Scope and trust boundary

The local profile is opt-in. The installed native loader remains an ordinary
user process until sealing. Runtime code must be trusted through that point.
The runtime digest and ordered path slots are build inputs. Neither the
catalog, a supplied path nor an application ID grants access. The measured
fixture runtime pins two whole format-1 manifests and two 1024-byte AMD64
console files. The approved identity covers package ID, version, runtime,
entry, dependency list, permissions and exact executable bytes. The
content key is SHA-256 over the NUL-terminated domain sunapp-compute-v1,
the binary manifest SHA-256 and the binary PE SHA-256. It changes on upgrade.
It is unsuitable as a stable storage key by itself. The generic kernel
takes four little-endian words from the selected runtime, checks the slot
and binds the key to one native task. It does not interpret Windows metadata.

1. Publish with sunpkg in the user Applications directory. Resolve through
   the existing catalog or absolute bundle launch and validate the metadata.
2. SunExec checks the managed profile, selects the bundled ELF and constructs
   an empty environment. Spawn verifies runtime input and creates the
   address space. Native parent, UID, session and stream inheritance apply.
3. The fixture runtime requires the exact installed user path, no extra
   arguments and the approved dependency list. It reads and closes the
   manifest and PE, compares every byte and copies only the verified six
   code bytes to the fixed entry page with NOREPLACE and RW to RX. There
   is no second executable read. This is a fixed fixture layout only.
4. SealComputation requires a native owner, nonzero UID, generation-checked
   PTY attachment and no other task in that VM. It accepts no grant request.
   The runtime checks GetPid, Open, Read, Write, IpcCall, ThreadSpawn,
   mmap and a second seal before calling the Win64 entry on its main stack.
   Group exit returns the fixture status to waitpid. The scheduler owns
   cleanup even when no userspace destructor runs.

A PTY tuple identifies a terminal attachment. It cannot replace an Account
session proof for protected mutations. This profile retains the loader's
address space and inherited descriptors. The dispatch restriction prevents
using them through syscalls. It does not scrub memory or create an independent
loader address space. No arbitrary PE, command-line input, active import
binding, guest pointers or shared mappings are qualified. Do not extend
this admission set to arbitrary applications.

## Files, modules and registry

| Selector or object | Current authority and required extension |
| --- | --- |
| C: Program and bundle | Runtime reads exact approved inputs before sealing. No PE file authority. User Home is mutable. A general broker needs a retained read-only installation root and checked dependencies. |
| D: data | Denied. Provision a private native object per verified installation owner and stable package lineage. |
| T: temporary | Denied. Require a per-instance retained root retired with the process. |
| H: user files and explicit shares | Denied. Require explicit native operation and object grants, checked again at use. No implicit cwd or inherited directory grant. |
| Built-in Prism providers | One implementation in the runtime image, private mappings per instance. No external redistributable DLL loading or directory search. |
| HKCU Software | Hosted typed, revisioned private values only. Native state service must authenticate the instance and select an authorized durable namespace before enabling reads or updates. |
| HKLM Software\\Prism | Virtual read-only RegistryFormat in the model. No native settings mapped. Other unsupported operations stay closed. |

The translation layer resolves logical components only. A future file owner
must enforce canonical lookup, rights and retained-object lifetime in VFS.
Neither the host registry adapter nor drive selection is a native capability.
There is no guest HKEY, mutable runtime object service or native Registry
Manager interface yet. Stream inheritance permits native diagnostics before
sealing. All three stream operations are unavailable to guest code.
