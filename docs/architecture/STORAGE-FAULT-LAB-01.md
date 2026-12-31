# STORAGE-FAULT-LAB-01 · VirtIO block completion and failure qualification

**Audit PASS within the fixed legacy device scope. Storage-error BLOCKED at
10/14.** The guest checks a fresh command. The approved rule counts a
conditional event below the device. It cannot reliably fail the required
clean command. No confirmed production defect explains these results.
One hosted regression added. No driver, cache, barrier, filesystem, installer
or QEMU behavior changed. MINIX v3 remains experimental and opt-in.

[Results](STORAGE-FAULT-LAB-01-results.json) · [Checksums](storage-fault-lab-01-evidence/SHA256SUMS)
· [Source and environment fingerprints](storage-fault-lab-01-evidence/provenance.txt)

Entry HEAD e06c31db9 includes c1c744e32 (hosted explicit barriers),
f9be2dc92 (cold correlation) and e06c31db9 (decision), with no subsequent
changes at entry. The three historical manifests verified locally with
70, 194 and 9 entries respectively. Counts describe manifest entries.
[01A](STORAGE-ERROR-01A.md) and [01](STORAGE-ERROR-01.md) retain their
original outcomes. All installed observations below are historical.

## Ownership and command flow

~~~mermaid
flowchart TD
  A[Application] -->|153 or 154 or StorageCtl| K[Kernel rights and copied VFS IPC]
  K --> V[Ring 3 vfs_server descriptions and namespace]
  V --> F[Ring 3 MINIX volume and barrier purpose]
  F --> D[Ring 3 leased BlockDevice]
  D -->|180 with lease generation| L[Kernel binding and DeviceLease authority]
  L -->|ticket and exclusive Probe| B[Kernel VirtioBlk queue 0]
  B -->|DMA chain and notify| Q[QEMU virtio-blk]
  Q --> N[Block graph node and children]
  N -->|conditional disk stage| H[Host backing store]
  N -->|result and error policy| Q
  Q -->|status byte and used ring| B
  B -->|typed receipt| L
  L -->|control return| D
  D -->|Result| F
  F -->|health and result| V
  V -->|publish| K
  K -->|take and ABI return| A
~~~

* [PCI scan](../../sunlight-virtio/src/pci.rs#L301-L335) checks buses 0–7,
  slots 0–31, function zero, 1af4 and 1001 or 1042 with I/O BAR0.
  A matching ID alone cannot establish modern transport support.
  [Boot](../../kernel/src/main.rs#L2357-L2459) allocates four contiguous
  queue frames and one bounce frame, maps via HHDM and records probe
  failure on rejection. [Registration](../../kernel/src/main.rs#L2497-L2614)
  retains the controller and uses a read-only discovery adapter.
  [Read accounting](../../kernel/src/storage.rs#L89-L112) charges bytes
  only on success. No disk means no boot block attachment.
* [Coordinated reservation](../../kernel/src/persistent_boot_mount.rs#L134-L183)
  under vfs_c2j3a_candidate excludes the boot function, zero and aliased
  ports, registers parent and partitions and installs the discovered parent.
  Separate C2B and N1 fixtures in main.rs select other attachments.
  [The writable fixture](../../services/vfs_server/src/directory/attachment/native.rs#L233-L262)
  requires MINIX_RW, the test path, marker and fixed nonprotected extent.
  [Binding](../../kernel/src/vfs_n1j_test.rs#L918-L1012) routes authenticated
  data and barrier calls. The [lease state machine](../../services/vfs_server/src/device_lease.rs#L574-L617)
  is shared source used by kernel authority here. Ring 3 owns filesystem
  policy. Neither the boot adapter nor USB supplies a fallback.
* [VirtioBlk](../../sunlight-virtio/src/blk.rs) line numbers below refer
  to this file. Lines 119–265 validate aligned addresses, 32-bit PFN,
  bounded reset, twice-matching capacity halves within eight attempts,
  nonzero representable capacity, negotiated block size 512 and segment
  limit. A fitting power-of-two split queue must hold three descriptors.
  Zeroed descriptor and available regions precede the page-aligned used
  region. Queue PFN precedes DRIVER_OK. The init failure path does not
  demonstrate reclamation of allocated frames. The reserve census below
  concerns attached controllers only.
* Lines 481–702 validate range, write permission, feature, idle slot,
  running status 7 and unchanged used index before touching live buffers.
  A 16-byte header (type, zero, sector), optional 512-byte data at +16
  and writable status at +528 initialized to 0xff form one direct chain.
  IN allows device writes to data, OUT supplies a copy. FLUSH (942–944)
  has sector zero and no data. Head zero, fenced available index publication,
  then port notify. Exclusive synchronous polling has a 50,000,000 iteration
  budget (16 in tests). Staged write polling also requires the exact ID.
* Lines 735–915 order used reads and require one wrapping index step,
  correct head, unchanged chain, running device, valid status and matching
  owner before retirement. Legacy used length is diagnostic. The wire
  head carries no generation. A conforming device returning each chain
  once is assumed. The hosted reused-head fixture documents why a fully
  replayed completion cannot be authenticated by software generations.
  The pinned pages predate publication. Slot and mapping records are
  bookkeeping installed before return from exclusive submission, never
  proof of an IOMMU fence.

## Specification matrix

References use the retrieved OASIS master texts, identified by SHA-256
in provenance (blk.tex is device-types/blk/description.tex). Master is
moving and the revision API returned 403. Use the named sections and
source hashes for comparisons. B denotes [block §5.2](https://github.com/oasis-tcs/virtio-spec/blob/master/device-types/blk/description.tex),
C [common status, reset and initialization](https://github.com/oasis-tcs/virtio-spec/blob/master/content.tex),
P [PCI](https://github.com/oasis-tcs/virtio-spec/blob/master/transport-pci.tex)
and S [split rings](https://github.com/oasis-tcs/virtio-spec/blob/master/split-ring.tex).
PASS refers to the described contract only. Hosted names are searchable
in the [execution log](storage-fault-lab-01-evidence/hosted.txt).
Native case names refer to [generation 5 receipts](storage-error-01a-evidence/replay.txt)
or the separately identified [contract run](STORAGE-CONTRACT-01.md).

| Area | Requirement and implementation lines | Hosted | Native | Decision and boundary |
|---|---|---|---|---|
| Discovery and initialization | P 87–93, 807–889, 945–965, 1065–69 and C 521–589 prescribe reset, ACK, DRIVER, subset, setup, ready, omitting FEATURES_OK on legacy. 135–229 writes 0, observes zero, writes 3 then 7 | queue_allocation_bounds, reset observations, no init port emulation | contract live status 7 and successful I/O | PARTIAL. ACK and DRIVER combined, no separately observed ACK step. Init stops without recommended FAILED on geometry refusal. Legacy-only scan assumes BAR0, no capability walk or modern/transitional conformance claim |
| Features | C 530–539, B 37–42, 292–302, 897. Accept implemented subset, respect RO. 29–31, 166–201, 546–569 | legacy_flush_is_independent_of_configurable_writeback | contract offer and acceptance | PASS for mask and observed subset. Other device combinations lack native coverage |
| Queue ownership | S 151–153, 271–274, 473–478, 690–705. Readable first, bounded chain, ordered indices and consumption. 598–702, 757–915 | staged, stale, wrap, duplicate, t15–16 | retired commands and idle release | PASS serialized, no adversarial replay or concurrent queue claim |
| Read | B 555–563, 894–909, 1230–40. In range, 512 multiple, status controls copy. 507–548, 837–854 | t5, t6, observed_read | read5 failure and recovery | PASS fixed capacity. No partial DMA count inferred |
| Write | B 894–909, 993–995, 1017–46. Respect RO, sectors and volatility. 546–559, 598–639, 847–875 | t6–7, staged writes | data5, partial5, inode5, create5 | PASS single sector. No multi-sector atomicity |
| FLUSH | B 904–905, 1017–64. Send after completed write, sector zero, omit data. 615–625, 842–854, 942–944 | valid_completion_and_flush_provenance, t8–10 | cold5 success, flush5 and mount5 failure | PASS command semantics. Fresh explicit failure BLOCKED |
| Status | B 555–563 and 1230–40. Interpret 0/1/2, ignore legacy length. 774–875 | t5–6, t16, f21/f22, new UNSUPP test | 0 and 1 | PARTIAL native coverage. No status 2 or malformed result in these boots |
| Cache | B 292–302, 418–437. Assume writeback with FLUSH alone. 29–31, 166–174 | mask combinations | contract cache transition, cold5 effective flags | PASS observed mode. No guest WCE toggle |
| Unsupported | B 555–563, C 530–534. Distinguish device UNSUPP from local capability refusal. 555–568, 856–874 | t8 and new test | no forced UNSUPP | PASS typed classification hosted. No discard, FUA, zoned or multi-queue support claimed |
| Availability and reset | C 61–76, 245–263. Distrust reset-needed completions, observe zero. 328–390, 438–469, 735–755 | f9–22, timeouts and late completion | normal startup and retired errors only | PARTIAL. Native removal, withheld reset and lost DMA completion NOT_RUN |
| Configuration change | B 891–895, 989–991. Recheck capacity on notification, never exceed capacity. 175–201, 266–282 cache initial geometry | geometry checks only | fixed raw extent | PARTIAL. No live resize handler. A shrink could stale bounds. Dynamic resize outside supported environment |

The combined status write records both completed steps on this legacy
driver. It does not show the intermediate state prescribed for transitional
drivers. Treat this as a portability limitation. No observed initialization
failure, missed command or incorrect completion follows from the trace.
No broader transport certification or speculative initialization change.

## Cache, backend and completion boundary

[Contract live QMP](storage-contract-01-evidence/final-live.json) shows
BLK_SIZE, FLUSH and CONFIG_WCE among the offers. The low-word mask 0x262
accepts offered SIZE_MAX, RO, BLK_SIZE and FLUSH only. Here the guest
accepted 0x240. Bit 11 is absent from acceptance. The driver neither reads
nor sets the optional writeback field. Guest mode is inferred from negotiation.
[QEMU v11.2.0 feature and status handling](https://github.com/qemu/qemu/blob/v11.2.0/hw/block/virtio-blk.c#L1397-L1458)
can offer bit 9 (WCE) even with initial writethrough and selects its
negotiated value at DRIVER_OK without CONFIG_WCE. [Cold5](storage-error-01-evidence/cold5-live.json)
independently shows the same guest subset, direct=true, writeback=true,
no-flush=false for test versus writeback=false on IDE system. Direct I/O
does not disable virtual writeback. Without negotiated FLUSH the driver
refuses this barrier and the writable Probe requires support. Absence of
an offer alone cannot guarantee stable writes (B 1056–1064).

The installed QEMU 11.2.0 executable hash matches the
[archived system check](storage-error-01a-evidence/system.txt). References
below count physical lines in the downloaded tag files including blank
lines. Rendered search line counts differ (01A cites 2844 for the same
bdrv_co_flush entry). This is source review, without a reproducible build
comparison against distribution patches.

1. [MINIX writer 243–282](../../sunlight-fs/src/minix/writer.rs#L243-L282)
   takes staged sectors and checks a barrier after each write. Serialized
   healthy explicit sync still requests a fresh volume barrier. No pending
   dirty interval is handed to the next caller.
2. [Probe 124–155](../../kernel/src/vfs_n1i_test.rs#L124-L155) takes an
   exact flush ticket after quiescence, requires drain and submits FLUSH.
   [QEMU dispatch 1008–09](https://github.com/qemu/qemu/blob/v11.2.0/hw/block/virtio-blk.c#L1008-L1009)
   calls [virtio_blk_handle_flush 371–385](https://github.com/qemu/qemu/blob/v11.2.0/hw/block/virtio-blk.c#L371-L385)
   which submits buffered writes before blk_aio_flush.
3. [block/io.c 2053](https://github.com/qemu/qemu/blob/v11.2.0/block/io.c#L2053)
   advances write generation. [bdrv_co_flush 3046–3163](https://github.com/qemu/qemu/blob/v11.2.0/block/io.c#L3046-L3163)
   samples per node, serializes active flushes and permits a driver-specific
   implementation. On the generic path after the OS stage, no-flush policy
   or equality with the successfully flushed generation jumps to children
   before BLKDBG_FLUSH_TO_DISK (3095–99). Eligible children can still
   flush. Success records the sampled generation at 3157. Equality can
   satisfy the same obligation without new disk work.
4. [QEMU completion 67–157](https://github.com/qemu/qemu/blob/v11.2.0/hw/block/virtio-blk.c#L67-L157)
   routes errors by policy. REPORT completes IOERR, STOP retains for retry,
   IGNORE can fall through to OK. The guest sees the resulting status,
   not every backend error. QEMU stores status before pushing used and
   notifying. No policy change. B 1038–46 requires stable writes committed
   by successful covering flush on persistent backing. It prescribes no
   event count. Virtual success supplies no independent physical proof.
5. The [existing rule](storage-error-01-evidence/second-flush.conf) counts
   eligible disk events. [Scratch controls](storage-error-01-evidence/flush-control.txt)
   distinguish intervening read (exit 0) and write (1).
   [Cold QMP](storage-error-01a-evidence/qmp.json) recorded one write at
   every sample, successful flushes 0/1/2/3/5 and zero failed flushes.
   Internal generations were not sampled. This explains the observation
   without assuming a QEMU defect or treating QMP counts as command IDs.

## From terminal result to application

[Receipt construction](../../sunlight-virtio/src/blk.rs#L393-L433) retains
device, request, operation, range, amount, source and durability.
[Legacy conversion](../../sunlight-block/src/contract.rs#L269-L291)
prioritizes uncertain durability. Boolean adapters discard detail.
[Probe](../../kernel/src/vfs_n1i_test.rs#L45-L155) also checks identity,
queue, next generation, operation, LBA, retirement, mapping users and drain.

| Observation | Typed result and ownership | Consequence |
|---|---|---|
| Valid 0 | Completed, exact 512 or zero for FLUSH, retired | Read copies, write remains NotEstablished, flush establishes VirtualBarrier through generation minus one. Complete exact lease ticket once |
| Valid 1 | Failed, unknown amount, retired | Read credit returned with Io and possible continued use. Write and flush remain uncertain, preserve first uncertainty and fence AmbiguousIo or AmbiguousFlush |
| Valid 2 | Unsupported, submitted, unknown amount, retired | Legacy read Unsupported. Mutation maps to Uncertain. Probe conservatively treats terminal failures like 1 |
| Local refusal | No submitted command, rejected or unsupported with exact zero | Missing FLUSH support leaves ring untouched. Rejected reasons narrow to OutOfRange in legacy bridge. Preserve typed reason |
| Pending or invalid | Pending poll gives no result. Deadline, wrong head, jump, descriptor change, absent status or bad running state cannot certify completion | Quarantine. Timeout requests cancellation, retains slot and mapping. Later Unavailable with uncertain durability cannot succeed. No assumed terminal ticket settlement |

[Terminal reset](../../sunlight-virtio/src/blk.rs#L328-L391) closes
admission, writes zero once and observes at most 64 reads. Zero, unexpected
status including removal, and exhausted budget are distinct retained states.
Even verified reset neither releases frames nor resolves media uncertainty.
No automatic retry. A retired device error can leave transport idle and
the parent excluded simultaneously.

[Ring 3 Device](../../services/vfs_server/src/directory/attachment/native.rs#L52-L149)
checks extent and lease. Nonzero sector or flush control narrows to
BlockError::Io. This loses the distinction between refusal and submission,
never authorizing safe replay. MINIX fences uncertain writes and barriers,
advances purpose counts only after success and exposes at most earlier
complete chunks. [File](../../services/vfs_server/src/open.rs#L788) and
[directory](../../services/vfs_server/src/directory.rs#L312) validation
precede [volume sync](../../sunlight-fs/src/vfs/minix.rs#L365-L377).
[Copied publication and take](../../kernel/src/ipc/vfs_registration/file.rs)
are separate from [FileSync](../../kernel/src/arch/x86_64/syscall.rs#L13866)
return. Io means errno 5, no failed payload, [native Failed -9 or Linux
-5](../../kernel/src/arch/x86_64/syscall.rs#L8522-L8543). StorageCtl uses
-5 for Io. Generic Failed cannot identify a device status. Keep the
[earlier FAT lookup precedence and failed-mount terminal IPC fixes](STORAGE-ERROR-01.md#confirmed-correction).
No lost failure or false success confirmed on this path.

## Qualification capabilities

| Existing facility | Observable guarantee | Boundary and approval | Can establish fresh native failure? |
|---|---|---|---|
| VirtIO ownership_tests and sunlight-block contract/quiesce | Synthetic used entries, sentinel, retirement, deadlines, mapping users, reset and amount | Offline hosted only, cfg(test), no PCI device | No |
| [rw.sh](../../tools/minix/rw.sh), MINIX BlockDevice fixtures, FAT and service lease tests | Sector faults, purpose counts, pins, lost lease, fences and heap | Hosted disposable outputs and pinned fixtures. Linux reader checks interop only | No |
| FD, registration, compat-linux, IPC and release trace tests | Ownership, terminal replies, errno, trace admission and saturation | Offline harness, no live application return | No |
| [Serial trace](../../ipc/src/vfs_rpc/storage_trace.rs) and [settlement analyzer](../../tools/minix/settlement.py) | Epoch/request joins, successful 0x102/103, typed failures, settlement and client results | Existing archived records read-only. New collection requires isolated authorized build with both flags. 128-event limit, serialized attribution, no individual 0x106 success generation | Only correlate existing observations |
| QMP features, cache and block stats | Effective mode, counts and failed operation classes | Archived snapshots. No per-request cause or internal generation proof | No |
| Existing approved QEMU blkdebug rules | Eligible sector failures and dirty disk-stage flush errors | Only previously authorized isolated disposable scenarios. No new rule, altered environment or equivalent attempt authorized here | No guaranteed event on clean command |
| [Accounting](VFS-ACCOUNTING-01-addendum.md), controller census, VFS heap and lifecycle receipts | Live references, copied slots, pins, mappings, exclusions, ticket drain | Hosted samples or authorized installed observations at matched phases. No inferred settlement for absent cases | Only after a real cut |
| [Stopped media](storage-error-01a-evidence/media.txt), qemu-img check, ESP verification, raw/partition hashes, fsck.minix and independent Linux readback | Container, layout, allocation, payload and namespace comparison | Historical evidence only for installed media. Require approved stopped read-only inspection, no repair or writable reattachment | Cannot identify command failure or physical durability |

[Generation 5 identity](storage-error-01a-evidence/identity.json) records
VM 80b9afec-d8ec-40e2-acd2-e2f656213e04, installation
1431a452-6a67-413b-bf3d-4af52f511d4c, dirty alpha-minix revision
1f6bd528c, both payload hashes and eight matching boots. Preserved stopped.
No live identity, deployment preflight or new installed run claimed.
The protected VMs and all incident media were left untouched.

## What remains unobserved

[Cold join](storage-error-01a-evidence/cold.json) covers epoch 1, queue 1,
lease 1. Each row below requires a separate authorized observation on a
healthy writable volume. No current approved facility supplies it.
Hosted test names below refer to [minix_rw](../../sunlight-fs/tests/minix_rw.rs#L1748-L1900).

| Gate | Required guarantee and source | Hosted evidence | Historical native evidence and missing observation |
|---|---|---|---|
| FileSync BLOCKED | 153, writable description, Explicit error with no count advance | explicit_barriers_after_synchronous_write | Request 92 generation 496 raw 0. Need fresh failed FLUSH, errno 5 publication/take and raw -9, then handle settlement |
| DirSync BLOCKED | 154, authorized directory, Explicit error independent of file | Same test, independent fixture and wrong-type rejection | Request 96 generation 621 raw 0. Need fresh failed barrier after successful lookup, errno 5 and raw -9 |
| Unmount teardown BLOCKED | [unmount_inner](../../sunlight-fs/src/vfs.rs#L1774-L1818) requires idle mount, valid root, successful Unmount before release | failed_directory_and_teardown_barriers_retain_the_mount | Generation 628, count 0 to 1. Need failed teardown, no increment or release, retained mount and StorageCtl -5 |
| Unmount release BLOCKED | After successful teardown require 0x106 barrier before 0x107 finish | lost_lease_after_barrier_fences_without_replaying_settlement plus whole_device_flush_drains_and_ambiguity_fences cover separate layers | Successful settlement, Vacant and two-flush delta. Need attributable failed release FLUSH, no finish or detach, retained exclusion and -5 |
| Health PARTIAL | Writer fence and lease AmbiguousFlush on retired failed barrier. Distinguish uncertain persistence from proven corruption | Barrier and lease tests above | Earlier fences only. For each missing case observe restricted follow-up, exclusion and independent stopped integrity |
| Settlement PARTIAL | Exact ticket once, idle mappings after retirement, retained custody on loss | repeated_lifecycles_reclaim_all_operation_and_flush_credits and heap tests | Require per-case descriptor, pin, staged data, copied receipt, heap, controller and retained lease census |
| Ten minutes NOT_RUN | Healthy final candidate after mandatory prerequisite gates, authorization and identity checks | No substitute | No new workload. Require reads, writes, metadata, both syncs, descriptor turnover, remounts, bounded resources and independent checks |

Preserve read5 recovery, data5 failure, partial5 512/513, inode5,
create5 bitmap, flush5 required write and mount5 writable preparation.
[flush5](storage-error-01-evidence/flush5-serial.txt) failed FLUSH 374
after WRITE 373 with status 1. A later fenced sync cannot qualify a new
failure. [mount5](storage-error-01-evidence/mount5-join.json) failed
generation 246 with terminal -5. No rerun or additional native credit.

[Accounting baseline](VFS-ACCOUNTING-01-addendum.md) and cold samples
retain 192,058 released and 193,073 mounted VFS heap bytes, a 1,015-byte
mount difference. Four queue pages plus one request page reserve 20,480
bytes per attached controller. Idle samples have zero outstanding requests,
mapping users, retained data, pending flush tickets and inode pins.
Lease exclusion after uncertainty is intentional. No new native delta
measured. Historical 2,075 bytes remain separate.

## Hosted checks and decisions

[Commands and test names](storage-fault-lab-01-evidence/hosted.txt)
and [diagnostics](storage-fault-lab-01-evidence/diagnostics.txt) record
offline x86_64-unknown-linux-gnu nightly 8954863c8. **896 Rust passes,
895 distinct names**, including all 894 prior names. FD 25, registration
167, FS/IPC/server 164/209/116 plus 3 ignored then explicitly run,
immutable/writable/heap 4/24/1, block/compat-linux/FAT/VirtIO 78/34/31/38,
release storage_trace 1 each with MINIX_RW=1 and trace 0 and 1.
The repeated name is image_prefix_and_saturated_cost. Suite summaries
cover interleaved fixture output. 659 injection points, unchanged fixture
hashes, Linux read-only interop and 24 Python diagnostics passed.
[New test](../../sunlight-virtio/src/blk.rs#L1314) exercises submitted
status 2 for all three commands, unchanged read output, retirement and
legacy uncertainty precedence. No production correction required.

| Decision | Status | Scope |
|---|---|---|
| VirtIO implementation audit | PASS | Fixed legacy subset reviewed with partial coverage above |
| Qualification infrastructure assessment | PASS | Missing capability identified, native attempts stopped |
| [Final-close](VFS-LIFECYCLE-01B.md) | PASS | CLOSED, historical |
| [Resource accounting](VFS-ACCOUNTING-01-addendum.md) | PASS | CLOSED 15/15, supplements [original](VFS-ACCOUNTING-01.md) |
| [Storage contract](STORAGE-CONTRACT-01.md) | PASS | 14/14 serialized scope |
| [Storage-error](STORAGE-ERROR-01A.md#original-admission-gates) | BLOCKED | 10/14, four remaining gate decisions unchanged |
| VFS-CANCEL-02 readiness | BLOCKED | Design only, requires storage-error and independent timing |
| [Native cancellation](VFS-CANCEL-01A.md) | BLOCKED | [01](VFS-CANCEL-01.md) and 01A lack all required timing, owner loss and endurance evidence |
| MINIX-04 | BLOCKED | Also requires VFS-AUTH-01, MINIX-ADMISSION-01 including integrated 30 minutes and separate crash qualification |

## Requirements for separately approved work

Require deterministic attribution of a failed guest barrier even when
the backend generation is satisfied, separately for all four cuts. No
implementation or authorization follows from this report. Keep independent
cancellation timing during device ownership, after completion before
filesystem return and after barrier before publication as separate evidence.

For VirtIO, future AHCI and NVMe record capabilities, cache semantics,
device and queue incarnation, request identity, submission, terminal
status, exact or unknown progress and covered writes. Separate rejection,
unsupported, recoverable I/O, ambiguous mutation, transport loss and
reset. Track buffer custody, mapping, callback, lease and ticket release
independently. MINIX v3, ext2 and later ext-family drivers and SunFS must
each declare barrier purpose, health transitions, allowed operations after
failure and recovery requirements. Join command, filesystem, publication,
take and client evidence without conflating them.

Require separate approval, isolated disposable media and immutable originals.
Before deployment verify VM and installation identities, generation, payload
and image hashes, disk roles, available space, filesystem and host integrity,
emulator version, backend policy and negotiated mode against matched
receipts. Revalidate running identity and configuration before credit.
Retain commands, bounded traces, before/after inventories, independent
offline format and payload checks, cold verification where safe and hashed
results. Missing attribution remains BLOCKED.
