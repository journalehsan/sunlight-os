# VFS-LIFECYCLE-01B

**Final-close admission CLOSED. MINIX-04 remains BLOCKED.**

[Results](VFS-LIFECYCLE-01B-results.json) · [Evidence checksums](vfs-lifecycle-01b-evidence/SHA256SUMS)

## Pre-change audit

HEAD was 9f1e952b6 with no subsequent changes. The [01A report](VFS-LIFECYCLE-01A.md),
results and checksum inventory describe generation 2 at 8d52c6586.

| Condition and classification | Live behavior and owner | Missing guarantee and expected terminal state | Evidence required |
|---|---|---|---|
| Committed loss, native gap | Kernel retire_file_registration invalidates the epoch and drops CLOSE slots. withdraw_parent revokes the lease and retains the parent. Service rows die with the image | Demonstrate safe withdrawal, failed pending work, stale FD disposal and exclusion even after transport retirement. Recovery required | Installed committed lease, live handle, caller result, withdrawal, DMA census, denied access and offline inspection |
| Permanent refusal, defect and contract gap | Ring 3 dispatch_file retries once after consuming the token. drain_files breaks one batch. Kernel retains tail credit and compensation can redeliver | Stop service dispatch on exhaustion, withdraw exact epoch and quarantine committed storage | Two identical refusals, one release, no further execution, bounded kernel credit and observed withdrawal |
| Teardown denial, defect and native gap | FD slots and service rows are consumed in place. Tail publication uses reserved storage. MINIX last_close can grow a free list and allocate pending sectors infallibly | Release local pins even on denial. Preserve unresolved orphan and fence if persistent staging fails | Allocator denial during owner sweep, no new close storage, staged failure with no panic or false settlement, post-release census |

## Contract

| Outcome | Owner, lifetime and visible status | Persistent meaning, permitted operations and recovery |
|---|---|---|
| Settled | Service consumed the last token and the kernel accepted the exact result. An earlier owner sweep can explain EBADF. EBADF alone does not establish a successful release | Ordinary access continues on a healthy mount. A successful CLOSE does not certify prior writes or durability. Required barriers and lease settlement have separate receipts |
| Deferred | The FD number is consumed. A zero return admits one bounded tail release. The service retains the description until processing or owner retirement. Installation failure uses the existing OPEN frame | Never retry by FD number. Existing delivery, copyout retry and queue rules continue. A queued obligation survives issuer exit |
| Terminal failure | On two refused replies the copied owner exits 1. Kernel withdraws the exact registration and releases invalid remote charges. Pending failed operations return EIO. Surviving local FDs expire on close or exit. A stale close consumes its slot and can return EIO | No further dispatch by that service. Do not replay an uncertain operation. Completed mutations retain the existing immutable-result rules. No clean settlement credit |
| Quarantined | Kernel revokes the exact session. The committed VirtIO parent stays reserved. Service memory disappears at image reap. No inode sweep can be inferred from image destruction | No new binding, authenticated grant or legacy writable access. Even a vacant controller leaves recovery required. Uncertain DMA stays charged. A live MINIX writer separately fences uncertain orphan reclamation |
| Recovery required | No live restart or fence reset. Normal clean S5 is ineligible on quarantined storage | Stop use, preserve failed media and check offline before a fresh boot. Use inspected known-good media for new writes. Recover damaged media separately. Reboot alone proves nothing |

The original 64 ordinary and 64 tail limits, 64 combined description and
tail credits per active epoch, reserved frame, direct encoding, Shell
publication rules and request authentication remain in force. A refused
CLOSE gets exactly one immediate retry of identical bytes. The retry never
executes a second close. A transient success returns to dispatch. Permanent
refusal includes a rejected compensation receipt. This policy sacrifices the
whole copied service, including unrelated mounts. A hung owner that never
attempts a reply is outside this bound. There is no general deadline for an
accepted mutation.

## Allocation audit

* Before admission, request and path storage, Arc construction, descriptor
  rows and the remote caller record can fail. The existing compensation and
  rejected OPEN/DUP cleanup paths remain in place. Ordinary reads may allocate
  payload copies. Diagnostic formatting runs outside the denial interval.
* Kernel FD consumption uses existing rows and a fixed 256-entry handle
  array. The file-owner event marks the reserved caller record. Final release
  uses the bounded tail with zero buffer capacity. Authenticating and
  consuming a failed read completion requires no payload allocation.
* Ring 3 sweeps the existing table in place. Dropping the last Arc releases
  the File and MINIX takes the handle slot before checking the last inode
  reference. Linked files need no writer staging. Unlinked files can require
  a zone list, a bounded vector of up to 64 sector records and boxed sector
  data. All three growth sites are fallible. Staging failure discards the
  transaction before submission, releases the pins and leaves the orphan
  tracked and writer fenced. The exit sweep has no error return channel.
* The denial boundary covers VFS retirement, service FD reaping and the
  selected Ring 3 sweep. It excludes general kernel OOM, unrelated IPC
  endpoint enumeration (which can collect a Vec for endpoint owners), VM
  destruction, other filesystems and private publication staging. It does
  not claim arbitrary process death can run an entire system out of memory
  safely. Controller reserves and the boot-local quarantine are independent.

## Diagnostic rejection

Generation 1 demonstrated two refused receipts and an exact image withdrawal.
It also exposed a failed READ publication still present at stale close.
The continuation lookup required an active registration even after withdrawal
had marked the request failed and woken its issuer. The issuer saw EIO but
could retain the slot until exit. The correction lets only the original
issuer consume a matching failed terminal result, without admitting new work
or adopting backing cleanup. The stronger hosted test goes through the
continuation selector and rejects a different operation and sibling. This
generation receives no final qualification credit.

## Candidate and reproduction

[Build](vfs-lifecycle-01b-evidence/build.txt) 1287ffdf30b1231bedabde7730e7b84a5448b9eb,
0.3.12458-alpha.3, isolated generation 2. Staging always marks the build
dirty. Later changes are analysis and documentation. No history after
9f1e952b6 preceded this work. The original qualification installation,
daily VM, VMware and installer defaults are unchanged. Only the guard and
test data were copied from 01A. A new 4 GiB BIOS installation used existing
installer media. No new ISO, cloned system disk or global cache reset.
[Preflight](vfs-lifecycle-01b-evidence/before-offline.txt) records host
capacity, generation zero, disk identities, GPT and filesystem checks.

Use offline tools/alpha-release.sh with SUNLIGHT_ARTIFACTS_ONLY,
SUNLIGHT_MINIX_RW and SUNLIGHT_VFS_LIFECYCLE_TEST set to 1. Append
`PARTUUID=87F4AE80-8AA5-4F51-894F-8EA307C48902 /mnt/minix-test minix3 rw,noauto,user-data=0`
to the default fstab in SUNLIGHT_DEV_HOME. Stage with tools/minix/stage.py
using the exact installation and revision. Deploy with tools/vm/dev.sh
in the isolated root. Use Q35, two TCG CPUs, 4096 MiB, no network,
IDE system and two legacy VirtIO disks. Before continuing paused QEMU,
check UUID, filenames and directsync (direct true, writeback and no-flush
false). Only the guard is read-only. Verify the boot marker and compare
expected, installed and running hashes via dev.sh version before each run.

The [stack extract](vfs-lifecycle-01b-evidence/stack.txt) uses nm -C
and objdump -d on the corresponding unstripped Alpha release ELF. Sum
the immediate RSP subtractions in the same prologues as 01A. Dispatch
5,336, retention 6,216, file control 216, NEXT 248, copy failure 352,
encode_into 0. Total 12,368 bytes, unchanged from qualified 01A, down
from the 33,616-byte diagnostic. The second rejection and withdrawal
do not nest a second encoding frame. These selected reservations exclude
saved registers, interrupts and other call paths. No whole-kernel stack
or high-water inference.

## Hosted qualification

[Hosted results](vfs-lifecycle-01b-evidence/hosted.txt) on offline
x86_64-unknown-linux-gnu total **703**. The FD manifest under
tools/tests/fd-description passed 25, tools/test_vfs_registration_host.py
165 and tools/minix/rw.sh 513 (160 FS, 207 IPC, 116 service, 3 explicit
ignored service fixtures, 4 MINIX, 22 writable and 1 isolated heap test).
Set MINIX_FIXTURES to the checked directory for both scripts. Ordinary
cargo check --offline -p sunlight-kernel passed. The two added tests
cover prebound and replacement sessions across a committed withdrawal
with a pending read, and 100 refused orphan receipts using the real
copied dispatcher against a memory disk. Existing tests additionally
check terminal notification, issuer continuation and denied orphan
staging. During development the new memory-disk test timed out because
the observer held its own harness mutex during filesystem inspection.
Dropping that guard before readback fixed the test. No native credit.

## Installed failure and recovery

[Identity](vfs-lifecycle-01b-evidence/failure-version.json) ·
[Serial extract](vfs-lifecycle-01b-evidence/failure.txt) ·
[Correlated owners](vfs-lifecycle-01b-evidence/terminal.json)

In the isolated TTY use storagectl devices, mount 4 at /mnt/minix-test,
then storagectl minix 4 check, detach, mount again and run mode teardown.
The root-only fixture opens a hard link to keep.txt in each child and
exits without closing it. The scheduler-held probe returns null only on
the selected CPU around VFS retirement and descriptor extraction. The
single-threaded service denies allocator growth during the marked
owner sweep. Each interval independently tries a fallible reservation.
No injection during unrelated execution. Parent wait and readback
serialize the next child. Detach and mount again before mode terminal.

| Point | Measured state |
|---|---|
| Before and after teardown | 114 owner FDs including observer, no worker FDs, service rows, refs, stat, file, detached or close slots. USB mouse exited in this configuration. Four global handles, 193,073 mounted and 192,058 detached bytes |
| Child | 200 entries at 117 FDs. Two idempotent retirement probes per child at one row and reference. Each of 200 reaps returned to zero. 200 exact PID and incarnation sweeps went from one row and description to zero with denial active |
| After child cohort | Zero mount handles, inode refs, orphans and staged sectors. 14 inodes and zones, normal barrier and detach |
| Permanent refusal | One committed owner, lease 3, epoch 1. CLOSE 1310 for token 424 dispatched once, twice refused. READ 1311 for surviving token 423 queued. The fixture yields up to 32 times before exit to expose that race |
| Withdrawal | Service exited 1, image reaped. Original close accepted. Pending read, stale close and writable reopen returned native Failed. Stale close found zero descriptions, refs and pending slots in all four classes |
| After transport retirement | Parent 3 vacant, zero blocks, mappings, retained data and flush obligations, 20,480 controller bytes reserved. Actual rebind returned Fenced. Recovery latch true and clean shutdown eligibility false |

The one native terminal drill satisfies both failure conditions at their
shared boundary. Counts are one permanent refusal and one committed loss
in the same boot. No extrapolation to 100 or 20 independent failures.
The victim was opened through a temporary hard link removed before close.
KEEP remained linked. The surviving service pin died with the image.
There is no postmortem service heap or inode census and no inference of
orderly orphan settlement. No in-flight physical command was observed
at withdrawal. The hosted late-completion case supplies separate coverage.

After exact retirement and verified transport quiescence, pause and quit
only this disposable QEMU instance. This is containment, without S5
credit. Preserve the raw image. Check GPT, ESP, host image and MINIX
offline, then cold-boot the inspected medium. No repair, automatic
restart, powered-write interruption or crash-consistency claim.

## Endurance method and excluded attempt

The [first attempt](vfs-lifecycle-01b-evidence/limit.txt) on generation 2
stopped in the fourth 100-remount group. After the 384th successful
release, reservation 385 returned TooManyOpenFiles. The 9-bit mount tag
allows 64 incarnations per slot. Two of eight slots were already occupied
on this installation, leaving 384 incarnations. The last ID was 512.
Vfs::mount_with_metadata advances each slot by eight and attachment
preflight refuses exhausted slots. The ceiling protects old handles from
aliasing. No tag reuse, reset or expansion was introduced. All 384 samples
had four handles and 192,058 bytes. S5 and offline checks passed. This is
a real per-boot mount limit. That run receives no endurance credit.

For the fresh run set up the mount, check, detach and remount. Measure
600 host monotonic seconds minimum, finishing the last full group.
Each group runs storagectl minix 4 release and then either mode cycles
(groups 1 and 8) or detach and mount 4 /mnt/minix-test, followed by
storagectl mounts. The loop includes command entry and response time.
The installed release command and prefix saturation are unchanged from
01A. The same client releases two independent tokens with the first
deferred. This does not model simultaneous process exits or 64 independent
issuers. On every fourth round a child exits holding KEEP. The transient
fixture rejects the first reply only and fails the first NEXT copyout.
The four pre-admission cuts per round are separate from teardown denial.

Use tools/minix/settlement.py with --terminal for the loss boot and
--series for the healthy boot, each with its own full serial and version
JSON. Exclude the boot-only Runtime. The series checker separates batches
at TTY completion, verifies successful remount commands and reuses the
single-cohort checks for child IDs, reaping, tokens, compensation, failed
delivery and receipts. The first implementation included the preceding
exit marker twice. Corrected interval boundaries reproduce the 01A
single-run JSON byte for byte. The checker rejects the failed remount
interval. The terminal checker rejects generation 1.

## Healthy results and independent inspection

[Installed identity](vfs-lifecycle-01b-evidence/main-version.json) ·
[Serial samples](vfs-lifecycle-01b-evidence/main.txt) ·
[Per-batch receipts](vfs-lifecycle-01b-evidence/series.json) ·
[CPU](vfs-lifecycle-01b-evidence/cpu.txt)

All 17 groups completed in 631.219 host seconds. QEMU used approximately
715 CPU seconds (113.3% of one host core across two TCG CPUs, including
emulation and serial logging). The CPU columns are elapsed workload seconds,
PID, lifetime seconds, cumulative CPU seconds, lifetime percent and process
name. No guest utilization estimate. The two simultaneous empty-buffer
tail obligations are the observed peak for each pressured pair. The
64-credit bound is separate. There is no continuous global high-water
instrument. Timing uses kernel ticks at 100 Hz, with zero meaning within
one tick and compensation starting at OPEN publication.

| Receipt | 0 ticks | 1 | 2 | 3 | 4 |
|---|---:|---:|---:|---:|---:|
| Ordinary | 15,235 | 1,747 | 18 | 0 | 0 |
| Paired | 5,817 | 979 | 4 | 0 | 0 |
| Compensation | 6 | 2,145 | 1,213 | 35 | 1 |

All 27,200 measured receipts had zero errno. Nineteen additional EBADF
receipts occurred outside those cohorts around exiting clients. Earlier
owner sweep is possible. Without a per-token trace these earn no success
credit. No unexpected MINIX read, write or flush error appeared. QMP
[start](vfs-lifecycle-01b-evidence/start-stats.json) to
[finish](vfs-lifecycle-01b-evidence/endurance-stats.json) deltas were
5,250,540 reads, 612 writes and 1,257 flushes. The read-only guard's
single refused write predated the interval and its written bytes stayed
zero. System and guard operation counts were unchanged.

All 850 child inventories showed 117 owner FDs. All 216 ordinary detaches
showed 114 including the observer, zero worker FDs, service rows, refs,
stat, file, detached and close slots. One setup detach, 215 workload
remounts and mounted shutdown produced 217 post-release samples at
four handles and 192,058 requested bytes. The 1,015-byte clean mount
cost recurred. Generation 217 of the lease was active before shutdown.
Pre-S5 had no lease, service descriptions, references, block requests,
mappings, retained data or flush obligations. The unchanged 20,480-byte
controller reserve stayed allocated. These are boundary samples across
owners. Desktop attribution remains with VFS-ACCOUNTING-01.

[Failure](vfs-lifecycle-01b-evidence/failure-offline.txt),
[healthy](vfs-lifecycle-01b-evidence/main-offline.txt) and
[cold](vfs-lifecycle-01b-evidence/cold-offline.txt) stopped checks used
qemu-img check, GPT validation, fsck.fat -n and vm_install.verify_esp
for the installation record and five file digests. Extract test sectors
2048 through 18431 and run fsck.minix -fls and tools/minix/verify.sh
in native3b mode. Independent read-only Linux inspection found 14 inodes,
14 data zones, no indirect zones and zero allocated zero-link inodes.
[All nine payloads](vfs-lifecycle-01b-evidence/payloads.tsv) matched
01A cold SHA-256 values including the symlink. Each record lists phase,
inode, first zone, length and digest. Use 64-byte inodes at offset 4096,
size at +8, first zone at +24 and 1024-byte zones for these single-zone
files. [Cold TTY](vfs-lifecycle-01b-evidence/cold.txt) verified KEEP,
reopened five UTF-8 names, read native via ref and detached before
another settled S5. Main and cold system and data disk hashes agree.
The isolated guest is stopped. Local media remain in
`.vfs-lifecycle-01.b-local` and full logs in `target/lifecycle-b`.

## Admission

| Mandatory gate | Status | Final-candidate basis |
|---|---|---|
| Ordinary final-close lifecycle | PASS | 17,000 ordinary CLOSEs and 3,400 alias checks |
| Integrated queue saturation | PASS | 3,400 full-prefix refusals with two tail obligations |
| Integrated allocation failure | PASS | 13,600 cuts across four sites, 3,400 compensations |
| Concurrent cleanup | PASS | 3,400 pairs, 6,800 exact releases |
| Interrupted delivery | PASS | 3,400 failed NEXT exposures followed by exact redelivery |
| Transient acknowledgement rejection | PASS | 3,400 first refusals with successful retries |
| Permanent acknowledgement refusal | PASS | One verified terminal withdrawal, two refused receipts |
| Committed-owner loss | PASS | Same drill, exact image retirement, failed pending read, blocked rebind and offline recovery |
| Allocation denial during teardown | PASS | 200 correlated children across kernel and service probes plus hosted orphan cuts |
| Resource settlement | PASS | Bounded, explained samples and explicit quarantine |
| Ten-minute final-candidate endurance | PASS | 631.219 continuous seconds with 215 remounts |
| Independent offline integrity | PASS | Failure containment, orderly and cold inspections |

**Final-close admission CLOSED** for the measured contract.
**MINIX-04 remains BLOCKED** on the independent accounting, cancellation,
write and flush failure, synchronization and authorization milestones and
MINIX-ADMISSION-01. The 30-minute integrated campaign was not run.
MINIX remains experimental. Installer defaults are unchanged.
