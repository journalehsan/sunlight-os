# STORAGE-ERROR-01 · Storage errors and containment

**BLOCKED.** MINIX v3 remains experimental and opt-in. The installer, cache
policy, legacy feature mask, barriers, capability checks and mount identities
are unchanged. [Results](STORAGE-ERROR-01-results.json) and
[receipt hashes](storage-error-01-evidence/SHA256SUMS).

## Scope and vocabulary

The checkout started at c49be4e78 with no intervening commits. All 70
[previous receipts](storage-error-01-evidence/history.txt) checked out.
[STORAGE-CONTRACT-01](STORAGE-CONTRACT-01.md) covers successful serialized
operations. [VFS-LIFECYCLE-01](VFS-LIFECYCLE-01.md) includes 200 terminal
read errors at LBA 2186, unchanged 18-byte destinations and a released
lease. Its device-to-reply write and sync trials were hosted. The
[final-close decision](VFS-LIFECYCLE-01B.md) and
[accounting closure](VFS-ACCOUNTING-01-addendum.md) stand independently.

A **rejection** precedes admission at the named boundary. A **failure**
means the requested operation did not succeed. **Partial completion** can
mean a reported prefix or effects on media that the caller cannot count.
An **uncertain persistent outcome** means the complete on-media result
cannot be established at return. A **synchronization failure** leaves
the required barrier unproved even if every byte reads back. A **fence**
prevents further unsafe mutation. **Recovery required** means isolate
the medium for independent inspection before any decision to reuse it.
**Settled** always names an owner and obligation. A retired DMA mapping
says nothing about integrity, and an error does not imply rollback.

## Canonical propagation matrix

Read from the bottom up for admission and top down for completion.
Each link identifies the live implementation on the Alpha copied path.

| Layer and owner | Completion, error and effects | Ownership and evidence |
|---|---|---|
| QEMU raw backend and legacy PCI | Backend EIO reported by the virtual device. Writeback with FLUSH and no negotiated CONFIG_WCE. The failed sector may have effects. | QMP failed operation counts corroborate a command class only. No physical durability credit. |
| [VirtioBlk](../../sunlight-virtio/src/blk.rs) | Used ring and status 0 complete a command. Status 1 fails, 2 reports Unsupported. Read copies only on success. A failed transfer has no reliable byte count. Failed write or flush retains uncertain durability. Only successful FLUSH establishes VirtualBarrier through the prior generation. | Controller owns descriptors and DMA. Terminal status can retire a mapping while first_uncertain retains media uncertainty. Invalid queue or timeout cannot use terminal settlement. |
| [Probe](../../kernel/src/vfs_n1i_test.rs) and [lease binding](../../kernel/src/vfs_n1j_test.rs) | Check device, op, LBA, queue, next generation, retirement, users and drain. fail_live returns a read credit and leaves Active, or fences AmbiguousIo on write. complete_flush clears the exact ticket and fences AmbiguousFlush. The applied flag is no proof of rollback. | [DeviceLease](../../services/vfs_server/src/device_lease.rs) retains unresolved work after transport loss. A retired failure can release its credit while excluding a parent. VFS-BLOCK records typed status. SE settled samples post-transition counters. |
| [Ring 3 attachment](../../services/vfs_server/src/directory/attachment/native.rs) | Local range error is OutOfRange. Read-only writes and flushes reject as Unsupported. Nonzero 180 sector/control returns collapse to BlockError::Io. Block operations have no positive partial byte result. | Lease generation and extent select the parent. A preflight rejection and a submitted error cannot be distinguished by Io alone. Success prefix counters advance only after a successful return. |
| [MINIX writer](../../sunlight-fs/src/minix/writer.rs) and [handle adapter](../../sunlight-fs/src/vfs/minix.rs) | Pre-submit failure drops staging. change writes each pending sector then checks its barrier. A failed write or barrier fences with Io. Earlier changes may be complete. | Ring 3 owns staging, allocations, orphan cleanup and mount health. Purpose counters only cover successful barriers. Census before withdrawal includes pins and staging. |
| [FAT](../../sunlight-fat/src/fat.rs) and [VFS](../../sunlight-fs/src/vfs.rs) | MountIo latches read errors locally because a cache miss can evict dirty data. Uncertain mutations notify the provider. A known barrier-only failure can permit a later explicit sync. A latched lookup error takes precedence over absence. | FatFs also poisons uncertain mutations. [Withdrawal](../../sunlight-fs/src/vfs/attachment.rs) rejects unclean writable state. No native FAT fault claim. |
| [Descriptions](../../services/vfs_server/src/open.rs) and [dispatcher](../../services/vfs_server/src/runtime.rs) | Checked cursor advances only by the returned count. Positional reads leave it unchanged. Failure replies carry errno, zero count and no payload. A positive short write can coexist with a fence. | Ring 3 consumes the handle on final release. A failed orphan cleanup may fence. Reply refusal retries acknowledgement only. |
| [Copied IPC](../../kernel/src/ipc/vfs_registration/file.rs) | Authenticated admission, NEXT, validated publication and live take are separate. A missing caller cannot turn a detached mutation into a rejection. | Kernel retains copied bytes, waiter, release credit and terminal slot through consumption or detached drain. No replay on resumed syscall. |
| [Syscalls](../../kernel/src/arch/x86_64/syscall.rs) and [libc](../../sunlight-libc/src/sys.rs) | service_errno_raw translates errno. Native check_io_count bounds byte results. Linux returns negative errno. No user copy of failed read payload. | Application checks count, explicit synchronization and close. A take alone does not establish application return. Probe checks raw results and reports no file data. |

### Visible outcomes and limits

| Operation | Contract |
|---|---|
| READ and positional read | EOF returns zero. A short successful read publishes only its bytes. MINIX sector error aborts the request even after filling an internal prefix. No cursor change or exposed scratch bytes. A terminal read with no uncertain mutation permits further MINIX use. |
| WRITE and append | Native copied call caps input at 4096. MINIX splits at 512-byte boundaries. A failure before the first complete change returns errno. After progress only the completed prefix counts, including inode save and barriers. A failed later sector can still have changed. Check the count before advancing. Never replay a non-idempotent request automatically. |
| Create, mkdir, link, rename, delete, chmod, allocation, truncate | Reject invalid or unauthorized work before submission. No partial namespace success code. Bitmap, initialization, pointer, inode and directory writes can span multiple barriers. Failed submission can leave a subset visible. Isolate a fenced mount even when names look correct. |
| FileSync 153, FileFinish 199, DirSync 154 | Validate writable description or directory, then require persistent volume sync. No global sync syscall on this path. Linux fsync and fdatasync share strict service synchronization. tmpfs rejects strict synchronization as Unsupported and validates volatile finish without a device command. Read-only backends may have no barrier obligation. |
| Unmount and shutdown | Busy mounts reject. MINIX checks teardown barrier before settlement, then release flush 0x106 and finish 0x107. Failed teardown retains the mount. A failed release cannot justify reuse. StorageCtl has its own negative status convention. |
| CLOSE | Descriptor removal, last reference release and cleanup acknowledgement are separate. Ordinary close supplies no generic durability guarantee. A failed final orphan operation consumes its pin and fences. Persistent receipt refusal withdraws the image and retains parent exclusion. Exit has no live error recipient. |

| Meaning | Reply errno | Native signed raw and libc | Linux |
|---|---:|---|---:|
| I/O | 5 | -9 Failed | -5 |
| Missing | 2 | -3 NoEntry | -2 |
| Bad descriptor | 9 | -5 BadFd | -9 |
| Allocation memory | 12 | -13 NoMemory | -12 |
| Permission | 13 | -4 Access | -13 |
| Busy | 16 | -15 Busy | -16 |
| Already exists | 17 | -16 Exists | -17 |
| No space | 28 | -12 NoSpace | -28 |
| Read-only | 30 | -19 ReadOnly | -30 |
| Unsupported filesystem operation | 95 | -17 Unsupported | -95 |

The native Failed variant also represents generic failure. Retain the raw
result. A device status 2 **after submission** remains distinct in the
typed receipt but loses specificity through the lease control return.
It does not prove a safe pre-submit refusal. Unknown service errors fall
back to I/O. FAT optional lookups can still lose non-device parse detail.
These limits preclude inferring a specific hardware cause from errno.
The ordinary Alpha path uses Ring 3. Hosted memory devices, USB provider
quarantine and the legacy fallback path are separate evidence domains.

### Confirmed correction

[Before](storage-error-01-evidence/fat-before.txt), the first failed FAT
directory sector during stat yielded NotFound. The optional lookup returned
None for both failed and absent entries. The VFS now checks existing mount
health immediately after lookup, including checks before create and mkdir,
and propagates rename destination lookup failures other than absence.
No new state or retry. A memory-backed FAT fixture fails the first read
after a genuine miss and checks stat, open, directory sync, listing,
exclusive create and mkdir independently. Each returns Io with zero
mutation calls and no provider quarantine. The existing read latch remains.
This changes error reporting before mutation, with no new persistent writes
or change to MINIX, CLOSE, cache, Shell finish/close/publication checks or
installer policy. FAT guarded cross-volume publication remains separate.

### Confirmed mount reply defect

On [generation 4](storage-error-01-evidence/g4/mount-serial.txt) a terminal
mount FLUSH failed once. The service reported Filesystem(Io). The same
mount invocation produced **492 rejected lease acquisition attempts**
before StorageCtl returned -5. No second accepted device operation is
established. The [reply validator](../../kernel/src/vfs_n1j_test.rs)
required Vacant on the error path, while a terminal ambiguous flush
correctly retained a fenced active lease. Thus the original error could
not pass validation. Repeated acquisition refusals are directly observed.
The generation 4 trace lacks PREPARE_STORAGE IDs to attribute each refusal
to a specific dispatch.

Commit 1f6bd528c accepts an error receipt on this path only for EIO with
no returned lease generation, the exact caller, registration, reservation,
current media and extent, the matching active lease, no ready, received,
settled or committed preparation, the ambiguous flush fence and idle
VirtIO transport with no outstanding credits, data or flush. The ordinary
candidate validates again on consumption, dropping the reservation.
Physical exclusion and the unresolved lease survive. No error grants a
publish cookie. Vacant and successful preparation paths are preserved.
The kernel owns receipt and lease validation. Filesystem policy stays in
Ring 3. No retry or recovery write was added.

[Generation 5](storage-error-01-evidence/mount5-serial.txt) shows a single
PREPARE_STORAGE admission, request 83, a failed command, authority
settlement, Filesystem(Io), errno 5 publication and take, user-visible
-5 and empty inventory. Zero repeated acquisitions. Both service and
kernel must agree on shutdown. The kernel refused settlement even after
the service reported no mounted work. The native regression and
[negative join tests](../../tools/minix/test_settlement.py) cover this
specific terminal state. No lost-transport admission or general relaxation.

## Qualification method

The [before record](storage-error-01-evidence/before.txt) and
[system check](storage-error-01-evidence/system-before.txt) identify the
private Q35 BIOS TCG guest, 4096 MiB, two CPUs, no network, QEMU 11.2.0,
189 GiB free. VM 80b9afec-d8ec-40e2-acd2-e2f656213e04, installation
1431a452-6a67-413b-bf3d-4af52f511d4c. The running daily VM
e44cea13-571a-4ca5-99f5-d9b683f4869f was excluded. No VMware access,
reinstall or historical image write. The single new qcow2 delta in
`.vfs-lifecycle-01.storage-error/dev` depends on the stopped storage-contract
delta and accounting base, opened as read-only backing with all running
locks held. Keep this chain and sibling private media. The dev.sh standalone
deployment path excludes overlays. As in the previous gate, checked backing
paths, used tools/minix/stage.py and vm_install.deploy on the isolated
delta, verified GPT, ESP manifest, FAT -n and five files. No live ISO.

Built offline with tools/alpha-release.sh target/se/staging, artifacts only.
SUNLIGHT_MINIX_RW, SUNLIGHT_STORAGE_TRACE and SUNLIGHT_VFS_LIFECYCLE_TEST
were 1. SUNLIGHT_DEV_HOME selected the default fstab plus the prior
noauto MINIX entry for PARTUUID 87F4AE80-8AA5-4F51-894F-8EA307C48902.
[Staged identity](storage-error-01-evidence/staged.json) records dirty
as set by the qualification stager. Guest source 1f6bd528c. Generation 5
build ID 270e6446f78eb878a0a0b1449ee425eb6df02a0a4f9e49c7ad527407f75afa62.
Each version receipt compares actual staged hashes to installation and
live boot markers. Generation 4 is diagnostic history only. Its initial
login preceded session readiness and was shut down without a test.
The first write rule there fired on a preparatory read. That client
failed its expected fence check because a later write and sync were
allowed. This is no write-failure credit. Subsequent rules explicitly
filter write I/O. An earlier sandbox socket bind refusal started no guest.

[Launch template](storage-error-01-evidence/launch.txt) uses directsync
on the IDE system disk, read-only VirtIO guard and disposable raw test
disk behind QEMU blkdebug. Separate copies start byte-identical to base.
QMP confirms direct=true, no-flush=false and writeback=true on the live
test backend. The guest accepts BLK_SIZE and FLUSH, without CONFIG_WCE.
No cache changes. The observer does not infer a new failure from a
successful write, QMP aggregate or an earlier boot.

On the installed TTY, inventory devices and mount source 4 at
`/mnt/minix-test`. Confirm parent 3, start 2048 and length 16384, then
run `storagectl minix 4 MODE` once. The modes used for file-channel
faults are listed below including repeated errwrite targets. Check
`storagectl unmount 9223372041149743107` using the observed ID, inventory
and request orderly shutdown. When shutdown refuses, confirm the exact
QMP UUID, test path and idle controller, then terminate only this disposable
guest with QMP quit. This is containment, not a clean release. Never
reattach uncertain images writable. Preserve originals for read-only
inspection and use new known-good disposable media for subsequent tests.
There is no online unfence, automatic retry, transparent restart or repair.

### Evidence boundaries

[settlement.py](../../tools/minix/settlement.py) --storage-error takes
one private serial log and matching version JSON. It bounds input to
8 MiB and 100,000 lines. Existing SC successful completions remain
capped at 128. New post-failure snapshots have a separate 128 limit.
Copied diagnostics stop after ID 1024. The pre-existing VFS-BLOCK
failure print is per failure. These runs bound injection to one per boot.
No diagnostic syscall or fault capability was made available to clients.

The join verifies a single authenticated epoch and lease, matching
retired request identity, device result, authority counters, dispatch
interval, reply, take and client result. Device-to-file attribution
depends on one serialized dispatcher and one client invocation. There is
no file ID in the device status. A generation is assigned by the driver.
The storage preparation path uses its own dispatcher and negative errno.
Numbered extracts preserve original line references. No credentials,
file bytes or unrelated user content are needed. Full logs stay local.

## Hosted qualification

[Results](storage-error-01-evidence/hosted.txt) ·
[Executions](storage-error-01-evidence/executions.txt) ·
[Diagnostic tests](storage-error-01-evidence/diagnostic.txt)

Offline x86_64-unknown-linux-gnu, rustc nightly 8954863c8. The sum is
**894 Rust passes across configurations**. The baseline was 892. These
are executions, including the same trace test twice and shared modules
in multiple harnesses. No claim of 894 unique cases. Earlier iterations
and the red FAT reproduction are excluded. The hosted registration suite
was rerun after the kernel change. It does not instantiate the live
VirtIO reply validator. Its native regression is the mount trial.

| Suite | Passed |
|---|---:|
| tools/tests/fd-description | 25 |
| tools/test_vfs_registration_host.py with copied candidate and MINIX fixture | 167 |
| tools/minix/rw.sh FS, IPC, server, explicitly rerun ignored server | 164 / 209 / 116 / 3 |
| Same script immutable, writable, heap | 4 / 23 / 1 |
| sunlight-block, compat-linux, fat, virtio library tests | 78 / 34 / 31 / 37 |
| sunlight-ipc release storage_trace, MINIX_RW enabled, trace off and on | 1 / 1 |
| Python unittest discovery under tools/minix | 22 separately |

Both fixture hashes and Linux interop passed. The 659 fault points are
inside the writable suite. Coverage includes pre-submit reads, before,
short and after writes, sync, namespace mutations, allocation and last
close. The [copied reply test](../../services/vfs_server/src/runtime/tests/file_channel/minix_tests.rs)
also checks a second-sector write or flush failure returns 512 of 513,
advances the shared cursor exactly 512, and fences further write and sync.
Read failure leaves the offset unchanged. Releasing a token twice returns
BadHandle. The [teardown test](../../sunlight-fs/tests/minix_rw.rs) fails
directory, unmount and shutdown flushes independently. Each retains the
mount with zero pins and no spurious barrier increment. tmpfs has memory
and quota coverage only. No native FAT fault or Linux syscall claim.

## Final-candidate measurements

Each row uses a new boot of generation 5. The same epoch 1, queue 1,
lease 1 and file request number recur across boots. Join only within
the named boot and serial hash. The failure is DeviceStatus(1), retired,
with unknown completed amount. The native raw count and stopped bytes
are independent observations. A successful probe exit means the client
recognized the expected error.

| Probe and receipt | Target | Application and health | Stopped observation |
|---|---|---|---|
| [mount5](storage-error-01-evidence/mount5-join.json) | Mount FLUSH | StorageCtl -5, AmbiguousFlush before publication | Identical to base |
| [read5](storage-error-01-evidence/read5-join.json) | errread, data LBA 2186 | -9, unchanged destination, Active. Same FD read 18 correct bytes and synchronized | Identical to base |
| [data5](storage-error-01-evidence/data5-join.json) | errwrite, data LBA 2186 | -9, AmbiguousIo | Identical to base |
| [partial5](storage-error-01-evidence/partial5-join.json) | errpartial, LBA 2187 | 512 of 513 after two write/barrier pairs, AmbiguousIo | Inode size 512, expected prefix digest, second sector unchanged |
| [inode5](storage-error-01-evidence/inode5-join.json) | errwrite, inode sector 2056 | -9 after successful data barrier, AmbiguousIo | One changed data byte, unchanged inode |
| [create5](storage-error-01-evidence/create5-join.json) | errcreate, inode bitmap 2052 | Exclusive open -9, AmbiguousIo | Identical to base |
| [flush5](storage-error-01-evidence/flush5-join.json) | errwrite, required FLUSH immediately after data | -9, AmbiguousFlush | One changed data byte, no inode update |

A write error never earns zero-effect credit, even when the file compares
equal. A failed barrier earns no durability credit even if the sector
persisted. Each committed fence requires recovery review. Subsequent
one-byte WRITE and strict FileSync returned errors. Explicit unmount
and inventory returned -5. Shutdown reported the fence and refused S5.
An unavailable transport without a terminal receipt must retain custody
until proven safe. Timeout and removal were not injected here.

### Settlement and resource accounting

* With storagectl running the comparable inventory samples report 117
  owner FDs, zero worker FDs, service rows, references, stat/file slots,
  detached calls and pending closes. This is a client-active snapshot.
  Reap records independently show zero process IPC residue. Global IPC
  activity is not a storage-owned request count.
* [Data failure](storage-error-01-evidence/data5-serial.txt) illustrates
  the file trials. The VFS heap moves 193,073 → 193,234 → 193,073
  requested bytes and files 0/0 → 1/1 → 0/0. Descriptions, mount handles,
  inode references, staged sectors and orphans are zero at attempted
  withdrawal. Global handles remain four. The local close succeeds.
  Owner retention sweep returns the heap before the late CLOSE receipt
  with errno 9. This ordering is consistent with the earlier sweep case in
  VFS-LIFECYCLE-01B. Do not count EBADF alone as a successful last release.
  No new leak or duplicate cleanup observed.
* [Read recovery](storage-error-01-evidence/read5-serial.txt) reaches
  192,058 bytes after release. A committed fence retains exactly the
  mounted 1,015-byte difference and one mount, with failed usage sampling.
  The failed mount stays at two protected mounts and 188,570 bytes at
  the comparable preparation samples. Different phases are not interchangeable.
* The post-failure ticket observations have zero outstanding and retained
  data and no pending flush. Shutdown confirms zero mapping users and
  pending blocks, no transport work and a 20,480-byte controller reserve.
  Six fenced boots still have an active lease and unresolved=true. The
  parent is deliberately excluded. No release, repair or successful S5
  credit on those boots. The barrier obligation remains unsatisfied even
  when no transport ticket remains. The application cannot clear the fence.
* Eight slots, 64 non-reusable incarnations each, two protected mounts.
  Each fresh registry starts with 384 available. A live test mount leaves
  320 immediately installable in the other slots. Successful release
  leaves 383. Seven installations in eight separate final boots, at most
  one per registry. Rejected preparation consumes none.

### Independent checks and remaining gap

[Linux baseline](storage-error-01-evidence/linux.txt) verified the
preserved contract image. Each stopped test has a corresponding
`*-inspect.txt` with raw hashes, extracted partition SHA-256,
non-repairing fsck.minix -fv, inode 2 size and zone, payload and bitmap
hashes, and changed LBAs. All have 15 used inodes and 83 used zones
including reserved regions. The allocated file starts in zone 69.
The [expected hashes](storage-error-01-evidence/payloads.txt) distinguish
a changed first byte from the successful 512-byte prefix. The unchanged
bitmap pair and successful structural checks cannot certify consistency
at the instant of failure. No uncertain medium was re-admitted.
[System inspection](storage-error-01-evidence/system-final.txt) checked
the stopped qcow2, GPT, FAT32, manifest and payloads and preserved backing
and guard identities. The healthy cold trial used a byte-identical copy
of read5. No abrupt-loss or physical power-loss credit.

The [clean control](storage-error-01-evidence/cold5-serial.txt) checked
KEEP after cold boot. With the same second flush_to_disk rule as flush5,
FileSync and DirSync returned zero. Both expected-error probes therefore
exited 1. Unmount succeeded. QMP counted five successful FLUSH commands
through release and no failed flush. The [scratch control](storage-error-01-evidence/flush-control.txt)
also distinguished a second flush after reading from one after writing.
The rule reached a dirty write barrier, but did not deliver the requested
error on clean explicit barriers. MINIX already checks a barrier after
each sector. No intervening external writes, weaker barriers or altered
cache policy to force a fault. A failed subsequent sync on an already
fenced volume does not exercise a newly failing explicit FLUSH.

## Admission

| Mandatory gate | Result | Boundary |
|---|---|---|
| End-to-end error contract | PASS | Source matrix with translation limits |
| Native read-error propagation | PASS | One transient error, sentinel and recovery |
| Native write-error propagation | PASS | Terminal EIO on first data write |
| Partial operations | PASS | One accepted 512-byte prefix, hosted cursor checks |
| Metadata failure classification | PASS | Inode and allocator writes, persistent differences |
| Native synchronization-error propagation | BLOCKED | No fresh failed FLUSH inside file, directory or unmount sync |
| Native flush-error propagation | PASS | Required write barrier and mount barrier only |
| Filesystem health policy | PARTIAL | Read recovery and active fences observed, explicit sync cuts missing |
| Failure containment | PASS | Observed uncertain mutations excluded, unmount and shutdown guarded |
| Resource settlement | PARTIAL | Measured returns and explained exclusions, outstanding scenario coverage |
| Final-close regression | PASS | Hosted cleanup and terminal paths, native zero pins and obligations |
| Resource accounting regression | PASS | Comparable samples, no unexplained growth observed |
| Focused final-candidate endurance | NOT_RUN | Conditional ten minutes require all focused gates |
| Independent integrity verification | PASS | Stopped checks by category and healthy cold comparison |

Final-close stays **CLOSED**, accounting **CLOSED 15/15**, and the prior
successful serialized storage contract **PASS** in its original scope.
**STORAGE-ERROR-01 BLOCKED** pending an approved deterministic way to
fail clean explicit file, directory and teardown barriers, matching
client, health and settlement evidence for each, then the ten-minute
healthy workload and independent checks on a single final candidate.
No waiver for hosted results.

**VFS-CANCEL-02 is ready for design only. Native qualification remains
BLOCKED** pending the error gate and independent timing evidence during
device ownership, between terminal completion and filesystem completion,
and between the last barrier and publication. Owner loss and cancellation
endurance remain separate. **MINIX-04 BLOCKED** pending those gates,
VFS-AUTH-01 and MINIX-ADMISSION-01 including integrated endurance and
crash qualification. VFS-MOUNT-ID-01 owns identity scalability. No
installer, performance, hardware, crash consistency or repair claim.
