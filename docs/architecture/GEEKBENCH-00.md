# GEEKBENCH-00 — Geekbench 6 on Helios

**2027-01-01 · Audit PARTIAL · Native startup BLOCKED · No scores**

Geekbench **6.7.3** completed Linux help and system identification. Even these
commands launch a separate worker process. Three independent checks explain
why a release SunApp cannot currently reach that point. SunExec rejects the
unmarked entry, the dynamic ELF parser rejects its 2 MiB alignment, and the
release interpreter binding accepts only a specific musl runtime. Further
barriers include worker size, process creation and child status collection.

The [results ledger](GEEKBENCH-00-results.json) separates admissions from
individual gates. All observations refer to clean source
`53105b63e7f5cf9926bd2430869136179d2d0370`. There were no later commits at
entry. The three commits after `1d274cf37` concern shutdown testing and
documentation. No guest or compatibility code changed in this audit.

## Acquisition and permitted use

Primate Labs' [legacy downloads](https://www.geekbench.com/legacy/) link to
[6.7.3 for Linux x86_64](https://geekbench-cdn.b-cdn.net/Geekbench-6.7.3-Linux.tar.gz)
and list Ubuntu 18.04 LTS 64-bit or later. Arch and Helios have no assurance
from that listing. The current main download is a different major release.
No verified local copy was found. One HTTPS download, 228,095,555 bytes,
expanded to 500,138,085 regular-file bytes. Archive SHA-256
`9b50bfa3e99007f3ebb1fa3e58732204b88834f24af528ab69c363052b5f4b52`.
Provenance rests on the official link, successful extraction, executable
banner and local digests. No independent vendor checksum or release date
was established. December 15, 2026 is the archive members' date.

[Full listing](geekbench-00-evidence/archive.txt) and
[per-file hashes](geekbench-00-evidence/files.sha256) cover all five files.
No separate libraries, documentation, license text, configuration, extra
architectures or helper files shipped. The launcher and both workers stayed
unchanged. All five hashes matched before and after the diagnostics.

The [Geekbench 6 EULA](https://www.primatelabs.com/legal/eula-v6.html)
§§1–5 governs this review. The user accepted it and authorized documented
Linux CLI diagnostics only.

| Operation | Decision |
|---|---|
| Local Linux installation | Conditional on eligibility, platform, named user and device rights. Personal use is restricted to personal or household devices outside business use. Pro has separate entity and user conditions. Private temporary extraction only here. |
| SunApp including unchanged files | No express repackaging or extra copying permission established. Obtain vendor clarification for the target platform and local layout before packaging. Pre-release use also requires publication rights. Design only. |
| Runtime libraries | Separate grants apply. Prefer an existing licensed runtime. Review glibc LGPL and libgcc GPL/runtime exception terms, actual build notices and source obligations before supplying anything. No runtime copied. |
| Automation | §4 restricts automated access to documented allowances. No unattended benchmark loop, unlocking, disassembly or modification. |
| Results | Personal results require upload. The installed edition announces internet access and automatic Geekbench Browser upload. Offline use requires an eligible license such as Pro and its documented workflow. Pro upload is discretionary under §2. Neither a score run nor publication was authorized. |
| Sunlight Online | Redistribution prohibited under the reviewed terms. No payload, installer, mirror, key, credential or redistribution recipe. |

## Binary and runtime inventory

Each link contains the complete ELF header, program headers, segment sizes,
dynamic tags, notes, version needs by provider and relocation counts.

| Image | Bytes | Entry before bias | TLS zero bytes | GNU stack | Observed role |
|---|---:|---|---:|---|---|
| [geekbench6](geekbench-00-evidence/geekbench6.txt) | 3,484,424 | 0x1c7b0 | 16 | RW | Launcher, waits for child |
| [geekbench_avx2](geekbench-00-evidence/geekbench_avx2.txt) | 91,629,552 | 0x3aeef0 | 96 | RWE | Selected for both traced commands |
| [geekbench_x86_64](geekbench-00-evidence/geekbench_x86_64.txt) | 83,836,672 | 0x3a3d70 | 96 | RWE | Alternate worker, never forced |

All are little-endian ELF64 GNU OSABI 3 AMD64 ET_DYN PIE, with PT_INTERP
`/lib64/ld-linux-x86-64.so.2`, PT_DYNAMIC, two RX/RW PT_LOADs aligned
to 0x200000, PT_TLS alignment 8, RELRO, SYSV and GNU hash tables and Linux
ABI note 3.2.0. No GNU property establishes an ISA floor beyond the target.
Workers request executable stacks. The trace proves no need to grant RWX
by itself. Keep NX and W^X, test actual behavior under an approved policy
and escalate incompatibility to the vendor if necessary. No header edits.

All three need the same seven objects. The [provider graph](geekbench-00-evidence/providers.txt)
records exact package versions, hashes and outgoing edges. The loader has
no further NEEDED entry. libdl.so.2 and libpthread.so.0 need libc.so.6,
which needs the loader. libm.so.6, librt.so.1 and libgcc_s.so.1 each need
both libc and the loader. These seven form the smallest observed loader
closure on this host. A legally deployable minimum remains unresolved.
No RPATH or RUNPATH was found. Both traces use the system cache.
The launcher requires versions up to GLIBC_2.15, workers up to GLIBC_2.27,
and all use GCC_3.0, GCC_3.3 and GCC_4.2.0. See the individual reports
for every intermediate version. Comparing distinct versioned undefined
symbols against the union of defined dynamic symbols (normalizing @@ to @)
found zero missing among 169, 595 and 600 respectively
([selected imports](geekbench-00-evidence/imports.txt)). This checks names
and versions only. Relocations include RELATIVE, 64, GLOB_DAT and JUMP_SLOT.
The alternate worker's binding and TLS remain untested.

[Runtime library opens](geekbench-00-evidence/optional.txt) separate the
six DSOs seen with system identification from additional help discovery
and their direct dependencies. The interpreter is loaded by the kernel.
Help opened OpenCL, Vulkan, Mesa drivers, LLVM, libstdc++, zlib and zstd
among others. Successful open alone does not establish symbol use. None
of those is a direct NEEDED entry of the benchmark. No separate crypto
or network DSO requirement was established. Worker imports include dlopen,
dlsym, socket and connect. No socket syscall or reporting path was observed.
CPU workload and submission closures remain unknown.

## Linux observations

[Host snapshot](geekbench-00-evidence/host.txt) records an Alder Lake-P
i7-1260P, 12 physical cores, 16 logical CPUs allowed (0–15), about
31 GiB RAM, intel_pstate powersave, CPU0 limits 400–4700 MHz, thermals,
load and storage. The execution context reports container-other with
seccomp, Manjaro release 27.2 packages, glibc 2.44, CachyOS kernel
7.2.4-1-cachyos and Ubuntu 24.04 LTS in os-release. Geekbench prints
Ubuntu. Process visibility is limited. This cannot certify bare-metal Arch.

[Command log](geekbench-00-evidence/diagnostics.txt) ·
[help](geekbench-00-evidence/help.txt) ·
[traced sysinfo](geekbench-00-evidence/sysinfo.txt) ·
[untraced sysinfo](geekbench-00-evidence/sysinfo-untraced.txt).
Both direct and traced invocations exited 0. No version switch is listed.
Use the banner. Help lists -h/--help, --sysinfo, --unlock and --cpu
(the default). Vulkan options appeared only in the traced environment.
OpenCL discovery warned with -1001. Cache values varied between the two
system reports, including L2 2 MiB versus 1.25 MiB. Hybrid core placement
is a possible cause. The reported 4.70 GHz matches a maximum frequency
query and cannot establish sustained speed. No traced time is a score.

* **Startup.** [Events](geekbench-00-evidence/events.txt) show FS setup,
  robust list, rseq, stack limits, nonblocking randomness, private wake,
  executable path lookup and opening geekbench.plar. The launcher blocks
  signals, uses process clone with CHILD_CLEARTID, CHILD_SETTID and SIGCHLD,
  then waits by PID. The child execs the sibling AVX2 worker, passing the
  original argv0 and option. It opens both PLARs including the 316,571,967
  byte workload archive, probes .geekbench6 under home and beside the
  executable, exits zero and returns normal wait status. No direct worker
  invocation is an equivalent test.
* **System identification.** Two processes, no further clone. The worker
  reads affinity, sysinfo twice, uname, os-release, DMI, network interface
  metadata, CPU online list and package/core/cluster IDs, CPU0 maximum
  frequency, urandom and the proc UUID endpoint. See [normalized opens](geekbench-00-evidence/queries.txt).
  It sleeps five seconds via relative CLOCK_REALTIME. No observed reads of
  /proc/cpuinfo or /proc/meminfo. Cache and model derivation cannot be
  attributed to a syscall. No clock_gettime trap was seen. vDSO calls and
  instructions such as CPUID are invisible to this trace.
* **Help only.** Two processes plus one worker thread via clone3, with
  shared VM, files, FS and handlers, explicit TLS and TID words. RT signal
  installation, guard advice, batch scheduling, affinity, nice 19, thread
  naming, DRM queries, realtime WAIT_BITSET with and without PRIVATE,
  page discard and thread exit occurred in this path. These observations
  cannot establish mandatory CPU test behavior.
* **Unobserved.** No CPU workload, result generation, upload, offline
  export, workload thread peak or resource sample. No failed score attempts.
  The initial denied strace invocation failed before benchmark exec.

## Compatibility matrix and execution boundary

The [47-row Linux x86_64 matrix](geekbench-00-evidence/syscalls.tsv)
counts syscall entries once across all descendants, excluding resumed
lines and signals. Help has 44 types / 2,757 entries and sysinfo 33 / 867.
The [hosted dispatcher replay](geekbench-00-evidence/routes.txt) covers
every number from the host UAPI header through [translate_syscall](../../compat-linux/src/lib.rs#L377).
Negative codes are internal selectors. Follow them through
[Linux dispatch](../../kernel/src/arch/x86_64/syscall.rs#L703) and the
[handler table](../../kernel/src/arch/x86_64/syscall.rs#L1666).
Seven return the default -38. Five more lack the observed operation despite
a route. 25 are partial and ten unverified. Missing means the observed
form is unavailable, including optional probes. A dash in hosted_subset
means no extra test credited beyond route replay. Other tags refer to the
[48 hosted tests](geekbench-00-evidence/tests.txt). No exact Geekbench
native sequence is qualified. Earlier [coverage](../Helios_LinuxCompat/coverage.md)
is historical, particularly for clone and futex. Follow-up numbers map below.

### Launch and ELF

1. **Preflight stopped before discovery.** User installation can copy
   bundles under [SUNAPP-INSTALL-01](../packages/SUNAPP-INSTALL-01.md).
   [SunExec](../../sunlight-libc/src/sun_exec.rs#L1001) restricts Helios
   selection to registry or /Applications and validates UID 0, modes,
   executable and HLNX01. [Terminal](../../sunlight-libc/src/sun_exec/console.rs#L15)
   revalidates the system path. No unmodified file has that marker.
   Even a protected system installation would reach UnsupportedRuntime
   assuming prior checks passed. Fixture exceptions are path-specific.
2. **Hosted experiment only.** [Actual parser results](geekbench-00-evidence/parser.txt)
   show Linux personality via OSABI 3 on each file and InvalidSegment in
   [DynamicImage](../../sunlight-elf/src/lib.rs#L409). The first load's
   alignment exceeds PAGE_SIZE. Static parse requires ET_EXEC.
   [Live exec](../../kernel/src/arch/x86_64/syscall.rs#L5232) also performs
   static preflight. Support larger congruent alignments with checked
   bias, overlap, overflow and rollback tests before accepting these images.
3. **Runtime.** [Release binding](../../kernel/src/process/elf_loader.rs#L175)
   authenticates one sibling musl loader under vfs_c2e_candidate. GNU
   handoff requires debug assertions and probe features with an embedded
   resource. Its 0x20000000 PIE and 0x80000000 interpreter biases and
   16 MiB interpreter window are fixture choices. [Stack setup](../../kernel/src/process/spawn.rs#L613)
   supplies argv, envp, PHDR/PHENT/PHNUM, pagesize, entry, credentials,
   SECURE and interpreter BASE, plus EXECFN, entropy-backed RANDOM and
   NULL. Verify alignment, feature inputs, dynamic TLS, version lookup,
   lazy binding, dlopen, fixed file mappings, BSS and RELRO with a matched
   GNU user loader. No kernel symbol resolver or host library search.
4. **Worker acquisition.** The [wire ceiling](../../ipc/src/vfs_rpc/file_transport.rs#L325)
   is 4,431,872 bytes. [VFS snapshot allocation](../../services/vfs_server/src/open/snapshot.rs#L31)
   accepts the launcher size but neither worker. This executable ceiling
   does not apply to ordinary data reads. Qualify bounded immutable backing,
   authority, memory pressure and last-close settlement before scaling.
   The [128 MiB repository download limit](../packages/SUNAPP-REPO-02.md)
   is separate and grants no publishing rights.

[Native C/C++](../Helios_LinuxCompat/runtime-linkage-audit.md) requires
native linking. [Git](../../Git.sunapp/README.md) runs its qualified static
Linux build unchanged from the port artifact. [Qalculate](../apps/helios-qt-interactive-qualification.md)
demonstrated interactive Qt on a prepared Alpine/musl stack, with a
[stamped input](../apps/helios-qt-dynamic-release.md#L113),
specific libraries and platform integration. [Musl handoff](../apps/helios-musl-handoff.md)
and [diagnostic ELF fixtures](../audit/helios-dynamic-elf-handoff.md)
do not certify arbitrary upstream GNU PIEs.

### Process, time and extended state

[Thread validation](../../compat-linux/src/clone.rs) and
[clone](../../kernel/src/arch/x86_64/syscall.rs#L4732) support bounded
shared-VM threads. The launcher instead requires an independent child.
Both this clone form and [wait4](../../kernel/src/arch/x86_64/syscall.rs#L9306)
return ENOSYS. Ordinary fork and vfork are also contained. Native spawn
cannot supply fork return paths, independently mutable memory, fd inheritance
and wait status by translating a number.

[Static parity](../Helios_LinuxCompat/runtime-parity-smoke.md) covers two
workers, TLS, joins, I/O and reap. [SIG-01](../Helios_LinuxCompat/helios-sig01.md)
covers SIGUSR1 return including XMM15. Neither covers glibc's RT signal
above 32 or [futex](../../kernel/src/arch/x86_64/syscall.rs#L4955)
WAIT_BITSET. Exercise clone3 fallback, FS isolation, TID publication and
clear on exit, robust owner death, lost-wake races, interruption, deadlines
and group teardown under SMP. Validate [EEVDF](../../kernel/src/sched/mod.rs#L1431)
selection, migration, fairness, accounting and CPU masks against scheduler
state. [Clock dispatch](../../kernel/src/arch/x86_64/syscall.rs#L10893)
handles realtime and monotonic. Test precision, sleep overshoot, cross-core
monotonicity and load separately. No workload CPU-time or rusage trace exists.

The Linux worker reports SSE2, SSE3, PCLMUL, FMA3, SSE4.1, AES-NI, AVX,
AVX2, SHA, VAES and AVX-VNNI. Host flags also include SSE, SSSE3 and
SSE4.2. These are capabilities, not a mandatory instruction list.
GET_XCOMP_SUPP returned 0x207 including YMM. Helios
[arch_prctl](../../kernel/src/arch/x86_64/syscall.rs#L9285) only sets FS.
[CPU initialization](../../kernel/src/arch/x86_64/cpu.rs#L24) enables
x87/XMM and clears CR4.OSXSAVE. Per-task FXSAVE64/FXRSTOR64 saves 512
bytes. CPUID hardware AVX alone cannot authorize YMM use. Reuse
[cpufeat](../../cpu-utils/src/cpufeat.rs) to check OSXSAVE before XGETBV
and require XCR0 bits 1 and 2 for AVX. Reuse the
[2/4 CPU FP probe](../native-std-foundation.md#L89), add migration, signals
and cross-task isolation. Qualify per-CPU XSAVE/XRSTOR sizing, masks, reset
and signal frames before enabling wider state. Leave feature detection
untouched. No guest CPUID dump or evidence of automatic baseline worker
selection here.

### System information

[uname](../../kernel/src/arch/x86_64/syscall.rs#L9844) returns SunlightOS,
the build version and Helios static Linux ABI. Preserve that identity even
if the application labels its own platform Linux. [Procfs](../../kernel/src/linux_procfs.rs)
provides stat, uptime and meminfo. [Self executable](../../kernel/src/arch/x86_64/syscall_procfs.rs#L79)
depends on the recorded executable path. Verify it after worker exec.
[Affinity](../../kernel/src/arch/x86_64/syscall.rs#L9372) derives an online
mask. Linux sysinfo has no route. Use authoritative scheduler, memory and
time snapshots for its layout and units. Supply topology and cache from
validated per-CPU discovery, frequency only from a meaningful source and
firmware data only where permitted. The queried sysfs tree, UUID and DMI
coverage are unqualified. Keep unavailable values absent and device
identifiers private. Do not copy a Linux os-release. Networking for automatic
upload would additionally require authorized DNS, transport and trust roots.
[Linux sockets](../../kernel/src/arch/x86_64/syscall.rs#L11431) admit limited
Unix and route netlink operations, excluding Internet sockets here.

## Local SunApp design and native decision

Proposed format 1 fields for `Geekbench6.sunapp/Manifest.toml`, following
[Git](../../Git.sunapp/Manifest.toml). This is a design constraint only.

| Section | Fields |
|---|---|
| bundle | format = 1 |
| application | id = "org.sunlight.helios.geekbench6", name = "Geekbench 6", version = "6.7.3", kind = "terminal" |
| runtime | type = "helios" |
| entry | executable = "Program/geekbench6", working_directory = "Program", arguments = ["--sysinfo"] |

Keep all five original siblings in Program. Reserve Resources for permitted
presentation assets. Prefer a verified shared GNU runtime. A future private
Program/lib would require separately licensed matching DSOs and an
authenticated loader mapping. No ambient LD_PRELOAD or host paths. Use
ordinary Terminal PTY, authenticated HOME and session environment. Keep
user state under that home, respecting the observed .geekbench6 lookup.
No writable package tree or embedded credentials. The intended user scope
requires generic launch authorization. Do not fall back to a privileged
install. Avoid an empty argument vector because the default runs the CPU
benchmark. Check argument delivery at the Terminal boundary before use.

[Read-only DevVM status](geekbench-00-evidence/excluded-vm.json) and
[version](geekbench-00-evidence/excluded-version.json) confirm the isolated
shutdown VM 33322da4-9377-4aef-a40a-660c2230977d, installation
1431a452-6a67-413b-bf3d-4af52f511d4c, stopped at generation 9. Staged and
installed clean alpha-minix hashes match. Running is null. The historical
[running match](shutdown-lifecycle-01-evidence/version.json) belongs only to
[SHUTDOWN-LIFECYCLE-01](SHUTDOWN-LIFECYCLE-01.md), BIOS Q35 TCG max,
2 vCPUs, 4096 MiB, 4 GiB IDE, guarded VirtIO test storage, no network.
QEMU here is 11.2.0 with about 164 GiB host storage free. The default
running generation 63 VM e44cea13-571a-4ca5-99f5-d9b683f4869f is protected
and stale for this purpose. No approved fresh target with a matching running
identity was identified. No boot, deployment, disk duplication or VMware use.

**No native invocation.** Authorization stops at Linux diagnostics and the
package fails the admission review. The deepest successful program-related
step on Helios code was hosted personality classification. No manifest
discovery, launch, guest process, exit status, linker diagnostics or workload
exists. The parser failure is a hosted observation. No speculative correction
was made. These gates require general policy, loader and lifecycle work.

## Measurement protocol

Keep bare-metal Arch and later bare-metal SunlightOS in their own paired
series. No suitable isolated Arch VM was identified. Provision a separate
Arch installation and a dedicated authorized SunlightOS test installation.
Use the same physical host and QEMU binary, Q35, identical firmware,
4 vCPUs (1 socket × 4 cores × 1 thread), 4096 MiB, KVM host CPU with
identical exposed flags, equal dedicated disk geometry/controller/cache,
network mode and power settings. Verify KVM access first. /dev/kvm is absent
in the current context. A TCG max pair is a separate diagnostic series.
Never pool accelerators or compare the historical 2-CPU guest to 4-CPU data.

Pin vCPU threads to the same physical cores of the same class, reserve
separate emulator capacity, record SMT siblings, microcode, governor,
frequency limits and guest-visible CPUID/XCR0. Recheck cache, topology,
worker choice, runtime hashes and exact five-file identity. Label differing
ISA paths explicitly and withhold like-for-like ratios when they diverge.
Use identical licensed result modes. Obtain separate execution and publication
approval first. Run sequentially, alternate guest order across rounds,
start at comparable idle load and temperature and log throttling. Retain
all failures and valid lows. At least three complete official CPU runs per
configuration, without tracing or workload selection. Preserve original
outputs privately. Record public URLs only when authorized.

Use the record in [results](GEEKBENCH-00-results.json) once per configuration.
Measure monotonic wall time and process-tree CPU seconds, peak RSS and
process/thread maxima externally at a fixed recorded cadence. Record whether
RSS sums double-count shared pages. CPU percent is 100 × CPU seconds / wall
seconds. Per score report minimum, median, maximum and range / median × 100.
Only after equivalence checks compute 100 × SunlightOS median / matched
Arch median separately per score. Separate runtime, scheduler, memory,
storage and virtualization effects. Use [CompatBench](../audit/benchmark/r1-helios/guest-command.txt)
controls for syscall, IPC, open/close and storage costs, with targeted
allocation, synchronization and scheduler probes. Never pool unrelated
scores or rewrite historical data.

## Qualification and dependencies

| Gate | Decision | Evidence or gap |
|---|---|---|
| Official acquisition | PASS | Official CDN and local verification |
| Version and identity | PASS | Banner and five hashes |
| License and packaging review | PASS | Restrictions recorded, no distribution |
| ELF inventory | PASS | Three metadata reports |
| Runtime graph | PARTIAL | CLI observed, no workload or submission |
| Syscall matrix | PASS | All 47 observed diagnostic calls only |
| Dynamic linker readiness audit | PASS | Hosted rejection and release policy traced |
| CPU and SIMD | PARTIAL | No guest feature or extended-state qualification |
| Threading and scheduler | PARTIAL | Diagnostic paths only |
| System information | PARTIAL | Linux inputs observed, native parity absent |
| Arch command line | PARTIAL | Linux diagnostics PASS, mixed OS identity |
| Arch CPU baseline | BLOCKED | No authorized score workflow or verified bare metal |
| Matched VM method | PASS | Design only, Arch VM NOT_RUN |
| Local bundle design | PASS | Format and launch constraints identified, packaging blocked |
| Initial native execution | BLOCKED | Stopped at preflight, guest execution NOT_RUN |
| Roadmap | PASS | Dependencies below |
| Regression preservation | PASS | 34 Linux ABI and 14 ELF tests, no runtime changes |

1. **GEEKBENCH-01 — trusted GNU PIE startup.** Use redistributable fixtures
   with OSABI 3 and 2 MiB alignment. Test secure user launch, interpreter
   binding, small and worker-sized immutable images, exec, stack policy,
   relocations and TLS. Preserve malformed and unauthorized rejection.
2. **02 — process and thread lifecycle.** In parallel test process clone,
   independent address space, exec, SIGCHLD, wait4 and failure cleanup.
   Then test glibc synchronization and fallbacks with the 01 runtime.
3. **03 and 04 — CPU state and system information.** Run existing FP and
   affinity controls first. Validate truthful feature selection and topology
   independently. Require wider state only for paths that use it.
4. **07 — local qualification** after vendor rights, 01–04 and a verified
   disposable installed target. Check Terminal discovery, arguments,
   both diagnostics, exit, rollback, VFS settlement and orderly shutdown.
5. **05 — standard CPU execution** after 07 and licensed result collection.
   **06 — matched Arch comparison** after equivalent valid runs.
   **08 — bare metal** requires independent hardware qualification.
6. **WIN-00 — future audit only.** [Current PE support](../compat-windows/README.md)
   runs an AMD64 fixture on a native loader thread with shared authority.
   Audit the separate Windows binary, isolation, PE imports, DLL search,
   relocations, NT/Win32, TLS, waits, virtual memory, clocks, topology,
   SIMD and reporting. Share Helios mechanisms, keep Arch/Linux,
   Windows/Windows and each SunlightOS personality as four distinct series.

Installed Desktop boot, first-request shutdown, warm restart, mount identity
and storage contract retain PASS. Final-close and resource accounting (15/15)
remain CLOSED. Storage-error, native cancellation, authorization and MINIX-04
remain BLOCKED. MINIX is experimental. No installer changes or new native
regression credit.

## Reproduction and evidence

Verify [checksums](geekbench-00-evidence/SHA256SUMS) inside the evidence
directory. The private digests identify excluded raw logs, not repository
files. For an authorized extraction use sha256sum against files.sha256,
readelf -Whldn and -WV for headers and needs, -Wr for relocation counts
and --dyn-syms -W for imports. Inspect providers with -Wd. Count strace
entries by PID and syscall name before the opening parenthesis. Exclude
resumption lines. Events are selected and addresses reduced. Queries collapse
CPU and interface names. Do not publish raw buffers. Rebuild the hosted
read-only checks from the repository root with these commands.

```sh
d=docs/architecture/geekbench-00-evidence
(cd "$d" && sha256sum -c SHA256SUMS)
t=target/x86_64-unknown-linux-gnu/debug
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-elf -p sunlight-compat-linux --lib
cargo build --offline --target x86_64-unknown-linux-gnu -p sunlight-elf -p sunlight-compat-linux
rustc -C panic=abort --edition 2021 "$d/routes.rs" --extern sunlight_compat_linux="$t/libsunlight_compat_linux.rlib" -L dependency="$t/deps" -o "$t/gb-routes"
"$t/gb-routes" | diff -u "$d/routes.txt" -
rustc -C panic=abort --edition 2021 "$d/parse.rs" --extern sunlight_elf="$t/libsunlight_elf.rlib" -L dependency="$t/deps" -o "$t/gb-parse"
# Pass one verified local ELF path to gb-parse. It only reads the file.
```
