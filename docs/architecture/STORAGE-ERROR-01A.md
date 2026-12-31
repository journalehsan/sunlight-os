# STORAGE-ERROR-01A · Explicit synchronization

**Storage-error BLOCKED.** The guest issued and checked fresh barriers on
all three clean paths. The injected error depends on a lower-level event
that QEMU can skip when no write has intervened. None of the three calls
received a new device error. The [original decision](STORAGE-ERROR-01.md)
stands at 10 of 14. Endurance remains conditional. MINIX v3 stays
experimental and opt-in. No production or installer changes.

[Results](STORAGE-ERROR-01A-results.json) ·
[Evidence hashes](storage-error-01a-evidence/SHA256SUMS) ·
[Historical checks](storage-error-01a-evidence/history.txt)

## Why the rule missed

There were no commits after 47c824ebe at entry. The difference from the
guest revision 1f6bd528c through that baseline consists of documentation,
hosted tests and offline analysis. All 194 prior receipts verified. We
reprocessed the eight installed generation 5 boots, including the complete
cold control. **Zero new installed boots**. Repeating the same rule with
identical code and no intervening write would repeat the control. No
external writes, substitute injector, new guest interface or cache changes.

1. [MINIX change and barrier](../../sunlight-fs/src/minix/writer.rs#L243)
   order each sector write before its own flush. The completed mutation
   leaves no deferred sector queue for the next operation. Even then,
   a writable volume's explicit and teardown paths call device flush.
2. [QEMU 11.2.0 bdrv_co_flush](https://github.com/qemu/qemu/blob/v11.2.0/block/io.c#L2844-L2955)
   samples the node's write generation and serializes flushes. In the
   generic path, after the OS stage, equality with the successfully
   flushed generation branches to child traversal **before** the
   flush-to-disk event. Success records the generation. Child processing
   can continue. This explains how a VirtIO command succeeds without a
   fresh disk-stage event at the watched node. No assertion about host
   physical commands or direct observation of QEMU's internal counters.
3. The [rule](storage-error-01-evidence/second-flush.conf) advances on
   that event and injects once on a subsequent eligible flush. Its index
   counts eligible events, not guest requests. The [scratch comparison](storage-error-01-evidence/flush-control.txt)
   returned 0 with an intervening read and 1 with a write.
   [Cold QMP](storage-error-01a-evidence/qmp.json) recorded one write
   already at the first sample, unchanged through release. Flush successes
   progressed 0 → 1 → 2 → 3 → 5 with zero failed flushes. The origin of
   that initial write is outside the sampled interval.
4. In [flush5](storage-error-01-evidence/flush5-serial.txt), WRITE 87
   completed data command 373. FLUSH 374 retired with DeviceStatus(1),
   unknown completion and uncertain durability. The exact ticket settled
   AmbiguousFlush, errno 5 reached publish and take, and raw -9 reached the
   client. The changed byte survived without an inode update. This is a
   required dirty write barrier. The later rejected sync encountered a fence.

The missing failure is a qualification limitation. No evidence of a lost
guest barrier, incorrect clean classification or production defect emerged.
Successful guest flushes are directly evidenced even where the backend
can satisfy them from earlier work.

## Contract on the copied writable MINIX path

Clean means prior submitted changes completed their barriers, with no
active mutation or fence. Dirty describes work **inside** a change.
The filesystem lock and single mutable volume serialize these operations.
There is no admitted healthy interval where an independent sync can take
over another call's half-submitted sector list.

| Operation | Clean after validation | Dirty or unresolved |
|---|---|---|
| FileSync 153 | Validate writable token and live handle. Require one Explicit volume barrier even on repeat. | Wait behind mutation. Each accepted chunk includes gap and allocation work as needed, data and inode save, with a barrier per sector. Then require Explicit. A fenced volume cannot certify a prefix. |
| DirSync 154 | Authorize path for write, resolve mount, stat directory, require Explicit. Lookup can need reads. | Serialize behind directory records, link counts, parent and child inodes and allocation changes. Require Explicit after successful mutation. Reject lookup or barrier error. |
| Volume sync | Internal Volume::sync uses Explicit for the entire volume. No separate global native sync on this path. | Same ordering for all purposes. No pending-sector drain hidden in sync. A failed writer remains failed. |
| Orderly unmount | Require zero mount handles and valid root, then Unmount, release flush and finish. Shutdown uses Shutdown instead of Unmount. | Busy while pinned. Prior admitted work must settle. Reject failed teardown or release and retain mount and exclusion. No successful detach on uncertainty. |

**State invariant.** During staging, reads can see staged sectors.
The writer takes the pending vector before propagating a staging error.
Before submission that change can be discarded. During submission the
vector is local, so a zero staged census alone cannot prove cleanliness.
Each successful purpose count advances only after flush. Failed writes,
unavailable device at a barrier and failed flushes latch failure and
notify the provider. No rollback or compensating replay. A
[short write](../../sunlight-fs/src/minix/writer.rs#L413) reports only
earlier complete chunks. An unlinked open inode has a separate final-close
obligation. Sync neither consumes its pin nor performs future reclamation.
Without a writer the volume barrier itself returns immediately. Access and
path checks still apply. Strict tmpfs sync is unsupported. Volatile finish
has different semantics. [FAT sync](../../sunlight-fat/src/fat.rs#L648)
has separate cache admission and barrier-only error handling. These
observations do not extend native fault coverage to FAT.

**File and directory receipts.** [Native dispatch](../../kernel/src/arch/x86_64/syscall.rs#L13866)
checks WRITE rights and resumes the descriptor owner's existing operation.
[Ring 3](../../services/vfs_server/src/open.rs#L788) validates the
description and rejects directory descriptors or missing write access.
[DIR_SYNC](../../services/vfs_server/src/directory.rs#L312) instead uses
namespace authorization. [VFS](../../sunlight-fs/src/vfs/minix.rs#L365)
checks the handle or directory type before the shared volume call.
A successful sync returns zero. Io becomes copied errno 5 with no payload,
native -9 Failed or Linux -5 on the strict service file path. Publication,
take and observed user return are separate. Close remains necessary.
File success does not validate any directory path or later rename.
Create, mkdir, regular-file hard link, unlink, rmdir and same-volume rename
can span multiple independently completed changes to sectors. Directory
hard links are refused. No cross-volume atomic rename, multi-sector
atomicity, guaranteed rollback or namespace crash consistency is implied.
Preserve Shell finish, close and publication checks.

**Transport and release.** [Native attachment](../../services/vfs_server/src/directory/attachment/native.rs#L134)
uses lease control 0x103. [Binding](../../kernel/src/vfs_n1j_test.rs#L971)
authenticates the lease. [DeviceLease](../../services/vfs_server/src/device_lease.rs#L571)
quiesces admission and refuses a flush ticket with pending data.
[Probe](../../kernel/src/vfs_n1i_test.rs#L124) requires drain,
[typed FLUSH](../../sunlight-virtio/src/blk.rs#L942), matching queue,
generation, used completion and successful status, VirtualBarrier through
the previous generation and exact ticket completion. A retired terminal
failure clears that ticket and fences AmbiguousFlush. A lost transport
cannot claim terminal retirement. Preserve custody until safe.
A read-only operation's recoverable terminal read error can leave Active.
Uncertain write or barrier requires restricted access and independent
recovery review even if bytes match. Neither proves corruption.

[Withdrawal](../../services/vfs_server/src/directory/attachment/native.rs#L870)
checks the epoch and local mount under the owner lock.
[unmount_inner](../../sunlight-fs/src/vfs.rs#L1773) refuses protected
mounts or open handles before teardown. Failure short-circuits removal.
After successful teardown, the [release closure](../../services/vfs_server/src/directory/attachment/native.rs#L244)
requires 0x106 to quiesce, flush and verify idle ownership, then 0x107 to
finish. Settlement error fences even after a successful teardown count.
Only success removes the mount. StorageCtl uses negative errno including
-5 for Io. A local cleanup, parent release and consistent disk are three
separate conclusions. The terminal failed-mount receipt correction and
FAT lookup Io precedence remain intact.

## Native evidence and limits

[Identity](storage-error-01a-evidence/identity.json) and
[stopped verification](storage-error-01a-evidence/system.txt) identify
private VM 80b9afec-d8ec-40e2-acd2-e2f656213e04, installation
1431a452-6a67-413b-bf3d-4af52f511d4c, generation 5, build
`270e6446f78eb878a0a0b1449ee425eb6df02a0a4f9e49c7ad527407f75afa62`.
Staged alpha-minix dirty flag preserved. Both staged payload digests
match the verified ESP and all eight archived running identities.
The guest is stopped. No current live identity claimed. Q35 BIOS TCG,
two CPUs, 4096 MiB, no network. QEMU 11.2.0 binary and system delta,
backings, base and guard hashes match historical receipts. 188 GiB free.
IDE directsync system, read-only guard, disposable VirtIO raw parent 3,
source 4 at 2048 for 16384 sectors. Effective test backend direct and
writeback enabled, no-flush false. BLK_SIZE and FLUSH without CONFIG_WCE
preserve the [negotiated behavior](STORAGE-CONTRACT-01.md).

[Cold join](storage-error-01a-evidence/cold.json) ·
[Numbered serial](storage-error-01-evidence/cold5-serial.txt) ·
[Failure replay](storage-error-01a-evidence/replay.txt)

| Generation 5 case | Observation and result | Health, persistence and settlement |
|---|---|---|
| cold5 mount and KEEP | FLUSH 246, verified 18 bytes on cold copy of read5 | Healthy, one lease, base bytes |
| Clean file requiring barrier | Epoch 1, request 92 op 26, queue 1 generation 496, lease 1 return, fs 0, publish 0, take, raw 0 | Healthy, unchanged, handle settled |
| Clean directory requiring barrier | Request 96 op 38, same epoch, queue and lease, generation 621, return, fs 0, publish 0, take, raw 0 | Healthy, unchanged namespace image, handle settled |
| Clean unmount requiring barriers | Generation 628 returned, Unmount count 0 → 1, settled and released lease 1, StorageCtl exit 0 | Vacant, unchanged, no recovery |
| Fresh FileSync failure | BLOCKED, no fresh failed receipt | Health, persistence and settlement unobserved |
| Fresh DirSync failure | BLOCKED, no fresh failed receipt | Same gap |
| Fresh unmount failure | BLOCKED at teardown and separate release flush | Same gap |
| Required write and mount failures | flush5 above and [mount5](storage-error-01-evidence/mount5-join.json) request 83, generation 246, errno 5, raw -5, zero repeated acquisitions | Fenced, review required even on byte-identical failed mount |
| Health and resources | PARTIAL for new cuts | Healthy control and prior fences measured below |

Both expected-error clients exited 1 because raw 0 contradicted their
expectation. The bounded offline [analyzer](../../tools/minix/settlement.py)
now accepts `--storage-control` with the original cold5 serial and
[cold5 version](storage-error-01-evidence/cold5-version.json). This mode
selects the 15-inode fixture and checks the ordered control separately
from the default 14-inode fixture and failure join. SC records successful
0x102/0x103 within 128 events. It excludes release 0x106. File attribution
uses serialized intervals, without a file ID in the device receipt.
Release success follows from settlement and release records, source and
the two-flush QMP delta. No individual release command generation inferred.
All seven prior failure joins reproduced exactly, including read recovery,
first data failure, 512/513 prefix, inode and bitmap cuts. No new fault credit.

## Settlement and integrity

* Cold inventory during client activity showed 117 owner descriptors,
  zero worker descriptors, service rows, references, stat/file slots,
  detached calls and pending closes. Zero descriptions at withdrawal.
  Heap bytes 193073 → 193234 → 193073 per open and sweep, 192058
  released. Four global handles, zero mount handles, inode pins, staged
  sectors and orphans. Late CLOSE errno 9 after sweep alone proves no
  final release. Controller pending blocks, mapping users, retained data
  and pending flush all zero, reserve 20480 bytes, no unresolved lease.
* [flush5](storage-error-01-evidence/flush5-serial.txt) returned to
  193073 with zero pins and staging. The retained 1015 bytes correspond
  to the excluded mount. Follow-up write and sync failed, unmount returned
  -5 and shutdown refused. Idle transport with 20480 reserved and a live
  unresolved lease is intentional. Failed preparation retained exclusion
  without installing a mount. No unexplained growth observed in these
  samples. No extrapolation to the missing cuts.
* Eight slots × 64 incarnations with two protected mounts give 384 per
  registry, 320 immediately installable while mounted, 383 after one
  release. Seven installations across eight historical boots. No new
  identities consumed or restored.
* Rechecked the stopped system with qemu-img check and vm_install layout,
  extract and verify_esp on temporary copies, including GPT, FAT -n,
  manifest and five files. [Media checks](storage-error-01a-evidence/media.txt)
  compared all eight raw hashes and partition slices with prior evidence,
  reran fsck.minix -fv and verified inode 2 size, zone 69, payload and
  bitmap digests. Each showed 15 used inodes and 83 zones. Healthy cold
  readback is historical. Six fenced media remain isolated for review.
  No repairs, writable reattachment, physical loss or crash credit.

## Hosted regression

[Commands, names and results](storage-error-01a-evidence/hosted.txt) ·
[Diagnostic tests](storage-error-01a-evidence/diagnostics.txt)

Offline x86_64-unknown-linux-gnu nightly 8954863c8. **895 Rust executions,
894 distinct reported test names**. Release storage_trace ran twice with
MINIX_RW=1 and trace 0/1. Shared harness code can overlap. FD 25,
copied candidate registration with MINIX 167, rw.sh FS/IPC/server
164/209/116 plus 3 ignored rerun, immutable/writable/heap 4/24/1,
block/compat-linux/FAT/VirtIO 78/34/31/37, trace 1/1. Linux read-only
interop and both fixture hashes passed. 659 injection points within
the writable suite. **24 Python tests** including two new control tests.

The [new hosted test](../../sunlight-fs/tests/minix_rw.rs#L1843)
checks completed directory, data and inode work, busy refusal, wrong type,
repeated clean syncs, then fresh file and directory flush faults independently.
It verifies no false count, persistent fence, pin settlement and unchanged
bytes. Existing teardown, lost lease, copied errors, failed orphan close,
shared descriptors, queue deadline, failed copyout, terminal refusal and
cleanup regressions passed. The preserved cold lifecycle census records
200 allocation failures, 200 queued releases and zero residual settlement
count. No repeat of the full final-close campaign.

## Original admission gates

| Gate | Decision | Scope |
|---|---|---|
| End-to-end error contract | PASS | Source and translation limits preserved |
| Native read-error propagation | PASS | read5 and recovery |
| Native write-error propagation | PASS | data5 |
| Partial operations | PASS | partial5 |
| Metadata failure classification | PASS | inode5 and create5 |
| Native synchronization-error propagation | BLOCKED | Fresh explicit and withdrawal errors missing |
| Native flush-error propagation | PASS | Required write and mount only |
| Filesystem health policy | PARTIAL | Explicit failure states unobserved |
| Failure containment | PASS | Prior exclusions preserved |
| Resource settlement | PARTIAL | Missing per-cut settlement |
| Final-close regression | PASS | Focused coverage preserved |
| Resource accounting regression | PASS | Explained retention |
| Focused final-candidate endurance | NOT_RUN | Mandatory focused gates incomplete |
| Independent integrity verification | PASS | Stopped checks and historical cold control |

**Final-close CLOSED. Resource accounting CLOSED 15/15. Storage contract
PASS** within its successful serialized scope. **Storage-error BLOCKED**
until approved deterministic failure of a required guest FLUSH even when
the backend generation is already satisfied, with separate file, directory,
teardown and release observations, application errors, health, settlement
and independent inspection. Then run ten healthy minutes on one matched
candidate with reads, writes, metadata, both syncs, descriptor turnover,
remounts and bounded resource and identity sampling. Keep recovery cases
separate.

**VFS-CANCEL-02 readiness BLOCKED** pending storage-error closure and
independent timing capability during device ownership, after completion
before filesystem return and after barrier before publication.
**Native cancellation BLOCKED** pending independent timing, owner loss
and endurance qualification. **MINIX-04 BLOCKED** pending these admissions,
VFS-AUTH-01 and MINIX-ADMISSION-01 including integrated 30-minute and
crash qualification. No installer or performance decision.
