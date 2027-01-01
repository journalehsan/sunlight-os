# GEEKBENCH-01 — Trusted GNU PIE startup

2027-01-01 · [Decisions](GEEKBENCH-01-results.json) · [Evidence](geekbench-01-evidence/SHA256SUMS)

## Source and entry paths

The working tree was clean at 73b88c62a. There were no intervening changes
after [00](GEEKBENCH-00.md) and its evidence commit 86cee650d.
[Read-only recheck](geekbench-01-evidence/prior.txt) covers 24 evidence
files and the five original private distribution files. The historical
PARTIAL stands. Generation 10 at 6e907300b7e251315706e88a883d61d0419324be includes
the loader, manifest, tests, fixtures and SSH helper dependency lock.

```mermaid
flowchart TD
  A[Desktop / sun-open] --> B[SunExec registry or bundle manifest]
  B --> C[Terminal console inspection and PTY]
  B --> D[Native executable or port]
  B --> E[Native Windows loader reads PE]
  C --> F[spawn 39]
  D --> F
  E --> F
  S[Interactive shell absolute command] --> F
  F --> G[embedded_bytes_for_path]
  G -->|immutable match| H[Unpublished child]
  G -->|ordinary copied route| I[Acquisition and caller receipt]
  I --> J[VFS OPEN_EXECUTABLE and single snapshot]
  J --> K[PREAD into loader slot and settle CLOSE]
  K -->|recognized PIE once| L[Same VFS path for sibling ld]
  L --> M[Size and SHA-256 binding]
  M --> H
  K -->|static| H
  H --> N[Personality and private address space]
  N --> O[PT_LOAD plans and region reservations]
  O --> P[Stack and saved user context]
  P --> Q[Ordinary VFS inheritance and scheduler publication]
  Q --> R[iretq to static start or interpreter]
  R --> T[Ring 3 linker relocates and starts app]
  O -->|failure| X[Rollback unpublished VM and drop buffers]
  P -->|failure| X
```

* [SunExec](../../sunlight-libc/src/sun_exec.rs) resolves the registry,
  checks metadata, paths, UID 0, write bits, executable mode and no-follow
  open. [Console](../../sunlight-libc/src/sun_exec/console.rs) rechecks
  the system bundle, literal arguments and Program working directory.
  The shell can request an executable directly. It still needs execution
  rights. A direct command does not prove desktop discovery.
  [Windows](../compat-windows/README.md) runs its PE in a native loader
  process with shared authority. No PE passes through the GNU parser.
* [sys_spawn and executable_bytes](../../kernel/src/arch/x86_64/syscall.rs)
  retain embedded-first lookup under vfs_c2j3a_candidate. The copied
  vfs_c2e_candidate path uses [Acquisition](../../kernel/src/arch/x86_64/syscall_executable.rs)
  and [Source](../../kernel/src/ipc/vfs_registration/executable.rs).
  The caller, receipt, epoch, original path and operation survive parking.
  Replay mismatches, cancellation, retirement, rebased roots, short replies,
  allocation failure or changed authority stop launch. No silent fallback.
  Embedded images alone can supply embedded service identity.
* [spawn](../../kernel/src/process/spawn.rs) replaces the address space
  transactionally, restores old state on failure and rolls back an initial
  image before publication. [Ordinary spawn](../../kernel/src/ipc/vfs_registration/ordinary.rs)
  stages VFS inheritance and stream receipts. On resume the scheduler
  enqueues the published child. [init_context](../../kernel/src/process/mod.rs)
  builds the saved frame consumed by [context return](../../kernel/src/sched/context.rs).
  Live exec still requires static preflight. No GNU execve claim.

## Admission and loader corrections

[HLNX01 stamping](../../tools/stamp_helios_elf.sh) disambiguates Linux
ports from native SYSV ELF. It is a packaging and ABI identifier, with no
cryptographic provenance. [Classification](../../sunlight-elf/src/lib.rs)
still treats OSABI 3 or marked images as Linux and unmarked OSABI 0 as
native by default. A static GNU OSABI 3 ET_EXEC can use direct Linux spawn.
Ambiguous unmarked SYSV static files get no new Linux selection.
Recompiled Git and the stamped Qalculate musl port retain their contracts.
Native static linking, native base-image references and the debug-only
handoff fixtures remain separate. No general native dynamic ABI is inferred.

The [fixture manifest](../../tools/helios-dynamic-elf/gnu/Manifest.toml)
selects format 1, terminal, runtime.type helios and runtime.abi gnu-x86_64.
Without the opt-in the existing marker rule remains. [sunpkg](../../sunlight-utils/src/sunpkg.rs)
and SunExec check a 64-byte GNU PIE candidate header. This check alone
cannot identify a working program. It grants no capability. A malformed
or duplicate ABI field fails inspection. Existing system console ownership
checks remain. User installation does not make the user bundle a system
console target. Repository HLNX01 filtering and update checks are unchanged.

For direct spawn, the explicit Linux request comes from PT_INTERP on the
authorized bytes. [GNU profile](../../sunlight-elf/src/gnu.rs) requires an
unmarked little-endian AMD64 ET_DYN with OSABI 0 or 3, PT_DYNAMIC and
one exact /lib64/ld-linux-x86-64.so.2. Only a direct Program child of
/Applications/NAME.sunapp or /home/USER/Applications/NAME.sunapp selects
the sibling ld-linux-x86-64.so.2. Both opens use existing VFS authority.
The [binding](../../kernel/src/process/elf_loader.rs) hashes the acquired
interpreter, repeats application checks and requires ET_DYN without a nested
interpreter. Only this paired path can override SYSV classification. Root
and LD_* or GLIBC_TUNABLES environment overrides are refused for GNU.
There is no guest-global alias, kernel library search or replacement runtime.
Bad path or interpreter leads to rejection, a failed open, size or digest
stops acquisition, and bad plans stop image construction. No application
success follows from the handoff log alone.

The [runtime pin](../../tools/helios-dynamic-elf/gnu/runtime.sha256) covers
the host glibc 2.44+r95+ga19add984c22-1 loader and libc.so.6. The kernel
pins the loader only. Build and staging checks cover libc and the test DSO.
The fixtures request $ORIGIN through RUNPATH. GNU ld owns DSO search,
symbol versions, relocations, TLS and RELRO. Its normal fallback search
is not a sealed dependency namespace. There is no runtime-wide attestation
of later opens. Keep distribution qualification open. The private test
copy contains only the two runtime objects and fixture outputs. [Package
metadata](geekbench-01-evidence/host.txt) lists LGPL-2.1-or-later and
GPL-2.0-or-later. See [GNU libc](https://www.gnu.org/software/libc/) and
[LGPL 2.1](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html).
Supply corresponding sources, notices and relinking rights as applicable
before redistribution, including static linkage obligations. The fixture
[MIT license](../../tools/helios-dynamic-elf/gnu/LICENSE) covers our sources.
No runtime or proprietary binary is in Git.

## Mapping and process state

[ELF program headers](https://gabi.xinuos.com/elf/07-pheader.html) require
load offset and virtual address congruence. [00 headers](geekbench-00-evidence/geekbench6.txt)
show RX at zero, then RW offsets 0x2a0758, [0x4698270](geekbench-00-evidence/geekbench_avx2.txt)
and [0x40347c0](geekbench-00-evidence/geekbench_x86_64.txt). Each RW
address is offset plus 0x200000. The original DynamicImage check capped
p_align at PAGE_SIZE. It rejected even the first load. Commit 58c6f4b7c
retains 4 KiB congruence, accepts 0, 1 and powers of two through 2 MiB,
checks full congruence and enforces the maximum alignment on application
and library bias before emitting plans. Larger values remain unsupported.
No huge pages. The [aligned fixture](geekbench-01-evidence/headers.txt)
uses two loads spanning 4,198,400 virtual bytes and three mapped pages.
The ordinary four-load hello uses five pages. Different linker layouts
preclude attributing the difference to alignment alone.

Static ET_EXEC uses zero bias within [4096, 4 GiB). Dynamic spawn retains
16 MiB windows at 0x20000000 and 0x80000000. No arbitrary ET_DYN library
entry, static PIE or dynamic ET_EXEC support is added. Each image gets at
most eight loads. Validate file and memory extents, checked additions,
entry coverage, mapped PHDR and RELRO before handoff. The mapper checks
PTE collisions, excludes gaps, rejects W+X page unions, reserves regions,
zeros frames and copies exact file contents. BSS uses the zero tail.
The stack stays NX. Executable-stack requests remain unqualified.
PT_DYNAMIC presence is checked for GNU, its contents belong to the linker.

Linux uses a 2 MiB eager stack with 16-byte aligned RSP, argc, terminated
argv and envp, PHDR/PHENT/PHNUM, PAGESZ, biased ENTRY, real and effective
UID/GID, SECURE=0 for unchanged credentials, interpreter BASE, EXECFN,
16 entropy bytes for RANDOM and NULL. Missing entropy aborts setup.
No invented HWCAP, platform, clock or vDSO values. The previous register
extension put envp in RDX even where [GNU startup](https://codebrowser.dev/glibc/glibc/sysdeps/x86_64/start.S.html)
expects a finalizer. Clear RDX for bound GNU and unmarked Linux OSABI 3
static entry. Native and marked ports retain envp. This is a source-level
ABI correction without a reproduced pre-change crash. The interpreter
sets FS through arch_prctl. No kernel TLS emulation was added.

## Acquisition, memory and timing

The [Git sizing decision](../apps/helios-git-executable-acquisition.md)
rounded 4,429,976 bytes to 1,082 pages. The [wire limit](../../ipc/src/vfs_rpc/file_transport.rs)
of 4,431,872 bytes is now an intentional resource bound. Both workers
(83,836,672 and 91,629,552 bytes) independently exceed it and the
16 MiB PIE window. [Capture](../filesystems/vfs-bounded-executable-acquisition.md)
holds the namespace lock through a single read from the authorized handle.
The [service slot](../../services/vfs_server/src/open/snapshot.rs) uses
anonymous private mmap on target. Only that immutable snapshot supplies
successive 4 KiB PREADs. The kernel reserves an exact fallible Vec and
holds one buffer slot through loading. CLOSE precedes the interpreter OPEN.
Drop unmaps the service copy and releases the slot. The loader releases
both inputs after mapping. Pages remain owned by the process until teardown.

For application size A, interpreter size I and 4 KiB rounding R, the
requested peak temporary payload is max(R(A)+A, A+R(I)+I). The second
term applies only to dynamic launches. The mapped process can overlap
the loader inputs. This excludes original storage, transport, allocator
overhead, page tables, stacks and descriptors. The bound for an admitted
application is 8,863,744 bytes even with the pinned interpreter. The two
eight-entry plan arrays have 896 bytes of element capacity on the measured
host ABI. Additional region scratch and allocator costs were not profiled.

| Fixture | File bytes | Temporary payload model | Planned image bytes | Virtual span |
|---|---:|---:|---:|---:|
| static | 856744 | 1716904 | 790528 | 790528 |
| hello | 15968 | 545360 | 20480 | 20480 |
| aligned | 2100832 | 4202080 | 12288 | 4198400 |
| bss | 16000 | 545392 | 8409088 | 8409088 |
| below | 4415096 | 8830584 | 4419584 | 4419584 |
| above | 4447864 | refused | 4452352 | 4452352 |
| worker scale | 91643512 | refused | window refused | unknown |

The [plan replay](geekbench-01-evidence/plans.txt) measures virtual
coverage. Add 266,240 mapped bytes for ld and account separately for any
libc mappings. Figures above are estimates, not physical RSS samples.
The oversized fixture never enters a guest loader buffer in this design.
The hosted slot test accepts the exact ceiling, rejects one byte more and
concurrent use, and verifies reuse. The copied channel tests cover mutation
during transfer, failure and cancellation. These do not establish native
large-file support.

Retain the cap for this change. A configurable increase still doubles
payload and expands lock time. Streaming fresh reads from a mutable handle
loses snapshot isolation. Existing shared mappings grant neither immutable
executable identity nor arbitrary private executable permissions. Prefer
a VFS-owned read-only backing lease for immutable installed content,
with bounded header reads, checked segment offsets, private writable
pages, caller and epoch checks through publication, and release on every
abort or exit. Require a stable generation or reject mutable sources above
the old cap. Qualify page, deadline and ledger budgets before widening the
PIE window. This requires a separate backing contract.

## Reproduction and coverage

Run these commands from the repository root with the pinned host packages.
Generated files remain under target/gnu01. Fixture sources and commands
are [here](../../tools/helios-dynamic-elf/gnu/). Use a clean output directory
for first generation. Run the tests before recording a clean build because
the independent FD harness can refresh its historical lockfile.

```sh
f=tools/helios-dynamic-elf/gnu
bash "$f/build.sh"
bash "$f/qualify.sh"
bash "$f/plan.sh"
bash "$f/tests.sh"
(cd docs/architecture/geekbench-01-evidence && sha256sum -c SHA256SUMS)
```

[Linux samples](geekbench-01-evidence/linux.txt) are fork through wait4
on CLOCK_MONOTONIC, one untraced child each, with per-child ru_maxrss.
All eleven printed GNU startup OK and exited zero. args received alpha
and PROBE=beta and checked auxv. entry uses ld with no NEEDED object.
The large images check both ends. Lazy host paging explains why file
size cannot be used as RSS. Peak observed RSS was 1,916 KiB for the
91,643,512-byte fixture. No attribution of launch subphases, post-exit
memory delta or matched comparison. [Host](geekbench-01-evidence/host.txt)
combines Ubuntu os-release, Manjaro packages and CachyOS. This is a
mixed Linux baseline, with no verified bare-metal Arch admission.
[Hashes](geekbench-01-evidence/fixtures.sha256) and [program headers,
dependencies and symbol versions](geekbench-01-evidence/headers.txt)
identify the actual inputs.

[Hosted runs](geekbench-01-evidence/tests.txt) on x86_64-unknown-linux-gnu
passed Linux ABI 34, ELF 18 (14 original), SunExec 16, sunpkg 17, VFS server
123, FD descriptions 25, VFS registration 166 and bundle resolver 8.
Six ignored cases require external registry or MINIX fixtures.
sunlight-mm discovered zero tests. The registration harness includes
PMM, backing, process identity and settlement checks. Neither the harness
nor planning executes a guest instruction.

## Installed guest

The stopped [Terminal DevVM](geekbench-01-evidence/before.json) originally
held a dirty generation 9. Machine 027e2ea7-2a55-44ae-a3a2-34141f9a19cc,
installation 8e5d2848-c29e-48b4-85e2-861406ec1b15, UEFI Q35, TCG max,
two vCPUs, 4096 MiB, VirtIO GPU, 16 GiB IDE dev/disk.qcow2, separate
Home 966353ea-2dde-4302-8dd8-046ffbbc8b2c and SSH state.
[VM launch](../../tools/vm.py) requires user networking with SSH forwarded
on 127.0.0.1:22953. This target was separate from the protected daily,
VMware and historical storage machines. No installer changes, ISO,
disk cloning or external guest requests were needed.
The first build refused input drift after the SSH helper lock changed.
Only clean generations were deployed.

Use SUNLIGHT_VM_DIR=$PWD/.sunterm-02-vm for every dev.sh operation.
With the VM stopped, copy the local GnuStart.sunapp directory through
mcopy -s into Downloads on home.raw@@1048576, refuse existing destinations
and [read back](geekbench-01-evidence/staged.txt) before launch. The size
control GnuSize.sunapp changes gnustart to gnusize, GNU Startup to GNU Size
and Program/hello to Program/below. Its Program contains the two runtime
objects plus data4400000 as below and data4431872 as above
([hashes](geekbench-01-evidence/size.sha256)). Use build, deploy, start
--headless, verify and version. Compare all three identities before SSH.
The exact commands and outputs are in the guest transcripts. Use stop
before offline readback. FAT short names can appear uppercase in mcopy.

* [Generation 10](geekbench-01-evidence/g10-version.json) passed
  [verification](geekbench-01-evidence/g10-verify.txt). cpufeat showed
  XSAVE, AVX and AVX2 but OSXSAVE and XCR0 AVX disabled. No AVX-dependent
  code was requested. The user inspected, installed and listed the package.
  [Installed hashes](geekbench-01-evidence/installed10.txt) matched.
  Seven dynamic programs exited zero. Static GNU libc reported permission
  denied while applying protection after relocation and exited 127.
* Static load omitted RELRO entirely. [Region policy](../../kernel/src/process/region.rs)
  rejects mprotect outside designated regions. The same validated RW
  interval as dynamic loading can now transition to read-only for unmarked
  Linux ET_EXEC. The plan test locates [0x4b5000,0x4b9000) and rejects
  a non-writable backing plan. No generic permission relaxation.
  [Final generation 11](geekbench-01-evidence/version.json) at
  f4eac3d4b5cc18da336cdc999731d6f3055a6ff8 passed [verification](geekbench-01-evidence/verify.txt).
  Static and all seven dynamic programs printed the expected line and
  exited zero. Their output establishes application entry, including
  real libc initialization where linked. No breakpoint observed the
  interpreter's first instruction. The assembly control has no libc.
  The oversize OPEN returned errno 12 before publication. The next
  4,415,096-byte launch succeeded. Worker-scale guest acquisition remains
  blocked. The controls use native SSH PTY and sh under UID 1000.

[First guest](geekbench-01-evidence/guest.txt) · [First serial](geekbench-01-evidence/serial10.txt) ·
[Final guest](geekbench-01-evidence/guest11.txt) · [Final serial](geekbench-01-evidence/serial11.txt) ·
[Installed readback](geekbench-01-evidence/installed11.txt).
The PTY transcripts strip terminal control sequences and collapse line
redraws to the submitted commands. Serial excerpts retain loader, mapping,
exit, reap, memory and shutdown records. Both packages remain installed
locally with their source bundles in Downloads on the [stopped VM](geekbench-01-evidence/stopped.json).

| Final fixture | PID of first launch | Repeats | Deepest observed stage | Reaped user frames / page tables per exit |
|---|---:|---:|---|---:|
| static | 46 | 0 | PASS output, exit 0, reap | 739 / 10 |
| entry | 48 | 0 | PASS output, exit 0, reap | 583 / 12 |
| hello | 49 | 20 | PASS output, exit 0, reap | 1167 / 15 |
| aligned | 50 | 20 | PASS output, exit 0, reap | 1165 / 17 |
| shared | 51 | 10 | PASS output, exit 0, reap | 1173 / 15 |
| tls | 52 | 10 | PASS output, exit 0, reap | 1167 / 15 |
| bss | 53 | 0 | PASS output, exit 0, reap | 3215 / 19 |
| args | 54 | 0 | PASS output, exit 0, reap | 1167 / 15 |
| above | none | 0 | BLOCKED at OPEN_EXECUTABLE, expected refusal | unavailable |
| below | 56 | 5 | PASS output, exit 0, reap | 2241 / 17 |
| worker scale | none | 0 | NOT_RUN, hosted plan rejected | unavailable |

The 65 repeats used one fifth of the suggested counts because TCG took
about two seconds per launch. All 65 matched stdout and exit status, with
no missing reaps. In total 74 successful fixture launches plus one expected
refusal on the final candidate. The earlier failed static launch remains
in generation 10. The extra 2048 BSS frames agree with the 8 MiB zero
check. The aligned image used two fewer user frames and two more page
tables than hello. Counts are teardown observations, not peak RSS.

[Host PTY timing](geekbench-01-evidence/pty-timing.txt) records seconds
and output bytes per packet. Lines 46–105 total 117.051475 s for 60 mixed
launches through the last prompt. Lines 110–115 total 11.341968 s for five
below-limit launches. These are batch observations from the preceding
command echo packet, including SSH, shell and scheduling. There are no
separate acquisition, mapping, ld, application or true peak RSS timers.
No timing ratio or benchmark score is justified.

The one-second DEV-MEM sample maximum was 278,802,432 bytes used system
wide at tick 3958. Peak sampled kernel heap was 9,307,608 at tick 22559.
The serial loader reported exact Vec capacities matching file sizes.
At ticks 8658, 21059 and 23059 the session returned to 263,847,936 bytes
used, 73,924,608 private, 41 tasks, 117 descriptors, two pending and two
deferred operations, no receipts or grants. Heap use stayed at 4,842,272
through the mixed batch then rose 4,088 bytes after the size batch, with
a corresponding decrease in reusable space. After logout ticks 1158 and
27660 agree on 262,086,656 bytes used, 40 tasks and 114 descriptors, but
live heap differs by 53,184 bytes across the whole session including
package installation. No attribution of that difference or proof of a
plateau. VFS reported zero descriptions and references before shutdown
settlement and before S5. Per-launch executable and interpreter reference
counts were not sampled. Resource settlement therefore remains PARTIAL.

Native utility execution, SSH shell profiles, user listing and [existing
btop 1.4.5](geekbench-01-evidence/control.txt) passed. This installation
did not list Qalculate. Graphical Terminal activation, Qalculate, other
native dynamic applications and guest PE execution were NOT_RUN. Hosted
Windows manifest tests do not establish guest execution. Desktop readiness
was false at both verifier probes. No desktop regression credit is claimed.

## Qualification and independent admissions

| Gate | Decision | Scope |
|---|---|---|
| Architecture audit | PASS | Source trace and installed path |
| Standard Linux ELF admission | PARTIAL | Explicit GNU PIE and OSABI 3 static, limited launch surfaces |
| Existing executable authorization | PASS | Existing VFS checks, hosted denials, no new privileged grant |
| GNU PIE loading and mapping | PASS | Tested spawn profile only |
| 2 MiB alignment | PASS | Actual execution and checked bias |
| GNU interpreter binding and startup | PASS | Pinned sibling and fixture closure only |
| Initial process state | PASS | Tested argv, env, auxv, TLS and static startup |
| Large executable acquisition | BLOCKED | No worker-sized backing or window |
| Bounded loader memory | PARTIAL | Measured capacities and samples, modeled peak |
| Fixture provenance | PASS | Source, pinned runtime and matching readback |
| Arch baseline | PARTIAL | Mixed Linux PASS, verified Arch NOT_RUN |
| Native GNU/Linux fixture execution and PIE entry | PASS | Nine supported programs |
| Native output and exit | PASS | 74/74 final published fixtures |
| Repeated execution and native settlement | PARTIAL | 65/65 reaped, attribution incomplete |
| Existing native application regression | PARTIAL | SSH, utilities and btop |
| Local redistributable SunApp runtime | PARTIAL | User install and direct launch, distribution and lifecycle open |
| Geekbench diagnostic readiness and native startup | BLOCKED | No licensed guest deployment, workers and child lifecycle blocked |
| Native Geekbench help | BLOCKED | NOT_RUN |
| Native Geekbench system information | BLOCKED | NOT_RUN |
| Native CPU benchmark | NOT_RUN | Public submission not attempted |

After the corresponding small GNU gates passed, the [hosted launcher
recheck](geekbench-01-evidence/launcher.txt) used the original 00 parser
driver and the fixture plan driver against the unchanged launcher only.
Two loads, mapped headers and RELRO validated. All five hashes matched
again. No worker replay, packaging or vendor execution. The original CLI
diagnostics require child creation and wait even for help. The selected
loader alone cannot satisfy all seven vendor runtime dependencies.
Worker stack requests and SIMD remain independent limits.

1. **GEEKBENCH-01A** should qualify bounded immutable executable backing,
   a larger checked placement window, dependency identity and per-launch
   release measurements. Keep the existing loader and VFS owners.
2. **LINUX-PROCESS-01** should cover process clone, dynamic execve,
   SIGCHLD and wait4. Current shared-VM threads cannot substitute.
3. **HELIOS-SIMD-01** and **LINUX-SYSINFO-01** should independently
   qualify extended state and authoritative system information.
4. **GEEKBENCH-02** requires vendor authorization and those generic gates.
   Keep CPU qualification and matched Arch comparisons for 03 and 04
   under separate authorization.

Installed Desktop boot, first-request shutdown, warm restart, mount
identity scalability and storage contract retain PASS. Final-close and
resource accounting (15/15) remain CLOSED. Storage-error, native cancellation,
authorization and MINIX-04 remain BLOCKED. No unrelated campaigns reopened.
