# GEEKBENCH-01A — Bounded executable backing

[Decisions](GEEKBENCH-01A-results.json) · [Evidence](geekbench-01a-evidence/SHA256SUMS) · [00](GEEKBENCH-00.md) · [01](GEEKBENCH-01.md)

Work started at eb250f1af, the 01 evidence commit. No intervening implementation changes.
The original [Git decision](../apps/helios-git-executable-acquisition.md)
rounded 4,429,976 bytes up to 1,082 pages. The old 4,431,872-byte ceiling
was a shared admission policy. [Snapshot](../../services/vfs_server/src/open/snapshot.rs)
refused a larger stat size before allocation with NoMemory (OPEN errno 12).
[Wire validation](../../ipc/src/vfs_rpc/file_transport.rs) and
[Source](../../kernel/src/ipc/vfs_registration/executable.rs) independently
reject oversized successful replies. The shell reports failed execution.
The 4 KiB IPC payload controls transfer count. Two independent constraints
were the [16 MiB general heap](../../kernel/src/memory/heap.rs) shared by
all subsystems and the dynamic application's 16 MiB virtual window.
The older [FAT timeout investigation](../filesystems/vfs-bounded-executable-acquisition.md)
also explains why repeated reads against a live FAT handle are inappropriate.

## Live ownership and allocation inventory

```mermaid
flowchart TD
  A[SunExec registry and manifest] --> B[Terminal inspection and PTY]
  B --> C[spawn 39]
  D[Shell command] --> C
  C --> E{Embedded match}
  E -->|yes| F[Borrow read-only local image]
  E -->|no| G[Caller receipt and service OPEN_EXECUTABLE]
  G --> H[VFS locked handle and private snapshot]
  H --> I[Checked 4 KiB PREAD replies into single loader slot]
  I --> J[Settle description and retain input]
  J -->|one bound sibling| G
  J --> K[Verify interpreter size and digest if dynamic]
  K --> L[Unpublished VM and checked segment plans]
  F --> L
  L --> M[Private zeroed pages and initial context]
  M --> N[Release inputs and commit VFS inheritance]
  N --> O[Publish and schedule]
  O --> P[Static entry or user interpreter]
  P --> Q[DSO opens and private mappings]
  Q --> R[Application and exit]
  R --> S[Description settlement and VM reap]
  L -->|abort| T[Rollback VM and release inputs]
  I -->|abort| U[Drop input and settle token or owner barrier]
```

* [SunExec](../../sunlight-libc/src/sun_exec.rs) and [console](../../sunlight-libc/src/sun_exec/console.rs)
  retain metadata, header, path, argv and terminal state. System console
  validation includes ownership, mode and no-follow checks. Direct execution
  under the shell does not demonstrate desktop activation. Neither path
  sends a complete executable through Terminal. Native PE hosts keep their
  separate user-space PE interpretation.
* [Dispatch](../../kernel/src/arch/x86_64/syscall.rs) borrows embedded
  bytes first on vfs_c2j3a_candidate. A selected DevVM replacement uses
  its existing local verified copy. Only borrowed local images confer
  embedded service identity. On vfs_c2e_candidate the copied path uses
  [Acquisition](../../kernel/src/arch/x86_64/syscall_executable.rs).
  Retained paths, caller incarnation, operation, registration epoch,
  authority and receipt accompany a single parked source. Cancellation,
  root changes, replay mismatch, bad replies and changed admission fail closed.
  Legacy builds retain their original route. Live exec 31 still needs static preflight.
* [VFS](../../services/vfs_server/src/directory.rs) resolves once and
  checks executable mode and caller permissions on the handle. Under the
  namespace lock a single backend read fills a private anonymous mapping.
  This copy isolates the authorized contents from later file changes.
  The backend can use sector buffers or existing tmpfs pages. There is
  no second service file-sized Vec on target. [File](../../services/vfs_server/src/open.rs)
  holds captured stat, handle and exclusive snapshot slot. Only that
  description supplies PREAD. A short capture drops the slot and closes
  the handle. Unpublished and abandoned opens retain the existing transport
  cleanup rules. Successful transfer queues CLOSE before sibling acquisition.
* [Input](../../kernel/src/ipc/vfs_registration/executable_input.rs)
  uses exact fallible heap reservation through 1 MiB. Larger files use a
  kernel-only direct-map run charged to OtherAccounted. The [PMM](../../kernel/src/memory/pmm.rs)
  scan skips every start invalidated by an occupied frame. It can still
  refuse fragmented memory. With the service snapshot live, admission
  requires at least twice the requested pages plus 1,024 free pages before
  allocating the run. This headroom check cannot guarantee later BSS or
  page-table availability. Short or incorrect replies never advance the
  initialized prefix. An exclusive owner moves through pending, application
  and loader states. Drop releases abandoned runs. At image completion
  finish releases under the existing PMM guard. Small pinned interpreter
  inputs always fit below the run threshold. No user mapping aliases the run.
* [ELF mapping](../../kernel/src/process/elf_loader.rs) borrows slices,
  limits each image to eight loads (two plan arrays with 896 bytes of
  element storage on the measured ABI), sorts region boundaries and
  preflights reservations. [Ledger](../../kernel/src/process/region.rs)
  bounds stored regions to 16 KiB per space and 16 pending insertions.
  The 128 MiB application interval starts at 0x20000000 and ends before
  0x28000000. The sibling retains [0x80000000,0x81000000). Static bounds
  remain [4096,4 GiB). Checked extents, bias and congruence up to 2 MiB,
  PHDR, entry, RELRO, page collisions and W+X rejection remain active.
  Each fresh 4 KiB page is zeroed, then only its file overlap is copied.
  Holes consume no image pages. Shared edge pages use the existing permission
  union rules. BSS tails remain zero. No huge pages or executable stack change.
* [Image transaction](../../kernel/src/process/spawn.rs) owns the new
  root, page tables, private loads, NX stack (2 MiB for Linux), argv,
  environment, auxv, entropy and saved context. Errors restore the old VM
  or discard an unpublished child. [Ordinary inheritance](../../kernel/src/ipc/vfs_registration/ordinary.rs)
  precedes scheduling and [context return](../../kernel/src/sched/context.rs).
  Input release precedes application entry. User mappings belong to the VM
  until unmap or reap, independent of input lifetime.
* [GNU profile](../../sunlight-elf/src/gnu.rs) still requires the explicit
  path and interpreter contract of 01. The unmarked SYSV exception is
  restricted to the recognized x86-64 PIE with PT_DYNAMIC and exact PT_INTERP
  in an eligible Program directory. Terminal manifests opt into gnu-x86_64.
  Root and loader environment overrides remain restricted. The loader
  verifies the separately authorized sibling against its pinned size and
  SHA-256. No global runtime, broader marker exemption or dynamic execve.
  GNU ld owns TLS, relocations and dependency search. The [runtime pins](../../tools/helios-dynamic-elf/gnu/runtime.sha256)
  and bundle readbacks cover the glibc 2.44 fixture closure. RUNPATH
  $ORIGIN does not seal fallback or future dlopen. [Private mmap](../../kernel/src/process/mmap/service.rs)
  retains a readable description and epoch during each transaction,
  stages pages off heap with a frame deque, rechecks placement and releases
  the retain on completion or retirement. Bounds are 184 MiB ordinary and
  106 MiB fixed file spans. This is descriptor continuity per transaction.
  There is no digest binding across later opens or proof against in-place
  DSO mutation. General runtime identity remains PARTIAL.

## Design comparison

A is the application size, R rounds to pages, M is resident mapped image
payload, W is bounded scratch. All options require separate authenticated
interpreter acquisition and independent DSO policy. None alone seals DSO
search. Costs exclude original storage and allocator overhead.

| Choice | Temporary / resident | Identity, IPC and cleanup | Compatibility and review cost |
|---|---|---|---|
| A. Larger heap snapshot | R(A)+A / M | Stable capture, same wire, two drops | Simple for native, GNU and future PE readers, exceeds heap |
| B. Segment reads from snapshot | R(A)+W / M | Stable VFS token through mapping, interleave parked IPC with rollback | Both ELF paths need noncontiguous parsing and resumable mapping, reusable for PE with work |
| C. Existing private file mmap | Staged span plus frame index / M | Current descriptor can observe mutation, lacks executable snapshot authority, needs immutable generation and lifetime rules | Complex adaptation for all image formats, existing DSO semantics insufficient |
| D. Shared immutable object | R(A)+W / shared clean pages plus private writes | Needs sealing, grants, revocation, mapping references and exit accounting | Potential cross-format reuse, largest trust and VM change |
| E. Selected snapshot plus owned run | 2R(A) for large capture / M | Same VFS authority, wire and settlement, single kernel owner | Small parser impact across both ELF paths, PE host unchanged, contiguous allocation required |

The 96 MiB file limit allows 24,576 exact chunks. It covers both known
workers while leaving placement space for alignment and BSS. For a large
application, temporary payload per sequential launch is the greater of
2R(A) and R(A)+R(I)+I with interpreter size I. Mapping can overlap
R(A)+I with M, interpreter pages, stack and page tables. The IPC and
slice design still duplicates the complete file during transfer. It
removes proportional general-heap payload for large files but does not
reduce the two-copy peak. Anonymous mapping journals and the reusable
[swap candidate deque](../../kernel/src/memory/swap.rs) also cost heap.
No zero-copy, demand-loading or shared physical backing claim.

## Inputs and hosted checks

The [MIT fixture sources](../../tools/helios-dynamic-elf/gnu/) and
[build recipe](../../tools/helios-dynamic-elf/gnu/build.sh) extend
the original collection. The 5, 16, 32 MiB and worker arrays have
volatile initialized endpoints in PT_LOAD. The 8 MiB BSS control
checks every byte. The new dynamic client calls a DSO that reads a
2 MiB initialized array at three offsets. The worker executable is
hard-linked to the original size fixture on the host. Runtime objects
and all generated binaries stay outside Git. Existing glibc licensing
and redistribution limits from 01 apply.

```sh
f=tools/helios-dynamic-elf/gnu
bash "$f/build.sh"
bash "$f/qualify.sh"
bash "$f/plan.sh"
bash "$f/tests.sh"
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-kernel --lib
```

[Linux identity](geekbench-01a-evidence/host.txt) is mixed Ubuntu 24.04
os-release, Manjaro packages, kernel 7.2.4-1-cachyos, GCC 16.2.1, GNU ld
2.47 and glibc 2.44. The [16 invocations](geekbench-01a-evidence/linux.txt)
all printed GNU startup OK and exited zero. This includes a second path
to the same worker. Peak child ru_maxrss was 2,228 KiB for bigshared.
The [hashes](geekbench-01a-evidence/fixtures.sha256), [ELF headers](geekbench-01a-evidence/headers.txt)
and [plans](geekbench-01a-evidence/plans.txt) identify actual files.
Linux fork through wait4 latency is incomparable with guest shell timing.
No independent Arch or matched performance claim.

[Hosted baseline](geekbench-01a-evidence/tests12.txt) passed 407.
[Generation 13 suites](geekbench-01a-evidence/tests.txt) passed 408 across Linux ABI 34,
ELF 18, MM 0, SunExec 16, sunpkg 17, VFS server 123, FD descriptions 25,
registration 167 and bundle resolver 8. Six fixture-dependent cases
remain ignored. The [kernel library](geekbench-01a-evidence/kernel-tests.txt)
passed 259, overlapping the registration harness. The initial attempt
to mount nested test storage hit the existing Downloads reservation.
The hosted Linux harness now gives that mount an explicit test quota
before publication. The default guest mount still uses Tmpfs::new.
A transitional quota-helper compile failure was fixed before deployment.
The original boundary test exercises a full 96 MiB transfer after
rename, overwrite and replacement and rejects one byte over. This harness
uses Vec storage. Independent PMM tests check fragmented refusal and
release. Queue tests measure chunk reuse, rollback and drop.

## Installed protocol

Only the [isolated Terminal DevVM](geekbench-01a-evidence/before.json)
was used. The existing [QEMU command](geekbench-01a-evidence/launch.json)
uses Q35 UEFI, TCG max, two CPUs, a 16 GiB IDE system disk, VirtIO Home
and State and user networking for SSH on loopback port 22953.
The standard 4096 MiB configuration began at generation 11. No installer,
ISO, daily or VMware changes. All 53 [historical checks](geekbench-01a-evidence/prior.txt)
passed. Set SUNLIGHT_VM_DIR=$PWD/.sunterm-02-vm for every dev.sh call.
While stopped, mcopy -s -n copied GnuLarge.sunapp once into
::/Applications on dev/home.raw@@1048576 after checking absence.
[Readback](geekbench-01a-evidence/staged.txt) matched all nine files.
Only 189,194,240 bytes were free before staging. This exercises an offline
local directory bundle and preserves the existing GnuStart and GnuSize
installs. It does not qualify package-manager installation or graphical
Terminal activation of the large bundle. Run dev.sh build, deploy,
start --headless, verify and version, then use an interactive dev.sh ssh
PTY. The transcripts collapse line redraws and strip terminal control
sequences. Serial excerpts retain loader, mmap, exit, reap, resource
and shutdown records. Times in script timing files are output packet
intervals in seconds followed by byte counts before normalization.

## Vendor readiness

After generic native execution the [read-only replay](geekbench-01a-evidence/readiness.txt)
verified all five 6.7.3 files against the original [hashes](geekbench-00-evidence/files.sha256).
From the private directory run sha256sum -c against that manifest,
readelf -Wl and the fixture plan tool on each ELF. All use the exact
GNU interpreter path and two 2 MiB-aligned loads.

| Object | File | Rounded input | Mapped bytes | Virtual span |
|---|---:|---:|---:|---:|
| geekbench6 | 3484424 | 3485696 | 4997120 | 7094272 |
| geekbench_x86_64 | 83836672 | 83836928 | 72585216 | 74682368 |
| geekbench_avx2 | 91629552 | 91631616 | 79306752 | 81403904 |

File and mapping bounds pass in hosted planning only. Both workers
request RWE stacks. The NX policy remains intact. No qualified seven-object
runtime closure, licensed guest deployment, process clone, dynamic execve,
wait4 or AVX/YMM preservation. Even help and sysinfo spawn workers in
the [00 traces](GEEKBENCH-00.md). The diagnostics-only scope does not
authorize a vendor bundle or CPU test. No native vendor process or
diagnostics, benchmark, activation or public submission was attempted.

## Candidate history and native gates

* Generation 12 b7414a21a [identity](geekbench-01a-evidence/version.json)
  [verification](geekbench-01a-evidence/verify.txt)
  [PTY](geekbench-01a-evidence/run12.txt)
  [serial](geekbench-01a-evidence/run12.serial) had 90 successes including
  75 mixed launches over 915.504 s (timing rows 78–153).
  Heap rose from 4,804,584 after inspection to 5,358,528 after the initial
  large batch and returned to 5,358,528 after endurance. The 4 GiB run
  did not have VFS heap or reclaim allocation diagnostics.
* Generation 13 f8958e7cb [identity](geekbench-01a-evidence/run13.version.json)
  [PTY](geekbench-01a-evidence/run13.txt)
  [serial](geekbench-01a-evidence/run13.serial) added those diagnostics.
  122 fixture successes at 4 GiB plus btop 1.4.5. The 96 mixed launches
  took 748.837 s (rows 102–198). All 244 VFS snapshots, including btop,
  unmapped. Heap returned to 5,357,360. [1 GiB](geekbench-01a-evidence/low.serial)
  succeeded 20/20 including worker. At [640 MiB](geekbench-01a-evidence/tight.serial)
  the worker and 32 MiB class each failed twice with Capacity. The other
  four attempts printed the expected line and exited normally.
* The contiguous allocator stopped at TOTAL_FRAMES, a page count that can
  be smaller than the highest usable frame index. The isolated PMM test
  now locates a run in an eight-page extent starting at page 32 and
  verifies failure with fragmented space, retry and exact settlement.
  CPU-only staging in 5f84579b4 searches the bounded bitmap through
  MAX_FRAMES (16 GiB physical address range) and honors all occupied bits.
  Device allocation ranges stay unchanged. On the [same 640 MiB workload](geekbench-01a-evidence/tight14.txt)
  both 32 MiB attempts succeeded. Both worker requests were rejected
  before publication. With 398 MiB managed, about 357 MB already in use
  after capture, another two runs of 22,374 pages plus headroom could
  not fit. [Serial](geekbench-01a-evidence/tight14.serial) records both
  unmaps and successful subsequent launches. Six successes and two
  capacity refusals. 512 MiB was NOT_RUN. The installed UEFI layout
  exposed about 242 MiB less managed than configured RAM across these
  boots. At 512 MiB a similar layout would leave little margin above
  the session itself. 640 MiB isolates admission with a functioning shell.
* The [final clean build](geekbench-01a-evidence/run14.version.json)
  is 5f84579b4281460a5b80be8a326b3978f1cc1165, generation 14,
  Alpha SSH. The [verifier](geekbench-01a-evidence/run14.verify.txt)
  confirmed the installed boot and authenticated shell. The final
  [hosted](geekbench-01a-evidence/tests14.txt) and
  [kernel](geekbench-01a-evidence/kernel-tests14.txt) reruns use the
  same suite configuration and passed 408 and 259 respectively. The counts overlap.

## Where the 4,088 bytes went

The first different settled 01 sample was tick 22959 after five launches
under sh. Tick 21759 still had 4,842,272 live bytes. Tick 22959 had
4,846,360. The [original serial](geekbench-01-evidence/serial11.txt)
had no allocator tag. The [cold reproduction](geekbench-01a-evidence/low.serial)
isolates the same change. A mixed GNU batch and a direct below launch
left 4,842,272 at tick 4227. The nested shell retained 256 additional
anonymous candidates. At executable snapshot mmap, 10,588 live entries
plus 1,078 new ones exceeded 11,560 slots. The queue grew to 11,730.
Its requested storage grew from 277,984 to 282,072. Tick 6327 had
4,846,360 live heap bytes. The next five launches left exactly that
value at tick 8627. The final candidate repeats the same increment
from 4,843,952 at tick 4925 to 4,848,040 at tick 6527.

[Anonymous mmap](../../kernel/src/process/mmap.rs) reserves reclaim
metadata before installing frames. [CandidateQueue](../../kernel/src/memory/candidate_queue.rs)
uses the kernel global allocator for a linked ring of 170 entries of
24 bytes plus an eight-byte link. Range untracking removes candidates.
It retains the empty slots for reuse by the entire machine until queue
destruction. Successful growth rounds the highest requested live plus
additional entries (including swap reservations) to the next 170.
The 16 MiB kernel heap bounds these fallible allocations globally.
This is a reusable capacity increase. Physical snapshot pages and
application references do not stay live in the chunk.

[Final serial](geekbench-01a-evidence/run14.serial) shows the larger
effect. Tick 2124 had 263,860,224 used and 4,794,856 heap. The queue
already held 249,368 bytes. Tick 13241 had 263,868,416 used and
5,359,040 heap. The queue now held 793,072 bytes (32,980 slots).
Of the 564,184-byte cold-to-loaded heap difference, 543,704 bytes
are queue storage. All 511,000 bytes after the below batch are accounted
for by the queue. The earlier 20,480 heap bytes and two private pages
appeared during the initial session workload. The logs do not establish
their individual owners. Preserve this residual and 01's separate
53,184-byte whole-session observation. Neither is evidence of a leak.

## Final observations

[PTY](geekbench-01a-evidence/run14.txt) · [serial](geekbench-01a-evidence/run14.serial) ·
[output timing](geekbench-01a-evidence/run14.time) · [per-launch data and distributions](geekbench-01a-evidence/observations.json)

On 1 GiB, 20 focused fixture launches preceded 12 continuous iterations
of five, large, worker, bigshared, five, bigshared, hello, hello. The
96 consecutive expected output packets and final prompt (rows 90–186)
spanned 736.843582 s. Counts reflect TCG acquisition times and replace
the suggested larger repetition targets. Every one of the 116 fixture
launches produced GNU startup OK, exited zero and reaped. The 117th
observed executable was btop. Both the final 640 MiB and cold 4 GiB
boots add six successes each. Across generation 14 this gives 128
fixture outputs and 128 zero-status exits, two recorded capacity refusals, one
additional successful btop and no missing fixture reaps. The earlier
four capacity refusals are separate. No silent retries.

| 1 GiB program | Launches | File | Input capacity | PT_LOAD pages in bytes | Peak sampled system used | Reaped frames / tables |
|---|---:|---:|---:|---:|---:|---:|
| hello | 25 | 15968 | 15968 | 20480 | 271720448 | 1167 / 15 |
| below | 6 | 4415096 | 4415488 | 4419584 | 275906560 | 2241 / 17 |
| above | 1 | 4447864 | 4448256 | 4452352 | 276037632 | 2249 / 17 |
| five | 25 | 5258872 | 5259264 | 5263360 | 277037056 | 2447 / 17 |
| medium | 1 | 16793208 | 16793600 | 16797696 | 299212800 | 5263 / 23 |
| large | 13 | 33570424 | 33570816 | 33574912 | 332804096 | 9359 / 31 |
| worker | 13 | 91643512 | 91643904 | 91648000 | 449064960 | 23537 / 58 |
| bigshared | 25 | 16008 | 16008 | 20480 | 273870848 | 1685 / 16 |

The mapped column excludes ld, stack and DSOs. Virtual image span for
these programs matches page coverage. See plans for the sparse aligned
control. Per-program samples begin at the kernel snapshot line and end
at reap. Short executions can fall between samples. These are whole-system
observations. The peak is 185,196,544 bytes above the settled 263,868,416.
The worker uses two 91,643,904-byte acquisition allocations (183,287,808
bytes total), verified by the service length, page rounding and kernel
capacity. Each completed worker released 22,374 staging pages. The
interpreter costs 263,152 input bytes and 266,240 mapped bytes. The
large DSO's first private span is 2,117,632 bytes with 2,112,352 bytes
read. libc initially spans 2,240,512 bytes. Fixed remaps overlap these
spans. Do not sum them as RSS. The frame index uses eight bytes per staged
page on this ABI. There is no per-process peak RSS or exact combined
allocator watermark. Kernel heap peaked at 5,682,488 in periodic samples
and 5,714,856 at instrumented loader boundaries. The VFS heap high-water
reading was 243,864 bytes at snapshot boundaries, excluding anonymous
payload. The worker's service mapping and unmapping logged the same
242,064 backing bytes. Across the final three boots, 258 allocations
and 258 unmaps were recorded, including refused inputs and btop.

At ticks 13241 and 93104 the 1 GiB VM had identical 263,868,416 used,
73,932,800 private, 5,359,040 live heap, 41 tasks, 117 descriptors,
two pending and two deferred operations, no replies, receipts or grants.
No queue growth occurred during endurance. Shutdown on each boot
recorded zero descriptions and refs, released leases and S5. Those
snapshots do not count every DSO reference continuously. Repeated
settlement passes within these observations. Whole-session attribution
remains PARTIAL.

### Timing scope

Run python3 tools/helios-dynamic-elf/gnu/observations.py on the
evidence directory's *.serial files in shell sort order. It summarizes
sequential launches and reports acquisition errors separately. The
first generation lacks VFS allocation instrumentation. A zero event
count there means unobserved. The JSON includes minimum, median,
nearest-rank p95 for n at least 20 and maximum. Guest acquisition
spans OPEN through final PREAD including parking. The ld time excludes
hash verification. Planning includes repeated parses, header and RELRO
validation for both objects. Mapping includes reservations, frame
allocation and file copies for both. Static entry lacks these paired
timers. The 13 worker samples on generation 14 at 1 GiB give

| Stage | Minimum ms | Median ms | Maximum ms |
|---|---:|---:|---:|
| Acquisition | 20350.04 | 26772.15 | 38034.17 |
| Interpreter acquisition | 120.91 | 131.16 | 185.96 |
| Plan | 0.016 | 0.021 | 0.052 |
| Map | 52.76 | 64.19 | 462.01 |

There are no independent timers for first interpreter instruction,
user relocations, main entry or exact launch-to-exit. Host packet
intervals include shell, scheduling and SSH. Concurrent hosted builds
overlapped some loops. The historical 01 below batch took 11.342 s.
A changed configuration and unmatched schedules preclude speed claims.
01 peaked at 9,307,608 sampled heap while supporting smaller files.
At the old below size, 4,415,096 heap payload bytes moved into 1,078
PMM frames. The comparable modeled temporary pair grew by 392 bytes
from page rounding. The main gain is file-size admission.

## Integrity and compatibility limits

The [1 GiB offline check](geekbench-01a-evidence/run14.integrity.txt)
followed orderly S5 and a [qcow2 check](geekbench-01a-evidence/run14.qcow2.txt).
fsck.fat -n examined the 254 MiB Home partition extracted at 1 MiB
and the existing State volume. Both returned zero. Both had unknown
free-cluster summaries. The State primary boot signature differs from
its backup at bytes 510–511 as deliberately configured by
[ensure_state](../../tools/ssh-dev/provision.py). No repairs.
[Installed hashes](geekbench-01a-evidence/installed.sha256) cover 26
files, normalizing FAT case. GnuStart and GnuSize were compared with
01, GnuLarge with this Linux run. The old assembly entry differs from
this rebuild by six bytes in the non-loaded .strtab. The [binary section
comparison](geekbench-01a-evidence/entry.txt) matched and the guest
retains the original 01 Linux-qualified file.

[Cold verification](geekbench-01a-evidence/cold.verify.txt) and
[identity](geekbench-01a-evidence/cold.version.json) confirmed generation
14 at restored 4096 MiB. [Native sunpkg, hello and all large controls](geekbench-01a-evidence/cold.txt)
ran before another [orderly shutdown](geekbench-01a-evidence/cold.serial).
[Repeat filesystem and hash inspection](geekbench-01a-evidence/cold.integrity.txt)
and [qcow2](geekbench-01a-evidence/cold.qcow2.txt) agreed. The installed
VM remains [stopped](geekbench-01a-evidence/cold.stopped.json) with
the local test bundle. No power-loss or crash-consistency credit.

Native shell, sh, sunpkg, cpufeat, user discovery, btop and the GNU
fixtures passed in their respective traces. AVX and AVX2 are exposed,
OSXSAVE and XCR0 AVX are disabled. The verifier did not report Desktop
ready at its probes. Graphical Terminal, other native dynamic programs,
Qalculate (absent from the installed list), PE execution and verified
Arch comparison remain NOT_RUN. The installed boot, first-request
Desktop shutdown, warm restart, mount identity and storage contract
retain prior PASS. Final-close and resource accounting (15/15) retain
CLOSED. Storage-error, native cancellation, authorization and MINIX-04
remain BLOCKED. MINIX is experimental and installer defaults unchanged.

## Qualification matrix

| Gate | Decision | Scope |
|---|---|---|
| Executable acquisition architecture audit | PASS | Source and installed trace |
| Snapshot ceiling root cause | PASS | Shared admission policy and independent heap and placement limits |
| Selected backing architecture | PASS | Single snapshot and bounded owned run |
| Immutable executable backing | PASS | Captured application and pinned sibling only |
| Runtime dependency identity | PARTIAL | Interpreter authenticated, DSO hashes verified offline only |
| Bounded mapping windows | PASS | 128 MiB app, 16 MiB interpreter |
| Existing executable authorization | PASS | Existing policy and hosted refusal coverage |
| Previous snapshot ceiling | PASS | Resolved |
| Large GNU PIE native execution | PASS | Unchanged GCC fixture binaries |
| Worker-sized fixture native execution | PASS | 91,643,512 bytes at 1 and 4 GiB |
| Large shared library execution | PASS | Initialized 2 MiB data, status and reap |
| Peak loader memory accounting | PARTIAL | Capacity, stage and periodic observations, no per-process RSS |
| Historical 4,088-byte discrepancy | PASS | Attributed to reclaim metadata |
| Repeated resource settlement | PASS | Matched post-focus snapshots and release records |
| Focused endurance | PASS | 96/96 over 736.84 seconds on final candidate |
| Existing native application regression | PARTIAL | Installed command subset only |
| Existing GNU PIE regression | PASS | All earlier positive controls |
| Independent integrity verification | PASS | Two read-only inspections, cold boot, no repairs |
| Geekbench worker readiness | PARTIAL | Read-only geometry, no execution |
| Geekbench diagnostic execution | BLOCKED | No licensed guest deployment or child lifecycle |
| Standard Linux ELF admission | PARTIAL | Restricted GNU profile |
| Local SunApp runtime | PARTIAL | Offline user bundle, manifest discovery and shell |
| Loader resource settlement | PARTIAL | Historical delta attributed, separate first-use residual remains |
| Native Geekbench process startup | BLOCKED | Hosted plan only |
| Native Geekbench help | BLOCKED | NOT_RUN |
| Native Geekbench sysinfo | BLOCKED | NOT_RUN |
| Native Geekbench CPU | NOT_RUN | No public submission |

Executable backing scalability and large GNU/Linux execution pass for
the stated envelope. The old ceiling is resolved. GNU PIE PASS is
preserved. Neither successful fixture execution nor size admission
qualifies a proprietary worker.

## Follow-up order

1. **GEEKBENCH-01B** should attribute the separate cold-session residual,
   qualify immutable DSO identity across opens, and measure a paged or
   segment-oriented backing against this two-copy baseline under fragmentation.
2. **LINUX-PROCESS-01** should qualify process clone, dynamic execve,
   SIGCHLD and wait4 independently.
3. **HELIOS-SIMD-01** and **LINUX-SYSINFO-01** should qualify YMM context
   preservation and authoritative system reporting.
4. Reconsider licensed diagnostic startup only after those gates and
   the worker stack and dependency requirements are resolved.
