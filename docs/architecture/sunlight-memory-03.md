# SUNLIGHT-MEMORY-03 — service heaps and physical memory

December 20, 2026. **Eager native main stacks remain the production default.**
The largest service charge is VFS's read-only boot seed, about **88.81 MiB**
of mapped image pages. Its libc heap has **0.25 MiB** of backing. Display is
the strongest separate heap candidate: **8 MiB** backed, with **5,376 bytes**
of occupied allocator backing in the settled sample. No production changes.

[Machine ledger](sunlight-memory-03-results.json) and
[raw evidence](../../target/memory-03/) include the guest commands, serial
logs, screenshots, telemetry, PFN ownership and page-table data, allocator
free-list samples, file hashes, failed attempts and reproduction scripts.
This follows [02](sunlight-memory-02.md), [02A](sunlight-memory-02a.md) and
[02B](sunlight-memory-02b.md). Fresh guests use the byte-verified 02 release
ELFs/ISOs (0.3.10901-alpha.3); workspace version 0.3.10904-alpha.3 was
not rebuilt into them. The damage-only compositor, ordinary VFS, default timer
configuration and guest permissions were unchanged. Each run had separate
copy-on-write FAT disks. No deployment, commit or push.

## Physical reconciliation

[PMM](../../kernel/src/memory/pmm.rs) owns the bitmap, packed owner/class
ledger and free count. [Accounting](../../kernel/src/memory/accounting.rs)
captures the PMM pool and class counters under the existing lock.
[Telemetry](../../kernel/src/telemetry.rs) walks live user roots, deduplicates
PFNs per address space, and transfers multiply observed UserPrivate frames
to Shared in its system summary without changing the sum. The v6 seqlock
page feeds [sunlight-telemetry](../../sunlight-telemetry/src/lib.rs) and
[Tasks Monitor](../../services/sunlight-tasks/src/main.rs). The process
Mapped column is **present mappings**; it is not the total reserved virtual
range. Private and Shared in a process row use mapping visibility and can
differ from the allocation owner. Shared process columns are non-additive.

| Settled 2 GiB, 1280×800, pages | Eager | Demand | Interpretation |
|---|---:|---:|---|
| Configured installed | 524288 | 524288 | QEMU RAM configuration; separate domain |
| Limine reported installed, representative diagnostic | 524152 | 524152 | Sum of RAM-typed intervals; excludes framebuffer and reserved MMIO |
| Limine reserved/bad map bytes, representative | 500736 B | 500736 B | May describe address space outside installed or managed RAM |
| Managed | 448775 | 448798 | Usable tracked frames plus pinned image; varies with placement |
| Free | 301828 | 318713 | Managed free frames |
| **Used** | **146947** | **130085** | Managed minus free; **574.01 / 508.14 MiB** |
| PMM image | 77453 | 77454 | 302.55 MiB rounded reservation, physical once |
| PMM kernel heap | 4096 | 4096 | Boot mapped, includes heap allocated kernel stacks and metadata |
| PMM page tables | 392 | 392 | Dynamic PMM class; does not include unmanaged boot tables |
| PMM UserPrivate / SharedMemory | 63971 / 1004 | 47108 / 1004 | Physical ownership before telemetry redistribution |
| PMM other | 31 | 31 | Includes unseparated device/kernel uses |
| Tasks unique private / shared | 50817 / 14158 | 34937 / 13175 | Transfers 13154 / 12171 pages from raw private |
| Tasks kernel core / RAMFS file data | 38715 / 38738 | 38716 / 38738 | Splits the same image; these rows replace PMM image |
| Unattributed managed frames | 0 | 0 | Independent owner scan equals used; subcategory attribution remains incomplete |

The primary sums are **image + heap + tables + raw private + raw shared +
other = used**. For the Tasks view substitute core plus RAMFS for image and
the two adjusted user classes for their raw equivalents. Installed minus
managed is outside this equation; it includes memory absent from the
tracked pool and cannot be labeled entirely as firmware overhead. Raw PFN
counts reconcile both diagnostic runs exactly. The main-stack mapping sum
is 17,408 → 545 pages, a reduction of 16,863; one more reserved image
page in demand leaves 16,862 fewer used frames overall.

Zero separate cache, graphics, DMA, kernel-stack and ZRAM charges at idle
are observations of the **class counters**, not inventories of those
owners. MMIO and the Limine framebuffer are mappings without a new guest
PMM allocation; 1,000 such framebuffer PTEs appear in TTY. GPU backing and
audio/DMA mappings may carry UserPrivate, SharedMemory or Other. RAMFS
metadata is explicitly unavailable as a separate category; kernel-side
metadata is inside the kernel heap, with separate user-side structures in
VFS. Dynamic tmpfs leaves may remain charged to the allocating VM instead
of a dedicated file/cache class. Swap logical bytes overlap the backing
story: use the physical compressed store only in the physical sum. Active
swap and hardware DMA beyond this topology were not measured.

The host diagnostic paused disposable guests to dump the exact 16 MiB
PMM owner array and the PMM-owned page tables. It validated roots from
main-stack PFN owners, then joined all 34 roots to telemetry by PID.
The free-list pass used mapped writable ELF data to locate allocator
extent records, bounded and validated the lists, and counted complete free
pages. It injected **zero guest bytes or frames**. That overhead was checked
independently: allocator probes used the same ELFs and reconciled the same
idle PMM count as ordinary boots. QMP pauses were about 0.4–0.9 s for the
standalone diagnostic snapshots (0.31–1.17 s including workload captures);
each pause is logged. Diagnostic
guests are excluded from primary timing; PMM can lead the most recent
published telemetry during transitions. No global tracing, pressure, or
fault injection was needed.

## Ranked leaders

Settled census, pages. Owner counts are PMM UserPrivate leaves mapped by the
allocation owner and can include leaves classified as shared by Tasks.
Other owner excludes ELF and main stack, so it is not a heap estimate.
Vortex and dialogd are examples: Tasks has zero private for these rows,
although their images, stacks and other backing still have live owners.
Both main stack profiles reserve 512 pages per leader. The ledger includes
ELF execute/read-only/writable/fileless page splits where a catalog match
is unambiguous, plus VA apertures, tables and process generations. The
walk does not recover all reserved virtual regions, or uniquely split
runtime TLS, worker stacks and arbitrary anonymous objects.

| # | Leader | Eager owner | Demand owner | Demand Tasks private | Demand stack | ELF | Other owner | Shared mapped | Present mapped |
|--:|---|--:|--:|--:|--:|--:|--:|--:|--:|
|1|vfs_server|23577|23108|23108|43|22937|128|1|23109|
|2|sunlight-vortex-shell|7546|7070|0|36|1422|5612|8075|8075|
|3|sunlight-dialogd|5608|5101|0|5|484|4612|5101|5101|
|4|tty_server|3925|3430|3430|17|813|2600|1005|4435|
|5|sunlight-display|3817|3311|3311|6|257|3048|1000|4311|
|6|wayland|2582|2081|2081|11|22|2048|0|2081|
|7|uac_service|1055|560|560|17|543|0|0|560|
|8|sunlight-tls|874|366|366|4|298|64|0|366|
|9|net_server|824|316|316|4|312|0|0|316|
|10|sunlight-account-broker|796|288|288|4|284|0|0|288|
|11|sunlight-kv|786|278|278|4|18|256|3|281|
|12|audiod|707|222|222|27|170|25|4|226|
|13|sunlightd|564|206|206|154|52|0|0|206|
|14|deviced|634|126|126|4|122|0|0|126|
|15|wiseowl-memorydb|615|107|107|4|103|0|0|107|
|16|sunlight-clipd|601|93|93|4|89|0|0|93|
|17|timezone_service|600|92|92|4|88|0|0|92|
|18|pty_server|520|85|85|77|8|0|0|85|
|19|niced|524|54|54|42|12|0|5|59|
|20|sunlight-sessiond|544|54|54|22|32|0|0|54|
|21|sunlight-sm|526|18|18|4|14|0|0|18|
|22|init|524|16|16|4|12|0|0|16|
|23|timed|524|16|16|4|12|0|0|16|
|24|networkd|523|15|15|4|11|0|0|15|
|25|gcd|523|15|15|4|11|0|5|20|
|26|thermald|519|11|11|4|7|0|0|11|
|27|resolved|518|10|10|4|6|0|0|10|
|28|mezzo|518|10|10|4|6|0|0|10|
|29|sunlight-gpu-comp|518|10|10|4|6|0|0|10|
|30|powerd|517|9|9|4|5|0|0|9|
|31|sunlight-kbd|516|8|8|4|4|0|0|8|
|32|sunlight-mouse|516|8|8|4|4|0|0|8|
|33|rand_service|516|8|8|4|4|0|0|8|
|34|timer_server|514|6|6|4|2|0|0|6|

## Allocator architecture and small services

| Implementation | Initial / maximum backing | Placement, granularity and recovery |
|---|---|---|
| [Libc static](../../sunlight-libc/src/alloc.rs) | 256 KiB / 256 KiB | Page-aligned BSS mapped at ELF load. Process-wide address-ordered free list, alignment plus 56-byte allocation header, adjacent free block coalescing; no page release. VFS and other static Rust/C clients. |
| Libc single mmap | Zero until initialization, then 1/8/16/128 MiB depending on build features | Ordinary native anonymous mappings are eager; no expansion or trimming here despite the feature name `dynamic-heap`. First suitable block, large requests share the same arena; process exit withdraws it. Display uses 8 MiB; Vortex, dialogd and Terminal select 16 MiB ceilings; others are indexed in the source inventory. |
| [Libc adaptive](../../sunlight-libc/src/alloc/adaptive.rs) | TTY 6.25 MiB → 16 MiB; TLS 256 KiB → 8 MiB; document profile 256 KiB → 128 MiB | First extent on demand; growth in 256 KiB extents or page-rounded large request plus alignment, bounded by cap and extent slots. Fully free noninitial extents can unmap; the first extent and partially free extents remain. Separate physical extents, no max-sized reserved VA span. |
| [Native Rust std](../../tools/native-std/overlay/alloc/sunlightos.rs), native C | Rust `System` and C ABI dispatch to libc | [Bridge](../../sunlight-libc/src/std_runtime.rs) reuses process allocator and selected feature; no second Rust system heap. Thread handles/TLS and stacks carry separate costs; generic libc has no per-thread heap or tcache. |
| Fixed linked list heaps | UAC 2 MiB, net_server 1 MiB, account broker 1 MiB if linked, Solar 256 KiB, runas 4 MiB | Statically reserved BSS, reuse/coalesce in arena; no PMM recovery until exit. The broker build declaration alone does not prove the arena survived linking in every image. |
| Local bump arenas | Examples: sunlightd 64 KiB; timed/timezone/niced/gcd/top 256 KiB source arenas; Edit/Fetch 2 MiB, Writer 1 MiB, installer 4 MiB, CLI tools typically 16–96 KiB | Monotone aligned allocation in a fixed array; dealloc usually no-op. LTO can omit unused arenas. Source capacities and linked image bounds must be checked independently. |
| No-allocation stubs, dedicated mappings | Tasks/Calculator have no general allocation in their stub; buffers can still be allocated by IPC or VM APIs | Pixel surfaces, tmpfs, hardware and SHM take separate paths; they do not consume the libc arena. Helios musl programs use their external runtime implementation and are outside the native rank. |
| [Kernel heap](../../kernel/src/memory/heap.rs) | 16 MiB at boot / fixed | Reusable linked list; all 4,096 PMM pages remain backed. |

[Source inventory](../../target/memory-03/allocator-source.tsv) records
declarations, feature selectors and additional apps/utilities. The
libc stats API exposes requested bytes, allocated backing, counts,
high-water backing, total and largest free blocks. The sampled free lists
here expose occupied backing (including allocator overhead) and
fragmentation at each checkpoint. They do not measure requested payload or
continuous allocator peaks. For example, 32 completely free VFS heap
pages can coexist with 137,128 free bytes. That is a possible future page
release bound at this snapshot, not recoverable RAM under today's ABI.

Small demand examples: init 16 pages (12 ELF), timer 6 (2 ELF), sunlightd
206 (154 stack; its 52 non-stack pages are significant but small),
sessiond 54, niced 54, networkd 15, resolved 10, clipd 93 and pty_server
85. Many tiny daemons have no observed separately mapped heap; some have
fixed storage folded into ELF BSS. UAC, net and broker use much larger
BSS-dominated images. Audiod has 25 private nonstack/nonimage pages and
four shared mappings; these do not isolate DMA and queues. Notification
metadata also lives in the shell/compositor rather than a separately
ranked idle daemon. MemoryDB has 107 pages and no observed anonymous heap
in this snapshot; log shows failure to create `/state/wiseowl-memorydb`,
then the unavailable-storage waiting state. No initialized database
working-set estimate follows.

## VFS: allocation and ownership

The exact VFS PT_LOADs occupy **22,937 pages** (89.60 MiB):
134 executable; **22,735 read-only**; two writable pages containing file
bytes; 66 wholly zero-fill pages. The read-only interval shares one
boundary page with the GOT; the live PTE is writable and counted once.
The writable group includes the 64-page
libc BSS heap. The demand leader has 23,108 private pages: add 43 main
stack and 128 anonymous pages (one 512 KiB tmpfs pool chunk). The eager
baseline has 23,577 private pages (**92.10 MiB**) because its main stack
maps all 512 pages. One shared page is separate. The prior 16,384-page
walk limit is removed by the host PFN walk.

| Category and source | Capacity and physical backing | Occupancy / lifetime |
|---|---|---|
| Boot seed, [ramfs.rs](../../sunlight-fs/src/ramfs.rs), [VFS entry](../../services/vfs_server/src/main.rs) | 22,735 read-only ELF pages including seed and code constants; 87.88 MiB of verified asset ranges | Resident at image load and stays mapped all samples; immutable RAMFS names borrow the payload; occupancy of an inode is not demand for its resident bytes. |
| Allocator/BSS | 256 KiB arena inside the 66 zero-fill pages | 125,016 bytes of live backing at idle, up to 125,352 bytes in corrected workload samples; 137,128 bytes free at idle, largest span 135,152 bytes, six free blocks; never unmaps on free. |
| Open metadata and descriptors, [main.rs](../../services/vfs_server/src/main.rs), [open.rs](../../services/vfs_server/src/open.rs) | Legacy 64 slots with 32-byte path field; retained 64 description slots per registration plus backend pins and refcounted open descriptions; all overlap stack or arena above | Rows follow open/close/retirement; dup shares description. Occupied rows and true peak were not sampled. |
| Namespace, clients and mounts, [runtime.rs](../../services/vfs_server/src/runtime.rs), [vfs.rs](../../sunlight-fs/src/vfs.rs) | Runtime `<64,64,4>`; registrations are boxed lazily. Eight mounts, tmpfs 32 and FAT 16 handles per backend. Root path limits in [namespace.rs](../../services/vfs_server/src/namespace.rs) | Active boot registration and runtime FAT mount observed; retired epoch policy can remain by design. Per-table current/peak and byte partition inside arena unavailable. |
| Inodes, paths, directory state, [tmpfs.rs](../../sunlight-fs/src/tmpfs.rs) | Trusted static seed uses borrowed entries. Dynamic inode, path and page vectors are bounded by mount quotas (default 64 MiB/4,096 inodes); quotas do not preallocate the payload. User data uses 512 KiB chunk mappings. | One idle chunk; seven after the interrupted copy; last close of unlinked files and empty chunk settlement govern release. Per-inode occupancy not sampled. |
| Requests, directory enumeration, read/write, [file_transport.rs](../../ipc/src/vfs_rpc/file_transport.rs), [directory.rs](../../services/vfs_server/src/directory.rs) | 4,096-byte copied payload plus 176-byte header; 80-byte directory records; legacy 4–8 KiB stack staging; temporary Vecs and transferred SHM separate | Scratch/request lifetime; idle shared charge one page. No measured dedicated cache pool. Short-lived occupancy and exact SHM peaks not sampled. |
| Storage and backend state, [device_lease.rs](../../services/vfs_server/src/device_lease.rs), [FAT](../../sunlight-fat/src/fat.rs) | Sector-sized and bounded request buffers; block grant storage is profile dependent. Ordinary boot keeps legacy FAT/data mount code in kernel, alongside Ring 3 file and namespace continuations. | Cache slot/sector occupancy and live heap allocation split unavailable. No evidence that this explains the 92 MiB charge. |
| Executable staging, [open snapshot](../../services/vfs_server/src/open/snapshot.rs), [kernel acquisition](../../kernel/src/ipc/vfs_registration/executable.rs) | Bounded snapshots up to 1,082 pages; VFS snapshot and kernel staging can coexist while copying the ELF | Acquisition release and last close drop temporary staging; new PMM PT_LOAD frames live with the loaded VM. Read/close receipts available; continuous snapshot peak not sampled. |

Files directory browsing of /mnt, repeated native reads, Melody's decoded
audio and timed native video showed **no sustained VFS private-page
increase**. The three corrected read clients each recorded 512 reads of
4 KiB over the 512 KiB fixture. Separate scan guests read all 5,015,662
bytes of the video fixture, first alone and then from two independent
native processes in a pipeline. Both clients had open descriptors and
had read 1 MiB when both PIDs appeared in the same memory sample.
Each reached EOF, verified the expected checksum, closed, and reaped with
code zero. VFS's private-page count stayed flat. This proves overlapping
reader lifetimes, without claiming simultaneous device commands or
measuring the peak live VFS objects between telemetry samples. A first
read/write attempt left 768 additional VFS pages plus one page-table page
after a timed-out temporary copy. This is consistent with six extra tmpfs
chunks, and the interrupted copy left no successful unlink receipt. The
fixture was retired; the result is neither successful cleanup nor a leak.
The revised read-only workload returned both modes to exact baseline.

## TTY and Display

TTY's 813 image pages include its embedded login SIMG and fonts. In
[tty_server](../../services/tty_server/src/main.rs), the adaptive first
extent retains 1,600 pages (6.25 MiB), with 6,290,168 bytes of occupied
backing and 263,432 bytes free (64 whole pages) at settled idle, unchanged
in the corrected workload samples. The remaining 1,000 anonymous pages
are its separate 1280×800 VirtIO login render target. Its mapped legacy
framebuffer and five read-only telemetry pages belong to other owners.
The decoded login bitmap lives with the login/VT state, while screen grids,
cursor/state, input and per-tab auxiliary buffers have separate lifetimes.
Fixed service capacity includes ten shell states, 256-byte input,
128-byte pending input, 1,024-byte foreground capture and 32×256 history;
kernel TTY rings add 1 KiB input and 8 KiB output per reserved tab.

The ordinary **Sunlight Terminal** GUI allocates per-tab main/alternate
grids, rendered cells, 64×columns scrollback cells and a four-byte UTF-8
decoder in [sunlight-tty](../../sunlight-tty/src/grid.rs). A 220-line native
cat succeeded, screenshots show the trailing output, and two-tab and
close tests exercised Terminal/PTY lifetime. They did not exercise
multiple independent VT sessions in tty_server. TTY private backing
stayed flat; per-grid occupancy and tab-specific high-water bytes were
not measured. The 18 MiB historical private figure is compatible with a
rough figure for eager image + general arena + target + stack (15.33 MiB
in this exact 1280×800 workload); resolution and measurement domain matter.

Display uses a separate [PixelBuffer](../../services/sunlight-display/src/main.rs)
for the VirtIO resource. The same buffer is attached as scanout backing:
no second allocation should be added for attach. The 1280×800 empty
desktop has 257 ELF pages, 2,048 heap pages and 1,000 scanout pages plus
the main stack. Its 1,000 shared mappings are the desktop surface, not
another 1,000 pages of private Display heap. Vortex owns wallpaper decode
and its rendered desktop surface; transient input file/decoded buffers
and the compositor destination are distinct. Window and launch metadata,
input queues, notifications, damage/decoration state and small temporary
objects occupy the image, stack or allocator; client surfaces use SHM.
Cursor/font resources are image data or allocator objects. No separate
object-level cache charge was established. At idle the 8 MiB heap has
8,383,232 free bytes, three free blocks and 2,046 whole free pages; the
corrected activity/recovery samples occupied 5,560 bytes. This is an
actionable first-extent observation pending true peak/latency qualification.

| Demand mode, desktop | Bytes per 32-bit surface | TTY private pages | Display private pages | Display shared mapped pages | Idle used pages |
|---|---:|---:|---:|---:|---:|
| 800×600 | 1,920,000 | 2899 | 2780 | 469 | 127956 |
| 1280×800 | 4,096,000 | 3430 | 3311 | 1000 | 130085 |
| 1920×1080 | 8,294,400 | 4455 | 4336 | 2025 | 134195 |
| 2560×1440 | 14,745,600 | 6030 | 5911 | 3600 | 140514 |

TTY and Display each increase by one surface's page-rounded difference.
The configuration changes the VirtIO scanout only; the early Limine
framebuffer remains 1280×800. Four resolutions reached the desktop; the
activity runs captured Tasks Monitor, Terminal, Files, repeated Calculator
launches, Melody playback and video where labeled. The 1920×1080 and
2560×1440 runs returned to the same idle count after audio/video.
Multi-window visibility with Files over Terminal passed; the optional
overlap automation for Tasks and Calculator failed to refocus Terminal.
No composition behavior was changed.

## RAMFS, ELF and kernel image

The [ELF audit](../../target/memory-03/elf-audit.json) parses the actual
release image. The complete 93,680,280-byte VFS ELF is itself resident
inside the kernel image. Within VFS read-only PT_LOAD, **92,154,095 bytes**
of non-overlapping asset contents were found verbatim again outside that
embedded ELF in the kernel image. This is a conservative lower bound based
on source-linked assets ≥64 KiB and matched content ranges, not a count
of RAMFS path aliases. Examples: three Empires tracks totaling 17.28 MB,
Git at 4.43 MB, wallpaper variants, other audio and application resources.
The loader copies ordinary ELF PT_LOAD bytes into independently owned
frames, including the VFS read-only pages. Thus the matching bytes in
these ranges have **three** backing locations at boot: standalone kernel
RAMFS/resource bytes, bytes inside the embedded VFS ELF, and VFS's
resident ELF pages. The standalone RAMFS entry itself borrows static
storage; it does not make a fourth copy. The telemetry RAMFS carve
uses summed payload sizes and a page round, not the union of linker PFNs;
aliases can distort the split between kernel core and RAMFS without
changing total image ownership.

Read-only sharing or a single on-demand resource owner could avoid a
VFS-facing copy without changing files' identities. A second eliminated
copy would need separate verification after changing how the VFS ELF is
packaged; the scenarios below budget only one. Source and measured
identity for the biggest asset ranges do not prove all executable
mappings are shareable. Alignments, relocations, authentication,
resource availability, edit isolation, and last-map lifetime must be
qualified. Writable initialized and BSS pages stay separate. Mutable FAT
executable inputs stage VFS snapshots and temporary kernel copies before
load; application assets may also be read/decoded into heap or surfaces.
Existing read-only backing experiments are separate controlled profiles.

On eager, the approximately 172 MiB historical kernel bucket maps here
to **168.88 MiB** when core, heap, tables and Other are grouped. The
physical image alone is 302.55 MiB before the RAMFS carve. ELF splits
the image into 373 executable, 69,804 read-only, 4,261 initialized
writable and 3,015 wholly zero-fill pages. This includes embedded
payloads as well as kernel code/data. Largest attributable kernel
structures after payload:

| Category | Source-bound capacity / what scales |
|---|---|
| Owner map and bitmap | [PMM](../../kernel/src/memory/pmm.rs): 16 MiB initialized owner map + 0.5 MiB bitmap. Compile-time 16 GiB coverage, same cost at 1/2/4 GiB. These are inside image. |
| Ownership walk scratch | [Telemetry](../../kernel/src/telemetry_frames.rs): three 512 KiB bitmaps, 8 KiB dirty map, 32 KiB external table, plus small fields. Fixed coverage; inside image. |
| Kernel heap and scheduler | 16 MiB fully backed; [process](../../kernel/src/process/mod.rs) has 32 KiB heap stack per admitted task, and process records/IPC heaps/VM-region state occupy part of it. Current live and peak breakdown unavailable. |
| Per-CPU structures | [SMP](../../kernel/src/arch/x86_64/smp.rs) reserves 63×64 KiB AP stacks; [scheduler](../../kernel/src/sched/mod.rs) reserves 64×32 KiB idle stacks. BSP exception stack reservations add 512 KiB. These maxima are image cost; transient activity still scales with CPUs/tasks. |
| Page tables, IPC, storage and devices | 392 tagged frames at idle; increases with VM layout and display surfaces. Fixed IPC/TTY tables and diagnostic resources overlap image/heap. Device DMA, block caches, storage maps and swap metadata need allocation-site attribution; no isolated disk capacity sweep. |

## Boot and recovery evidence

PC BIOS KVM2, 2 GiB, 1280×800, fixture digests equal within each set.
Auto clock admission varied: match the two TSC/one-shot pairs and the
one ticks/periodic pair. All six early PMM logs show 1,450/1,753 MiB
free/managed (integer serial values); no coherent v6 publication was
available at that early point. The core and first desktop samples
are latest coherent telemetry at readiness anchors; they can straddle
asynchronous service and wallpaper setup. Do not infer a performance
result from those samples.

| Run pair | Core eager / demand | Desktop eager / demand | 60 s and 180 s eager / demand |
|---|---:|---:|---:|
| eager1-r2 / demand2-r2 | 125079 / 113592 | 135776 / 129084 | 146947 / 130085 |
| eager2-r2 / demand3-r2 | 124294 / 109466 | 145946 / 129084 | 146947 / 130085 |
| eager3-r2 / demand1-r2 | 125441 / 108754 | 145946 / 129084 | 146947 / 130085 |

Tasks Monitor opened and reaped at the end of each primary boot. The
instantaneous telemetry often preceded its first sample; do not use those
records as peak usage. The primary harness subsequent Terminal launcher
failed due to retained search text; the original logs remain. The
independent corrected activity pair allowed search text to clear and
reached guest S5. Around each major user workload:

| Checkpoint | Eager used pages | Demand used pages | Evidence |
|---|---:|---:|---|
| Settled before activity | 146947 | 130085 | Same as all six 180 s idle samples |
| Files browsing /mnt | 153198 | 135335 | Files navigation receipt, image and mount |
| Melody actually playing | 159382 | 141017 | PCM playback and active sample in activity pair |
| Video active | 155892 | 137530 | Timed video started, active screenshot and reap in corrected pair |
| Two full-file readers open | 155135 | 135748 | Same sample includes both clients; VFS private unchanged |
| Terminal scroll and tab activity | 153198 | 135335 | Sampled counts; telemetry can trail tab transitions |
| Return to idle, corrected read-only workload | 146947 | 130085 | Same process and physical counts, 392 table frames |
| Return to idle after interrupted copy, separate pair | 147716 | 130854 | +768 VFS owned pages and +1 PT; preserved as failed-copy evidence |

Each corrected guest reaped three Calculator processes; 727 eager or
219 demand user pages and eight tables per exit. Files and media have
their own reap receipts. Shared, private and table totals settled exactly
after the corrected applications closed; this bounds retained physical
growth for this workload only. VFS and Display retain small additional
occupied bytes within already-backed arenas. Audio is from a separate
successful activity phase, not concurrent with the corrected video.
Secondary 1/4 GiB, KVM1/KVM4 demand guests booted, measured 10-second
idle, and shut down: 130,085 pages in all except 4 GiB (130,087).
These runs do not form matched timing pairs.

## Opportunities and stop decisions

| Rank / component | Observed physical / live / sample peak | Conservative recovery scenario | Complexity / risk | Required proof |
|---|---|---|---|---|
| 1. VFS boot payload | 88.81 MiB RO; 87.88 MiB matched duplicate contents; live resource demand unmeasured | Model 80 MiB from one backing copy after metadata/alignment allowance; no credit for second copy | High / high | Portable immutable ownership; boot fallback, authorization, read/exec and retire; 05 before 06 |
| 2. Display arena | 8 MiB / 5,376 B / 5,560 B occupied in snapshots; high water unmeasured | Model 6 MiB after qualification of smaller first extent and growth; up to 2,046 whole free pages at idle | Medium / medium | All modes, overlapping windows, active media, resize, failure and latency tails |
| 3. Vortex, dialogd, Wayland | 5,612 / 4,612 / 2,048 other-owned pages respectively; allocator/asset occupancy unresolved | No credit until lifetimes and separate buffers are sampled | Medium / medium | Wallpapers, dialog overlap, SHM and heap identity, launch and closure |
| 4. TTY login/sessions | 10.16 MiB anonymous; 6,290,168 B occupied heap at sampled points | 0.25 MiB wholly free in arena; target the larger login resource lifetime only with VT qualification | Medium / medium | Login/lock/switch, multiple TTY sessions, scroll and mode change; no capacity reduction |
| 5. Small fixed arenas and kernel | 0.25 MiB VFS arena, larger fixed per-service heaps, 168.88 MiB aggregate kernel view | No additive savings credited; 32 free VFS arena pages at idle, kernel shares categories with payload and heap | Medium to high / variable | Per-service high water, allocation failure and cleanup; 04 inventory |

Strict thresholds from measured idle need at least **74.02 / 124.02 /
174.02 MiB** of additional savings from eager for below 500/450/400.
From controlled demand they need **8.15 / 58.15 / 108.15 MiB**. Display
alone at the modeled 6 MiB reaches neither 500 MiB floor. One 80 MiB
immutable backing reduction gives ~494 MiB eager and ~428 MiB demand
before any Display credit; the demand scenario requires separate stack
qualification and is diagnostic. With 6 MiB Display credit the eager
scenario still needs ~38 MiB additional validated savings to cross 450;
the demand scenario still needs ~22 MiB to cross 400. No target is
qualified by this investigation. The scenario credits two disjoint
charges only; kernel image, RAMFS, and VFS alternate views cannot be added.

| Next milestone | Readiness |
|---|---|
| **03A – targeted service heap** | Ready for a scoped Display pilot with an independently sampled allocation high-water, complete lifecycle and exact performance controls. Other service heaps need live/peak confirmation. |
| **04 – kernel accounting** | Ready for diagnostic inventory of fixed tables, stacks, heap objects and device ownership. No kernel optimization approved. |
| **05 – RAMFS and executable backing** | Ready; highest value. Duplicate contents and independent resident VFS backing are demonstrated. Qualify immutable backing through boot, exec and release. |
| **06 – VFS optimization** | Ready for targeted lifetime attribution and a resource prototype after 05; no cache sizing, handle limit or request policy change justified by this evidence. |

Open evidence includes per-object VFS occupancy and continuous peaks,
memory peaks during overlapping device requests, independent TTY server
sessions and complete virtual reservations/TLS/worker accounting. The ledger uses null for unavailable
values. Stop here at MEMORY-03.
