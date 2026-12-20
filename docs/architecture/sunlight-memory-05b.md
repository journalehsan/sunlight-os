# SUNLIGHT-MEMORY-05B — resource qualification

December 20, 2026. **Keep embedded resources as the ordinary default and
keep the module opt-in.** The module preserves about **180.62 MiB** of
physical backing savings, passes the tested mutation and ordinary application
workloads, and supports the tested 512 MiB desktop workload with demand
stacks. The repeated 4 KiB read results support practical parity for the
tested stream. Full performance qualification, including reopen tails and
concurrent application traffic, remains open. Eager native main stacks
remain the independent default.

The [results ledger](sunlight-memory-05b-results.json) indexes the
[raw receipts](../../target/memory-05b/), including failures, immutable
artifact hashes, inputs, timing distributions, frame walks and screenshots.
The [05A matrix](sunlight-memory-05a.md) was reused, as were the independent
reader runs, original archive content census, accounting clients, ordinary
release boot, and eager RAM controls. No earlier data or live source was
changed. The measured releases predate concurrent IDLE-04A work.

## Physical reconciliation

These are settled **resident pages accounted by PMM plus the actual pinned
boot archive once**. They are not configured RAM minus free pages. The four
rows use the 05A matched PDF-enabled cohort, three independent 2 GiB boots
per row, all at ACPI S5. MEMORY-03 compares only the embedded cells. MEMORY-05
also includes the archive in its resident column, using the independent PFN
walk to correct its then-inaccurate telemetry.

| Stacks / resources | MEMORY-03 PFNs | MEMORY-05 PFNs | MEMORY-05A PFNs | MEMORY-05A MiB | Change from 05 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Eager / embedded | 146,947 | 146,947 | 149,922 | 585.63 | +2,975 |
| Demand / embedded | 130,085 | 130,085 | 132,554 | 517.79 | +2,469 |
| Eager / module | — | 100,709 | 103,683 | 405.01 | +2,974 |
| Demand / module | — | 83,847 | 86,315 | **337.17** | +2,468 |

- **Physical backing:** both 05A resource comparisons save 46,239 PFNs
  (189,394,944 bytes). Both stack comparisons save 17,368 PFNs.
  The matched diagonal saves 63,607 PFNs (248.46 MiB). For eager stacks,
  45,439 image and 22,721 live VFS private PFNs disappear; 21,921 pinned PFNs
  are added. One image PFN explains the resource delta versus MEMORY-05.
  The four fresh 05B non-PDF read guests independently reproduce 146,947
  vs. 100,709 PFNs, or 46,238 saved; no cross-cohort subtraction is needed.
- **Attribution:** the corrected embedded RAMFS carve is 22,719 image
  PFNs, the union of touched pages, versus the previous 38,738 logical
  PFN estimate. The 16,019-page difference moves between image buckets
  without changing physical backing. The module RAMFS carve is zero;
  its 89,788,416 resident bytes are tracked outside PMM. Corrections to
  attribution and shared counts do not add RAM. The ledger checks
  `managed - free == used` and `used + pin == tracked` for all 12 samples.
- **Artifacts and workload:** the 05A cohort includes the native document
  viewer and its live document service and predates the final telemetry
  client repackaging. In embedded eager, +1,151 image, +1,812 telemetry
  process-private and +12 page-table PFNs account for the +2,975
  difference. In embedded demand the private increase is 1,306;
  shared totals cancel within each stack comparison across milestones.
  The net runtime and layout differences are observed deltas; this does
  not allocate every extra frame to the PDF service. The changed stack
  saving across milestones is 506 PFNs. Boot wall time, CPU and the
  active process population should be compared only within a cohort.
- **Resource inventory:** the 629 linked records and 93,018,292 unique
  payload bytes describe the same seed. The archive reused for 05B has
  identical file bytes and hash; the additional launch catalog ELFs do
  not expand the seed archive. MEMORY-03 used an earlier recorded version;
  its embedded settled PMM totals match the MEMORY-05 counterparts.

## Reads and attribution

Primary comparison: A = final ordinary embedded release, C = final
corrected module release, eager stacks, otherwise ordinary features. The
probe used the same executable and an identical deterministic wallpaper
access sequence in independent desktop guests, in A/C then C/A order.
It collects TSC samples before serial emission for each batch and
converts them with each guest's calibration. The timestamp pair costs
about 0.016–0.019 µs at the median. Per guest, each 4 KiB pattern has
1,024 successful reads; each other size/pattern has 256. Tests include
sequential, deterministic random seeks on one descriptor, and separate
open/read/close. The 16 and 64 KiB calls return at most 4 KiB under the
existing native service transport. Reported throughput uses actual bytes.

| Guest / 4 KiB sequential | Median µs | P95 µs | P99 µs | Max µs | Read MiB/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| A1 | 186 | 280 | 454 | 709 | 20.13 |
| C1 | 183 | 283 | 433 | 687 | 20.45 |
| C2 | 171 | 230 | 377 | 743 | 22.01 |
| A2 | 189 | 277 | 422 | 859 | 19.80 |

Random 4 KiB medians were 186–189 µs in A and 183–189 µs in C. Random
P99 reversed ordering across repetitions. Reopen P99 was 573/324 µs in
A and 451/457 µs in C; the largest C reopen call was 3.13 ms and the
largest A call was 1.64 ms. The 64 KiB request still returned 4 KiB;
its sequential P99 was worse in C in both repetitions (703/505 vs. 479/472 µs,
256 calls per repetition); 4 KiB sequential throughput did not show this
direction. This is a targeted tail finding, with no isolated production
impact established. It is not proof of a decoder bottleneck. Individual
open, seek, read and close distributions and all sample counts are in
the ledger. Dedicated mutation guests also read and independently hash
complete files and check EOF. In the first matched pair, complete
wallpaper/MP3/Git streams were 20.32/19.72/19.81 MiB/s in A and
21.11/21.29/20.53 MiB/s in C, including client validation.

Boot through wallpaper took 18.34/22.82 s in A and 13.86/16.74 s in C.
Across the short desktop-to-settled windows, VFS used 0.29–0.60% of
guest CPU capacity in A and 0.27–0.70% in C; overall guest CPU was
8.05–9.15% in A and 8.26–9.28% in C. The boot receipts are descriptive
and include host scheduling and login automation. There is no
reproducible idle CPU direction or isolated boot speedup claim.

B = the old per-block checksum module. Use the 05A historical replay
(128 calls per cell; old 4 KiB sequential median/P99 402/1,242 µs,
embedded 315/768 µs, corrected 340/939 µs). The A/C builds and run
conditions above have their own hashes and lower overall times; do not
use those absolute times to calculate a 05B speedup versus B.
The independent two-reader 05A intervals overlapped with both processes
reaped in A, B and C; they establish concurrency correctness, not tails
for concurrent traffic. The whole-file probe checks embedded ELF data
as data. Native VFS-backed executable acquisition additionally ran the
FAT-resident read and mutation probes through the snapshot loader.
Native catalog applications use the existing independent kernel
acquisition route. Catalog launch and FAT executable acquisition are
separate from reading the bundled Helios Git ELF.

Ordinary open resolves the namespace, inode and description. The
kernel read resolves the FD and its rights, submits the authenticated
operation, parks the caller, then copies the bounded completion to user
memory. VFS resolves a retained description, checks access and offset,
locks the backing filesystem, reads into its bounded output buffer, and
encodes a reply. Both paths share those stages and the intermediate
continuation copies. Tmpfs checks its retained handle and overlay
before selecting the seed. The embedded seed clamps count to the
remaining slice and copies. The module adds block index/within-block
arithmetic, descriptor bounds, and direct raw copy or LZ4 decode.
Compressed partial blocks can add a scratch-to-output copy. The archived
wallpaper has 460 compressed blocks out of 739; the Git image has 1,081
out of 1,082. Admission validates each distinct immutable descriptor span;
the read path does not rehash a complete resource or scan path metadata.

### Candidate and instrumentation

The [host provider probe](../../target/memory-05b/provider.py) runs the
exact archive reader apart from VFS and compares it to the embedded
slice using the same payload and offsets. Four alternating 10,000-call
groups per size/alignment and profile are in the ledger. In the stable
wallpaper groups, aligned 4 KiB provider medians were about 0.17–0.19 µs
embedded and 0.99–1.06 µs in C. Random unaligned 4 KiB usually touches two
blocks and was about 1.84–1.94 µs in C versus 0.19 µs embedded. Those
measure bounds/offset/index/decode/copy together; they are not native
scheduler measurements. The host timestamp median was 25–27 ns.

D is a diagnostic scratch placement variant. It passes full independent
byte comparisons; the raw branch copies directly and only the partial
compressed branch initializes scratch. The full decompression writes
directly to output as in C. It costs zero persistent pages and at most the
same 4 KiB scratch; archive bytes and validation are unchanged. Small
improvements on aligned reads were accompanied by slightly worse
unaligned wallpaper medians (approximately 2.04–2.22 µs). There is no
demonstrated reason to ship it. Metadata and descriptor state are already
retained. No cache, second copy, integrity change or production optimization
was added.

The separate VFS trace uses existing enqueue, pull, reply, ready and
consume markers. The admitted runs (`stage-a2`, `stage-c4`) each join
all 1,024 focused 4 KiB reads to a complete unsaturated trace. Both use
TSC/LAPIC one-shot; the final C trace used host CPU affinity to pass
clock admission, so small A/C differences are descriptive. All times
below are in microseconds.

| Instrumented interval | A median / P99 | C median / P99 |
| --- | ---: | ---: |
| Submit to enqueue | 1.72 / 2.80 | 1.69 / 2.39 |
| Queue to VFS pull | 116.28 / 216.50 | 113.02 / 244.85 |
| VFS pull to accepted reply | 18.48 / 30.93 | 17.94 / 36.11 |
| Reply to client ready | 1.75 / 3.38 | 1.72 / 2.23 |
| Client ready to consume | 18.88 / 154.05 | 19.11 / 163.72 |
| Consume through kernel read return | 2.45 / 9.18 | 2.43 / 9.21 |
| Client-observed full syscall | 178.70 / 386.80 | 173.96 / 415.34 |

Queue residence dominates the median in both releases. The largest C
client-ready-to-consume interval (2,757 µs) occurred after the archive
and VFS execution; the largest pull-to-reply interval was 77 µs.
Ready-to-consume includes client dispatch and continuation. There was
no separately joinable client dispatch marker. The aggregate queue and
reply timings do not identify a particular scheduler defect. FD lookup,
offset/bounds, descriptor loads, memory access and individual copies
likewise are not timed independently. Host data isolates their combined
provider cost from native VFS transport.

The trace buffer uses 4,194,312 bytes and the trace images use 1,026
additional settled PMM pages each, including image layout. The first focused
no-trace controls entered periodic fallback. The subsequent one-shot,
affinity-matched module no-trace control was slower than the trace run
(421 vs. 174 µs median); this unreplicated direction does not isolate
causal trace cost. The separate timestamp-only overhead above is measured;
it is not the overhead of tracing. The first
diagnostic pair inherited two linker-script flags (zero image span),
and two subsequent module boot attempts used coarse time. These
captures are preserved and excluded from the stage timing comparison.

## Mutation and supported lifetime

Two disposable guests per backing ran the same mutations. The tested
3,385,188-byte seeded image was partially overwritten across a page
boundary, appended through a separate description, reopened, and
truncated. An independently opened reader retained its own cursor and
saw the mutation; the independent home-directory alias kept its original
full checksum. Expected original, changed and truncated contents are
computed from linked bytes on the host and checked through the guest VFS.
Dynamic replacement after the destination closed, rename, removal and
reopen/absence also pass. The historical open-destination replacement
failure remains a separate filesystem defect in both profiles. No attempt
was made to bypass file modes or change lifetime behavior.

The settled mutation checkpoints both show **+768 PID 3 private PFNs and
+1 page-table PFN** during preserving materialization, returning to
pre-mutation backing after truncate. The logical file spans 827 pages;
the physical debit is whole backing pool chunks on top of the existing
pool. One remaining occupied page can use the existing pool. Pinned
backing is unchanged. The first checkpoint attempt sampled the preceding
telemetry interval; its raw records are retained. The repeat waited within
each stable stage for telemetry publication.

The archive is loaded once by Limine, validated at kernel bootstrap and
original VFS inventory admission, then owned by the kernel for the boot.
05A proved the archive's complete physical byte identity. The 512 MiB
guest's independent frozen page walks found the same 21,921 outside-PMM
PFNs, all user-readable, read-only and NX, on both sides of the application
sequence. Its PMM conservation delta is zero in both snapshots and the
VFS page-table root is unchanged. Asset checks, concurrent reads,
applications and repeated acquisition consume that backing. Shutdown
reports zero descriptions and references, both storage leases settled
and ACPI S5. The archive is pinned through the terminal pre-shutdown
sample; there is no post-S5 live guest accounting.

Supervised replacement VFS is independently unsupported in the ordinary
architecture. A later design should specify authentication of a new
generation, fixed backing ownership across service loss, invalidation
of old descriptors/epochs, mutable tmpfs disposition, mount re-admission
and verified shutdown/restart recovery. It must not free or grant archive
frames based only on the previous service's exit. No restart behavior
was added or exercised here.

## Native compatibility

The paired 2 GiB PDF-enabled releases reached desktop and opened all
twelve requested apps. The ledger records visual readiness, action and
reap independently. Calculator relaunch passed; Terminal ran a command;
Files listed the wallpaper directory; Edit opened motd; Calendar,
Reminders, System Preferences and Tasks Monitor rendered and handled
input. The Tasks Monitor Ctrl+Q route provided a detach/reap witness.
Most ordinary window closes request SIGTERM (143), while Melody Mina
and Voice Recorder returned 0. Voice Recorder required only UI
qualification here; no physical microphone recording is claimed.

The desktop wall and Light Lens screenshots show the decoded SIMG,
and Files, Preferences and shell show their icon and font consumers.
An SVG icon is also checked as full VFS file content. UI fonts render
from linked assets; the independently recorded `/usr` traversal limit
still prevents the specified MiniType file path from opening. The PDF
service opened and rendered the bundled test document. Initial captures
were too early; the follow-ups wait for first-render. The 441×624 first
page RGB crop matches byte for byte and both viewers reaped and reached
S5 in these focused runs.
Melody Mina decoded and played the bundled MP3. Both main UI runs
finished their application sequence but the automation collided at the
final Terminal close; that failure is preserved separately from app
reap and the dedicated boot/shutdown receipts.

## Dedicated 512 MiB desktop

The final disposable guest used PC BIOS KVM2, VirtIO GPU 2D, 1280×800,
event-driven VFS, the module and demand-backed native main stacks. It
kept bundled resources, ordinary services, and the additional PDF
viewer and service. No limits were reduced. The configured total was
131,072 frames; the admitted PMM domain was 78,004. Including the 21,921
retained resource frames yields a tracked domain of 99,925 frames.
Firmware, loader staging and other excluded RAM are accounted separately,
so these denominators need not match. The earlier Tasks UI client in the
PDF-enabled image reports the PMM denominator; 05A's final packaging
separately verifies the corrected consumer totals.

| Checkpoint | Free PMM pages | Witness |
| --- | ---: | --- |
| Limine map consumed at PMM init | 44,838 | Loader reclaimable 127,021,056 B; image and module 225,636,352 B |
| Pre-scheduler | 39,586 | Boot low-water log |
| VFS initialized / phase 3 | 36,806 | Module inventory ready |
| Namespace | 36,803 | Boot checkpoint |
| Login and base services | 24,230 | Login-ready and session serial markers; early telemetry can lag |
| Desktop first observed | 14,611 | Coherent telemetry |
| Settled idle | 13,610 | 64,394 managed used + 21,921 archive = 337.17 MiB |
| Terminal and Melody Mina playback, highest captured | 2,678 | 75,326 managed used + 21,921 archive = 379.87 MiB |
| Recovered desktop | 13,610 | Exact settled PFN total restored |
| Subsequent shutdown | — | Zero VFS descriptions/references; ACPI S5 |

Calculator, Terminal, Files, Edit, Tasks Monitor and Melody Mina reached
the screen and were reaped across the 512 MiB runs. The final run used a
separate launcher Terminal for Edit, Tasks Monitor and Melody Mina; those
programs were exercised one at a time. Terminal and Melody Mina visibly
overlapped and guest PCM counters advanced with zero underruns in the
sampled interval. QEMU recorded nonzero 48 kHz stereo PCM; a playable
copy corrects the WAV length fields while retaining the original capture.
The final Files window ID could not be joined to its create geometry in
the harness; native window-visible, detach and reap receipts still match
PID 46, and the preceding independent run captured the Files window.
The [desktop](../../target/memory-05b/desktop-512-r3/desktop.png),
[Tasks Monitor](../../target/memory-05b/desktop-512-r3/tasks.png),
and [playback](../../target/memory-05b/desktop-512-r3/melody-playing.png)
screenshots are native guest output.

At both frozen snapshots 551 native main-stack pages were mapped across
the identified address spaces. Kernel heap backing was 4,096 pages;
unique shared backing reached 19,344 pages at the observed playback
sample and returned to 13,175. The archive size was constant. No ZRAM
physical or logical pages were observed in the sampled checkpoints.
The largest logged anonymous mapping request was 16 MiB; a request is
not a contiguous allocation or a physical peak. The playback row is the
highest coherent application sample, not a continuous low-water bound.
There is no claim for arbitrary concurrency, long media workloads,
other topologies or physical audio hardware.

The eager 512 MiB failure is a distinct physical headroom failure. In
MEMORY-05 resolution and segment mapping progressed before NoMemory;
settled free pages were 479, below the 512-page eager stack by itself.
In 05A the matching larger eager image had only 106 free PFNs and
reported segment mapping failure before completing app load. The
demand guest later reaped 219 Calculator private pages including its
committed stack; the ELF loader allocates owned frames per page, with
additional page-table and stack allocation, and Calculator uses the
embedded launch catalog. These receipts support exhaustion of available
frames; they do not identify a failing DMA-style contiguous request or
a VFS snapshot acquisition failure. The 640 and 768 MiB eager controls
reached Calculator and reaped it. Do not generalize a 512 MiB result to
ordinary 2 GiB compatibility or use the eager failure as an argument to
change the ordinary stack default.

## Decisions

| Gate | Decision |
| --- | --- |
| 1. Resource read parity | Practical parity for the repeated 4 KiB stream on this topology; full tail, concurrency and acquisition performance acceptance remains open. |
| 2. Resource ownership | Pass for the supported boot, original VFS and shutdown lifetime. Supervised restart remains a separate architecture gap. |
| 3. Ordinary application compatibility | Pass for the exercised app launch, rendering, operations and reaping; no claim outside the recorded capabilities. |
| 4. Mutable resources | Pass for supported operations, including alias independence, private materialization and closed-destination replacement. Historical live-destination case remains separate. |
| 5. 512 MiB desktop | Pass for the exercised module + demand-stack KVM2 workload through S5, with 2,678 free pages at the captured playback peak. |
| 6. Production readiness | Hold pending full read-performance acceptance, including the reproducible direction of the large-request tail and a paced concurrent workload. |
| 7. Default activation | Keep ordinary embedded build: `cargo build --locked --release -p sunlight-kernel`. The opt-in kernel build adds `--features boot_resources` and packages the matching SUNRES01 archive via `SUNLIGHT_BOOT_RESOURCE_MODULE`. Demand main stacks remain independently controlled. |
| 8. MEMORY-06 | Ready for narrowly scoped diagnostics with an independent performance gate; no runtime/cache/transport expansion is approved here. |
| 9. Independent kernel accounting | Settled physical accounting and pin attribution pass PFN conservation and existing consumer checks. Readiness is independent of the resource default; these results do not qualify unmeasured instantaneous peaks. |

The ordinary default release was already verified without extra feature
arguments in 05A; the 05B ordinary comparison reused the same SHA-256.
05A host checks (147 embedded FS, 149 module FS, 194 IPC and 13 telemetry)
and the unchanged VFS host boot-root publication failure carry forward.
The 05B qualification adds probe byte/EOF checks, retained archive
permission and accounting checks, and measured runs in disposable guests.
No scheduler, timer, VFS polling, permission, storage format or Display
allocator change, commit or push was made.
