# SUNLIGHT-MEMORY-04A: Incremental kernel heap backing

December 20, 2026. **The opt-in boot pilot passes; a smaller resident
kernel heap does not qualify.** The pilot starts with 8 MiB and extends the
same allocator in four 2 MiB steps. It restores the full 16 MiB before
normal boot allocation contexts run. Both matched controls retain 16 MiB,
as do both pilots: **zero retained heap pages saved**. Keep eager backing
as the production default. The [machine ledger](sunlight-memory-04a-results.json)
indexes raw captures and failed attempts under `target/memory-04a/`.

## Heap architecture and growth boundary

The contiguous 16 MiB virtual interval starts at the greater of
`0xffff_ffff_9000_0000` and the kernel image end rounded up to 2 MiB.
`init_heap` owns this interval; it does not reserve a second address-space
allocation or reduce the interval when it maps a prefix. The ordinary
boot path takes PMM, maps all 4,096 pages into the Limine-derived kernel
root, then initializes `linked_list_allocator` 0.10.6 `LockedHeap` in
place. All heap leaves are 4 KiB, supervisor, present and writable. They
are individually allocated and tagged `KernelHeap`; there is no requirement
for physically contiguous backing. The mapper may allocate intermediate
tables via the existing `OtherAccounted` PMM path. Process roots inherit
the kernel half of the boot mappings. PMM, VMM, ACPI, SMBIOS and IDT
initialization precede the heap; the first ordinary allocation is the
boot test's 64-byte vector. Before AP bring-up the sampled peak reaches
5,688 bytes embedded or 61,040 with the resource module.

The 56-byte locked control lives in the kernel image. The allocator
rounds up to a 16-byte minimum and 8-byte granularity, observes the
requested alignment, and keeps 16-byte headers inside free holes. It
splits address-ordered holes on first fit, preserves space for headers,
and coalesces on deallocation. Its search and insertion can walk the
whole list. Alignment gaps, nonadjacent holes and pinned live blocks
can prevent a large request despite sufficient aggregate unused bytes.
The 2,252,800-byte process slot vector is the largest observed individual
ordinary allocation; its full payload needs a single VA run. Rounded
live usage includes container capacity. Padding measured as allocator
occupied minus request bytes does not measure unused capacity inside a
container, and free-list headers count as free capacity. Null from
`GlobalAlloc` reaches the existing fallible paths or the kernel allocation
error handler; boot mapping failure already aborts initialization.
Deallocation never returns a physical frame to PMM.

The dependency supports contiguous `Heap::extend`, which inserts and
coalesces a free hole at the high edge. It cannot add an arbitrary
disjoint extent, skip an unmapped region of its current span, or shrink.
The key runtime constraint is a real lock order: the native exec path
holds `PMM` while building argument vectors, and process construction
under the same guard allocates the stack and FD table. Reentering PMM
from `GlobalAlloc` can therefore deadlock even on one CPU. Dropping the
heap guard and attempting `PMM.try_lock()` still introduces refusal on
contention or when the caller holds PMM. That can turn formerly available
heap capacity into a null return or a fatal allocation. Kernel thread
admission also consults existing allocator free bytes ahead of allocation.
Changing this to report unbacked capacity would weaken its admission
check. Page-table publication and failure handling after APs and process
roots are live would need a separate proof.

| Strategy | Initial/retained memory and latency | Compatibility and maintenance |
|---|---|---|
| Smaller backing plus explicit boot growth | 8 MiB initially, 16 MiB at handoff; bounded four expansions, each at most 512 leaf mappings | Uses the BSP boot PMM/VMM guards; same allocator and protections; per-frame ownership retained |
| Explicit growth on allocator miss at runtime | Could retain 6–12 MiB on these workloads; new PMM contention and mapping latency on allocation misses | Incompatible with existing lock-held callers; an emergency pool large enough to guarantee the old bound charges the withheld capacity back |
| Independently added regions | Can fit backing to phases; searches must choose a region; large requests cannot span gaps | Existing heap has no disjoint-region interface; separate heaps need ownership lookup and can reduce the effective contiguous allocation bound |
| Fault-driven 4 KiB backing | Limits backing to touched pages, adds first-touch faults and per-page work | Allocator writes free metadata itself; kernel faults can occur with PMM or scheduler state locked; no compatible existing kernel demand paging path |
| Existing contiguous `Heap::extend` | Adds ordinary free space and preserves contiguous VA across extents; no larger physical contiguous run required | Used by the pilot; mapping and PMM accounting precede publishing bytes; no decommit or reclamation interface |

The historical settled idle observation alone is too weak to select a
runtime prefix. This cohort measured 4.77–4.84 MB peak up to settlement
and over 5.3 MB during the app runs, with the 2.25 MB request and free-list
geometry recorded separately. A 6 MiB desktop profile leaves under 1 MiB
over the observed app peak; 8 and 12 MiB offer more observed margin but
do not solve lock-held growth or qualify arbitrary workloads. The
8 MiB pilot is the midpoint for testing four page-table-sized increments.
Only the bounded boot vector uses the reduced prefix. No application,
SMP or service allocator sees that smaller limit. The 6 and 12 MiB
candidates were evaluated as headroom scenarios; they were not tested as
runtime profiles. The probe does exercise 12 MiB as an intermediate extent.

## Implementation and verification

`incremental_kernel_heap` stages mapping in the existing boot mapper.
It publishes each adjacent suffix only after all its leaves are mapped,
using `Heap::extend` under the existing allocator lock. There is no
heap allocation, background worker, runtime lock ordering change, or
page reuse in growth. A failed frame allocation or mapping aborts boot
as in the eager path; a half-mapped extent is never offered as free memory.
`incremental_kernel_heap_test` fills and reads every page in each of the
8/10/12/14/16 MiB extents, checks that the following page is absent until
mapped, and verifies repeated small aligned allocations, a request larger
than capacity, exhaustion with the full extent in use, deallocation and
complete coalescence. The matching native ISO reached VFS settlement and
ACPI S5. The kernel host library suite passed 255 tests. A separate release
with both new features disabled used 16 MiB, reproduced the predecessor's
149,992 tracked settled pages, and reached S5.

`kernel_heap_profile` is separate from the pilot and is enabled in both
sides of each matched cohort. It has no serial or allocation overhead in
the ordinary build. It records successful allocations/frees, failures,
requested and occupied byte peaks, block-count peak, and largest request
and alignment under the allocator lock. It keeps 16,384 post-operation
occupied-byte samples and copies the most recent 2,048 allocation and
2,048 deallocation latency samples (one in every 16 successful operations
of each kind). Counters and rings take 98,384 static bytes including the
lock. Lifetime peaks are continuous across observed phases. Per-phase
interval peaks are exact where the ring covers the whole interval; gaps
are null in the ledger. A paused read rejects an in-flight PMM or
profile update. Early/boot and VFS startup receipts are separate from
paused desktop and application snapshots. The pre-S5 sample is taken
at the shutdown command boundary; the final VFS settlement and S5 are
verified by serial receipts and QEMU exit, not by sampling a live heap
after the machine stops.

## Primary physical results

All twelve valid runs were independent 2 GiB PC BIOS KVM2 boots with
1280×800 VirtIO GPU 2D, fresh copies of the same FAT media, isolated
snapshot writes, the same embedded application set in each pair and the
unchanged normal Display, VFS, MemoryDB and timer selectors. The module
payload is the frozen 89,785,609-byte `resources.bin` from MEMORY-04.
The nested x86-64 ELF payload hashes match within A/B (152 instances)
and C/D (148). The run ledger retains the QEMU setup and artifact hashes. Firmware
loading and host contention can differ even when the guest is matched.

| Profile | Initial heap pages | Settled heap pages | Tracked settled pages / MiB | Largest lifetime peak up to settle | S5 |
|---|---:|---:|---:|---:|---:|
| A: embedded/eager, control | 4,096 | 4,096 | 150,017 / 586.00 | 4,826,304 B | 3/3 |
| B: embedded/eager, pilot | 2,048 | 4,096 | 150,017 / 586.00 | 4,824,072 B | 3/3 |
| C: module/demand, control | 4,096 | 4,096 | 86,411 / 337.54 | 4,834,592 B | 3/3 |
| D: module/demand, pilot | 2,048 | 4,096 | 86,411 / 337.54 | 4,836,928 B | 3/3 |

All primary captures reconciled with zero unexplained managed frames.
The host independently enumerated admitted PFNs from the Limine map and
image span, walked the PMM bitmap/owner array, and checked the counters.
It independently followed the PTEs by heap VA and matched the leaf PFN
set exactly to the heap owner class. The archive adds 21,921 pinned pages
in C/D outside managed frames. There are eight leaf tables for the full
heap in each arm, and zero additional retained heap tables in B/D. The
initial prefix defers four leaf table pages along with 2,048 heap pages;
each step consumes its 512 heap leaves and one table frame. No boot
frames were reclaimed. Diagnostic image layout adds 25 pages vs the
previous ordinary and module/demand census; the unprofiled ordinary
control reproduces MEMORY-04.

At A's `a-2` settlement, 4,694,488 bytes were occupied for 4,689,036
requested bytes (5,452 bytes of allocator padding); 1,033 live blocks
followed 58,411 allocations and 57,378 frees; the lifetime peak was
1,037 blocks. The 64 free holes totaled 12,082,728 bytes and the largest
was 11,995,408 bytes. There were 2,945 wholly free pages (11.50 MiB),
38 mixed pages, and 1,024 bytes of in-place free headers. At D's `d-1`
settlement 4,752,696 bytes were occupied for 4,747,244 requested bytes;
the largest hole was 11,937,584 bytes and 2,930 pages were wholly free.
This capacity is retained until power-off. Reclaim would have to preserve
free metadata and replenish pages before allocating from a hole.

The separate phase samples recorded an A/B post-SMP peak of 0.66–0.67 MB,
about 2.82 MB at login/VFS startup and 4.78 MB at desktop readiness. C/D
observed roughly 0.72 MB after AP startup and login, then 4.83 MB at desktop
readiness. These stop points are keyed to serial markers and are not
instruction boundaries; service startup logs and all sampled counts are
in the ledger. The pilot never grew after the boot boundary. The login,
VFS and session readiness receipts do not imply optional service health:
the MemoryDB identity-store suspend receipt reproduces in the predecessor
and in matched profiles, independently of the heap experiment.

## Workloads and performance

Matched app episodes opened Terminal, Files, Edit, Calculator, System
Preferences, Tasks Monitor, Calendar, Voice Recorder and Light Lens.
They browsed the FAT media, recorded a real Files resize to 1278×731,
showed overlapping apps, passed three Calculator launch/reap cycles,
and captured app windows and process reap receipts. The original four
app episodes stopped at a clipped cursor during Light Lens closure;
the image was visibly rendered. Separate follow-ups witnessed Light Lens
reap and used the unchanged native Melody Mina to play a 48 kHz stereo
WAV from a fresh FAT fixture in all four profiles. Each WAV run recorded
advancing consumed frames, 414,541–480,361 nonzero PCM samples in the
later playback window after leading silence, clean app reap, and VFS
settlement before ACPI S5. QEMU left the RIFF size fields zero on S5;
the reducer reads complete PCM frames after validating the known header.
The MP3 attempts timed out during setup and remain unqualified. Voice
Recorder coverage is UI launch and close, without microphone input.

Across the four app episodes, the Calculator cycles returned to the
same physical count with Terminal and its shell still open: 156,274
tracked pages embedded and 91,667 with module/demand. The post-cycle
live bytes stayed around 5.03/5.08 MB, and the matched profiles without
and with the pilot held the same physical heap capacity. The app peaks
through Light Lens were 5.25 MB embedded and 5.31 MB module/demand.
The separate `*-cycles` episodes closed Terminal as well and recovered
the exact settled physical totals in every arm, followed by S5 via a
fresh Terminal launched from the dock. The final idle live heap was
roughly 0.26 MB above the initial live heap in both controls and pilots
(4.955–4.956 MB embedded, 5.012–5.014 MB module/demand). The retained
allocation has no owner-level attribution. The per-stage ledger shows
allocation/free counts, whole free pages, and physical totals. Three
cycles establish bounded stability, not long-duration leak freedom.

| Measurement | A | B | C | D |
|---|---:|---:|---:|---:|
| Allocation, TSC cycles | 301 / 4,196 / 38,935 / 5,391 | 353 / 4,093 / 51,038 / 5,267 | 215 / 4,288 / 128,523 / 5,286 | 235 / 2,563 / 23,054 / 6,144 |
| Deallocation, TSC cycles | 234 / 2,287 / 32,703 / 5,326 | 347 / 2,137 / 55,443 / 5,203 | 181 / 2,214 / 39,869 / 5,221 | 171 / 992 / 23,262 / 6,144 |
| Boot expansion, TSC cycles | — | 605,057 / 10,433,884 / 10,433,884 / 12 | — | 639,804 / 5,009,235 / 5,009,235 / 12 |
| Host to login, s | 26.86 / 58.67 / 58.67 / 3 | 31.15 / 44.92 / 44.92 / 3 | 13.10 / 52.25 / 52.25 / 3 | 15.86 / 39.15 / 39.15 / 3 |
| Host to desktop, s | 28.70 / 61.44 / 61.44 / 3 | 33.04 / 47.54 / 47.54 / 3 | 15.05 / 55.81 / 55.81 / 3 | 17.86 / 41.35 / 41.35 / 3 |
| Settled host CPU, % of one core | 11.60 / 25.40 / 25.40 / 3 | 23.80 / 29.40 / 29.40 / 3 | 24.00 / 24.20 / 24.20 / 3 | 16.80 / 23.80 / 23.80 / 3 |

Each cell is median / nearest-rank P95 / maximum / sample count. Allocation
times cover the first-fit operation inside the lock and exclude lock wait,
profiler accounting, and the separately timed expansion. The boot times
include QEMU launch, firmware, and login input to the desktop marker;
some boots overlapped host build or qualification work. CPU is host QEMU
process time over a 5 s settled interval. It is neither a long guest
baseline nor proof of a numerical idle CPU change. There is no new
runtime allocation or wake path in the uninstrumented pilot. Small
samples and host variation prevent a production non-regression claim.

The IPC tool records nine batches of 512 synchronous round trips for
each of immediate and deadline call. VFS/process microbenchmarks measure
128 native 4 KiB FAT reads and 32 `/bin/true` spawn/wait pairs with TSC
cycles. All read samples returned 4 KiB. Wait measures the interval from
spawn return to successful child wait; serial reap separately proves
retirement. The ledger contains raw distributions for these endpoints
and window/reap receipts. The app distributions distinguish guest
main-to-window time from the host observation after sending close input.
Serial polling and guest tick resolution limit these times; they do not
qualify end-to-end launch and teardown tail latency.
IPC and VFS timings varied across runs, including slower pilot samples,
with no demonstrated connection to the boot-only growth. No change to
VFS, IPC, scheduler or timer policy is justified.

## Qualification boundaries

| Gate | Decision |
|---|---|
| Incremental heap correctness | Pass for the staged BSP boot path and full 16 MiB allocator capacity. Runtime growth has no compatible implementation in this milestone. |
| Physical memory savings | 8 MiB of heap leaves deferred at initialization; **0 MiB retained savings**, so the 4–10 MiB desktop objective is unmet. |
| Allocation performance | Bounded costs measured; no production non-regression claim. No expansion takes place in ordinary allocation. |
| Application compatibility | Pass for the requested app smoke across split episodes, including WAV playback and S5. MP3 setup and physical microphone input remain unqualified. |
| Production readiness | Hold. Keep eager backing; keep the pilot and accounting opt-in. |
| Runtime reclamation | Separate design needed. Whole free pages are a bound, not a reclaim credit. Need allocator metadata, race, failure and lock-held refill proof. |
| MEMORY-04B boot ownership audit | Ready for the read-only per-range ownership and last-use inventory. No reclaimable type-5 subtotal or authorization to import boot frames. |
| MEMORY-03A Display heap | Keep the separate scoped Display work ready under MEMORY-03. Nothing in the kernel pilot qualifies a Display change. |

The focused D follow-ups passed Terminal, Files browse/close, Calculator
input/reap, VFS settlement and real S5 on KVM1, KVM4, Q35 OVMF KVM2, and
at 1 GiB, 768 MiB and 512 MiB. All settled at 86,411 tracked pages except
OVMF, which had two more device/accounted pages. At 512 MiB the second
run had 13,525 free managed pages at settle; both 512 MiB boots reached S5.
First-attempt shutdown failures remain indexed. At 512 MiB this is the
combined resource-module/demand-stack experiment. It does not change the
prior 512 MiB qualification or establish support for the ordinary embedded
build at that size.
