# SUNLIGHT-MEMORY-03B — Display heap compatibility and qualification

December 20, 2026. **Keep the original Display heap as the production default.**
The corrected opt-in profile restores the full contiguous **8 MiB** allocation
contract and saves **7.75 MiB** of settled Display backing in the measured
combined profile. It still needs the original 8 MiB at bootstrap and has
additional cost when it repopulates the released pages. The desktop, timing
and memory evidence below defines which gates are closed. See the
[results ledger](sunlight-memory-03b-results.json) and
[raw evidence](../../target/memory-03b/README.md). The
[03A report](sunlight-memory-03a.md) and its failed runs are retained.

## Allocation contract

Display obtains ordinary Rust allocations through
[`SunlightAlloc`](../../sunlight-libc/src/alloc.rs). Client surfaces,
wallpaper pixels, and the compositor target have separate VM or SHM
backing. This change does not alter those allocations.

| Property | Original fixed arena | 03A independent extents | Corrected Display opt-in |
|---|---|---|---|
| Virtual address space | One 8 MiB native anonymous mapping on first valid request | No contiguous reservation; successive allocations from native mmap cursor | Same 8 MiB address span and cursor advance as original; the released suffix is absent from the VM ledger |
| Physical backing | 8 MiB at first allocation and for process life | 256 KiB normally retained; up to 8 MiB across extents | 8 MiB at initial map; normally 256 KiB after first call; backs a prefix up to 8 MiB |
| Growth and release | No growth or release before exit | 256 KiB preferred or a page-rounded request; completely free noninitial extents unmap | Extend the same prefix on 256 KiB boundaries, with a minimum page-rounded retry; release a free page-aligned suffix, retaining the final free header |
| Maximum individual request | 8,388,544 bytes at 16-byte alignment in an empty arena | As much as the original on a suitable first map; later constrained by an existing extent's free span or remaining mapping headroom | 8,388,544 bytes at 16-byte alignment in an empty arena |
| Aggregate limit | 8,388,608 occupied bytes including metadata, padding and tiny tails | Same total bytes, split across extents | 8,388,608 occupied bytes |
| Alignment, placement and fragmentation | Address-ordered first fit. Page-aligned arena; power-of-two layout alignment with at least 8-byte backing alignment. C malloc uses 16 bytes. | Same local first fit; inter-extent gaps and per-extent tails cause extra fragmentation | Same base, logical free-list layout and tail absorption as original |
| Coalescing | Merge both address-adjacent free neighbors | Merge only inside an extent | Merge both neighbors throughout the one logical arena |
| Realloc | Allocate replacement before releasing old block; copy preserved prefix; failure leaves old block and data live | Same contract, but replacement can be refused earlier | Same code and ordering as original |

The original live header is 56 bytes. For C malloc or Rust with alignment
16, the payload offset is 64; backing size is rounded up to 8. The full
coalesced arena therefore admits 8 MiB minus 64 bytes at that alignment.
At 8-byte alignment the maximum is 8 MiB minus 56 bytes. Higher alignment
uses a larger header offset and may leave an alignment gap at the start of
the free block. There is no unconditional maximum for fragmented heaps or
an arbitrary alignment. The allocator may absorb a leftover tail smaller
than the 16-byte free header. Zero-sized or invalid requests, size overflow,
VM errors and exhaustion retain their existing null/abort semantics.
The 8 MiB limit describes occupied backing, not an 8 MiB payload budget.

After the 03A probe released its live objects, its first extent remained
only 262,144 bytes. The remaining 8,126,464 bytes were *uncommitted mapping
headroom*, not part of a contiguous free-list node. The request needed
8,388,608 bytes after its header; neither the retained extent nor any new
extent fit it. The sum still equaled 8 MiB. Even adjacent addresses from
the bump cursor could not coalesce across independent allocator descriptors.

## Growth strategy

| Strategy | Capacity and fragmentation | Backing, latency and complexity | Decision |
|---|---|---|---|
| True unbacked reservation, then incremental commit | Would preserve one arena if a native reservation operation existed | Lowest possible bootstrap backing; requires an ABI change. Native ordinary anonymous mmap is eager, raw `PROT_NONE` also maps frames, and protection changes do not remove backing. | Unavailable in scope |
| Current extent allocator, or try to append extents at the cursor | Same aggregate cap; cursor can be advanced by other mappings, and the allocator does not coalesce separate descriptors | Low startup backing; more mapping and free-list churn under stress | Insufficient for parity |
| Dedicated mapping for large requests or replace a fully empty initial extent | Can fix the empty-heap probe but loses mixed live sequences where contiguous tail space is required; a spill outside the cap would increase supported footprint | More branches and metadata; can transiently duplicate backing | Rejected |
| Reuse native mmap cursor advance, then trim and back the original suffix | Same arena address, first fit and alignment as original; original maximum remains available when frames can be recommitted | Same 8 MiB bootstrap peak; returns unused suffix; later maps and unmaps cost work | Selected, Display opt-in |
| Eager original | Full contract; no runtime expansion risk or latency | Simple; retains 8 MiB even when idle | Production and explicit compatibility build |

[Native mmap](../../kernel/src/process/mmap.rs) reserves a range using a
monotonic [deferred cursor](../../kernel/src/process/mm2a_plan.rs); unmapping
does not rewind it. Display owns this arena and does not manually place
other mappings in the released suffix. SHM uses a separate native address
range. The new [Display profile](../../sunlight-libc/src/alloc/display.rs)
first maps exactly what the original maps. It then unmaps the unused upper
pages. It grows with the existing kernel `MAP_FIXED_NOREPLACE` path, exposed
through native libc flag validation. The kernel checks the ledger and
PTEs without replacing another mapping, and backs the range with ordinary
4 KiB frames; no physical contiguity is needed. Linux `brk` and demand mmap
are personality-specific; native `mremap` is a stub and the demand-stack
mechanism only owns stacks. No kernel, scheduler, timer, VFS, graphics or
resource policy changes were made.

The shared allocator chooses a block against the full logical arena. Before
touching it, the candidate makes the allocation and a possible trailing
free header resident. Failure occurs before mutating the free list.
Deallocation coalesces as before and can trim after the highest free header.
A failed trim keeps the backing and cap accounting intact. Heap telemetry
reports current backing separately from logical free space. Backing is
reacquired on later growth: a competing process can consume those released
frames, so growth may return null under physical pressure even if the eager
arena, which held the frames earlier, would still have served the request.
The logical allocation limit is unchanged. The cursor convention prevents
automatic reuse; it is not a kernel-enforced reservation against explicit
fixed mappings made by Display itself.

## Differential qualification

- The hosted 4,096-operation trace compared admission, exact relative
  placement, occupied bytes, free-list summaries and writable live
  boundaries with an address-congruent eager reference. It forced multiple
  growths and coalesced back to one 8 MiB free block. The hosted mapping
  adapter protects the unbacked suffix; native tests establish actual
  reclamation.
- The paired native capacity fixture passed 64 KiB alignment, a touched
  640 KiB allocation (256 → 768 → 256 KiB in the corrected profile),
  preservation after failed realloc, eight concurrent 900 KiB blocks,
  fragmentation rejection and full coalescing, 32 grow/shrink realloc
  cycles, and a touched **8 MiB minus 64** byte request after prior use.
  The last request backed all 8 MiB and free recovered to 256 KiB.
  Both native probe processes exited and reaped. The first probe attempt
  with direct C allocator calls failed and is retained; the corrected
  fixture calls the real functions through opaque function pointers.
- 10 allocator tests passed, including Rust global allocation and realloc;
  125 Display tests passed with six ignored using `sunlight-ui/app`.
  A Display-only hosted invocation without that dependency feature has
  an existing publication-method compile error; the invocation is retained.
- The unchanged stable-source replay matched **7,800/7,800** identities
  again against the corrected build. Hosted pixel comparisons independently
  exercise full, damage, occlusion and publication destinations. Native
  replay does not prove the stability of a racing client SHM source.

## Desktop interaction and peak

Booted PC BIOS KVM2 guests reached login, Vortex readiness, initialized
wallpaper and the application launcher. The corrected seven-app rerun
showed Terminal, Files, Calculator, Edit, Tasks Monitor, Calendar and
Document Viewer concurrently. There are serial visibility and reap
receipts for every process plus a Calculator relaunch/reap, screenshots,
and VFS settlement followed by S5. Document Viewer is window evidence
only. The desktop context menu and Alt-Tab chooser were captured.
The drag sequence visibly moved Files while it overlapped Terminal;
the resize produced a real 857×620 client surface (generation 2,
2,125,360 bytes). It demonstrates a real pointer-driven resize; it does
not furnish a timing distribution over multiple resize generations.
Light Lens visibly rendered a bundled image in a large window, then
closed and reaped. In both profiles, two native wallpaper replacements
changed the visible background while Terminal remained open, and two
notification toasts appeared. The disposable native fixture used the
production notification API and ordinary config publication. Its
optional hint was denied to this caller in both arms; the existing
config watcher still performed the replacements.
The minimize/restore attempts left Files visible throughout. The captures
do not qualify a window state transition. This is an open input gate,
not evidence of an allocator defect.

| Corrected Display checkpoint | Peak occupied | Largest request | Display physical backing at checkpoint |
|---|---:|---:|---:|
| Pre-login | 104 B | 48 B | 256 KiB (after initial trim) |
| Desktop idle / initial wallpaper | 5,600 B | 3,200 B | 256 KiB |
| First Terminal | 30,872 B | 23,424 B | 256 KiB |
| Wallpaper replacement / notification | 31,584 B | 23,424 B | 256 KiB |
| Files resize | 56,736 B | 23,808 B | 256 KiB |
| Light Lens image preview | 56,736 B | 23,808 B | 256 KiB |
| Seven overlapping apps | 188,032 B | 24,576 B | 256 KiB |
| 640×360 MJPEG | 53,568 B | 23,424 B | 256 KiB |
| Terminal + Melody after app churn | 56,744 B | 23,808 B | 256 KiB |
| Stable-source stress replay | 5,678,200 B | 4,096,000 B | 256 KiB after replay |

The initial 8 MiB peak follows from the successful eager 8 MiB map;
the first PFN snapshot was after trim. The 256 KiB retained profile covers the measured ordinary workload,
with 74,112 bytes between the seven-app high water and 256 KiB. It is
not a universal maximum or an initialization peak. The replay exercised
129 suffix maps; ordinary sampled workloads had none. MiniType glyph
data is in the Display image, not a dynamically loaded Display font.
Client font and image decode storage is charged to the client. Files
rendered its vector text; advanced font loading was not isolated.
The previous 320×240
and 640×360 media evidence is retained; the corrected build also ran
640×360 to EOF, closed cleanly, and settled. Both new media arms submitted
240 frames without cancellations or omissions.

## Matched performance

Three fresh boots per arm used the same PC BIOS, KVM2, VirtIO 2D, 1280×800,
2 GiB, external module, demand stacks and damage-only compositor. Timing
runs used identical scripted input and avoided PMM pauses. Other
qualification guests and normal host load were not completely isolated;
host startup and utilization should be treated as descriptive. Nearest
rank P95 equals the maximum with three samples. Zero measured guest
duration denotes clock quantization, not zero work. The JSON includes
typing-to-visible, launch-to-visible and raw run identities.

| Metric | Original median / P95 / max / n | Corrected median / P95 / max / n |
|---|---:|---:|
| Host Display initialization, s from boot | 15.98 / 16.34 / 16.34 / 3 | 11.31 / 23.53 / 23.53 / 3 |
| Host desktop readiness, s from boot | 17.02 / 17.37 / 17.37 / 3 | 12.34 / 24.56 / 24.56 / 3 |
| First Terminal request to registration, guest ms | 10 / 10 / 10 / 3 | 0 / 0 / 0 / 3 |
| Subsequent Calculator request to registration, guest ms | 10 / 20 / 20 / 3 | 10 / 20 / 20 / 3 |
| Subsequent Files request to registration, guest ms | 10 / 10 / 10 / 3 | 10 / 10 / 10 / 3 |
| Damage-only replay composition, ms | 0 / 9.975 / 10.159 / 2,600 | 0 / 9.993 / 10.167 / 2,600 |
| 640×360 client commit round trip, TSC cycles | 1,460,749 / 11,333,577 / 27,182,827 / 240 | 1,558,020 / 8,460,080 / 13,359,059 / 240 |
| Wallpaper config receipt to decode receipt, host s | 0.608 / 0.609 / 0.609 / 2 | 0.508 / 0.608 / 0.608 / 2 |
| Cold aligned allocation, TSC cycles | 3,758,412 / 3,758,412 / 3,758,412 / 1 | 45,621,595 / 45,621,595 / 45,621,595 / 1 |
| First later 640 KiB allocation, TSC cycles | 1,552 / 1,552 / 1,552 / 1 | 1,983,544 / 1,983,544 / 1,983,544 / 1 |
| Grow realloc, TSC cycles | 746 / 1,097 / 1,373 / 32 | 1,307,648 / 1,799,838 / 1,878,724 / 32 |
| Settled QEMU utilization, % of one host core | 15.66 / 21.99 / 21.99 / 3 | 21.66 / 22.00 / 22.00 / 3 |

Media samples come from one independent guest per arm, with synchronous
commit round-trip timing; they are not independent boots or display
completion fences. The replay correction performed 129 later maps costing
188,716,963 TSC cycles in total, with 3,106,604 maximum. These are synthetic
stress growth costs, separate from normal rendering and client commits.
Initial mapping timings exclude the following trim; the timed allocation
fixture measures the whole first allocation and first later growth. A
release-quality timing gate still needs isolated replications, independent
wallpaper presentation and continuous resize timing, and Display-specific
guest idle CPU accounting. Wallpaper measurements include serial polling
and stop at reported decode; the captures establish the result separately.
The host CPU sample includes all QEMU threads.

## Combined RAM and 512 MiB checks

The fresh combined arms used the same frozen kernel with the external
resource module, demand native main stacks, 16 MiB kernel heap and
ordinary damage-only compositor. The QMP observer joined the Display
PML4 to its loaded ELF and checked each backed page's PFN owner. It
also checked that the corrected arena's unbacked suffix had no user
leaves. Managed usage reconciled to PMM ownership. The resource module
pinned 21,921 pages in each arm outside the managed PMM domain. Native
main stack backing below counts resident owned leaves in the 2 MiB
main-stack aperture of the measured user roots, excluding worker stacks.
Kernel allocator live bytes are separately sampled; its 16 MiB
physical mapping is already measured in the managed total. Free pages
can differ from the inverse used-page delta when the boot map admits
different managed totals.

| 2 GiB combined stage | Managed used pages, original → corrected | Managed free pages | Main stack pages | Kernel live bytes | Display heap pages |
|---|---:|---:|---:|---:|---:|
| Settled desktop | 64,453 → 62,466 | 406,776 → 408,759 | 551 → 551 | 4,752,696 → 4,703,640 | 2,048 → 64 |
| Melody playing with Terminal | 75,401 → 73,414 | 395,828 → 397,811 | 585 → 585 | 5,193,320 → 5,144,712 | 2,048 → 64 |
| After close and return to idle | 64,454 → 62,467 | 406,775 → 408,758 | 552 → 552 | 5,044,688 → 4,996,176 | 2,048 → 64 |

The displayed settled managed totals are 251.77 and 244.01 MiB
respectively. Including the separately pinned 85.63 MiB resource backing
gives 337.40 and 329.64 MiB of accounted physical use.
The **measured Display delta is exactly 1,984 pages (7.75 MiB)** at every
matched settled or activity checkpoint. The system delta at idle was
1,987 managed-used pages, including three page table pages. The separate
seven-app corrected run reached 111,331 managed-used pages at the
overlap checkpoint, then recovered to 62,475 after reaping all seven
(nine more pages than its first idle). That run is not the matched
original/corrected comparison.

At **512 MiB**, both fresh arms ran Terminal, Calculator, Files, Tasks
Monitor and Melody Mina, paired window receipts with normal reaps,
recorded consumed audio frames and zero underruns in the sampled
playback rows, returned to idle and shut down through VFS settlement and
ACPI S5. Original/corrected free frames were **13,556 / 15,543** at idle,
**2,608 / 4,595** at the sampled playback stage, and **13,555 / 15,542**
after closing all apps. The corrected heap stayed at 64 backing pages
through those samples, with no later map. Managed used returned to
within one frame of the initial desktop in both arms. This qualifies
the specified experimental workload; it does not establish arbitrary
512 MiB app admission or remove the bootstrap requirement.

## Production decision

Individual and aggregate capacity, ordinary lifecycle at 512 MiB,
stable-source rendering, and the measured 7.75 MiB savings pass.
Production promotion remains on hold pending the remaining interactive
and isolated latency evidence, including the cost of the eager map and
trim and later memory pressure. Keep `sunlight-display/adaptive-heap`
opt-in. Omitting it keeps the original compatibility profile. The
feature-off Display release was built independently; the feature-off
test image reached the desktop and completed S5. The runtime evidence
uses companion ELF packaging into the pinned kernel, not a rebuild of
the complete ordinary system ISO. Resource and stack defaults remain
as before. No commit or push.
