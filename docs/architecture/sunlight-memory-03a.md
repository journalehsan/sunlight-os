# SUNLIGHT-MEMORY-03A — Display heap backing

December 20, 2026. **Retain the original 8 MiB Display heap as the production
default.** The opt-in profile retains **256 KiB** at the matched desktop
checkpoints, saving **1,984 physical frames (7.75 MiB)**. It passed the
exercised Display workloads and grew and trimmed in the native replay.
It retains the 8 MiB aggregate ceiling, but a native probe demonstrated
that it can refuse a near-limit contiguous request the original serves.
The full interaction, multimedia and performance qualification also remains
open. [Results](sunlight-memory-03a-results.json) and [raw
evidence](../../target/memory-03a/) retain unsuccessful attempts.

## Allocation ownership

[MEMORY-03](sunlight-memory-03.md) isolated 2,048 Display heap frames and
5,376 occupied bytes at idle. [MEMORY-04C](sunlight-memory-04c.md) classified
staged executable, module and managed frames separately; none of those
loader reservations is reclaimed here. DISPLAY-LATENCY
[02](sunlight-display-latency-02.md)/[02B](sunlight-display-latency-02b.md)
qualified decoration caching and noted observer effects.
[03](sunlight-display-latency-03.md) establishes the ordinary damage-only
compositor. [04](sunlight-display-latency-04.md),
[04A](sunlight-display-latency-04a.md) and
[04B](sunlight-display-latency-04b.md) leave occlusion opt-in; the existing
04B replay is used separately. [05](sunlight-display-latency-05.md)
establishes stable-source explicit damage parity but does not treat a
commit acknowledgement as a pixel snapshot or a reuse fence.

Display links libc's `SunlightAlloc` as its Rust global allocator on the
native target. [The original allocator](../../sunlight-libc/src/alloc.rs)
eagerly backs one page-aligned anonymous read/write arena on the first
valid allocation. Before that call there is no heap VA or backing; afterwards
the mapped span and the fixed cap both equal 8 MiB. It never grows or
unmaps on free. It uses address-ordered first fit, 8-byte free-list
alignment, a 16-byte intrusive free header and a 56-byte live allocation
header. User alignment is honored with padding; tiny suffixes may be
absorbed into the live block. Large allocations use the same list. Free
checks the recorded layout and coalesces both neighbors; invalid requests,
mapping errors and exhaustion yield null. Reallocation obtains the
replacement before freeing the old allocation, preserving it on failure.
Infallible Rust collections still use the existing allocation error
behavior. The 256 KiB static BSS arena in libc is compiled out for Display.
The original descriptor is 32 bytes on x86-64; its lock and occupancy
counters live in the executable's writable mapping.

| Display memory | Ownership and allocation |
|---|---|
| Executable, static data, BSS | Native ELF PT_LOAD pages. Text, compiled glyph data, icons, TGA cursor source, and shadow/decoration tables use image storage. Native writable state includes the allocator descriptor, counters, and cursor scratch. BSS is zero-fill; it does not include the 8 MiB arena. |
| Main stack | The loader reserves a 2 MiB main stack; eager and experimental demand stack profiles retain their existing backing rules. Compositor state and local geometry scratch use this stack. |
| Worker stacks | Ordinary Display runs its compositor inline in the service loop; no Display worker stack allocation was identified. Other processes' workers and kernel task stacks are separate. |
| Heap backing and live objects | Window, app and launch tracking vectors; per-window input regions; pointer queues; notification text and lists; window switch and mode snapshot vectors; short-lived strings and exit/cleanup lists. Occupied bytes include live headers, alignment and unsplittable tails; reserved/free backing is separate. |
| Desktop composition buffers | `PixelBuffer` uses an anonymous VM mapping. The VirtIO target is attached as scanout backing; attachment does not create a second Display-side pixel allocation. Limine copies into its hardware framebuffer, with the compositor buffer deferred until activation. |
| Framebuffer and graphics backend | Limine's mapped framebuffer is outside the arena. VirtIO resource, cursor upload, device queues/attachments and GPU/DMA ownership are distinct from allocator pages. No experimental GPU composition savings were measured. |
| Client SHM and wallpaper | Client pixels and desktop wallpaper/overlay surfaces use SHM. Vortex owns source assets, decode scratch and wallpaper replacement. These may drive redraw and transfer work without consuming Display heap. |
| Font, decoration, damage and cursor | MiniType glyph tables, included cursor/icon images and precomputed shadow masks are image data. The damage list, clipping regions, corner spans and current cursor state use bounded inline/static or stack storage. Dynamic labels and notification text use the heap. |
| Temporary rendering work | The ordinary compositor paints into the existing pixel mapping with bounded geometry scratch. The 04B replay deliberately creates independent heap-backed source pixels and timing rows; these are diagnostic allocations, excluded from the normal desktop peak. |

## Profile selection and capacity

The baseline login/startup sample peaked at 104 occupied bytes before
session entry and at 5,600 once Vortex and wallpaper were ready. Calculator
raised that to 23,304 bytes. Terminal plus Melody raised it to **56,384**
in both 512 MiB arms. The concurrent desktop run on the adaptive profile
raised it to **188,616 occupied / 185,729 requested bytes**; the largest
individual successful request was **24,576 bytes**. The last recorded
global peak was in loop housekeeping (context 1), with Calculator,
Terminal, Files, Edit, Tasks Monitor, Calendar and Document Viewer active
or being admitted. Several earlier peaks fell in `COMMIT_FRAME` (0xA102).
An operation tag gives the context of the allocation; it does not identify
every object responsible for the live total. The concurrent run returned
to 16,992 occupied bytes at its post-close checkpoint; it did not return
to the first-boot 5,376-byte sample. This is retained allocator occupancy
including process-lifetime collection capacity, with no object-by-object
allocation tag or repeated-cycle flatness proof.

| Initial backing candidate | Decision from observed occupied peak |
|---|---|
| 64 KiB | Covers startup, Calculator and sampled Melody overlap; insufficient for the concurrent peak without growth. |
| 128 KiB | Insufficient for the concurrent peak without growth. |
| **256 KiB** | Covers the ordinary observed peak with 73,528 bytes of total backing margin and uses the existing quantum. |
| 512 KiB / 1 MiB | Also cover the sampled peak; retain more idle backing without demonstrated benefit. |

Only the 256 KiB profile ran in the desktop matrix. The others are
arithmetic candidates; occupied bytes alone do not bound fragmentation.
The candidate uses the existing [extent allocator](../../sunlight-libc/src/alloc/adaptive.rs)
used by TTY (6.25 MiB initial, 16 MiB aggregate) and native TLS (256 KiB
initial, 8 MiB aggregate). Display's 32 extent descriptors cap metadata.
The first successful mapping is at least 256 KiB in the normal case;
subsequent mappings use 256 KiB or the page-rounded size and worst-case
alignment padding of a larger request, limited by uncommitted headroom.
If a preferred mapping fails, the allocator can retry at the minimum
required span. A completely free noninitial extent is unmapped; the
first and partially used extents remain. There is no max-sized VA
reservation. The fixed ceiling is aggregate; independent extents cannot
coalesce. The native stub checked 64 KiB alignment, a touched 640 KiB
request with 644 KiB added backing, trim back to the initial capacity,
and failed realloc preservation. An **8 MiB minus 64 bytes** request
succeeded after full coalescing in the original and failed after retaining
the adaptive initial extent even when the live tally was zero. This
is a concrete promotion blocker, even though the real desktop never
made this request. Native mmap supplies no reserved, unbacked native
heap aperture on the audited path; a subsequent contiguous growth
design needs a separate address-space ownership review.

Use `-p sunlight-display --features adaptive-heap` on the native service
build to select the experimental profile. Omit the feature to select
the original profile; it remains the ordinary and compatibility choice.
For a test image, package the selected service into the ordinary build's
Display slot. `heap-diagnostics` is separate and does not select the
adaptive profile. Changes are confined to the Display manifest and loop,
libc feature selection, the common allocator observer hooks and the
diagnostic counter module. Kernel, scheduling, timer, rendering, IPC and
other service selectors were not changed.

## Physical measurements and workload boundaries

The host observer paused disposable KVM2 guests. It identified the
Display page-table root by matching the loaded instruction prefix to the
exact companion ELF, obtained the process owner from the PTE's frame,
checked the allocator lock and walked every heap PTE. Each heap page was
present, distinct and tagged Display UserPrivate. Total used pages
reconcile with PMM managed minus free and the frame owner counts. These
are physical counts; framebuffer mappings and client SHM contribute no
heap savings. ELF bytes, module pin and Limine staging are separate.
The negative comparison at the immediate Melody reap marker reflects
nonmatched transition timing and is not used to infer a negative saving
or a memory leak.

| Settled PC BIOS KVM2 / 2 GiB / VirtIO 1280×800 | Heap pages | Display-owned private pages | Guest managed used pages | Occupied / free heap bytes |
|---|---:|---:|---:|---:|
| A · Embedded / original | 2,048 | 3,805 | 149,980 | 5,376 / 8,383,232 |
| B · Embedded / adaptive | 64 | 1,822 | 147,994 | 5,376 / 256,768 |
| C · Module + demand main stacks / original | 2,048 | 3,299 | 64,453 | 5,376 / 8,383,232 |
| D · Module + demand main stacks / adaptive | 64 | 1,316 | 62,467 | 5,376 / 256,768 |

Each arm used a fresh COW guest with the same reference kernel for its
pair. A second independent A/B boot reproduced the settled delta and
passed S5. The adaptive diagnostic ELF has one more mapped page, so the per-process
private reduction is 1,983 frames. Three fewer page-table frames account
for the remaining difference between that value and the 1,986-frame system
reduction in both settled pairs. Within-guest idle repeats reproduce
the backing; they do not substitute for independent repetitions of the
full A–D workload. Aborted or unmatched runs remain in the ledger.

The VirtIO 800×600, 1920×1080 and 2560×1440 candidates and the Limine 1280×800 arm
reached the desktop, launched Terminal and completed S5. Their steady
heap extent stayed at 64 pages while Display private pages were 1,291,
2,847, 4,422 and 1,822, respectively. The private-page variation
tracks pixel-target and page-table layout, not increased heap capacity.
At the measured checkpoint heap demand follows app counts and metadata
work; content and backend independence beyond these tests is unqualified.

The ordinary application runs qualify window visibility/registration and
incremental concurrent growth, with close and reap receipts for the
seven-app run. Document Viewer was window-only, without a document-render
receipt. System Preferences, Voice Recorder and Light Lens did not
produce the required window receipt in the concurrent attempt. Launcher,
login/session, initial wallpaper, Terminal input and normal closure were
observed. Live continuous resize/drag, minimize/restore, notification
delivery, lock/unlock, repeated independent wallpaper swaps and verified
relaunch/settlement for every app are still open.

The 512 MiB C/D guests use the resource module, demand main stacks and
the existing 16 MiB kernel heap. Both reached the desktop, executed
Melody with measured consumption and zero underruns in the recorded
playback row, reaped Melody, and reached VFS settlement and ordinary
ACPI S5 with two CPU health rows. Available managed frames were
13,556 → 15,542 at idle and 2,609 → 4,595 at the sampled Terminal +
Melody playing boundary. Once settled back to Terminal alone, used pages
returned to the corresponding Terminal checkpoint in both profiles.
This is measured headroom at these stages, not a claim of arbitrary
additional app admission. Calculator visibility was observed in the
separate 512 MiB candidate run; Files and Tasks Monitor lack qualified
512 MiB receipts. Display's 56,384-byte playback peak does not include
Melody's decoded audio or client media buffers. There is no dedicated
visualizer-frame sequence or matched audio/video timing comparison.
Independent adaptive runs played the unchanged native timed player to EOF
in front of Terminal: **192/192** submitted frames at 320×240 and
**240/240** at 640×360, zero cancellations or omissions at stop,
balanced client allocator checkout, reaping and healthy S5. Display
peaked at **54,592** and **53,568** occupied bytes; the player itself
peaked at **914,888** and **1,586,888** occupied allocator bytes.
Display kept 64 heap frames, and managed-used memory returned to the
Terminal checkpoint after each player closed. These tests do not prove
all requested live interaction and media relaunch combinations.
The 320×240 drag repeat shows advancing video frames as the window moves
from fully over Terminal to partly over the wallpaper. It submitted
192/192 frames, reaped after cleanup and reached S5. The first drag
attempt clicked outside the title bar, lost focus and did not settle;
it remains a failed attempt.

## Pixels, observer cost and performance

Hosted suites passed **707** checks with six ignored, including independent
full versus damage destinations, alpha/corners/shadows, title/control
geometry, overlap, popup, and exposure/cursor tests. Two dedicated
native VirtIO 2D replay images matched all **7,800** stable-source
scene/damage/pixel identities across profiles, including the damage-only
arms. This is hash identity in the native replay, alongside byte
comparison in the hosted oracle. It does not qualify arbitrary writes
to a racing client SHM surface or actual pointer-driven resizing.

Replay deliberately drove **5,678,200 occupied bytes** in both profiles.
The maximum request was **4,096,000 bytes**. The adaptive run recorded
253 successful mappings, including the initial 256 KiB map, no failed
allocations or maps, and 64 retained heap pages after replay; the
original recorded one map and retained 2,048 pages. Adaptive replay
growth cost was 377,279,860 guest TSC cycles across 252 later maps,
3,854,876 cycles maximum; it is a stress result and not a recurring
desktop render allocation. The native probe separately witnesses the
contiguous-capacity limitation.

The diagnostic build adds an 88-byte counter block, one context word,
atomic peak updates under the existing allocator lock, a label marker
at dispatch, and fenced TSC reads around mapping calls. It does not
allocate, scan on the render path, or print from the allocator. Host
QMP pause cost is reported separately. Counter overhead relative to a
matched no-observer series is not isolated. The ordinary native Display
release built independently without either opt-in. A separate feature-off
service in the replay packaging reached the desktop, launched Terminal
and completed S5. The evidence ISOs
replace a unique same-size embedded service slot in the frozen reference
kernel, padded after the ELF, preserving kernel code addresses, resource
layout and boot/timer policy. They use a size-optimized Display link to
fit this slot; they do not stand in for a new full ordinary release ISO.

| Metric (descriptive observations, not a performance gate) | Original median / P95 / max / n | Adaptive median / P95 / max / n |
|---|---:|---:|
| Host time to observe Display initialization and desktop readiness | Per-profile median, P95, max and n in ledger | Per-profile median, P95, max and n in ledger |
| First heap mmap, guest TSC cycles | Separate samples and distribution in ledger | Separate samples and distribution in ledger |
| Replay damage-only composition, ms | 0 / 10.15 / 10.32 / 2,600 | 0 / 10.00 / 10.72 / 2,600 |

The ordinary clock quantizes the replay composition rows; the zero
median is below measurement resolution, not zero work. Host boot times
include loader, scheduling, sampling and host contention. The ledger
keeps individual window-create/visible traces and the capture overhead.
Independent release distributions for startup and desktop readiness,
first-window and client submission latency, continuous resize, wallpaper
replacement, later-growth percentiles, settled Display CPU and guest
idle CPU remain open. Code inspection confirms no new recurring
allocations in the production rendering loop; sampled idle counts do
increase from pre-existing housekeeping. There is no matched long-run
idle allocation-rate or CPU claim.

## Decisions

| Decision | Status |
|---|---|
| 1. Display heap accounting | **Pass** for continuous allocator high-water and sampled present PFNs. Keep graphics, shared surfaces and executable staging separate. |
| 2. Adaptive heap correctness | **Partial.** Native alignment, growth, trim, and failure-preservation pass. Original contiguous-capacity contract is not preserved. |
| 3. Physical memory savings | **Pass at sampled stages.** The 7.75 MiB reduction exceeds the 6 MiB target with separate frame ownership evidence. |
| 4. Rendering compatibility | **Pass for hosted stable pixels and matched native replay identities.** Interactive and multimedia coverage remains partial. |
| 5. Production readiness | **Hold.** Keep the original default for Display. Require the contiguous-capacity contract and complete native functional/performance evidence before promotion. |
| 6. Other service heap opportunities | **Investigate only.** Vortex owns large wallpaper decode lifetimes; separate those from arena retention. Dialogd and Wayland merit allocator peaks and native lifecycle evidence. VFS's large charge is its image, and TTY already uses an adaptive profile. |
| 7. MEMORY-06 diagnostic readiness | **Ready for scoped diagnostics.** Reuse PFN/extent verification and bounded peaks. No production or wider heap-policy change is implied. |

No commit or push. Stop at SUNLIGHT-MEMORY-03A.
