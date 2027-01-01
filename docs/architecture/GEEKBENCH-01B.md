# GEEKBENCH-01B — Executable staging and runtime identity

[Decisions](GEEKBENCH-01B-results.json) · [Evidence](geekbench-01b-evidence/SHA256SUMS) · [00](GEEKBENCH-00.md) · [01](GEEKBENCH-01.md) · [01A](GEEKBENCH-01A.md)

The starting tree cb45617cf added the observation tool and evidence after
generation 14 (5f84579b4). All 130 prior evidence checks matched.
The initial changes were 5279d589d (input), 03a99f518
(DevVM telemetry) and 713f4c284 (fixture). The final build includes 7ee0d910a (Linux
getcwd) and bc825f7f9 (stack and descriptor accounting). The clean
generation 16 build is bc825f7f90d5f49fe608ba0efeab1377a6a10c1e.
**Overall decision is PARTIAL.** Physical staging scales without a
large run. Immutable dependency binding, graphical user-bundle launch
and additional dynamic applications remain open.

## Ownership before and after

```mermaid
flowchart TD
  A[SunExec manifest and terminal inspection] --> B[spawn 39]
  C[Shell] --> B
  B --> D{Local executable}
  D -->|embedded or selected override| E[Existing local bytes]
  D -->|service path| F[Caller receipt and OPEN_EXECUTABLE]
  F --> G[VFS permission check and locked capture]
  G --> H[Private VFS snapshot and handle]
  H --> I[Authenticated 4 KiB PREAD loop]
  I --> J[Input formerly a run, now paged above 1 MiB]
  J --> K[CLOSE and interpreter selection]
  K -->|one bound sibling| F
  K --> L[Static or authenticated dynamic plan]
  E --> L
  L --> M[Unpublished private image and stack]
  M --> N[Drop inputs and commit inherited descriptors]
  N --> O[Schedule static entry or user interpreter]
  O --> P[DSO opens and private mmap transactions]
  P --> Q[Application exit, close and reap]
  I -->|error| R[Drop prefix and settle caller]
  M -->|error| S[Rollback mappings and release input]
```

* [SunExec](../../sunlight-libc/src/sun_exec.rs) and [console](../../sunlight-libc/src/sun_exec/console.rs)
  inspect metadata and retain paths and arguments. Only the explicit
  gnu-x86_64 terminal profile opts into GNU preflight. [Dispatch](../../kernel/src/arch/x86_64/syscall.rs)
  retains the local-first vfs_c2j3a_candidate route, borrowed embedded
  identity, selected override and legacy routes. Live exec 31 retains
  static preflight. [Acquisition](../../kernel/src/arch/x86_64/syscall_executable.rs)
  parks the original caller, receipt, path and operation. Cancellation,
  root or incarnation change and replay mismatch still prevent publication.
* [VFS](../../services/vfs_server/src/directory.rs) owns permissions and
  resolves the handle once under the namespace lock. [Snapshot](../../services/vfs_server/src/open/snapshot.rs)
  owns one page-rounded anonymous copy of A file bytes, up to 96 MiB,
  independently of backend buffers. It belongs to the open description
  through CLOSE or owner cleanup. Short capture releases it. This memory
  contributes to private pages and reclaim tracking, outside VFS heap.
  The kernel [Source](../../kernel/src/ipc/vfs_registration/executable.rs)
  checks epoch, token, length and each reply. One parked input advances
  only on exact successful replies. The service snapshot and complete
  logical input coexist from the final append until service unmap.
  The application stays through separate sibling acquisition. No path
  reopen supplies application segments.
* [Input](../../kernel/src/ipc/vfs_registration/executable_input.rs)
  reserves exact heap capacity through 1 MiB, including the 263,152-byte
  GNU interpreter and 670,312-byte musl interpreter. Larger inputs
  previously held one page-rounded direct-map run throughout transfer
  and mapping. Now each nonzero reply takes one OtherAccounted frame
  from [PMM](../../kernel/src/memory/pmm.rs). Exactly zero chunks reuse
  one fully initialized frame within that input. The final partial page
  has a cleared tail. No hash-based equality, global cache or user alias.
  Dense files still have a full second payload. Every byte crosses IPC.
* A single atomic lease excludes reuse until the last leaf is gone.
  [VMM](../../kernel/src/memory/vmm.rs) installs supervisor read-only NX
  leaves after the full [heap](../../kernel/src/memory/heap.rs) extent
  in the same [shared upper subtree](../../kernel/src/process/address_space.rs).
  Non-global translations are flushed before a slice borrow and on leaf
  removal. This relies on the current CR3 switch and no-PCID contract.
  PMM serializes edits. The PTEs index the frames. A 2 MiB aligned
  window needs at most 48 leaf tables plus any missing intermediate
  tables, retained for boot lifetime and charged by the VMM allocator
  to OtherAccounted. No per-page heap vector. The unchanged admission
  check requires twice rounded pages plus 1,024 free after capture.
  It reserves no guarantee against later pressure. Map failure returns
  the new frame, and Drop releases the initialized prefix on abandonment.
  Normal finish uses the held PMM guard. Zero aliases unmap before their
  one free. The physical release count excludes persistent tables.
* [ELF](../../kernel/src/process/elf_loader.rs) still parses the same
  immutable slice that supplies file overlaps. Two arrays of up to
  eight 56-byte plans, bounded [region ledger](../../kernel/src/process/region.rs)
  (16 KiB per space, 16 pending inserts), checked PHDR and entry,
  ET_EXEC and ET_DYN placement, PT_INTERP and PT_DYNAMIC recognition,
  up to 2 MiB alignment, shared edge checks, W^X and RELRO remain.
  Application and interpreter windows remain 128 and 16 MiB. Fresh
  zeroed 4 KiB private pages receive initialized PT_LOAD intersections.
  BSS tails remain zero. Holes do not allocate payload.
  [Spawn](../../kernel/src/process/spawn.rs) owns page tables, initial
  context, auxv, argv, environment and stack. Mapping overlaps kernel
  input and final image. The latter survives input release and belongs
  to the process until unmap or reap. Failure discards the child or
  restores the prior VM. VFS inheritance precedes scheduling.

## Alternatives

R is rounded file size, W bounded scratch, U unique staged bytes including
at most one zero page. All estimates exclude final private images. Only
the previous path and B have native data. All retain Ring 3 capture and
need independent DSO policy unless specified.

| Option | Temporary memory and allocation | Identity, compatibility, cleanup and cost |
|---|---|---|
| A. Read checked segments | R + W if directly consumed, otherwise R plus staged ranges | Same token, fewer reads for gaps. Native and GNU planners need resumable range access, validation of late metadata and cancellation across IPC. Useful future PE reader and pager input. |
| B. Independent frames, selected | R + U plus reusable tables, 4 KiB requests | Existing immutable slice, same IPC and native/GNU checks. One window lease and prefix rollback. Reusable for other byte readers. No faults or PE path change. |
| C. Populate final pages | R + W, separate final frames | Same snapshot must survive parked IPC in an unpublished VM. Requires splitting PMM and scheduler critical sections, preserving overlap and BSS semantics and rollback for both loaders. Format-specific, useful before paging. |
| D. Existing mapping or shared object | Private mmap stages spans plus frame index. Sharing could approach R + W | Ordinary description lacks executable snapshot authority. Sealing, grants, revocation and lifetime through unmap need new IPC and accounting across native, GNU and future PE. Strongest paging potential, highest review cost. |
| E. Earlier release alone | 2R at final append, one R run | Same authority, wire and loader. Release already precedes entry. Earlier drop needs proof of last segment use. Little benefit to PE or paging. |

B avoids a parser fork and any parked IPC under VM construction locks.
Segment-only acquisition was not selected. No demand paging, zero-copy,
general shared executable backing or fragmented guest guarantee follows.

## Runtime identity and stack

[GNU admission](../../sunlight-elf/src/gnu.rs) remains restricted to
eligible Program siblings and the exact x86-64 PIE profile. The marker
policy elsewhere is unchanged. The kernel authenticates sibling size
and SHA-256 against glibc 2.44 before binding. GNU ld owns libc, direct
and transitive DT_NEEDED resolution and dlopen. Each [service mmap](../../kernel/src/process/mmap/service.rs)
retains its description and epoch, stages a bounded span of frames with
an eight-byte index per page, revalidates placement and releases the
retain on completion or retirement. Private mappings survive close.
Ordinary and fixed limits remain 184 and 106 MiB. Neither a retained
description nor ORIGIN RUNPATH pins future opens, fallback or in-place
content. Offline digests establish fixture identity at inspection time.
Sealing the dependency set would require VFS generation or immutable
bundle authority across loader opens. No lookup policy was expanded.

[Read-only inspection](geekbench-01b-evidence/vendor.txt) matched all
five official 6.7.3 hashes. Launcher and x86_64 and AVX2 workers fit
the file and GNU windows in hosted planning. Each requests the GNU
interpreter. PT_GNU_STACK has zero size and alignment 16 in all three,
RW for launcher and RWE for workers. Linux help observed an 8 MiB soft
stack limit with unlimited hard limit, a separate 8,392,704-byte RWX
MAP_STACK mapping, a successful 4 KiB MADV_GUARD_INSTALL and clone3
stack_size 0x7fff00 with TLS. This is a reservation, not measured use
or evidence that executing stack code is necessary. Initial consumption,
growth and worst thread depth remain unknown. Helios supplies a 16-byte
aligned initial RSP on an eager 2 MiB Linux NX [stack](../../kernel/src/process/layout.rs).
Native demand stack policy is separate. [madvise](../../compat-linux/src/madvise.rs)
accepts DONTNEED and FREE only. No equivalent guard, resource-limit,
growth or thread contract has been qualified. Preserve NX. No benchmark
deployment, activation, diagnostics, CPU workload or submission. The
seven-object closure, licensed local installation, process clone,
dynamic execve, SIGCHLD/wait4 and extended state remain independent gates.

## Cold attribution

[First reproduction](geekbench-01b-evidence/one.serial) split the
workload. At ticks 1893 and 1993 the first nested sh printing a constant
changed private bytes by 8,192 in PID 45 and heap by 18,416. Subtract
8,176 in known queue capacity to obtain 10,240. A direct static child
reused slot 41. The first grandchild required slot 42. The final small
batch had the exact original 4,843,952 heap and 73,932,800 private.
The two extra table frames from staging aligned are separately visible
in total used.

[Instrumented reproduction](geekbench-01b-evidence/run.serial) retained
the original pre-command baseline throughout. Compare settled 41-task
samples with the live reclaim storage from the most recent growth event.

| Tick | Work completed | Heap | Queue | Heap less queue less cold | Private |
|---|---|---:|---:|---:|---:|
| 1922 | interactive PTY | 4793688 | 249368 | 0 | 73924608 |
| 2022 | sh echo | 4812104 | 257544 | 10240 | 73932800 |
| 6422 | nested GNU graph | 4859136 | 294336 | 20480 | 73932800 |
| 6622 | PE thread | 4869376 | 294336 | 30720 | 73932800 |

The two independent mechanisms are directly observable.

* The SSH shell (PID 45) committed two additional private NX
  [main stack](../../kernel/src/process/spawn.rs) pages in the echo
  interval. Its own private count rose from 1,691,648 to 1,699,840.
  The same mappings serve later calls until VM teardown, bounded by the
  2 MiB reservation. The verifier shell PID 44 released 413 user frames
  and PID 45 released 415, with ten tables each. No GNU application
  was needed to produce the change.
* The [scheduler](../../kernel/src/sched/mod.rs) appended slots 41 and
  42. Each [boxed FdTable](../../kernel/src/process/fd_table.rs) holds
  256 optional descriptors of 40 bytes. Reap takes all handles and
  leaves an empty box on the reaped Process. DEV-REAP reports 10,240
  bytes and zero open in each. The slot is reused by replacement,
  dropping the previous box. The PE thread independently predicts and
  confirms one further increment for slot 43. The bound is one table
  per retained scheduler slot, 30,720 incremental bytes at the observed
  44-slot high water. No claim that all spawn routes enforce the same
  thread limit. The retained box belongs to scheduler storage and needs no loader
  correction. The historical queue result is unchanged.

## Reproduction and tests

Use [build, qualify, plan and tests](../../tools/helios-dynamic-elf/gnu/)
in that order as in 01A. Also run cargo test --offline --target
x86_64-unknown-linux-gnu --lib separately for sunlight-kernel and
compat-windows. [Hosted](geekbench-01b-evidence/tests.txt) passed 409
including the new exact zero chunk check and the original full 96 MiB
capture, replacement, oversize, authority and final-close tests. Six
ignored. [Kernel](geekbench-01b-evidence/kernel-tests.txt) passed 259
overlapping, including an allocator test using all seven available frames
around a hole where a six-frame run failed. The registration harness
still substitutes Vec. The real mapping path was exercised in the VM.
[PE tests](geekbench-01b-evidence/pe-tests.txt) passed seven.

[Host](geekbench-01b-evidence/host.txt) is the same mixed Ubuntu 24.04
and Manjaro environment, 7.2.4-1-cachyos, GCC 16.2.1, GNU ld 2.47 and
glibc 2.44. No Arch comparison. [Linux](geekbench-01b-evidence/linux.txt)
passed 16 startup invocations and three graph runs, all wait status
zero. [Hashes](geekbench-01b-evidence/fixtures.sha256),
[headers](geekbench-01b-evidence/headers.txt) and
[plans](geekbench-01b-evidence/plans.txt) include file sizes and
initialized extents. Original installed Start, Size and Large hashes
match 01A, including the historical assembly entry whose rebuilt string
table differs. No proprietary fixture payloads.

Only the [isolated installation](geekbench-01b-evidence/before.json)
was used, SUNLIGHT_VM_DIR=$PWD/.sunterm-02-vm. The installed Alpha
SSH profile uses loopback forwarding on 22953 for an authenticated
user PTY. Q35, UEFI, TCG max, two CPUs, 16 GiB IDE qcow2, separate
VirtIO Home and State, no ISO. cpufeat exposes AVX and AVX2 but no
OSXSAVE or XCR0 AVX. See [launch](geekbench-01b-evidence/run.launch.json)
and [verification](geekbench-01b-evidence/run.verify.txt). An initial
build spanning source edits rejected changed inputs and was discarded.
Build and deploy used dev.sh. Change RAM only while stopped with
tools/vm.sh config dev --memory N. Start headless, verify and compare
version before interactive dev.sh ssh. The logs keep selected serial
lines and normalized PTY output. Script timing files are packet intervals
and byte counts before normalization.

Generation 15 [trial](geekbench-01b-evidence/one.txt) used the first
[graph build](geekbench-01b-evidence/gen15.sha256). Three launches
returned 2 at getcwd. The Linux raw call routed to the native pointer
return. 7ee0d910a returns length including NUL only for Linux. The
updated fixture also checks the raw return. After orderly stop only the
test graph binary was updated in the previously added Home bundle.
The fixed [generation 16](geekbench-01b-evidence/run.version.json)
printed the correct Program directory, GNU graph OK and GNU reload OK
three times with status zero. libbridge calls libanswer and adds its
initialized delta. Each run also loads, resolves, calls and closes the
large local DSO twice. The [trace](geekbench-01b-evidence/run.serial)
shows the private maps, empty tables and reaps. No per-library live
reference census or immutable graph guarantee.

The existing [PE recipe](../compat-windows/README.md) generated the
hello-exit42 bundle. Both new local bundles were copied via mcopy -s -n
into ::/Applications of stopped dev/home.raw@@1048576. The native
windows-loader took the installed hello.exe argument. Its worker and
parent both exited 42, cleared descriptors and reaped. This exercises
the existing PE host without extending it. btop --version returned
1.4.5 and reported a static build. Qalculate.sunapp contains only its
manifest here. The qualified Alpine payload and runtime under
target/helios-qt-02/alpine are unavailable. No replacement was installed.

## Measurements and admission

[Per-launch data](geekbench-01b-evidence/observations.json) comes from
running the extended observations.py on one, run, tight and cold serial
files. The earlier worker has the same SHA-256 starting 33ad372a and
identical segment plan. Both comparison runs used 1 GiB and the same
installed hardware profile. Current logs add stack, descriptor and
private change events. Neither run is a controlled speed benchmark.

| Input | File | Rounded PT_LOAD coverage | Kernel staging payload | 14 peak sampled used | 16 peak sampled used |
|---|---:|---:|---:|---:|---:|
| hello | 15968 | 20480 | 15968 | 271720448 | 271982592 |
| five | 5258872 | 5263360 | 24576 | 277037056 | 277135360 |
| medium | 16793208 | 16797696 | 24576 | 299212800 | 288079872 |
| large | 33570424 | 33574912 | 24576 | 332804096 | 305561600 |
| worker | 91643512 | 91648000 | 24576 | 449064960 | 363700224 |
| bigshared | 16008 | 20480 | 16008 | 273870848 | 274014208 |

The 23 worker runs each used six staging frames for 22,374 logical
pages. The two acquisition payloads together dropped from 183,287,808
to 91,668,480 bytes at full transfer, saving 91,619,328 payload bytes.
The largest temporary PMM request for that input dropped from
91,643,904 to 4,096 bytes. This excludes small heap inputs, service
journals and final images. The entire window accumulated 44 reusable
tables (180,224 bytes) on this boot. The peak sampled system reduction
was 85,364,736 bytes. It is smaller than the payload difference because
the final image, runtime and other processes also consume memory.
btop used 673 frames for 673 pages. The zero-filled arrays make these
test savings unsuitable for predicting proprietary worker consumption.

| Worker stage, ms | 14 median (13) | 16 min (23) | 16 median | 16 p95 | 16 max |
|---|---:|---:|---:|---:|---:|
| OPEN through PREAD | 26772.15 | 24356.28 | 33000.20 | 36586.88 | 37547.99 |
| Interpreter acquisition | 131.16 | 199.09 | 268.27 | 334.67 | 334.98 |
| Plan | 0.021 | 0.015 | 0.020 | 0.024 | 0.026 |
| Map | 64.19 | 137.79 | 186.55 | 217.71 | 526.19 |

Median acquisition and mapping regressed in this comparison. The path
adds a page classification, PMM lock and leaf operation per reply and
flushes on borrow. There is no isolated causal timing breakdown.
[Packet intervals](geekbench-01b-evidence/output-intervals.json)
use every fifth row starting at 180 through 289 of
[run.time](geekbench-01b-evidence/run.time) in workload order.
They include shell, scheduling and SSH. Exact launch-to-exit,
interpreter first instruction, relocation time, main entry and
per-process peak RSS are unavailable. Expected output and normal
reap establish execution. Kernel heap peaked at 5,757,904 at loader
events and 5,770,648 in periodic samples, with VFS high-water 243,864
on 1 GiB. Separate sampling can miss short peaks.

### Continuous run

The [interactive transcript](geekbench-01b-evidence/run.txt) includes
one truncated shell command rejected before launch. The split commands
passed all 15 focused original controls, including old-ceiling below
and above. Then 22 consecutive rounds of five, large, worker, bigshared
and hello completed in 1,275.510086 seconds through prompt (timing rows
180–290). All 110 outputs matched, PIDs 76–185 exited zero with empty
descriptor tables and reaped. This sustained run replaces the longer
suggested counts at observed TCG latencies. It covered 220 snapshot
lifetimes, 528 committed private file mappings and 396 released staging
frames with no further table growth. At ticks 21445 and 153278, used
264,052,736, private 73,932,800, heap 5,368,112, 41 tasks, 117 FDs,
two pending, two deferred, one session and no replies, receipts or grants
matched. Cold to warm used grew exactly two shell pages and 44 window
tables. The heap increment equals queue growth and three retained
tables for task slots. VFS releases and shutdown accounting agree at
the observed boundaries. This does not continuously count individual
library references. The scheduled GNU ld and glibc initialization are
observed indirectly through mapping records and the application output. The endurance pass covers the supported fixture
set only.

### RAM and native regressions

* [1 GiB](geekbench-01b-evidence/run.serial) passed 128 GNU fixtures
  including graph, plus btop and the PE loader. 257 captures and unmaps.
* [640 MiB](geekbench-01b-evidence/tight.txt) passed six including
  both large attempts. Both worker requests hit the original free-page
  gate before staging. [Trace](geekbench-01b-evidence/tight.serial)
  shows 14 captures and unmaps and successful subsequent launches.
  Settled used 263,942,144 includes 17 reusable tables and two stack
  pages over cold. No size or RAM adjustment.
* [512 MiB](geekbench-01b-evidence/low.serial) failed in Limine high
  memory allocation before kernel entry. SSH timed out. No running
  identity or executable result. QMP quit closed the halted firmware
  instance, followed by independent offline checks. No guest S5 credit.
* [4 GiB](geekbench-01b-evidence/cold.txt) passed six including the
  worker after restoring the original configuration. [Version](geekbench-01b-evidence/cold.version.json)
  matched the same clean payload. [Serial](geekbench-01b-evidence/cold.serial)
  includes later Desktop activity, with 13 captures and unmaps and
  VFS heap high-water 246,416. These three kernel boots total 140 GNU
  successes, two expected capacity refusals and 284 balanced snapshots
  including btop and the PE host.
* [Desktop Terminal](geekbench-01b-evidence/terminal.txt) launched via
  Run after normal console login. The independent app verifier timed
  out while QMP was in use. [Version](geekbench-01b-evidence/terminal.version.json)
  matched base, selected and live PID 60, bank zero, with no separate
  expected app build. [Commands](geekbench-01b-evidence/commands.png)
  show cpufeat, static musl hello-linux and btop. [Prism](geekbench-01b-evidence/profiles.png)
  opened beside Sunlight Shell. Exit and Ctrl+W closed Prism, Ctrl+D
  and Ctrl+W closed the last tab. Window detached, all 16 PTYs free,
  shell and Terminal reaped with zero status. The [cross-user attempt](geekbench-01b-evidence/terminal.png)
  returned shell 127 after VFS stat errno 13 on the SSH user's bundle.
  No permission change. Graphical GNU activation remains unqualified.
  User-scope sunpkg inspection and PTY launches with explicit cd do
  not prove manifest-driven Terminal activation or package installation.

### Integrity and boundaries

After the 1 GiB S5, after the 512 MiB loader halt and after restored
4 GiB first-request Desktop S5, qemu-img check found no errors. See
[run](geekbench-01b-evidence/run.integrity.txt),
[low](geekbench-01b-evidence/low.integrity.txt) and
[cold](geekbench-01b-evidence/cold.integrity.txt). fsck.fat -n checked
the Home partition at 1 MiB for 254 MiB and State directly. Both
returned zero with the prior free-cluster summary and State backup
signature notices. No repair. Each readback matched the same
[36 expected hashes](geekbench-01b-evidence/expected.sha256) after
FAT case normalization. The 512 MiB launch is a failed boot with no runtime identity.
No system partition fsck, power-loss or crash
consistency credit. The [VM](geekbench-01b-evidence/cold.stopped.json)
remains stopped at 4096 MiB with the two added local test bundles.

Installed Desktop, first-request shutdown, warm restart, scalable mount
identity and storage contract retain prior admission. Warm restart was
not requalified here. Final-close and resource accounting remain CLOSED.
Storage-error, native cancellation, authorization and MINIX-04 remain
BLOCKED. MINIX is experimental and installer defaults are unchanged.


## Qualification matrix

| Gate | Decision | Evidence scope |
|---|---|---|
| Existing backing audit | PASS | VFS snapshot through VM reap |
| Architecture alternatives | PASS | A through E evaluated |
| Selected architecture | PASS | B with exact zero chunk reuse |
| Executable backing scalability | PASS | 96 MiB policy and 128 MiB PIE window preserved |
| Segment-only acquisition | NOT_RUN | Not selected. All file bytes still cross IPC |
| Temporary memory reduction | PASS | Sparse fixture payload only |
| Physical contiguity | PASS | Large kernel staging requests one frame at a time |
| Immutable executable identity | PASS | Same snapshot for metadata and segments |
| Runtime dependency identity | PARTIAL | Pinned interpreter and offline DSO checks, no seal across opens |
| Existing executable authorization | PASS | Existing admission and denial checks unchanged |
| ELF mapping semantics | PASS | Original planner and mapper, focused hosted and native controls |
| Standard Linux ELF admission | PARTIAL | Explicit GNU PIE spawn profile only |
| Worker-sized native execution | PASS | 1 and 4 GiB |
| Large shared library execution | PASS | Initialized reads and repeated dlopen |
| Constrained-memory admission | PASS | 640 MiB clean refusal and recovery |
| 512 MiB installed boot | FAIL | Limine halted before kernel entry |
| Cold heap discrepancy | PASS | Two retained empty boxed descriptor tables |
| Two private pages | PASS | Interactive SSH shell stack, released on reap |
| Repeated resource settlement | PASS | Matched system boundaries, reaps and snapshot counts |
| Loader resource settlement | PARTIAL | No complete per-dependency reference lifetime trace |
| Peak resource accounting | PARTIAL | No per-process peak RSS or exact combined peak |
| Focused endurance | PASS | 110 supported mixed launches in 1275.510086 s |
| Graphical Terminal | PARTIAL | Native, musl, btop, Prism and PTY teardown passed. User GNU path denied |
| Qalculate | BLOCKED | Qualified Alpine bundle unavailable |
| Windows PE | PASS | Loader and thread returned 42 |
| Additional native dynamic application | NOT_RUN | No independent qualified dynamic payload available beyond GNU fixtures |
| Local redistributable SunApp | PARTIAL | User PTY and manifest inspection. No graphical activation of user bundle |
| Independent integrity | PASS | Offline qcow2, Home, State, hashes, cold boot and S5 |
| Worker stack audit | PASS | ELF and retained Linux traces |
| Worker stack readiness | BLOCKED | RWX thread stack, guard, limits and growth unqualified |
| Native Geekbench readiness | BLOCKED | Deployment, runtime, stack, process and SIMD |
| Native Geekbench diagnostics | BLOCKED | No vendor execution |
| Native Geekbench CPU benchmark | NOT_RUN | Outside authorization |

## Next work

Prioritize **HELIOS-STACK-01** for generic stack limits, kernel and
runtime guard semantics, measured growth and thread allocation while
keeping W^X. **LINUX-PROCESS-01** remains necessary for worker creation
and wait semantics. Resolve library generation binding in the existing
VFS and SunApp ownership model and requalify from a matching graphical
user session. Qualify extended processor state and authoritative system
information independently before considering GEEKBENCH-02. File-backed
paging is optional future work. No benchmark or Arch comparison admission.
