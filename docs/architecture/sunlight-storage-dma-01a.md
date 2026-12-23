# SUNLIGHT-STORAGE-DMA-01A — Interrupted I/O and resource settlement

24 December 2026 · **PARTIAL** · [Results and artifact hashes](sunlight-storage-dma-01a-results.json)

The repaired trusted-state Alpha completed new persistent workloads on live ISO
and installed SATA disk, including two-, four-, and eight-client guests.
VirtIO retained ownership as native clients were killed during submitted
writes, directory creation, and flush. Cold reopen established what persisted.
Cancellation after the device posts a used entry remains open.
SERVICE-MANAGER-03 can proceed independently for ordinary non-storage services;
storage-owner restart remains blocked.

All 19 [STORAGE-DMA-01](sunlight-storage-dma-01.md) shutdown logs, the four
original panic logs, and the controlled latency reproduction were rehashed
against that ledger. The original records and the driver's typed write
settlement repair are unchanged. The ordinary tests reused the retained ISO
`70c42434014f263d269fa2b3714c918959e836ac40ac12dad7c17aa3b5957a1e`,
which includes the Audio improvements described in
[AUDIO-PERF-01](sunlight-audio-perf-01.md). The separately compiled protected
boot fault fixture is not that release. [SERVICE-MANAGER-02](sunlight-service-manager-02.md)
remains the source for service ownership and cold activation prerequisites.

## Native workload

Each cell used a fresh 64 MiB SUNSTATE FAT32 image and a separate fixture
volume. The host assembled the installed OS disk from the same ISO and booted
it through SATA; the disposable SUNSTATE image survived both boots unchanged
by host tools except for read-only examination. Q35 BIOS, legacy VirtIO block,
VirtIO VGA, no NIC or audio controller. Trust for SUNSTATE is the existing
development build option. This evidence is for managed virtual storage.

| Accelerator | vCPUs | RAM MiB | Live clients | Installed clients |
| --- | ---: | ---: | ---: | ---: |
| KVM | 1 | 512 | 2 | 4 |
| KVM | 1 | 2048 | 4 | 8 |
| KVM | 4 | 512 | 8 | 2 |
| KVM | 4 | 2048 | 8 | 4 |
| TCG | 1 | 2048 | 2 (smoke) | 2 (smoke) |

Each cell passed a guest-requested S5 after writes, then a host ACPI power
button S5 after cold readback. The result requires VFS settlement and QEMU
exit zero on each boot. The matrix contains 20 new shutdowns; the interruption,
extended desktop, and GUI runs are separately indexed.

Each client held a persistent file description at a shared rendezvous. After
release, each wrote and read its own payload, synced the file, replaced it by
rename, verified the final bytes and missing source, and wrote and reread its
own KV key. All children had to exit zero. The closed-image audit checked
exact file bytes, KV contents, and FAT integrity after both boots. All 44
matrix KV records passed exact key, value, and CRC checks. Two supplemental
eight-client runs at 512 MiB and 2 GiB each also queried MemoryDB health and
statistics before doing KV work. These calls exercised the live DB endpoint
alongside filesystem activity. They did not write durable database records. Direct
FAT directory removal returned the backend's expected `EOPNOTSUPP`; each
worker also completed mkdir/rmdir and verified absence on tmpfs. This
qualifies independent client progress through the existing serialized path.
It does not imply simultaneous commands on the same physical queue.

## Interruption and resource accounting

| Scenario | Result | Disposition |
| --- | --- | --- |
| Close before submission | PASS | Child closed its writable description without submitting the planned data write. |
| SIGKILL while holding persistent description | PASS | At a gate before write, the killed child exited with 137 and reaped. The surviving parent read the original five bytes. |
| Delayed device write | PASS | QEMU suspended the actual write; the guest retained one request and one mapping user until the breakpoint was released. Cold readback passed. |
| Delayed device flush | PASS | QEMU suspended the actual flush with one live mapping user. Releasing the hold allowed a successful flush and cold readback. |
| Client killed during submitted write | PASS | Exact SIGKILL marker while the same request remained live; client reaped, cold file bytes were `after`. |
| Client killed during mkdir | PASS | SIGKILL before release of the live metadata write. FAT audit passed, the directory existed on cold reopen, and the neighbor file remained `prior`. Persistent FAT rmdir is unsupported. |
| Client killed during submitted flush | PASS | SIGKILL occurred while a real flush and its two descriptors were outstanding. Cold file bytes were `after`. |
| Host graceful power request with unretired flush | PASS (power request) | QMP accepted the power event while the same flush remained outstanding. The guest later settled and reached S5. The first VFS shutdown sample already had zero pending. |
| Shutdown with live descriptions | PARTIAL | A separate attempt reached shutdown with two refs and closed fixture admission. The fixture was retired before final VFS settlement or S5. |
| Cancellation after the device posts a used entry | NOT_RUN | Client result delivery was interrupted in the kill trials. Transport operations completed; no cancellation in the used-ring window was observed. |
| Timeout or uncertain outcome | NOT_RUN | No new uncertainty disposition is claimed. The earlier host-stopped fixtures are retired, with their media outcome unverified. |

The census reads the guest's ring indices and mapping state with matching
symbols and type layouts. To avoid draining a held block device via QMP
`stop`, it reads the active device while the QEMU backend is suspended.
`device_used_index == driver_used_index` at that boundary. The flush and
power repeats traversed both descriptors in the live chain and checked that
their addresses fell inside the reserved request page. The earlier write
capture derives three descriptors from the live request and its layout.
The native controller delivered SIGKILL only once the host saw the QEMU
suspension marker and sampled the queue. It used an isolated fixture gate.

| Storage resource, two-parent fixture | Initial | Two clients gated | Device held | Settled | Pre-S5 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Outstanding device requests | 0 | 0 | 1 | 0 | 0 |
| Mapping users | 0 | 0 | 1 | 0 | 0 |
| Live queue descriptors | 0 | 0 | 3 write / 2 flush | 0 | 0 from transport drain |
| Permanent queue + request pages | 10 | 10 | 10 | 10 | 10 |
| Permanent retained DMA bytes | 40,960 | 40,960 | 40,960 | 40,960 | 40,960 |
| Service open descriptions / refs | 0 / 0 | 2 / 2 | 2 / 2 (hold only); 1 / 1 → 0 / 0 (kill during flush) | 0 / 0 | 0 / 0 |
| Active storage leases | 2 at boot | Mount stayed active | Mount stayed active | 2 before shutdown | 0 |
| Broker endpoints / capability entries | 38 / 76 | 38 / 76 | 39 / 78 | 39 / 78 | Not sampled |
| Unretired device used entries | 0 | 0 | 0 before device progress | 0 | Transport idle |

Each parent reserves four contiguous queue pages and one request page,
including 256 nominal descriptor slots. An operation borrows these fixed
resources. No permanent allocation was reclaimed. In the flush/kill repeat,
the VFS description returned before DMA ownership released: one mapping
user, two descriptors and the flushing lease remained owned after client
termination. The two broker deltas coincide
with the explicitly opened second console tab; the tab persists at the
post-workload sample. Shared-region count stays four and the three additional
grant table counts stay zero. This is a broker table observation, not a
global ref census. The shutdown gate recorded both parents vacant, with no
retained data, mapping users, pending barrier or unresolved ownership.
Generic open descriptions, VFS background references outside the service
description pool, queued IPC and capability ref multiplicity, full PMM pin
census and software completion-record slots were not sampled. Device
used-ring occupancy is measured separately from those records.

The protected boot service-loss fixture reproduced a separate failure:
VFS was killed and reaped, stale native I/O was refused, and both leases
retired with zero pending blocks and mappings. The Helios control exited 74
on its post-withdrawal `openat` assertion, preventing the final fixture
attestation. The original serial and closed images are retained. This is
neither an ordinary release panic nor a qualified restart.

## Wise Owl and desktop

Wise Owl rendered twenty consecutive replies in one graphical session, then
closed through the desktop window path and reopened with a different PID.
The second cold boot rendered another reply. Both boots showed MemoryDB
Ready, the same identity fingerprint, both dependent endpoint registrations,
and matched offline ROOT/HEAD/LINEAGE bytes. The console's local replies
exercise Brain's graphical transport; they do not establish database CRUD
or persistent chat history. A separate repeat measured zero additional
recorded Brain runtime over 30.007 seconds after conversation and window
closure. Raw PNGs, OCR, and window detachment and process reap records are
indexed under `target/dma01a/owl-idle`.

All eight KVM boot/RAM/vCPU pairs reached 30, 60, 180 and 900 seconds from
Vortex readiness, then completed host graceful shutdown. At each sample
47,301 distinct user frames included 1,005 cross-address-space shared frames
(46,296 exclusive mapped frames). Those counts are a page-table census, not
PMM owner counts. Across the cells the PMM class scan showed 32,367 kernel
image frames, 4,096 kernel heap backing frames and 418 page tables; managed
physical memory varied from 320,327,680 to 1,934,508,032 bytes. The desktop
storage topology has one parent with 20,480 permanent DMA bytes. There is
no whole-system pin census or measured savings.

The JSON records per-service CPU and IPC generation deltas, and their closed
user CPU sum, for 0–30, 30–60, 60–180 and 180–900 seconds. CPU is task runtime
delta divided by host elapsed time, as a percentage of one core. This omits
unclosed CPU slices and time outside sampled userspace tasks. Audio ranged
from 0.162% to 2.314% across the windows, including discovery and warm-up;
Brain was 0% except one window at 0.00017% in the first matrix. The repeat
adds whole-guest busy runtime, timer interrupts and idle exits from per-core
telemetry, with the same wall-time normalization for CPU. Idle exits are
from all sources. Timer-induced task wakeups and allocations within the
kernel heap are unavailable. Concurrent host guest runs and brief QMP pauses
restrict absolute performance comparisons.

In the 180–900 s windows, whole-guest busy runtime was 9.73–10.15% of one
core at 1 vCPU and 23.19–24.12% at 4 vCPUs. Audio used 0.219–0.772% of one
core; Brain recorded no additional task runtime in those windows. The same
windows recorded 69,067–69,227 timer IRQs at 1 vCPU and 275,124–275,938
at 4 vCPUs. These are guest counters; they do not measure emulator CPU.

## SERVICE-MANAGER-03 readiness

| Gate | Ordinary non-storage services | Storage clients and owners |
| --- | --- | --- |
| Termination notification | The timezone manager confirmed exit before replacement. Unsolicited exit notification and race behavior still need tests. | App/client reap and the fault fixture's VFS reap were observed. Exact transfer of storage disposition to a supervisor remains unqualified. |
| Process cleanup | The old timezone PID reaped before the new spawn. Broker table counts returned to the same totals. | Client death during live I/O preserved transport ownership and settled. Global IPC and pin inventories remain incomplete. |
| Client recovery | Proceed on an explicit per-service readiness contract. | Cold reopen passed. Live recovery and a new generation while old work is pending are open. |
| Supervised restart | The manual timezone replacement registered and answered a native client. Independent development can proceed without enabling automatic restart. | Blocked until loss, quarantine, exact release, re-admission and durable reopen are proven together. |
| Dependency recovery | Cold ordering does not qualify live dependency repair or duplicate activation exclusion. | Both dependents activated on cold boot; live dependency loss and recovery remain blocked. |

The explicit timezone restart reproduced a manager reply carrying the old
PID even after the replacement spawned. The manager now takes success and
the returned PID from the replacement state. A separately built Alpha
reported PID 43 after PID 13 reaped, and the replacement registered and
answered the native `date` client. This changes the outcome of the existing
manual command, without changing policy. A live KVM/4-vCPU/512-MiB repeat on
that build also passed the eight-client workload, both shutdown paths, and
cold readback.

Reproduce with [the native client runner](../../tools/test_storage_dma_01a.py),
[the Wise Owl runner](../../tools/test_storage_dma_01a_wiseowl.py) and a fresh
evidence directory per attempt. Compile
[the native probe](../../tools/tests/storage-dma-01a.c) with
`cc -Wall -Wextra -Werror -Os -nostdlib -static -no-pie -fno-stack-protector
-Wl,--build-id=none tools/tests/storage-dma-01a.c -o target/DMA01A.ELF`.
The optional census needs the retained `repaired.sym` and `sm01-types.log`.
Use `--hold write_aio` or `--hold flush_to_disk` for delayed completion,
and `--interrupt` for a pre-submission close or client exit. Use
`--interrupt-pending write|directory|flush` for an exact live-operation
interruption, or add `--power-during-hold` to the flush case for the host
power event. The local desktop
sampler and raw attempts are under `target/dma01a`. Use
`python3 tools/storage_dma_01a_report.py` to regenerate the JSON summary.
The [restart check](../../tools/test_storage_dma_01a_restart.py) verifies the
returned PID and the native replacement lifecycle on its own disposable VM.
