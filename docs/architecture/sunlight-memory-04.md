# SUNLIGHT-MEMORY-04: Kernel physical memory accounting

December 20, 2026. Diagnostic audit at source base `1c95445cb` with the
existing worktree. The ordinary release still uses embedded resources,
eager native main stacks, damage-only composition, event-driven VFS and
the corrected MemoryDB blocking path. No production source or default
changed. See [the machine ledger](sunlight-memory-04-results.json) and
`target/memory-04/` for raw evidence, failed attempts and the host tools.

## 1. Result and ownership census

The fresh ordinary PC BIOS KVM2 desktop settled at **585.91 MiB tracked**.
All primary repeats gave the same counts. **323.42 MiB** is charged to
the resident kernel image, heap and miscellaneous kernel allocations.
That attribution includes embedded payloads in the image and free space in
the heap. It does not include user page tables, user leaves, the separate
archive or RAM retained outside the allocator. The historical 172 MiB
figure is not a current exclusive footprint.

Each row in the first part of this table is disjoint. The section and
object breakdowns below are subsets of these rows. A page is 4,096 bytes.

| Owner or disposition | A: embedded, eager | B: module, eager | C: module, demand |
|---|---:|---:|---:|
| Resident image | 78,669 | 33,231 | 33,232 |
| Kernel heap backing | 4,096 | 4,096 | 4,096 |
| PMM page-table class, all observed on user side | 404 | 404 | 404 |
| Process-private leaf backing | 65,788 | 43,067 | 25,698 |
| Shared leaf backing | 1,004 | 1,004 | 1,004 |
| Other managed frames | 31 | 31 | 31 |
| Unattributed managed frames | **0** | **0** | **0** |
| Independently counted managed used | **149,992** | **81,833** | **64,465** |
| Archive pin outside PMM | 0 | 21,921 | 21,921 |
| **Tracked desktop total** | **149,992 / 585.91 MiB** | **103,754 / 405.29 MiB** | **86,386 / 337.45 MiB** |
| PMM free | 297,636 | 389,393 | 406,764 |
| RAM outside PMM and archive (type 5) | 76,524 | 31,005 | 31,002 |
| **RAM reported by Limine** | **524,152** | **524,152** | **524,152** |

For the primary A run the wider physical inventory is **524,152 pages
reported as RAM** = 149,992 used + 297,636 PMM free + 76,524 type-5
pages. The allocator admits 447,628 pages: type-0 usable plus the image
counted exactly once as allocated. A further 136 pages separate QEMU's
nominal 2 GiB from this RAM-by-map inventory; the difference is outside the
defined RAM domain, not an allocator balancing item. The map separately
reports 500,736 bytes in type 1 and a 4,096,000 byte framebuffer range.
Neither is charged as managed RAM. Type 5 adds **298.92 MiB of unavailable
RAM** in this boot. Its aggregate is measured; its object ownership and
reclaimable share are not fully known.

The census starts from Limine's physical map and executable placement
(`kernel/src/main.rs`), reconstructs the admitted PFN set from the map and
the rounded image span, and reads the entire allocator bitmap and packed
owner vector from paused guest physical memory. It compares admitted,
free, used and each owner class against the in-guest counters in
`kernel/src/memory/pmm.rs`. It also checks that every archive frame is
outside the admitted set, is busy/sentinel in allocator metadata, and
does not overlap the image. All valid captures have zero managed, free,
used, class and image discrepancies. This is an independent enumeration of
published allocator state, with an independent address-space walk; it is
not an object-level ownership ledger for every boot or device allocation.

On the normal path firmware and the loader establish the map, kernel
placement, framebuffer, SMP records, direct map, and the initial
page tables. PMM admits usable frames below its absolute address ceiling
and separately accounts for its own loaded image. VMM adopts Limine's root
and direct map; kernel mappings, per-CPU state and heap backing are then
established for scheduling and service startup. Privileged PCI and
interrupt setup stays in kernel; storage and filesystem operation are
handed to the user-space owners through their existing interfaces. VFS,
display, session and desktop readiness are identified with their serial
receipts. An address-space mapping is not an allocation: upper-half
entries may be shared, the HHDM aliases managed and reserved ranges, and
MMIO maps a device aperture. Leaf and table PFNs are kept in separate
sets, and aliases never multiply the frame count. Unmapped arena capacity,
guard gaps and other virtual-only reservations contribute zero physical
pages until populated. Native main stacks belong to process-private leaves;
kernel task stacks belong to the heap.

## 2. Artifact and static allocations

The measured release ELF is `target/memory-04/ordinary.elf`. The symbol
companion has the same three PT_LOAD payload hashes, flags, addresses and
sizes. It supplied DWARF and the map; it was not the file booted.

| ELF component | Bytes |
|---|---:|
| Stripped file | 309,879,792 |
| PT_LOAD file bytes | 309,872,342 |
| PT_LOAD virtual memory bytes, summed without holes | 322,225,023 |
| Full virtual span, including 2,706 bytes between segments | 322,227,729 |
| Rounded resident image span | **322,228,224** |
| Executable `.text` | 1,534,574 |
| Read-only `.rodata` | 290,888,384 |
| Initialized writable `.data` | 17,429,968 |
| Zero-initialized `.bss` | 12,348,945 |
| `.got`, `.telemetry`, build-ID note | 72 / 16,744 / 36 |
| Padding within file-backed loads / memory loads | 2,564 / 6,300 |
| File bytes outside loads | 7,450 |
| Nonresident DWARF in 327,569,064-byte companion | 17,451,454 |

These are sorted substantial allocations or distinguishable payloads.
Entries within the image or heap are already in the ownership census.
LTO merges some anonymous objects and generated tables into section
payloads; the audit does not invent per-object symbols for them.

| Component | Provisioned bytes or PFNs | Owner and lifetime |
|---|---:|---|
| Module-profile delta in `.rodata` | 186,127,936 B | Embedded payloads removed by the existing opt-in; linked permanently in A |
| Nested ordinary VFS service ELF | 93,680,280 B | Embedded in A; contains seed content; included in image above |
| RAMFS seed carve, reported in A | 22,719 PFNs | Image subset; do not add it to the image or infer that remaining bytes are code |
| PMM owner vector and bitmap | 17,301,504 B | Static in image, for supported PFN address space |
| Kernel heap | 16,777,216 B | Separate fully backed pool, for kernel lifetime |
| AP boot stack array | 4,128,768 B | 63 × 64 KiB, statically linked |
| Scheduler process slots | 2,252,800 B | 512 × 4,400 B, retained heap capacity |
| TTY stdout ring array | 2,101,256 B | 256 × 8,208 B plus control; static |
| Idle stack array | 2,097,152 B | 64 × 32 KiB, static |
| Telemetry census scratch | 1,613,840 B | Static, separate from PMM's owner vector |
| NMI stack array | 1,048,576 B | 64 × 16 KiB, static |
| BSP interrupt stacks | 524,288 B | Two 256 KiB stacks, static |
| TTY stdin ring array | 266,248 B | 256 × 1,040 B plus control; static |
| Hardware inventory | 229,616 B | Static |
| Kernel VFS state | 189,152 B | Static state and tables on the existing VFS boundary |

The complete sections, descriptors, ranked symbols and linker placements
are in `ordinary-elf.json` and `ordinary.map`. A separate 89,785,609-byte
archive in B/C occupies 21,921 pinned pages, rounded to 89,788,416 bytes.
Its identity matches MEMORY-05A; those pages were not included in the
kernel ELF or type-0 free memory. The files staged into RAMFS and the VFS
process can have distinct physical backing after startup. For example
PID 3 holds 23,577 private PFNs in A; its nested ELF size is a file
measurement, not a second estimate of that RSS. MEMORY-05A traced
93,018,292 distinct seed bytes through three sites, with two duplicate
copies at the examined lifetime boundary. A vs. B measures the aggregate
physical effect of the opt-in, not a new claim of exactly two reclaimable
copies throughout the session.

## 3. Heap and PMM metadata

The kernel heap is one 16 MiB VA interval aligned to 2 MiB after the
configured minimum and linked image. At boot, VMM maps all 4,096 pages
before the allocator starts. The ordinary allocator has no growth path and
returns deallocated blocks to its coalescing, address-ordered first-fit
free list, with no PMM release. Minimum eligible block is 16 bytes with
8-byte size granularity and layout alignment. The 56-byte allocator
control object is in the image; free holes carry their 16-byte records in
the free pool. Heap data below sum the raw free list and cross-check against
the allocator's occupied-byte control. Occupied includes aligned sizes
and reserved container capacity. There is no requested-byte ledger with
which to measure exact internal fragmentation.

| Checkpoint | Allocator-occupied bytes | Physical backing |
|---|---:|---:|
| Before heap setup | 0 (source ordering) | 0 |
| Immediately after heap setup | No independent pause at boundary | 16 MiB (source and later page walk) |
| First post-SMP observation, already three process roots | 192,456 | 16 MiB |
| Login ready, core services started | 2,862,952 | 16 MiB |
| Desktop ready, before settlement | 4,669,280 | 16 MiB |
| A3 settled | 4,694,896 | 16 MiB |
| Largest sampled app-phase occupancy | 5,113,376 | 16 MiB |
| Audio reaped, Terminal still open | 5,029,176 | 16 MiB |

At A3 settle, 12,082,320 bytes are free across 58 holes. The largest
hole is 11,998,200 bytes, with 84,120 free bytes in the other holes and
928 bytes of in-place hole headers within the free capacity. There are
2,945 wholly free pages (11.50 MiB). This is a page-aligned upper bound
for a future reclaim design, before allocator metadata, emergency
reserves and rebacking costs. The measured peak is over snapshots;
between-snapshot demand and exact fragmentation under contention remain
unmeasured. During the audited lifecycle the heap's backing remains
constant, even when task stacks and application bookkeeping are freed.

The PMM has a 512 KiB bitmap and a 16 MiB packed owner vector for
4,194,304 absolute PFN slots: **4.125 bytes/slot**. The 1,568-byte PMM
symbol includes the lock and a control object with a 64 × 24-byte bounded
backing-reference array, scan cursor and enabled failure-injection
state. Class counters are global, with no per-page linked free node or
general-purpose refcount array. The firmware map is walked in its existing
representation; a second full region-descriptor array is not part of PMM
startup. There is no per-guest alignment rounding beyond the fixed static
allocation and image layout. Increasing usable RAM or moving RAM above a
hole changes entries actually used, not allocation size. The 16 GiB
ceiling is a physical-address ceiling, so MMIO holes and RAM remapped above
it matter independently of nominal guest capacity.

| Guest RAM | Bitmap + owner vector backing | Bytes per nominal installed page | Evidence |
|---|---:|---:|---|
| 512 MiB | 16.50 MiB | 132 | Historical guest reference; current cost from layout |
| 1 GiB | 16.50 MiB | 66 | Fresh census |
| 2 GiB | 16.50 MiB | 33 | Fresh census |
| 4 GiB | 16.50 MiB | 16.5 | Fresh census |
| 8 GiB | 16.50 MiB | 8.25 | Projection from current fixed layout |
| 16 GiB | 16.50 MiB | 4.125 | Projection from current fixed layout; not an admission claim |

## 4. Scheduler, stacks and IPC

Scheduler admission pre-reserves a 512-element heap vector. Each 4,400-byte
task record includes its execution and lifecycle state, wait registrations,
native and Linux compatibility state, signal state (1,056, 72 and 592
bytes in separate inline fields), a 64-byte address-space record and
descriptors for separately allocated FD/VM and compatibility structures.
Native worker records may share a process root. Task, root and core
counts are therefore separate. The ordinary measurements use 37/512 task
slots settled and reach 41/512 in sampled app activity; the slot allocation
stays 2,252,800 bytes in both cases. The eight pending child boxes are
allocated as needed, with 1,416 bytes of static controls. Neither their
peak occupancy nor a dedicated aggregate count of per-task heap allocations
was measured.

| Scheduler storage | Element and capacity | Backing and observed use |
|---|---|---|
| Scheduler object | 55,424-byte payload | 55,488 B static incl. lock/padding; lifetime global |
| Core descriptors | 256 B × 64 | 16,384 B within scheduler, 1/2/4 CPUs online |
| Hot core state | 320 B × 64 | 20,480 B static; indexed by CPU |
| Hot round-robin queues | 8 B × 512 per online CPU | 8 KiB heap for KVM2; empty at settled capture, individual depths in each capture |
| Deadline queue | 56 B × 512 records, 2 B × 512 positions, 16 B controls | 29,712 B within scheduler; one live at settled A3, sampled depths in ledger |
| IPC call/receive deadline slots | 8-byte indices in two vectors | Per-task association, separate heap allocations; no independent payload census |

Limine requests a 1 MiB bootstrap stack outside the image; the audit
does not give a separate physical PFN subtotal for that request. AP boot,
idle, NMI and BSP interrupt arrays are already in the image. The AP/idle/NMI
arrays provision 7,274,496 bytes for maximum capacity. Current CPU IDs
occupy provisioned slots totalling 49,152/163,840/393,216 bytes at
KVM1/KVM2/KVM4; the rest is physically resident capacity. This is slot
capacity, not the maximum number of stack bytes touched. At KVM2 the
inactive slots total **6.78 MiB**; future work must preserve late CPU
entry, exception, NMI and idle behavior. A task (including background
workers) has an eager 32 KiB boxed kernel stack, with no separate guard
page allocation in the heap path. There are 37/41 boxed stacks (1,212,416 /
1,343,488 bytes) at settled/observed app peak. Task reaping drops the
boxes after switching away; heap pages remain backed. No watermark or
guard-policy change was made. User stack policy is accounted separately.

The endpoint broker and SHM bookkeeping use runtime containers. The
288-byte capability broker plus its heap allocations is distinct from
the 16 × 56-byte static message/reply shard controls. A queue record is
64 bytes including notification state, plus B-tree overhead and its
on-demand deque. Each queued entry is 136 bytes; a 64-message endpoint
has 8,704 bytes of entry payload at its limit. Deferred-reply registration
has a 64-entry per-server bound; 8,192 active tokens and 4,096 endpoints
are semantic limits, not prebacked tables of those sizes. Process-side
synchronous and absolute receive state is already in the task record.
Notifications coalesce in endpoint state. TTY and the VFS static state
are listed separately; service payloads and SHM leaf backing do not
belong to the IPC control heap.

A3 settled had 36 registered endpoints, 69 capability records, five SHM
regions, 18 message-map records and 16 reply-map records. Aggregate queued
depth was zero; the cumulative high-water was 64 and includes boot tests.
The audio capture has up to two queued messages and ten registered SHM
regions. The ledger reports queue and SHM occupancy per checkpoint;
the lifetime counter is not a sampled workload-only peak. Per-endpoint
record and entry sizes are known, but B-tree occupancy, deque capacity and
complete idle/peak cross-subsystem heap charging cannot be recovered
exactly from the available allocator state. Returning app data and mapping
counts is independent of retained service queue capacity or free heap RAM.

## 5. Page tables, boot retention and devices

The page walker de-duplicates tables reachable from the kernel and from
35 distinct process roots at settle. All 404 PMM-owned table pages are
reachable and on the user side. It separately finds the live kernel CR3
and 167 distinct upper-half table pages outside the PMM page-table
class. Of these 168 pages, 160 are in Limine type 5 and eight are
in managed type 0. They are already included in their respective
boot/managed ranges. The upper half is shared, not charged per
process. User leaves (including 1,005 multiply mapped leaves in the A3
walk), huge direct-map spans, exposed framebuffer and device mappings
are not table pages. The walk uses physical reachability and PMM class
for backing; page reachability alone grants no ownership of a leaf.

| Boot allocation or mapping | Current disposition |
|---|---|
| Loaded image, static PMM metadata and embedded resource references | Required permanently by the ordinary layout; image accounted before kernel allocations |
| Archive in B/C | Explicit boot pin; owner lifetime established by MEMORY-05A, no new reclaim behavior |
| Limine type 5 | Excluded indefinitely by current PMM import; 76,524 PFNs in A with unresolved subownership |
| Initial root, direct-map tables, and reachable boot structures | In use after handoff; require replacement or proof of last use before reclaim |
| BSP loader stack, AP entry and handoff objects | Boundary-dependent; exact bootstrap stack ownership/last user still to prove across all CPUs |
| Map/firmware/ACPI data | Retain any referenced tables; do not generalize ACPI reclaim or NVS from the QEMU map |
| Temporary kernel loading/transfer and exec buffers | Scoped heap buffers free back to the existing allocator; no physical reclamation inferred |
| Early graphics and framebuffer | Separate device aperture and RAM scanout/DMA backing; a lease or mapping does not imply either is free |

The kernel has paths to release managed pages (private mappings, teardown,
SHM as references drop) and drop scoped heap allocations. It does not
bulk-import type 5 after init. The type-5 bytes alone cannot identify how
much is old loading scratch, alignment, live roots or loader state, and
do not justify speculative reuse. A reclaim proposal needs a per-range
ownership and reachability inventory at the handoff, including all CPUs
and the firmware tables that outlive it.

The primary device fixture has VirtIO GPU 2D, two VirtIO block devices,
VirtIO RNG and HDA; it has no exposed NIC or USB controller variant.
VirtIO GPU control/cursor queues, command and scratch backing account for
13 pages by setup topology (2+2, 1, 4+4); the 1280×800×4 RAM scanout
is 1,000 pages and its export is mapped into userspace. This is distinct
from the firmware framebuffer aperture. Block queue backing is four
pages plus one request/bounce page per initialized device;
the driver lease hands ownership to the existing storage service
path when admitted. HDA ring/buffer allocations remain RAM even when the
allocator's dedicated DMA class is zero: active audio produced a measured
SHM transition. IRQ storage includes static IDT/TSS and stack state, PCI
and interrupt descriptors and MADT decoding allocations. Network queues,
USB controller/transfer state and hardware-dependent DMA are source
inventories here; no measured per-device idle delta is claimed. The
31 generic frames in the primary ledger (33 in the measured 4 GiB/OVMF
profiles) are fully reconciled as frames but lack complete driver-level
tags. Do not add handoff, DMA or scanout estimates on top of those frames
or their respective leaf classes.

The debug-symbol companion contributes zero guest RAM. The out-of-tree
recorder uses QMP and host storage only. As a comparison build,
`vfs_wake_trace` adds `VFS_WAKE_TRACE` (4,194,312 bytes incl. control)
plus layout effects, for 1,026 extra resident image pages and **589.91 MiB**
tracked desktop; observed dynamic classes were unchanged. Other gated
timing buffers are listed in the build/source evidence, not included in
ordinary release totals. Ordinary crash/telemetry state, strings and
compiled boot tests are charged to the ordinary build when present.
The diagnostic build does not establish instrumentation-free timings.

## 6. Native matrix and lifecycle evidence

All three profiles use a matched 1280×800 VirtIO 2D fixture at 2 GiB
KVM2. The main ordinary boots are `a2-r3`, `a3-r3` and `a4`; a
fourth (`a1-r3`) supplied early snapshots. The firmware/RAM variants are
isolated boots with their own logs, not combinations of every axis.

| Ordinary fixture | Tracked used PFNs | Managed PFNs | Free PFNs |
|---|---:|---:|---:|
| PC BIOS KVM2, 2 GiB, independent repeats | 149,992 | 447,628 | 297,636 |
| PC BIOS KVM1, 2 GiB | 149,992 | 447,887 | 297,895 |
| PC BIOS KVM4, 2 GiB | 149,992 | 447,116 | 297,124 |
| PC BIOS KVM2, 1 GiB | 149,992 | 185,488 | 35,496 |
| PC BIOS KVM2, 4 GiB | 149,994 | 971,922 | 821,928 |
| Q35 OVMF KVM2, 2 GiB | 149,994 | 446,074 | 296,080 |

All three main ordinary boots initially report the TSC clock-event path.
Each serial clock log shows periodic fallback after wallpaper readiness.
The early sampling and module profiles also include periodic timing.
These boots qualify
settled memory under the recorded clocks, not a timing comparison or a
claim of three uninterrupted TSC/LAPIC one-shot runs. Earlier failed
attempts remain under the evidence directory. Firmware configuration and
guest S5 receipts are indexed in the JSON.

The comparable frozen MEMORY-05C figures were **574.01 MiB ordinary**
and **393.39 MiB module with eager stacks**, including the archive. Fresh
A is 3,045 pages higher: +1,216 image, +1,817 private and +12 page
tables, with the same heap, shared and other classes. The older payload,
session and fixture cohort is not an exact build/boot control; this
delta is not a demand-stack or allocator regression claim. Fresh A→B is
**46,238 pages (180.62 MiB)** net with the pin accounted; B→C is
**17,368 pages (67.84 MiB)** net. Both are opt-in comparisons and do not
override MEMORY-05C's previous performance/enablement gate. The 512 MiB
work remains historical supporting evidence only.

| Observed ordinary lifecycle | Tracked PFNs | Table PFNs | Shared PFNs | Kernel task stacks |
|---|---:|---:|---:|---:|
| Settled, before launch | 149,992 | 404 | 1,004 | 37 |
| Terminal visible | 156,249 | 436 | 1,516 | 39 |
| Terminal and Melody Mina visible | 162,440 | 460 | 2,248 | 41 |
| Audio playback receipt | 162,441 | 460 | 2,249 | 41 |
| Audio closed and process reaped | 156,249 | 436 | 1,516 | 39 |

The playback receipt records submitted and consumed audio frames and zero
underruns at that observation. The process reaper receipt and physical
census show recovery to the Terminal baseline, including the 24 user table
frames and additional shared leaves used by audio. Heap occupancy after
reaping was 131,592 bytes above the Terminal-only checkpoint while the
same heap frames remained backed. This is a snapshot delta, not a leak.

`work3` independently showed Files displaying `/mnt/SAMPLE.MP3` and
its containing directory. Files was at **162,818 PFNs** with Terminal
still open (461 table, 2,098 shared). Each window was closed through the
compositor and each app reaped. The return capture matched every settled
frame class: 149,992 tracked, 404 table, 1,004 shared and 37 kernel task
stacks. Heap occupancy was 260,568 bytes above its own start-of-cycle
settled value; allocator backing stayed at 16 MiB. No continuous peak or
persistent heap growth rate can be inferred from these snapshots.

In `work6`, before/after VirtIO display captures show the Files client
expand on maximize. The settled resized window added **331 shared
frames (1.29 MiB)** and zero page-table frames to its previous state.
Its 163,149 total pages were the largest physical count sampled in a
desktop workload. The process and shell reap returned every owner
class to the initial settled level. Heap occupancy after that cycle
was 261,112 bytes above the initial sample; again, heap backing stayed
at 16 MiB.

In `work4`, separate invocations of Melody Mina opened the same MP3
from the mounted fixture, decoded it and fed the playback path. Each
receipt recorded 48,128 frames submitted and at least 39,243 consumed,
with zero underruns. Each run had 162,441 tracked pages during playback.
After both reaps the Terminal baseline was 156,249 pages, with identical
owner classes and 5,029,720 heap bytes occupied. The final Terminal
reap snapshot was taken while one PTY shell task still owned frames;
the complete return-to-idle witness is the independent `work3` capture.
The generic `cksum` attempt did not witness completion. The repeated MP3
reads establish the application read/decode path; they do not establish
independent physical disk reads after a cache hit. No usable video fixture
was found in the checkout. Historical I/O evidence is supplementary and
does not establish fresh playback or a long-run growth rate.

## 7. Opportunities and engineering scenarios

The ceilings below are backed by this census. Recoverability in the
current release is zero unless the pages already return through existing
lifecycle code. Estimates are alternatives or subsets and must not be
summed across overlapping allocations. In particular heap slack, task
stacks, process slots and lazy heap-owned tables are in the same 16 MiB;
boot type-5 exclusion is outside the tracked-desktop metric.

| Priority | Candidate and measured requirement | Conservative bound for future work | Complexity, risk and qualification |
|---|---|---|---|
| 1 | Incremental backing or reclamation for the 16 MiB heap; 4.48 MiB occupied settled, 4.88 MiB largest sample | At most 11.50 MiB whole free at A3 settle before safety reserve; no minimum verified saving | High. Keep the full VA capacity. Validate boot and low-memory progress, interrupt context, TLB/reback latency, reserve and contention. Smaller initial profiles are the same experiment. |
| 2 | Reduce PMM metadata: 16.50 MiB fixed, no general per-frame refcount backing; 447,628 managed at 2 GiB | Zero qualified; a compact or segmented design should report its added indexes and metadata before claiming savings | High. Preserve 16 GiB PFN ceiling, sparse ranges, sharing/ownership semantics and alloc/free cost under stress. |
| 3 | Adaptive online-CPU provisioning for AP, idle and NMI arrays: 6.94 MiB resident, 160 KiB slot capacity provisioned for KVM2, 384 KiB at KVM4 | At most 6.78 MiB inactive at KVM2; usable stack high-water unknown | High safety impact. Prove BSP/AP entry and normal/exception/NMI stack availability, TSS setup, low memory and the supported CPU range. Watch startup, hot-path and interrupt latency. |
| 4 | Preserve budgets with dynamic backing of fixed tables; 2.15 MiB process vector with 37 settled / 41 sampled | 2,072,400 B unused slot payload at observed peak; zero additive physical saving until a heap design releases it | Medium/high. Keep all limits and stable identities; qualify PID/lifecycle, deadline, IPC and full-capacity load on the same allocator. First use may add latency. |
| 5 | De-duplicate boot resources using the existing opt-in; A→B saves 180.62 MiB net, B retains an 85.63 MiB pin | Verified opt-in snapshot only; additional duplication/reclaim benefit unmeasured | Requalify archive lifetime, integrity, production workload and prior performance failures before deployment. Do not double-charge embedded and pinned representations. |
| 6 | Reclaim boot-only ranges or initialize unused hardware/tables on demand | Type-5 exclusion is 298.92 MiB in A; proven reclaimable subtotal unknown. TTY ring arrays are about 2.26 MiB; active/peak occupancy unknown. No qualified idle-device savings | High for boot lifetime, device authority and failure handling. Inventory old pointers and DMA, run BIOS/UEFI, SMP, normal teardown and cold expansion before timing or savings claims. |

The following table gives the **additional** MiB to remove to reach
strictly below each threshold in the fresh cohort. These are engineering
scenarios, not milestone gates. Both fresh experimental savings are
already reflected in B and C.

| Tracked threshold | A ordinary | B eager module | C demand module |
|---|---:|---:|---:|
| Below 320 MiB | 265.91 | 85.29 | 17.45 |
| Below 300 MiB | 285.91 | 105.29 | 37.45 |
| Below 256 MiB | 329.91 | 149.29 | 81.45 |

A's image plus heap alone exceeds 320 MiB: the measured kernel slack
cannot establish any target for the default configuration. B likewise
needs much more than the measured local kernel candidates. C below
320 MiB is a credible research target if separate saved backing,
working-set margin and performance are qualified. Below 300 MiB needs
further disjoint savings beyond the measured heap/CPU candidates.
Below 256 MiB has no verified path in this audit. A different target
defined by all unavailable installed RAM also has to address boot
exclusion; excluding those ranges from the tracked metric does not make
them free.

| Readiness decision | Status |
|---|---|
| Kernel memory accounting correctness | **Pass** for the measured PFN domains; remaining boot and device subownership is explicit. |
| Kernel heap optimization | **Ready for bounded opt-in feasibility** with capacity intact; production enablement and continuous peaks unqualified. |
| Static allocation optimization | **Ready for focused occupancy/design work**, with current capacity limits held. |
| Boot resource reclamation | **Hold** pending handoff, firmware and all-CPU reachability evidence. |
| Per-CPU memory optimization | **Ready for feasibility only**, including entry/exit, NMI and exception protection. |
| Future qualification milestones | **Ready for paired experiments** with continuous or event-triggered peaks, controlled clocks and full workload/recovery receipts. |
