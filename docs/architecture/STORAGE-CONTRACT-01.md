# STORAGE-CONTRACT-01 · Storage completion and cache semantics

[Explicit synchronization follow-up](STORAGE-ERROR-01A.md) distinguishes
guest FLUSH completion from the conditional QEMU disk-stage event.

**PASS for successful ordinary operations on the installed MINIX v3 VirtIO fixture.**
QEMU selects writeback at DRIVER_OK because the legacy guest accepts
FLUSH without CONFIG_WCE. The explicit virtual barrier is required.
Native cancellation and MINIX-04 remain blocked.

[Results](STORAGE-CONTRACT-01-results.json) · [Receipts](storage-contract-01-evidence/SHA256SUMS)

## Scope and lineage

The audit starts at 831ca131d, the final VFS-CANCEL-01A report. No intervening
changes. [Rechecked inventories](storage-contract-01-evidence/history.txt) cover
[MINIX-03B](MINIX-03B.md) staged writes and CLOSE retention,
[01](VFS-LIFECYCLE-01.md) release credit, [01A](VFS-LIFECYCLE-01A.md)
retry and quarantine, [01B](VFS-LIFECYCLE-01B.md) terminal withdrawal
and allocation-independent teardown, [accounting](VFS-ACCOUNTING-01.md)
and [closure](VFS-ACCOUNTING-01-addendum.md), [224](VFS-CANCEL-01.md)
and [243](VFS-CANCEL-01A.md). Those detached receipts establish neither
device timing nor the last barrier at retirement. No interruption trials here.
MINIX remains experimental. Installer defaults and mount policy are unchanged.

## Canonical path

The diagram follows a service FD on an Alpha writable VirtIO mount. Source
names below identify the implementation even where the file still says test.

```mermaid
flowchart TD
  A[Native application and sunlight-libc] -->|FD or path| K[Kernel syscall and descriptor authority]
  K -->|park and publish| C[Copied file channel]
  C -->|authenticated NEXT| V[Ring 3 VFS dispatcher]
  V --> O[Open description or namespace policy]
  O --> M[Mount and filesystem driver]
  M --> R[tmpfs memory]
  M --> P[MINIX staged sectors or FAT32 MountIo]
  P --> D[Ring 3 attachment Device]
  D -->|180 lease and bounds| L[Kernel device lease]
  L -->|ticket| B[VirtioBlk legacy queue]
  B -->|descriptor and notify| Q[QEMU virtio-blk]
  Q --> H[BlockBackend and raw file]
  H --> F[Host filesystem and storage]
  Q -->|used ring and status| B
  B -->|typed result| L
  L -->|completed ticket or error| D
  D -->|BlockDevice result| P
  V -->|authenticated REPLY| C
  C -->|live continuation or detached drain| K
```

* [libc](../../sunlight-libc/src/lib.rs) supplies write, file_sync, dir_sync
  and file_finish. [sys_write_with_nonblocking and sync_service_file](../../kernel/src/arch/x86_64/syscall.rs)
  check the descriptor and service authority, including WRITE rights for
  SYNC. Retry of a parked operation uses its continuation. Directory operations
  instead carry namespace, directory generation and path receipt.
* [publish_file, next_file_at, reply_file, take_file_at](../../kernel/src/ipc/vfs_registration/file.rs)
  own copied buffers, waiters and terminal slots. **Accepted** means publication
  and parking under the scheduler lock. Successful NEXT copyout delivers work.
  Dispatch alone cannot prove handler execution. **Reply published** requires
  a validated result, including errno. A failed slot may also be marked replied.
  **Caller completed** requires consumption and return to the application.
  Taking the live slot proves kernel consumption only. An exited caller may
  have no continuation. Its detached mutation still owes settlement.
* [dispatch_file and file_request](../../services/vfs_server/src/runtime.rs)
  verify registration and decode requests. [Open descriptions](../../services/vfs_server/src/open.rs)
  serialize offset, access and owner checks. [Vfs](../../sunlight-fs/src/vfs.rs)
  resolves the mount incarnation and local handle. **Filesystem completed**
  means the selected backend returned its defined result, possibly an error.
  The service converts errors to reply errno before the kernel maps them to
  the native or Linux convention.
* [Device](../../services/vfs_server/src/directory/attachment/native.rs)
  translates local sectors and invokes 180 with lease generation. The
  [kernel binding](../../kernel/src/vfs_n1j_test.rs) checks the authenticated
  service image, current extent, operation and lease. 0x101/102/103 select
  read, write and flush. USB has a separate path. A lease is neither a file
  token nor a controller request.
* [Probe](../../kernel/src/vfs_n1i_test.rs) obtains a ticket and retains
  controller custody. **Submitted** means handed to the named next layer.
  At [VirtioBlk](../../sunlight-virtio/src/blk.rs) this is descriptor publication
  to queue zero and notification. **Device completed** means the device
  returned a used entry and status. The driver validates index, head and
  status, treating legacy used length as diagnostic. Queue incarnation and
  command generation are driver identities, never a generation echoed by
  the device. [verify](../../kernel/src/vfs_n1h_test.rs) checks exact typed
  success, device, next generation, retired mapping and drain. Successful
  WRITE has NotEstablished durability. FLUSH has VirtualBarrier through the
  previous command generation, which may itself be a read or a flush.
* **Authority completed** means complete_live or complete_flush accepted the
  matching ticket. A device error with proven retirement can relinquish
  ownership. An uncertain transfer stays fenced with its credit and DMA.
  A nonzero control result becomes a block error. Failed mutations may
  already have changed sectors. **Synchronization completed** requires
  all ordered work and the last required barrier to succeed at the filesystem.
  **Resources settled** additionally requires each responsible owner to drop
  its obligations. Reply, readback, controller idle and teardown answer
  different questions.

## Operation contract

| Operation | Ordering, success point and failure |
|---|---|
| Ordinary persistent write | Return the accepted byte count only after backend work. [MINIX change](../../sunlight-fs/src/minix/writer.rs) reads the newest staged sector, holds up to 64 pending sectors, discards unsubmitted staging on error, then writes in staged order with a barrier after **each** sector. A failed write or barrier fences the writer. No transaction rollback after submission. |
| Metadata | Bitmap, initialization, inode, indirect pointer, directory and data sectors use that same ordered loop. Purpose counters advance after successful flush. Orphan reclamation overlaps those categories. Metadata changes can span many barriers. No journal or atomic crash guarantee. |
| Native FileSync 153 | Writable non-directory description required. [MINIX sync_file](../../sunlight-fs/src/vfs/minix.rs) validates handle and calls volume.sync, whose Explicit barrier must succeed before Ok. [FAT32 sync](../../sunlight-fat/src/fat.rs) checks admission, flushes the inner device and latches failures according to barrier_only_failure. Unsupported and I/O errors propagate. |
| Linux fsync and fdatasync | [Both translate](../../compat-linux/src/lib.rs) to SHIM_FSYNC then 1068 and the same strict service path. No data-only optimization. No separate Linux native qualification here. |
| DirSync 154 | Resolve and check the directory. MINIX uses Explicit on the same volume. FAT32 validates directory and flushes writable media. A successful file flush alone does not establish a separate directory publication receipt. |
| FileFinish 199 and volatile storage | SYNC_ALLOW_VOLATILE uses finish_file. Persistent backends still sync. [tmpfs](../../sunlight-fs/src/tmpfs.rs) validates a handle for finish, rejects strict file and directory sync as Unsupported after validation. No physical barrier. Read-only MINIX without a writer and FAT read-only file/root checks can succeed without issuing flush. |
| Volume and mount | No separate global sync syscall identified on this path. Persistent file and directory barriers flush the device scope, potentially covering earlier unrelated work. Writable MINIX admission requires the Mount barrier. A failed probe cannot establish writable admission. Do not extrapolate this requirement to all FAT mounts. |
| Unmount and orderly shutdown | Reject busy mounts. MINIX sync_teardown uses Unmount or Shutdown, then settles the lease. A failed barrier retains the mount. Failed settlement fences it. [Attachment synchronization](../../sunlight-fs/src/vfs/attachment.rs) rejects unclean FAT work and syncs writable root before withdrawal. VirtIO 0x106 includes a further release flush, then 0x107 finishes. Inspect teardown counters and controller pre-S5 census separately. |
| Final CLOSE | Kernel drops the local descriptor and retains a release obligation. Ring 3 consumes the handle, including last-link reclamation where necessary. A failed cleanup may fence the mount. Retry only the acknowledgement. Persistent refusal withdraws the image and retains recovery exclusion. No universal CLOSE flush. [cp and mv](../../sunlight-utils/src/main.rs) retain finish and close checks and rename failure safeguards. |

## Cache ownership

| Owner and lifetime | Policy and synchronization | Error, evidence and limit |
|---|---|---|
| Application, until drained or abandoned | Flush application buffers before calling the ABI. Direct FDs in the workload. | Count short writes and check return codes. Device sync cannot cover unsent bytes. |
| Kernel channel and Ring 3 VFS, request through reply or retirement, handles through final close | Copied bytes, descriptions, namespace receipts, mount and inode pins. Synchronous backend calls. | Admission may fail. Check exact replies, detached slots and independent censuses. A retained descriptor has no durability meaning. |
| Filesystem, operation and mount | MINIX staging and writer health, FAT allocation hints, FSInfo and chain cursors, tmpfs objects until removal or teardown. Ordered writes and explicit barriers as above. | Purpose counters, fencing and offline allocation checks. No proof of crash atomicity. |
| Lease and driver, ticket and attachment | Serialized command, retained data and DMA. Queue plus bounce reserve 20,480 bytes per observed controller. Drain before flush. | Typed outcomes, mapping users and pending flags. Timeout can retain custody. |
| Virtual device, reset to renegotiation | Guest assumes writeback with FLUSH and no negotiated CONFIG_WCE. Flush orders covered commands. | Status and QMP features. A completed write can remain volatile. |
| QEMU, backend and image lifetime | File protocol, raw test extent and distinct qcow2 system mapping/metadata. Direct I/O request and flush policy are independent. | QMP cache flags and statistics, stopped image checks. Raw test results cannot qualify qcow2 allocation under interruption. |
| Host filesystem, dirty data and metadata until writeout | Host controls caching, allocation and synchronization. Direct I/O requests page-cache bypass for applicable I/O. | Host errors may surface during write or flush. No measurement of every host cache or physical transfer. |
| Physical controller and medium, hardware dependent | Firmware and volatile caches beneath the host flush boundary. | No independent power-cut, flush propagation or power-loss protection measurement. |

## Negotiation and the two cache settings

[OASIS block device specification](https://github.com/oasis-tcs/virtio-spec/blob/master/device-types/blk/description.tex)
§5.2, feature bits, configuration layout and device initialization, together
with legacy PCI §4.1.4 and initialization §3.1, distinguish FLUSH (bit 9)
from CONFIG_WCE (11). Without negotiated bit 11, a driver accepting bit 9
should assume writeback. It can submit T_FLUSH. It cannot rely on permission
to access or set the writeback field. With bit 11 negotiated the field
controls mode, 0 through and 1 back. Neither a visible field nor offered
features alone select behavior.

[Legacy driver](../../sunlight-virtio/src/blk.rs) writes status 0, waits
for zero, writes ACKNOWLEDGE | DRIVER (3), reads 32-bit device features at
offset 0, writes offered & 0x262 at 4 (SIZE_MAX, RO, BLK_SIZE, FLUSH).
Legacy PCI has no modern FEATURES_OK handshake. It checks stable nonzero
capacity at 0x14, supported sector size and segment limit where selected,
installs queue zero, then sets DRIVER_OK (7). No CONFIG_WCE selection,
configuration store, cache interrupt handler or post-init mode switch here.
A terminal reset closes admission and polls for acknowledgement. It does
not certify an uncertain write. Unsupported flush cannot qualify this
writable binding. Only the feature mask expression was extracted for tests.

[QEMU invocation](https://www.qemu.org/docs/master/system/invocation.html)
defines cache=directsync as the initial write-cache default off, direct on
and no-flush off. Ordinary [vm.py](../../tools/vm.py) omits this override
for the system and raw state disks, leaving QEMU's writeback default.
The isolated launch sets it explicitly on all three disks. QMP query-block
reports current BlockBackend writeback policy, distinct from file protocol
direct and no-flush. Flush suppression is off. This does not measure a host
fsync for every guest flush or establish what volatile controller caches do.

[QEMU 11.2.0 virtio-blk.c](https://github.com/qemu/qemu/blob/v11.2.0/hw/block/virtio-blk.c)
provides the mechanism. Realize saves original_wce, reset restores it.
virtio_blk_get_features can advertise bit 9 (historical WCE spelling)
even with the cache initially off when CONFIG_WCE and its compatibility
option are enabled. virtio_blk_set_status returns early until DRIVER_OK.
Then, absent negotiated CONFIG_WCE, it calls blk_set_enable_write_cache
with the **negotiated bit 9**. This changes the backend write completion
policy without any SunlightOS write to device configuration. The IDE
system disk has no such VirtIO transition. The correct interpretation
is writeback plus explicit flush after negotiation. No cache correction,
flush removal or change to normal launches is warranted.

## Observation contract

[storage_trace](../../ipc/src/vfs_rpc/storage_trace.rs) is compiled into
the two images only as an active observer with both SUNLIGHT_STORAGE_TRACE=1
and SUNLIGHT_MINIX_RW=1. It adds no syscall, frame field or user control.
Use only an isolated trusted serial and one uninterrupted authenticated
registration. Within that boot use epoch and request ID, with caller
PID and incarnation at admission. This is diagnostic provenance, never
delegation authority. The ordinary channel validates the full identity.

The synchronous owner samples a counter after authenticated decode and
again at result encoding. Each successful non-USB Device write or flush
advances it once on return. Independently, the serialized kernel advances
its counter after successful 0x102/103, following submission, device
retirement and lease completion. It emits the verified command generation
and queue incarnation. Reads cause legitimate generation gaps. Release
0x106 is deliberately outside this sequence. The nth return must match
the nth success by lease and operation. This is a structural join across
a serialized call boundary, **not** a file ID on the device wire. It
does not timestamp submission, the interval before authority completion
or the instant of handler entry.

[settlement.py --storage](../../tools/minix/settlement.py) checks payload
markers, single registration, active parent 3/source 4, monotone generations,
matching returns, disjoint ranges (before, after], exact publication and
consumption, and the [accounting census](VFS-ACCOUNTING-01.md). For
a MINIX WRITE require one or more ordered write/flush pairs. SYNC and
DIR_SYNC require exactly one flush and a successful service result. The
workload calls strict file_sync, since the wire op alone also admits
file_finish. A successful flush covers the preceding command generation
and can cover earlier independent writes. Only the triggering request
gets credit. Exclude unrelated events and requests crossing saturation.
No joins across restarts, parallel dispatchers, USB, missing or overlapping
events. The receipts describe successful operations only. Failed device
observations still require independent qualification.

Limits are 128 successful commands per image, one saturating machine word
per counter, 256 stack bytes plus length for service text, no event heap or
retained payload, channel logging restricted to WRITE/SYNC/DIR_SYNC with
IDs through 1024. The last sample is excluded from range credit. Serial
output itself may perturb scheduling. No new waits, retries or I/O to the
filesystem from the observer. No cancellation timing credit.

## Hosted qualification and cost

[Hosted results](storage-contract-01-evidence/hosted.txt) on x86_64-unknown-linux-gnu,
rustc nightly 8954863c8, offline. Baseline 708 Rust and 10 Python passed.
With changes, 890 Rust suite passes plus the same release integration test
once per trace setting, **892 passes across configurations**. Python
unittest discovery in tools/minix passed 17. The checker initially accepted
a missing filesystem record for an otherwise successful sampled request.
The negative test caught it. The checker now refuses unattributed successful
publications in the sampled lease. No storage behavior changed.

| Invocation or suite | Passes |
|---|---:|
| tools/tests/fd-description manifest | 25 |
| tools/test_vfs_registration_host.py, copied candidate and memory disk | 167 |
| tools/minix/rw.sh with verified MINIX_FIXTURES, FS / IPC / VFS / separately ignored server | 163 / 209 / 116 / 3 |
| Same script, immutable / writable / heap, followed by Linux interop | 4 / 22 / 1 |
| Cargo lib tests, sunlight-block / sunlight-fat / sunlight-virtio / sunlight-compat-linux | 78 / 31 / 37 / 34 |
| sunlight-ipc --test storage_trace --release, MINIX_RW on, trace off / on | 1 / 1 |

The hosted suites cover FAT, tmpfs, MINIX, held descriptions, stale epochs,
cleanup failures, fencing, acknowledgement refusal, queue and flush outcomes
and the legacy mask. These are separate from native timings and failure tests.
[Overhead](storage-contract-01-evidence/overhead.txt) on the first guest
was 1,441 lines and 33,671 bytes of new diagnostics in 1,469,407 bytes of
serial. The bounded offline storage join took 94 ms wall time once.
One million release-host iterations of two position samples and one saturated
completion took 0.887 ms disabled and 2.521 ms enabled. This measures the
post-limit counter path including loop overhead. It excludes serial cost,
guest scheduling and device latency. No guest latency improvement claimed.

## Installed candidate

[Host and media](storage-contract-01-evidence/before.txt) ·
[Build](storage-contract-01-evidence/build.txt) ·
[Staged](storage-contract-01-evidence/staged.json) ·
[Running](storage-contract-01-evidence/main-version.json) ·
[Launch](storage-contract-01-evidence/launch.txt)

QEMU 11.2.0, Q35 BIOS, max TCG ×2, 4096 MiB, no network, IDE qcow2,
read-only guard and fixed raw test volume. Host Btrfs, 189 GiB free.
VM a42b197b-c114-4145-bff8-a9fdb7bfb884, installation
1431a452-6a67-413b-bf3d-4af52f511d4c, generation 3, profile alpha-minix.
Guest source through 80fbe5371, build ID
7496a6155154ae7bb68ede046c05811b4cbf6db86b261a494aba7b69375c7168.
Build started with edits in progress. Both changed embedded binaries were
built after their source edits. Staging records dirty=true. Installed ESP
hashes and kernel boot markers identify the tested payload more precisely
than a revision alone.

Used the stopped accounting installation as read-only backing for an
isolated qcow2 delta in .vfs-lifecycle-01.storage-contract. No second
installed disk or reinstall. Private raw copies retain the GPT identities.
The [stopped baseline](storage-contract-01-evidence/initial.txt) verified
the installation and MINIX before deployment. Both running locks held for
deployment and boots. The ordinary dev.sh deploy path requires standalone
media. Applied the existing vm_install.deploy implementation to the private
delta after checking its absolute backing path. Kept the standard managed
disk checks unchanged. No daily-use, VMware or historical image writes.

Built with offline tools/alpha-release.sh target/sc/staging, artifacts only,
SUNLIGHT_MINIX_RW, SUNLIGHT_VFS_LIFECYCLE_TEST and SUNLIGHT_STORAGE_TRACE
all 1. SUNLIGHT_DEV_HOME was the default fstab, blank line and
`PARTUUID=87F4AE80-8AA5-4F51-894F-8EA307C48902 /mnt/minix-test minix3 rw,noauto,user-data=0`.
Used tools/minix/stage.py with explicit installation and revision. Verified
dev.sh version expected = installed = running each time and checked boot
source, network isolation, device order, read-only flags and extent.
Only parent 3 source 4 starting at 2048 for 16384 sectors is credited.

## Cache observations

| Point and authority | Test disk result |
|---|---|
| [Paused launch](storage-contract-01-evidence/main-paused.json) | No selected features, writeback false. FLUSH and CONFIG_WCE both offered. |
| [Firmware interval](storage-contract-01-evidence/cold-firmware.json) with [empty kernel serial](storage-contract-01-evidence/cold-firmware-context.txt) | DRIVER_OK already set with no selected features, writeback false. The firmware interval already accounts for 137 reads and one write. Do not assign those to the filesystem. |
| [Status trace](storage-contract-01-evidence/main-status.txt) | Repeated reset, 3 and 7 transitions. Device labels are local ordinals, not file or lease IDs. No isolated QMP sample between kernel feature write and DRIVER_OK. The exact transition follows from QEMU source. |
| [Initialized](storage-contract-01-evidence/main-live.json) | DRIVER_OK, FLUSH and BLK_SIZE selected (0x240), CONFIG_WCE absent. Writeback true. QMP host features are the device model's list, not a literal legacy register dump. |
| [Mounted](storage-contract-01-evidence/main-mounted.json), [paired work](storage-contract-01-evidence/main-active.json), [after sync](storage-contract-01-evidence/main-synced.json), [before shutdown](storage-contract-01-evidence/main-end.json) | Both VirtIO devices writeback true, IDE false. Direct true and no-flush false throughout. Active sample spans mixed writes and syncs. No instantaneous cache read inside a specific command. |

The evidence distinguishes the firmware's first initialization from the
kernel's renegotiation. No forced WCE controls, unsafe settings or repeated
failed preflight. The installed binary and observed feature/status changes
agree with QEMU's documented implementation. No production defect confirmed.

## First native workload

[Numbered serial](storage-contract-01-evidence/main-serial.txt) ·
[Correlations](storage-contract-01-evidence/main-join.json) ·
[CLOSE](storage-contract-01-evidence/main-releases.json) ·
[Resources](storage-contract-01-evidence/main-resources.json)

On the installed TTY, inventory, mount, check, then
`storagectl minix 4 contract`. Two independent names and descriptions,
one spawned peer, 500 iterations each. Each wrote four bytes, called strict
file_sync and checked the bytes after seek. Each performed 100 chmod and
102 directory syncs including creation and deletion. Both exited successfully.
This establishes overlapping workloads, without claiming 500 simultaneous
device operations. The serialized device never needs to hold two commands.

* First 128 matched device/return pairs gave 53 sector writes and 75 flushes.
  17 complete WRITE ranges (40 sector writes and their barriers), 16 file
  SYNC and six DIR_SYNC requests passed all joins. OPEN and chmod effects
  and the last truncated range receive no individual credit.
* In epoch 1 caller 46/95, WRITE 97 spans ordinals 20–29, command 632
  through flush 641. SYNC 99 was admitted at line 14686. Queue 1 command
  642 covers through 641, confirmed after complete_flush at 14688.
  Lease 1 returned at 14689, service success at 14690, publication at
  14691 and take at 14692. Another caller's WRITE had already been
  admitted. Adjacency of admissions would have given the wrong join.
* Mounted to post-work QMP deltas were 32,940 reads, 2,224 writes and
  3,428 flushes. Each staged write has one barrier plus 1,204 explicit
  syncs. The initial check is in the read interval. Before S5 cumulative
  counters were 358,744 / 2,261 / 3,765 including boot and release work.
  No reported failed read, write or flush. The final mounted shutdown
  follows that snapshot.
* The existing release client passed 1,000 ordinary closes, 200 pairs,
  800 allocation denials, 200 compensations and 50 child exits. The 100
  cycle client exercised the existing fixed remount batch. All 101 releases
  including mounted S5 returned 193,073 → 192,058 bytes with four global
  handles. Owner FDs reached 121 during overlapping work and 120 during
  release children. All 100 detach censuses had 117 owner and zero worker
  FDs, rows, refs, stat/file slots, detached work or owed closes. Six saw
  one unrelated or unattributed IPC call. No mount handles, inode refs,
  orphan debt or staging remained. Controller pre-S5 showed no active lease,
  pending blocks, flush, retained data or mapping users. Fixed reserve
  remained 20,480 bytes.
* Nine-bit IDs, eight slots, 64 non-reusable incarnations each, two protected
  slots. 384 initial installations minus 101 leaves 283. Occupied slots
  temporarily hide their remaining capacity. Detach never refunds an ID.
  Each fresh boot creates its own registry.

[Stopped inspection](storage-contract-01-evidence/main.txt) and
[cold inspection](storage-contract-01-evidence/cold.txt) passed. The
[cold TTY](storage-contract-01-evidence/cold-serial.txt) reopened KEEP,
five UTF-8 names and ref. One clean detach left 383 installations. The
extracted MINIX partition was byte-identical across this cold boot.

## Focused endurance

[Host samples](storage-contract-01-evidence/endurance.jsonl) ·
[Joined results](storage-contract-01-evidence/endurance-join.json) ·
[Serial](storage-contract-01-evidence/endurance-serial.txt) ·
[Inspection](storage-contract-01-evidence/endurance.txt)

After the focused gates and cold inspection, repeated contract on a fresh
boot of the same installed generation. Every fourth successful pair,
enumerate devices, detach, remount and check KEEP. Sample QMP before the
first batch, after every batch and after each remount group. The interval
includes TTY input, checks and remounts. The host also built the ordinary
Alpha profile at low priority during this run. No throughput comparison.

| Host uptime interval | 608.99 s, 54 samples |
|---|---:|
| Completed pairs / remounts | 43 / 10 |
| Four-byte writes / checked readbacks | 43,000 / 43,000 |
| File / directory sync | 43,000 / 8,772 |
| chmod | 8,600 |
| Device reads / writes / flushes, deltas | 1,414,253 / 95,632 / 147,434 |
| Failed read / write / flush counters | 0 / 0 / 0 |

All samples retained direct=true, writeback=true, no-flush=false.
[Checker](../../tools/minix/settlement.py) with --storage --samples
reconciled each QMP delta, both writer completions, peer exits and each
mount's barrier array. Each batch adds 2,224 sector barriers plus 1,204
explicit flushes. Each remount adds three (unmount, lease release, mount).
The last shutdown and release occur after the QMP interval. The prefix
again joined 17 writes, 16 file and six directory syncs. No request-level
credit for the remaining totals. 33,746 diagnostic bytes. Ten ordinary
detaches at 117 FDs, no worker FDs or outstanding file ownership, all
11 releases at 192,058 bytes, 373 installations left. The same 20,480-byte
reserve, no unsettled controller work at S5. This run gives no cancellation
or 30-minute admission credit.

[Ordinary build](storage-contract-01-evidence/disabled.txt) was an offline
Alpha artifacts-only build without qualification variables. No trace
record strings or contractpeer in the stripped kernel, embedded VFS or
storagectl. Hosted tests also exercised the disabled counter path. No
ordinary installation update or uninstrumented native latency comparison.

## Orderly persistence and independent integrity

The paired workload removes its names. To test a **new persistent file**,
preserved the stopped endurance raw disk and used the writable test copy
for a [separate boot](storage-contract-01-evidence/copy-serial.txt).
TTY cp copied keep.txt to receipt, mv renamed receipt to proof, and cat
reopened proof. All returned zero. WRITE 94 returned 18. FileFinish 97
used op 26 and command 585, before the rename. Its flush cannot by itself
certify the later namespace change. The MINIX teardown observed the
Unmount counter advance from zero to one and the release flush settled.
Readback at the next boot and offline inspection test orderly persistence.

[Copy inspection](storage-contract-01-evidence/copy.txt) ·
[Cold serial](storage-contract-01-evidence/final-serial.txt) ·
[Final inspection](storage-contract-01-evidence/final.txt).
The new [contract mode](../../tools/minix/verify.c) requires an independent
regular inode, one link, exact payload, and absence of the old name in
addition to native3b checks. It [rejected the pre-copy partition](storage-contract-01-evidence/no-copy.txt).
Inode 15, zone 82, 18 bytes, SHA-256
`3f60d63706fce5f82c424f9f8b173cd31c8cd2b8a6c8d65e105e2b024cabcc80`.
The original is inode 2, zone 69. The extra file changes the expected
allocation from 14/14 to 15/15 inodes/data zones. Use --copy-resources
only for the latter. Original settlement expectations remain unchanged.

While stopped, qemu-img check on the delta, vm_install.layout and verify_esp
including fsck.fat -n and five file digests, sfdisk --verify on raw GPT,
fsck.minix -fls on the extracted partition, then tools/minix/verify.sh
read-only in Linux. Checked all nine baseline inode sizes, first zones
and SHA-256 values against VFS-CANCEL-01A. No indirect zones or allocated
zero-link inodes. No repair. The full local serial and extracted partitions
remain under target/sc. The committed excerpts keep line numbers and omit
DMA addresses and cat output. QMP status trace pointers are replaced with
boot-local ordinals. The SHA256SUMS inventory covers the evidence directory
except itself.

[Preservation checks](storage-contract-01-evidence/preservation.txt)
matched the original installation, guard and test hashes. All five cold
starts used the same staged, installed and running generation. Both the
first workload and the later copy retained byte-identical extracted
partitions across their respective cold checks. Copy and final each used
one installation, leaving 383. The isolated VM is stopped. Preserve its
read-only backing dependency along with the delta.

## Qualification matrix

| Mandatory gate | Status | Evidence boundary |
|---|---|---|
| End-to-end architecture | PASS | Source path and owner diagram |
| Synchronization contract | PASS | Strict file and directory calls, staged sectors and teardown on writable MINIX, hosted shared paths |
| VirtIO feature negotiation | PASS | Legacy mask tests, host model and guest selection |
| Guest-visible writeback | PASS | Firmware, reset and initialization observations plus DRIVER_OK implementation |
| QEMU backend | PASS | QMP on all five boots, independent flags and counters |
| Cache ownership | PASS | Layer matrix above |
| Device completion | PASS | Matched successful synchronous WRITE and FLUSH commands only |
| Synchronization completion | PASS | Typed virtual barrier and authority success through filesystem result |
| Request correlation | PASS | Bounded serialized prefix only, no individual attribution from aggregate totals |
| Diagnostic overhead | PASS | Fixed state, measured serial and host cost, disabled build |
| Accounting regression | PASS | 115 releases across five boots, stable heap and retained reserve |
| Final-close regression | PASS | Release receipts, denial cohort and hosted fencing and withdrawal tests |
| Focused endurance | PASS | 608.99 seconds host elapsed, 54 reconciled observations |
| Independent integrity | PASS | Non-repairing stopped checks and cold persistence |

The between-register cache observation, exact submission instant, failure
injection and abrupt loss were NOT_RUN. They receive no qualification credit.
The scoped success decision does not extend to an arbitrary host, physical
power loss, native FAT writes, parallel dispatchers or cancellation timing.

## Downstream decisions

* **Final-close CLOSED. Resource accounting CLOSED, 15/15.** No confirmed regression.
* **Storage contract PASS** within the matrix boundary. **STORAGE-ERROR-01
  READY** to start with the verified success baseline, isolated disposable
  media and identified flush policy. Before awarding failure credit it needs
  trusted deterministic write and flush faults, keyed failed-command and
  authority receipts, caller errno, fence and ownership outcomes, then
  independent inspection. The success counter intentionally omits failures.
* **Native cancellation BLOCKED.** VFS-CANCEL-02 needs independent issuer
  retirement while a command is outstanding, after device completion before
  filesystem completion, and after the last barrier before publication.
  It also needs terminal error, owner loss and cancellation endurance evidence.
* VFS-AUTH-01 owns cross-user descriptor delegation, revocation and identity
  authorization. VFS-MOUNT-ID-01 owns long-running incarnation capacity.
* MINIX-ADMISSION-01 owns the integrated 30-minute gate after independent
  prerequisites. **MINIX-04 BLOCKED** pending these admission, authorization,
  cancellation and error gates. Abrupt loss and crash consistency belong
  there. MINIX-05 owns later performance and barrier optimization after
  independent ordering and crash evidence.
