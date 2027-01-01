# PRISM-PROCESS-01 — PARTIAL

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

## Native evidence

The [ledger](PRISM-PROCESS-01-results.json) gives the independent gates,
full build identities and fixture hashes. Only vm-prism-core-02 was selected.
Its UUID, installation, Home and Applications IDs matched CORE-02A. Checked
the stopped disk digest, both persistent volumes and installed Home files
before deployment. The baseline source was ahead of the installed kernel.
Generation 2 verified on the same boot after one SSH deadline. The initial
build started at 41fab681d was invalidated by edits and never deployed.
All recorded generations matched staging on their boots over UID 1000
SSH. Desktop readiness was false at the initial probes. No desktop claim.
The protected disk and SSH state inode/mtime pairs remained
46644713/1798666699 and 46644714/1798666703. This is a metadata check.

* Generation 2 returned 42. Generation 3 installed both local fixtures via
  sunpkg. Compute41 and Compute43 returned 41 and 43 three times each.
  An extra argument took the inspection route and returned 76. Direct
  Downloads launch returned 126. Removal withdrew compute43. Reinstall
  succeeded. The original fixture returned 42 and btop reported 1.4.5.
  Discard generation 3 admission measurements because the disabled trace
  left its origin at zero.
* Generation 4 timed from VFS source creation across retries to ELF load.
  The second process in a pair failed source acquisition. The existing
  single snapshot slot remains exclusive. The installed Stack test alias
  was unknown. Absolute Program/stack L verified 1536 KiB with a 2 MiB
  limit. Program/threads 4 and Program/native 4 verified GNU and native
  worker joins. All three returned zero. btop reported 1.4.5.
* Generation 5 tried bounded yields on contention. Three of 22 launches
  failed before admission. No overlap established. Removed the two fixture
  packages via the user installer before changing the loader pin.
* Generation 6 waits at most 25 times for 10 ms each through the native
  scheduler before restarting acquisition. No receipt is held by the waiter.
  The slot test only determines retry eligibility. Digest validation still
  applies. Compute41 checks its PID 16,384 times after sealing. Compute43
  checks once. In 11 pipeline pairs both were admitted and reaped every time.
  PIDs 83 and 84 had overlapping initialization in VMs 180 and 182.
  This tests process overlap only. No pipe data or simultaneous PE
  instruction execution was established.

## Measurement method

The ledger summarizes three separate 100-launch SunShell runs. Timing
starts at authenticated source acquisition and excludes catalog lookup and
pre-acquisition backoff. Startup spans ELF load through the seal checks,
including scheduling and tracing. The page walk counts present user mappings
at ELF load, seal and retirement. The maximum sample is a lower bound on
peak residency. Per-process status, VM and descriptor records are filtered
from the actual serial logs. No guest threads, DLL objects or registry
handles were allocated by the restricted code. Their settlement remains
untested.

Generation 4 used Compute41. All 100 tasks returned 41, with 275 user
frames and 12 page tables reaped each and zero descriptors at reap. Before
and after, the guest had 41 tasks and 117 descriptors. System heap went
from 4,817,560 to 4,909,600 bytes. Private bytes rose by 8,192. Generation 5
ran Compute43 after warming up with paired launches. All 100 returned 43.
At ticks 4828 and 21030 the same counters were 41 tasks, 117 descriptors,
4,973,080 heap and 72,912,896 private bytes. This evidence does not
attribute the first increase or establish absence of long-term growth.

Generation 6 ran Compute43 100 times after the pairs. Each launch returned
43, had zero descriptors at reap and used a distinct VM.
Median admission was 33.62 ms and median startup 39.65 ms under TCG.
Spawn trace points across the series spanned 103.29 seconds. Mapped bytes
were 73,728 initially and 1,126,400 at seal and retirement. Every process
released 275 frames and 12 page tables. Ticks 6441 and 18844 both show
41 tasks, 117 descriptors, 4,987,408 heap and 72,912,896 private bytes.
In a separate ten-iteration Compute41 loop Ctrl+C after three completions
returned 130 from sun-exec and sh. The fourth request stopped before
entry. The same counters returned at tick 21144. Cancellation inside
an executing PE is unverified.

Serial extracts by generation cover
[installation](PRISM-PROCESS-01-gen3.log),
[initial stress](PRISM-PROCESS-01-gen4.log),
[contention](PRISM-PROCESS-01-gen5.log),
[final candidate](PRISM-PROCESS-01-gen6.log) and
[cold restart](PRISM-PROCESS-01-cold.log). Timing data includes guest
scheduling and diagnostic costs.

## Compatibility and remaining gates

Host suites passed 23 Prism, 175 combined libc allocator and file operation,
six storage, 400 Terminal/TTY/Chronos (eight ignored), 37 Linux compatibility,
18 ELF, 261 kernel MM2A, 123 VFS (three ignored), 170 VFS registration (two ignored), 17 sunpkg (one ignored)
and one main stack ledger test. These are overlapping suites. No native
Chronos, separate interactive Prism Shell, graphical, dedicated UAC or
session transition matrix. The existing IPC and VFS checks remain in force.
The profile is unavailable without configured measurements and the copied
executable build. Existing Linux personality and legacy loader behavior
remain separate.

The installed 7-Zip manifest, loader and executable hashes match 02A.
Host inspection reproduced the exact [inventory](PRISM-CORE-02A-imports.json)
including 2,387 relocations and 15 covered imports out of 145. None were
bound. Native admission for that package remains blocked independently.
No 7za command was executed in this milestone. The required storage,
authority and console gates were not met. Status 76 for 7za is prior
evidence only. The restricted test set is not a production sandbox.

Before PRISM-WIN32-01, qualify a trusted launcher independent of mutable
bundle contents, a clean guest mapping and handle boundary, durable
installation identity and a native per-operation broker. Require native
denial tests and reboot evidence for data, temp, registry and shared
objects. Then cover CRT startup, stream and argument adapters, exception
support, deterministic authorized DLL loading and the remaining verified
imports. Keep general PE entry closed through those gates.

## Reproduction

Use the already installed isolated generation for repeat tests. Verify
the installation and running build against the ledger before probing.

```sh
export SUNLIGHT_VM_DIR="$PWD/vm-prism-core-02"
test -f "$SUNLIGHT_VM_DIR/dev/installation.json" || exit 1
tools/vm/dev.sh status
tools/vm/dev.sh version
tools/vm/dev.sh start --headless
tools/vm/dev.sh verify
tools/vm/dev.sh ssh
```

Run commands individually in the guest. Use echo $? after individual
commands and inspect serial output for both pipeline children.

```sh
compute41
sun-exec compute43
/home/user/Applications/hello-exit42.sunapp
compute41 extra
sun-exec compute41 | sun-exec compute43
sh -c 'for i in 1 2 3 4 5 6 7 8 9 0;do sun-exec compute41 | sun-exec compute43;echo $?;done'
sh -c 'for i in 1 2 3 4 5 6 7 8 9 0;do for j in 1 2 3 4 5 6 7 8 9 0;do sun-exec compute43;done;done'
btop --version
/home/user/Applications/Stack.sunapp/Program/threads 4
/home/user/Applications/Stack.sunapp/Program/stack L
exit
```

Stop with tools/vm/dev.sh stop and repeat start, verify and probes for
a cold boot. To reproduce the build separately from the preserved guest,
use the same isolated directory and the generation 6 source revision.

```sh
bash tools/build_prism_process.sh
cargo test --lib --target x86_64-unknown-linux-gnu -p compat-windows -p sunlight-state-storage -p sunlight-libc --features compat-windows/process-fixtures,file-ops,dynamic-heap,global-alloc -- --test-threads=1
export SUNLIGHT_COMPUTE_SHA256=8548aba39009ec7fcbfffdcd3497eaad92a4d32a710117237345f685f5eb04cf
export SUNLIGHT_COMPUTE_PATHS=/home/user/Applications/Compute41.sunapp/Program/windows-loader:/home/user/Applications/Compute43.sunapp/Program/windows-loader
tools/vm/dev.sh build
```

Compare fixture hashes with the ledger before deployment. Staging followed
the stopped Home procedure in CORE-02 using mtools at offset 1048576,
only under Downloads/PrismProcess for the final pair. Compare each file
after copying. Use dev.sh stop, deploy, start --headless and verify for
a deliberate update. The guest installer owns publication via
sunpkg install Downloads/PrismProcess/Compute41.sunapp --user and its
Compute43 counterpart. No reinstall is needed for routine tests.

## Final installation

Cold verification authenticated in 18.23 s on generation 6. Compute41 and
sun-exec compute43 returned 41 and 43. The legacy fixture returned 42 and
the extra argument returned 76. Stack and four-worker GNU joins passed
again. btop reported 1.4.5. Sunpkg inspected org.7-zip.7za version 26.07.
Stopped readback matched both final fixture bundles and the original
7-Zip PE. The isolated guest remains stopped with both computation bundles,
Stack, hello-exit42, SevenZip and Downloads sources retained. No protected
VM deployment, public distribution or push occurred.

Gate scope matters. Endurance and exit status cover the fixed computation
profile only. Cold verification covers installed files and launch behavior,
with no application-private state tested. Concurrent instances remain
partial because overlap was observed during initialization only. General
managed authorization, durable identity and native private state remain
prerequisites for a production launch.
