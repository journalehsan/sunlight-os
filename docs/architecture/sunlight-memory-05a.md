# SUNLIGHT-MEMORY-05A — shared boot resource backing

December 20, 2026. **Keep the module opt-in and keep the stack selector
independent.** This milestone corrects physical accounting and removes
repeated checksum scans from archive reads. Qualification distinguishes
boot, data identity, performance, app closure and shutdown.
The [machine ledger](sunlight-memory-05a-results.json) indexes raw evidence
under [target/memory-05a](../../target/memory-05a/). The
[MEMORY-05](sunlight-memory-05.md) ELF, ISO and archive hashes were verified
before reuse. [MEMORY-03](sunlight-memory-03.md) and
[MEMORY-02B](sunlight-memory-02b.md) records are predecessor evidence.

## Ownership and lifetime

~~~mermaid
flowchart TD
    Build["Packaged executables and static resources"]
    Handoff["Limine: staged ELF, kernel destination, optional resource module"]
    Kernel["Kernel initialization: reserved image and bootstrap root"]
    Ordinary["Embedded: standalone seed and nested VFS ELF stay in the image"]
    Module["Module: kernel pins archive outside PMM and retains HHDM view"]
    VFS["Original VFS VM: mount and retain file descriptions"]
    Serve["Register namespace; desktop reads existing seed"]
    App["App launch: catalog or VFS snapshot to private PT_LOAD"]
    Overlay["Tmpfs: private per-inode writable backing"]
    Exit["VFS exit retires service mappings; backing owner remains"]
    Restart["No ordinary admitted replacement VFS generation"]
    S5["Ordinary shutdown: settle VFS, then ACPI S5"]
    Build --> Handoff --> Kernel
    Kernel --> Ordinary -->|"Copy VFS PT_LOAD; borrow live VFS seed"| VFS
    Kernel --> Module -->|"RO/NX PTEs reference the same archive PFNs"| VFS
    VFS --> Serve
    Serve --> App
    Serve --> Overlay
    Serve --> Exit --> Restart
    Serve --> S5
~~~

The files arriving at boot are the linked executable and the optional
SUNRES01 archive. The staged ELF is reclaimable by Limine memory-map
type; the current PMM does not admit that range. Kernel image pages,
including the native launch catalog, are reserved for the boot. With
embedded resources both the kernel root and VFS root borrow their own
static seed bytes. The VFS live copy resides in private ELF load pages.
Creating a mount adds no immutable file data pages.

With the module, the kernel owns the boot-long physical pin. The original
authenticated VFS receives a separate read-only, non-executable mapping
of the same PFNs. Both roots parse their own inventories, with independent
namespace and inode state. Writes still follow existing modes and
authorization. Preserving a seed inode on first write copies that inode's
data; truncate can start empty. The archive and its aliases cannot be
changed by writes. Tmpfs uses a chunk pool, so changing logical bytes
does not directly imply new PMM frames.

Ordinary native executable loading uses the kernel launch catalog. VFS
file execution can hold an open description, read into a snapshot, and
copy to private ELF frames. Those temporary snapshots can coexist with
newly loaded pages; process cleanup retires its image and buffers. Decoded
wallpaper, font and media consumers have their own representation, and
render buffers mapped by several owners still have one physical backing.
BootSharedData teardown drops the service PTEs, not the pinned frames.
Neither the archive nor the compiled catalog is eligible for reclamation
at desktop readiness. S5 follows VFS description and storage settlement;
shutdown does not transfer runtime ownership.

## Physical accounting

The kernel now carves the union of actual embedded RAMFS payload pages
from its image reservation. Aliases and overlapping boundary pages are
counted once. A module build skips this carve. Nested ELF bytes in the
kernel image belong to kernel core unless they share a carved page; the
live VFS ELF and userspace heap remain process backing. Dynamic RAMFS
frames are classified by their owner. Metadata within existing heaps
cannot be independently subdivided.

The archive is reported as measured pinned boot backing through the
existing retained_boot_image_bytes field. PMM conservation excludes it;
tracked resident totals add it once. The ABI and legacy PMM totals are
unchanged. Consumers check the measured flag and unmeasured sentinel.
Tasks Monitor, memoryctl and sunlight-top use the same accounting helpers.
The tracked denominator is PMM capacity plus the measured pin. It does
not include firmware, staged ELF, MMIO or unadmitted memory. PID 3's
21,921 archive PTEs contribute to virtual mapped size independently.
Telemetry moves multiply mapped PMM-private PFNs from private to
unique shared without changing the physical sum. ZRAM logical pages do
not contribute to physical totals. The frozen frame walks and decoded
native telemetry are linked in the ledger.

## Savings reconciliation

MEMORY-05 measured 189,390,848 B of resident savings from 186,036,584 B
of duplicate seed payload and 3,354,264 B of net related differences:

| Component | Bytes saved |
| --- | ---: |
| Two extra payloads | 186,036,584 |
| Three original page sets: slack above payloads | 108,004 |
| Kernel image and live VFS delta beyond the three page sets | 16,384 |
| One-copy payload less complete archive | 3,232,683 |
| Archive last-page rounding | −2,807 |
| **Total** | **189,390,848** |

The 16 KiB is a net boundary, section and layout remainder:
45,438 image + 22,721 VFS − 68,155 original seed frames = 4.
Those frames cannot be individually attributed to metadata or code.
Archive inventory/header is 34,533 B, descriptors are 275,400 B, and
stored blocks are 89,475,676 B. Settled page tables and non-VFS private
frame totals cancel for the predecessor. No additional transient buffer
or allocator capacity saving is attributed. The rebuilt four-cell native
measurements are separate from this bridge.

Three independent PC BIOS KVM2 boots per cell used 2 GiB and the same
VirtIO GPU 2D 1280×800 desktop, VFS path, application catalog (with the
optional PDF viewer/service) and TSC/LAPIC one-shot configuration. All 12
reached ACPI S5 after ordinary VFS settlement. Settled RAM includes the
pinned archive where applicable.

| Stacks / seed | Settled PFNs | Settled MiB | Free PFNs | Wallpaper median, host s | VFS idle, % guest capacity |
| --- | ---: | ---: | ---: | ---: | ---: |
| Eager / embedded | 149,922 | 585.63 | 297,700–297,734 | 29.97 | 0.22 |
| Demand / embedded | 132,554 | 517.79 | 315,067–315,087 | 30.99 | 0.26 |
| Eager / module | 103,683 | 405.01 | 389,459–389,479 | 24.51 | 0.41 |
| Demand / module | 86,315 | **337.17** | 406,826 | 30.74 | 0.63 |

The measured resource delta is 46,239 PFNs in each stack mode. The
measured stack delta is 17,368 PFNs in each resource mode. Combined
savings are 248.46 MiB; the combined sample directly measures 337.17 MiB.
The eager frozen census reconciles to zero PFNs in both profiles. Its
image, private and pinned changes are −45,439, −22,721 and +21,921 frames
respectively; its dynamic page tables, heap and PMM shared frames cancel.
The one-frame change versus the predecessor is in kernel image backing.
The PDF-enabled cohort is larger than the predecessor and has a different
stack saving. Main matrix measurements preceded repackaging the telemetry
tools from their updated sources. Final client and ordinary-release
checks are recorded separately.

Boot phase observations, guest CPU, QEMU vCPU CPU, and app samples are
in the ledger. Boot and CPU timings have host scheduling noise where
independent guests ran alongside the cohort; no timing improvements are
claimed from the matrix. Reported peaks are maxima of the captured
samples or, where the module already emits them, named PMM low-water
samples. There is no continuous matched app and concurrent-app peak
series across all four cells.

## Reads and service lifetime

Open resolves the pathname. Read uses the retained description and inode
offset; it does not traverse the pathname or scan the whole inventory.
The old archive checked all output bytes of every touched block, even
for a 64-byte read. The candidate verifies bounds and the checksum once
per distinct descriptor span and length at admission to each immutable
root. It uses direct bounded copies for raw blocks, decodes whole
compressed blocks into the VFS output buffer, and uses 4 KiB scratch for
partial compressed blocks. The format and payload are unchanged. No
new per-file allocation, full copy, or decoded cache was added.

The ledger separates app-observed open, seek, read and close. Read
includes descriptor dispatch, resource offset and block lookup, copy or
decode, VFS reply and client resumption. There is no full instrumentation
of each of these stages; no client latency sample is presented as
isolated decoder time. The 16 KiB and 64 KiB requests returned at most
4 KiB; the benchmark reports actual bytes and throughput. Separate
full-file identity probes check EOF and representative archive assets.

In the default-desktop replay, the 4 KiB sequential read call median
was 315 µs embedded, 402 µs existing module, and 340 µs corrected
(128 calls per cell); P99 was 768, 1,242 and 939 µs respectively. Other
request sizes and the full-file streams were variable; the corrected
wallpaper stream was slower in that pass. The first cohort did not
reproduce that throughput direction, and its candidate had the PDF
service enabled. The optimization removes a real per-block pass, but
these timings do not establish production read parity.

A separate two-process workload completed five full wallpaper reads per
reader in each backing profile. Each reader received 15,126,575 bytes.
Both reaped successfully and their measured TSC intervals overlapped in
all three guests, followed by S5. This establishes concurrent compatibility,
with one sample per profile; it does not establish performance tails.

The ordinary boot does not supervise VFS restart. The kernel directly
creates and trusts the original VFS; name and transport registration
check that identity. Init waits for namespace publication before it
starts base services. Diagnostic init recovery of the manager is not
VFS recovery. Existing open descriptions refer to the service and its
epoch. A replacement would lack descriptions, mappings, metadata and
volatile overlays; there is no admitted replacement or reconnect
contract. The archive stays pinned independently of VFS exit. No VFS was
killed or replaced to create a restart receipt. This limitation predates
the resource module and applies to both profiles.

## Compatibility and decision

The independent host archive readback checks every path and decoded file
against the linked seed. Native checksum streams include motd, an icon,
wallpaper, MP3 and Git ELF. Supported mutations used disposable media;
the historical open-destination replacement failure remains separate
from replacement after close. It predates this change and was not fixed
or rerun here. There is no exact per-operation frame debit within an
existing tmpfs chunk.

Historical 512 MiB Calculator resolution succeeded and all four image
segments were reported. The loader then returned NoMemory. The settled
guest had 479 free PFNs (1.87 MiB); eager stack commitment alone demands
512 PFNs in addition to app image and page-table frames. The fresh
reduced-RAM receipts identify the observed boundary under the current
image, which includes the optional PDF service in the four-cell cohort.
A painted desktop is not an app-capable RAM floor.

| Candidate guest RAM | Settled free PFNs | ZRAM physical / logical PFNs | Calculator |
| --- | ---: | ---: | --- |
| 512 MiB eager | 106 | 197 / 466 | Failed at ELF segment mapping after resolution |
| 512 MiB demand | 13,608 | 0 / 0 | Visible; close reaped with exit 143 |
| 640 MiB eager | 29,009 | 0 / 0 | Visible; close reaped with exit 143 |
| 768 MiB eager | 61,807 | 0 / 0 | Visible; close reaped with exit 143 |
| 1 GiB eager | 127,313 | 0 / 0 | Visible; close reaped with exit 143 |
| 2 GiB eager | 389,459 | 0 / 0 | Visible; close reaped with exit 143 |

All these guests painted the desktop. The low-RAM Terminal, Files and
shutdown automations were not fully admitted; missing window or S5
markers are not counted as app or shutdown passes. In the eager 512 MiB
case, physical shortage at app image mapping is consistent with 106
available frames, fewer than Calculator's load pages even before stack
commit. It is distinct from the predecessor's post-segment NoMemory
receipt. No changed service admission, desktop assets or swap policy
were used to make the low-memory control pass.

Secondary KVM1, KVM4, Q35 OVMF KVM2 and TCG2 runs each reached
desktop, passed the resource probe and shut down through ACPI S5.
Native captures include the desktop, Terminal, Tasks Monitor and
sunlight-top. The final packaged module reports the 89,788,416-byte
pin in memoryctl with zero conservation delta; memoryctl and
sunlight-top exited normally, followed by S5. The final ordinary
release built with the default features reached 1280×800 desktop and
shut down via S5 independently. Files,
Edit, Calendar, Reminders, Preferences and Calculator (including one
relaunch) were observed and reaped. The Tasks Monitor window was
observed, but the normal detach automation did not settle. Dedicated
media and viewer runs observed and reaped Melody Mina, Voice Recorder,
Light Lens and the PDF viewer; the media run captured guest playback
counters with the null host audio backend. Its shutdown automation did
not yield an S5 receipt. The report separates application rendering,
normal exit, SIGTERM retirement and shutdown.

Host tests: 147 filesystem checks in the ordinary configuration, 149
with the module (including the new partial-block and corruption tests),
194 IPC and 13 telemetry checks passed. Each VFS library profile had
112 passes and the same historical boot-root publication failure.
The VFS ownership guard found zero new ring-0 references.

| Decision | Result |
| --- | --- |
| 1. Resource ownership | Correct for the original boot and shutdown contract. |
| 2. Physical accounting | Corrected without changing the ABI. Frozen census and consumer receipts are separate in the ledger. |
| 3. Repeated-read performance | Fast path implemented; independent readers pass. Tail and throughput parity remain open. |
| 4. VFS restart | Unsupported in the ordinary architecture; no recovery claim. |
| 5. Low-memory desktop | Qualify only the observed RAM and stack combinations. No general 512 MiB guarantee. |
| 6. Production resource module | Blocked by incomplete latency, lifecycle and application/mutation evidence. |
| 7. Default activation | Keep original resources as default and module opt-in. Stack selection remains independent. |
| 8. MEMORY-06 | Diagnostic follow-up only. No production approval carries forward. |

The [machine ledger](sunlight-memory-05a-results.json) lists run statuses,
regressions, checkpoints, screenshots and evidence gaps. No bundled asset,
access policy, scheduler, timer, polling or Display allocator changed.
