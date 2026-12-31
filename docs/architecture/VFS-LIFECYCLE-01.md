# VFS-LIFECYCLE-01

For current admission see [VFS-CANCEL-01A](VFS-CANCEL-01A.md) and the
[accounting addendum](VFS-ACCOUNTING-01-addendum.md). Final-close and
resource accounting are closed. Native cancellation and MINIX-04 remain
blocked. The following records the original milestone.

**Milestone PARTIAL. MINIX-04 BLOCKED.** The [admission matrix](#minix-04-admission)
and [machine-readable results](VFS-LIFECYCLE-01-results.json) separate the
final generation from diagnostic runs. See the [checksums](vfs-lifecycle-01-evidence/SHA256SUMS).

Experimental MINIX v3. Installer defaults unchanged. Starting tree bab879799,
also the tip of the reviewed [03B record](MINIX-03B.md). Its generation 2 at
bea87de2f is historical throughout.

## Closure matrix established before implementation

| ID | Starting blocker | Required closure evidence |
|---|---|---|
| B1 | Last FD disappears before fallible CLOSE allocation and queue admission | Bound release storage independently of ordinary admission. Exercise saturation, allocation failure, simultaneous exits, delivery faults and generation retirement. |
| B2 | Aggregate heap and slot samples omit owners | Reconcile FD, description, backend, IPC, lease and controller lifetimes across all 15 checkpoints. Attribute current desktop deltas. |
| B3 | Dispatch alone cannot locate a cancellation | Rendezvous in service, at outstanding and completed device I/O, durability, reply and final release. Check cleanup and persistent bytes. |
| B4 | Hosted fault outcomes include 119 uncertain cases | Trace read, write, metadata, allocation, directory, flush, sync, close and unmount failures to native results and inspect media independently. |
| B5 | Session denials and stat tests cover only part of authorization | Exercise separate credentials, ownership, stale calls, replies, PID reuse and unavailable generations. Compare rejected-operation state. |

Each row starts BLOCKED for admission. Hosted regressions and previous native
measurements alone cannot close any row.

## Audit and ownership (B1–B5)

The 03B report, results, hashed receipts and intervening diff agree that
bea87de2f..bab879799 changed the hosted allocation measurement, staging,
receipt parser and evidence. The serial and disk evidence belongs to that
earlier installation. No historical receipt or original disk is modified.

Native syscall dispatch in [syscall.rs](../../kernel/src/arch/x86_64/syscall.rs)
uses service_open, service_file and the shared FD table. A parked continuation
re-enters with its saved authority. [file_call](../../kernel/src/ipc/vfs_registration/file.rs)
checks eligibility, caller and registration with scheduler, capability broker
and runtime serialization. The service pulls a copied frame via syscall 180.
[Transport](../../kernel/src/ipc/vfs_registration/transport.rs) authenticates
the endpoint for NEXT, VALIDATE_OPEN and REPLY. This channel has separate
storage from ordinary endpoint IPC and the pending stat table. The
[Ring 3 dispatcher](../../services/vfs_server/src/runtime.rs) validates the
receipt and credentials, resolves an owner row, then invokes the backend
under the filesystem lock. File data and filesystem policy stay in Ring 3.

| Resource | Creator and owner | Holders and handoff | Release, failure, cancellation and owner loss |
|---|---|---|---|
| FD | FdTable::open_from, task or shared group | Duplication, supported inheritance and mapping retain their own references. Dormant worker tables count separately. | take consumes once even on backend failure. Replacement drops the old reference. Exit and CLOEXEC drop local entries and use the exact file-owner barrier. |
| Kernel descriptions | FD pools | Alias slots retain description IDs. Service rows bind token and epoch. Mapping transactions can outlive a slot. | Failed installation unwinds provisional rows. Final release hands off under scheduler serialization. Old epochs confer no replacement authority. |
| Registration and namespace | Kernel Registry and NamespacePolicy | Capability endpoint plus trusted service PID, incarnation, image and epoch. Remote caller receipt survives metadata acknowledgement. | Exact withdrawal closes admission. FileOwnerRetired waits for transfers and accepted mutations. Exec rekeys surviving descriptions. A failed transfer remains a separate risk. |
| Pending requests | Kernel publications, stat table or ordinary message bus | Waiter, retained receipt, frame, continuation and operation-specific credits | Unaccepted ordinary calls may expire. Accepted mutations detach. Reply or exact service retirement terminalizes them. Reaping returns pending resources. Generic IPC totals include unrelated calls. |
| Final releases | Kernel runtime | Last reference becomes a token, registration, issuer and request ID. Private and provisional OPEN reserve their own frames. | No caller wake. Proven copyout failure reopens delivery. Acknowledgement consumes once. Registration loss discards invalid remote identities without claiming persistence. |
| Service row and description | [open::Table](../../services/vfs_server/src/open.rs) | Token owner and optional opener, aliases share Arc, offset and File | Failed reply closes provisional file. Removal consumes the row before release. Final Arc drops the backend pin. Caller retirement sweeps matching rows. Process death destroys volatile state without guaranteeing orphan reclamation. |
| Mount, handle and inode | Vfs and MinixFs | Each backend slot pins a mount and a generation-checked inode. Distinct slots may reference one inode. Directory anchors also pin. | Busy unmount refuses pins. Last unlinked close reclaims or fences. An I/O error consumes the handle while the orphan remains diagnostic. Service death requires inspection. |
| Staging, allocation and caches | Volume writer, bitmaps and backend | Up to 64 staged sectors per change, inline slot array, path strings and orphan tree. No persistent MINIX sector cache. | Drop staging before submission or after error. Never replay a partial mutation. Unmount releases mount storage only after checks, flush and settlement. |
| Block work | Lease authority and controller | Session, geometry, lease generation and ticket bind one native request. DMA belongs to the controller independent of the client. | Abandonment can retire caller credit without freeing transport data. Exact terminal completion releases data. Quarantine uncertain DMA and prevent reuse. Owner retirement requires drain and settlement. |
| Heap and controller reserve | Respective allocators and device initializer | Requested VFS bytes include unrelated routes, tmpfs, Arc and collection capacity. Queue and bounce storage can survive idle. | Compare like phases and attribute retained owners. Zero requests does not prove heap settlement. |

### Final-close contract (B1, B2, B5)

The old producer needed both ordinary admission and Vec growth after
consuming its only reference. Dropping scheduler serialization before
publication also left a gap for reuse. Commit 60a1f861e partitions storage
into 64 ordinary entries and 64 release-only entries. The latter match
the service's 64-row table. Ordinary operations and transfers search only
the original prefix. Private admission retains its 32-entry ceiling.
Successful ordinary OPEN installation requires room for one more live row
plus outstanding releases in the active epoch. Failure uses the existing
OPEN slot for compensation. IDs are monotonic, with 128 held back from
ordinary allocation to cover all live rows and in-flight opens at exhaustion.

The last release, including dup2/dup3 displacement, exchanges a row for
a reserved entry without dropping the scheduler lock. Mapping completion
already holds it. A duplicate pending token in the same generation spends
no extra entry. NEXT encodes the retained fields on demand. A fixed scratch
frame for the single registered dispatcher avoids heap pressure at NEXT
and REPLY. It uses nonblocking acquisition and revalidates authority.
The service selects the oldest eligible ID and cannot overtake an executing
mutation. Shutdown waits for remaining entries. The mechanism assumes a
working synchronous dispatcher. A live hung owner can still prevent progress.
No watchdog, automatic restart or remote durability guarantee is implied.

Close returns native EIO on unavailable publication after consumption.
Successful asynchronous close reports acceptance only. A later orphan error
cannot be returned to that departed syscall. Displacement likewise has no
second result channel. Repeat close by FD number is unsafe. Compensating
CLOSE retains the existing success or bad-handle acknowledgement policy.
The failure tests in 07858402b force the allocator boundary after pinning a
real backend. They do not model allocator abort or general system OOM.

### Request and cancellation boundaries (B1, B3, B5)

| Boundary | Ownership, prevention and outcome | Evidence scope |
|---|---|---|
| Creation or queued | Kernel can reject without execution. Caller gets admission error or failed wait. Final CLOSE remains owed. | Ordinary admission and release are separate. |
| NEXT copyout | Kernel marks single delivery. Failed copyout prevents execution. Restore exact close or fail ordinary mutation. | Isolated channel exercise. |
| Executing | Service owns mutation. Termination detaches waiter. Service must finish and reply. | Native exact cut NOT_RUN. |
| Device outstanding | Lease and controller own ticket, mapping and credit. Mutation possible. No cancellation rollback. | Hosted abandonment. Native cut NOT_RUN. |
| Device complete | Controller may retire DMA. Driver still owns remaining sectors and barriers. | Native cut NOT_RUN. |
| Durable before reply | Barrier orders acknowledged writes. Operation remains committed if delivery fails. | Native cut NOT_RUN. |
| Replied before consumption | Kernel owns terminal result. Retired caller cannot receive it. Uninstalled OPEN needs compensation. | Native cut NOT_RUN. |
| Final release | Kernel retains obligation regardless of caller. Service consumes row and acknowledges. | Synthetic delivery is separate from service execution. |

A caller is PID plus incarnation and address-space generation. Token and
epoch come from the descriptor. Caller credentials come from live kernel
state, including the current limited group representation. Single-delivery
replies require dispatch and the original registration, operation, caller
and request ID. No completion targets a bare reused PID. A lost registration
fails unfinished file calls, invalidates uninstalled opens, preserves immutable
completed non-OPEN mutations and removes detached work. Backing cleanup has
its own reservation protocol. Recovery requires quiescing the system,
checking storage offline and starting a fresh owner. Registration retirement
alone establishes neither transport settlement nor a clean filesystem.

## Storage path and error policy (B1, B4)

[Device](../../services/vfs_server/src/directory/attachment/native.rs)
uses authenticated sector operations 0x101/102 and flush 0x103, followed
by seal and release 0x106/107. The kernel checks owner, lease, extent and
generation. [VirtIO](../../sunlight-virtio/src/blk.rs) copies read data only
on success. Only a successful flush supplies VirtualBarrier through the prior
generation. Previously Probe::confirm fenced then panicked on device errors.
c6966e141 makes ordinary native transfers and barriers fallible. An exact
terminal error with retired mapping returns the buffer, advances receipt
identity and fails the operation. Failed writes and flushes fence. Unconfirmed
retirement keeps transport state charged. Dedicated destructive qualification
paths still contain assertions. Kernel failure returns the private block
call sentinel. Device maps it to BlockError::Io. The writer returns FsError::Io,
service errno 5 maps to native ERR_EIO (u64::MAX minus 8), libc Errno::Failed.
Busy maps to 16, bad handle 9, no memory 12, access 13, no space 28 and
read-only 30 at the service. Linux uses its own errno encoding.

| Failure | Required behavior | Hosted evidence |
|---|---|---|
| Read | No fabricated data. Preflight can fail cleanly except when reclaiming an orphan. | Fault matrix |
| Write or short completion | Fail and stop submission. Possible on-media change. | Before, After and Short rows |
| Metadata, allocation or directory publication | Fence uncertain submitted changes. No rollback claim. | Inode, bitmap, link, rename and staging cases |
| Flush or sync | No durable success on error. Keep previous barrier counts. | Injected flushes and lease tests |
| Final close | Consume handle once, retain diagnostic orphan on failure. | Failed orphan close regression |
| Unmount | Busy before teardown. Retain mount on barrier or settlement failure. | Barrier and lost lease regressions |

9d6147fdf fixes a separate gap after the final barrier. A failed settlement
callback could leave a mounted writable writer despite possible lease loss.
The writer now latches failure and exposes fenced in its diagnostics. An
uncertain mount refuses further changes and synchronization, including
another normal unmount. It requires offline inspection. Read-only mounts
have no writer. No online repair or automatic retry was added.

### Independent byte comparison of the 119 ambiguous hosted outcomes

The replay produced the identical [659 rows](minix-03a-evidence/faults.tsv)
with SHA-256 16e90b6929ecf602acb8d466f1b348eaf88d5670ad80f4a14c4c5c0cef829899.
254 failed before submission. 286 failed inspection or writable reopen.
For the remaining 119 fenced trials, [whole-image hashes](vfs-lifecycle-01-evidence/fault-bytes.tsv)
compare each operation with its Before-1 trial and first After trial past
the last injected write. Both controls include the same setup. 29 match
only the original bytes, 76 only successful completion, one matches both
and 13 match neither. [Byte offsets](vfs-lifecycle-01-evidence/intermediate.txt)
show destination records outside the old directory size in four rename,
four directory move and five symlink rename samples. The source remains.
A clean checker and successful reopen cannot establish atomicity. All
119 remain failed operations. These file-backed observations cannot prove
power-loss durability or resolve the historical host incident.

## Supplemental failures and regression scope (B1–B5)

[Each utility result](vfs-lifecycle-01-evidence/utilities.tsv) compares the
original receipt and two Linux runs with the same test binary, nightly
compiler and default threading. The harness emitted its 60-second warnings
and both full runs were terminated at 75 seconds. Both have 198 passes,
30 assertion failures, eight timeouts and one external-registry ignore.
[Isolated assertion output](vfs-lifecycle-01-evidence/utilities.txt) was
collected from the pre-change binary. The 03B one_empty_file timeout
became a repeatable empty-output assertion before any changes. The affected
set is identical. No CLI copy or move fallback was added.

| Tests | Classification and investigation |
|---|---|
| comm (8) | Pre-existing. Both mock opens return FD 1, which indexes the second map key. next_line returns the same nonempty line while needs_read is false. Seven cases time out, one returns empty output. |
| compare (3), expand (1) | Pre-existing order, field offset and tab-stop mismatches. Assertions show Less vs Equal, Greater vs Less, 4 vs 3 and 12 vs 13. |
| regex (5) | Pre-existing. Alternation accepts a negative case, two group forms return UnmatchedParen and empty compilation succeeds. Whole-line wrapping prepends BOL without relocating absolute Split targets, permitting a self-loop. Timeout remains open. |
| sort (8) | Pre-existing empty output. The mock returns FD 1 and indexes a zero-based key list, missing the sole input. |
| uniq (2), wc (11) | Pre-existing count padding and final-newline mismatches. wc prints padded fields. No storage errors are needed for these mock failures. |

The [extra hosted runs](vfs-lifecycle-01-evidence/hosted-extra.txt) include
a separate failed combined Cargo invocation. Feature unification with Files
selects dynamic-heap-16m in libc. All nine allocator and dirent failures
reproduce serially and with that feature explicitly enabled. The hosted
syscall6 stub returns EOPNOTSUPP for the mapping needed by alloc::map_heap.
Standalone libc passes 161. Static global allocation plus file-ops passes
174. The dynamic configuration remains FAIL on this host. These results
do not qualify native allocation pressure.

28a0d511f corrects an additional B1/B5 defect. Rejecting a protocol DUP
reply left a new service alias reachable. A late close succeeded (0) when
the test expected bad handle (9). The service now retires only that
provisional alias, as for OPEN. Across 200 pairs both late closes fail
and the original token still reads the original six bytes. Normal native
dup shares a kernel row. No native protocol DUP consumer was found.

## Qualification environment and reproduction (B1–B5)

The [baseline](vfs-lifecycle-01-evidence/baseline.txt) records host capacity,
the dedicated 4 GiB BIOS installation and initial non-repairing checks.
This networkless VM uses Q35, two TCG CPUs, 4 GiB RAM, a standalone qcow2
system disk and two separate raw legacy VirtIO disks. Only the second
VirtIO device accepts writes. No shared daily disk, prior qualification
disk, VMware disk or historical incident image was attached. Installation
used existing media followed by incremental deployments. No installer
policy changed.

* VM UUID 202ad62e-99d5-4b5b-81f9-42dbb70042eb
* Installation e42cba85-f2e4-458e-9117-fd318902e31a
* Test partition 87F4AE80-8AA5-4F51-894F-8EA307C48902, sector 2048,
  16,384 sectors, storage source 4. Marker, geometry and lease checks remain active.
* Build with offline Cargo, SUNLIGHT_ARTIFACTS_ONLY=1, SUNLIGHT_MINIX_RW=1
  and SUNLIGHT_VFS_LIFECYCLE_TEST=1. SUNLIGHT_DEV_HOME appends
  `PARTUUID=87F4AE80-8AA5-4F51-894F-8EA307C48902 /mnt/minix-test minix3 rw,noauto,user-data=0`
  to the ordinary fstab. Use tools/alpha-release.sh, tools/minix/stage.py
  and dev.sh deploy in the isolated root.
* Each launch starts paused. QMP validates UUID, devices, read-only guard,
  direct I/O, writeback disabled and flushes enabled before continuing.
  Directsync narrows host caching exposure. Physical-media failure and
  power-loss behavior are outside this evidence.
* Files named main, qmp-main, deploy.txt and unnumbered stats refer to
  generation 1 at 58460eeb5. Its 1,000 cycles are diagnostic only.
  Generation 2 started on a fresh copy of the original disposable **test**
  disk. [Version](vfs-lifecycle-01-evidence/gen2-version.json) compares
  expected, installed and running payloads at 28a0d511f. The staging
  metadata declares dirty. Hashes identify the actual artifacts. The
  subsequent e1c671d21 change only adds a hosted fixture and runner filter.

## Focused results and limits (B1–B5)

| Boundary | Status | Observation |
|---|---|---|
| Full ordinary publication array | PASS | 200 rounds in an isolated kernel Runtime. 64 transfers fill the original admission range and the next fails with Capacity. |
| Reserved release admission | PASS | Fill all 64 release slots twice with identical token pairs per round. Each pair takes one slot. No publication frame capacity. 26,112 static bytes plus one 4,272-byte dispatcher frame, excluding lock and alignment. The opt-in second Runtime is test-only. |
| Delivery and receipt validation | PASS | 13,000 failed NEXT copies, premature acknowledgements rejected, redelivery with identical ID, changed incarnation rejected, exact acknowledgement accepted and replay rejected. Empty array after every round. |
| Full system under pressure | PARTIAL | An older CLOSE settles with all 64 ordinary transfers still queued. A further 64 releases drain after issuer retirement and transfer expiration. Simultaneous process exits with the live full queue, interleaved mount teardown and service dispatch under memory pressure remain unqualified. |
| FD and description allocation | PARTIAL | Full FD table and reaping tests plus 200 hosted description failures after real MINIX pin acquisition. Each returns NoMemory with table capacity restored and zero mount and inode pins. |
| Other allocation cuts | NOT_RUN | No systematic native allocator refusal in backend handle creation, publication, reply, backend cleanup, exit or unmount. Empty Vec capacity proves only the close publication path. Infallible Box and collection allocation can still terminate a service. |
| Registration loss | PARTIAL | 100 synthetic file-registration retirements reclaim kernel close entries. No live service was killed. Pending waiters, open handles, interrupted cleanup and replacement require integrated qualification. |
| Device to service reply | PARTIAL | e1c671d21 injects an error once at read, write, write flush and SYNC flush on separate memory disks. All four encoded file replies carry errno 5, result 0 and no payload. Read recovery returns original bytes. Other cases reject subsequent write and SYNC even when the device resumes. Each token closes once, then returns 9. |

The opt-in kernel fixture has no dedicated application syscall. Its 64 synthetic
transfer tokens and 64 unrelated release tokens stress storage beyond a
single real table's row capacity. Its internal serial counts do not measure
real users, allocator failures, service death or concurrent storage activity.
The host tests use real driver and service methods but bypass native dispatch.

### Additional allocation and teardown findings

58f60fbbd fixes the remaining panic at ordinary open-description growth.
A fallible service row was followed by an infallible allocation wrapper
in open_from. Now a failed description allocation returns NoSlots. The
native service install callback maps that to 24 and finish_open reuses
the provisional request for compensation. install_at reserves the replacement
before retaining its backend or touching the displaced entry. Initial
stdio constructors still include infallible paths. This change cannot
guarantee survival of a fatal allocator failure.

The [FD harness](vfs-lifecycle-01-evidence/descriptor.txt) at 62e5b5f58
passes 25 tests ten times. In each run 200 barrier-synchronized pairs of
independent table reapers race with one surviving alias release. Both
tables are drained twice. The original owner retains one usable row and
the last take releases it exactly once. An earlier parallel run failed in
a different test which expected a released pool index to stay empty.
Another test had installed token 1 of epoch 1. The revised check assigns
a unique epoch and requires zero rows anywhere in that epoch. These are
real table operations on host threads. They do not include guest scheduling,
the live retirement barrier or remote handle teardown.

### Hosted replay and shared coverage

[Core](vfs-lifecycle-01-evidence/hosted.txt) at e1c671d21 passed 511
checks with tools/minix/rw.sh on x86_64 Linux. Counts are 160 filesystem,
206 IPC, 115 base VFS, three explicitly enabled fixture tests, four
immutable, 22 writable and one isolated heap case. The channel and
storage variants passed 123 and 124 including fixtures. These crates
were unchanged by the subsequent kernel FD fix. Additional packages
ran separately, with overlap. The earlier FD run is superseded above.
Files passed 40 with one ignored, block 78, compat Linux 34, FAT 31,
kernel host library 255, VirtIO 36 and two mount configuration probes
one each. The ordinary target check and the opt-in Alpha build have
different coverage.

MINIX has native and hosted operation coverage. tmpfs participates in
the hosted file channel and native name copies. FAT has hosted and
offline ESP checks. Live FAT32 mutation, process-exit and error coverage
remain partial. No Shell publication rule or FAT32 transfer guard changed.
The preserved 03B session is the historical comparison only.

### Attribution method

[Release layouts](vfs-lifecycle-01-evidence/layouts.txt) were remeasured
with the user-space linker script. The first layout-only command used
the default kernel linker script and failed the build-ID check. The
corrected command is in the receipt. Each clean writable mount accounts
for 1,015 requested bytes, comprising 864 for the boxed MinixFs (including
inline slots and Volume), 104 for the boxed StorageDevice, 24 for the
lease Arc allocation, eight for the boxed generation captured by the
settlement callback and 15 for the exact mount path. The path reservation
is in Vfs::install_mount. Do not count the inline writer twice.

A live orphan adds a 56-byte B-tree leaf. The hosted allocator replay
isolates this node for 1,000 cycles and releases it on unmount. An open
native description adds 152 bytes including Arc counters. A retained
/alias03a path adds nine. After release the nonempty orphan tree can
become empty while retaining the leaf. The TTY name-copy run also retains
174 tmpfs path bytes, comprising 13 directory bytes, five 14-byte prefixes
and 91 filename bytes. This is a source-based estimate checked against
paired inventories. It does not instrument every allocation.

## Integrated hosted channel (B1–B5)

[Registration adapter](vfs-lifecycle-01-evidence/registration.txt) at
4a4db4b7e passed 162 tests with one fixture skipped by default, then
163 with MINIX_FIXTURES and RUST_MIN_STACK=16777216. Use
`python3 tools/test_vfs_registration_host.py`. The process fixture lacked
service_identity and the new FD census interface. Ordinary fixtures now
have identity zero. The adapter has no installed kernel descriptors and
reports zero live rows. Its publication arrays, dispatcher, MINIX driver
and receipt checks use repository implementations. The FD harness covers
real pool bookkeeping separately.

An older test expected timeout alone to consume a queued close. It failed
with request 1 still available. The corrected test requires that exact
delivery, no caller wake, one acknowledgement, empty slots and refusal
of a second acknowledgement. No production timeout changed.

The [boundary tests](../../kernel/src/ipc/vfs_registration/lifecycle_tests.rs)
use synchronous callbacks at known events. There is no timing inference.

| Controlled condition | Trials | Observed hosted result |
|---|---:|---|
| First service read during a write | 200 | Caller retired, request detached, mutation completed |
| Inside block write before modifying the sector | 200 | Completion and ordered flush still required |
| Inside flush after a completed write | 200 | Retirement did not suppress the barrier |
| After successful barriers before kernel reply | 200 | Detached completion accepted exactly once |
| After kernel reply before caller consumption | 200 | Retired result cannot be taken or replayed |
| Final unlinked close during block write | 200 | Orphan reclaimed, no second release |
| SYNC owner loss queued and dispatched | 100 each | Exact registration retired twice, blocked process ready after wake scan, one EIO, no stale completion after re-registration |
| Reused PID and token, changed incarnation and image | 200 | Replayed ID and wrong caller rejected, new waiter stayed blocked until exact reply |
| Both queue ranges full at OPEN completion | 200 | Installation refused before callback. Existing OPEN slot delivered compensating CLOSE. Withdrawal during another dispatched CLOSE invalidated its late reply. |

The first six cases use fresh memory images. Each trial calls process
retirement twice, verifies empty publication storage, consumes the exact
file-owner event and repeats owner retirement. Every completed write reads
back new bytes. After cleanup the inode and zone counts equal the original
fixture and unmount succeeds. The initial prototype left one mount pin
because it acknowledged metadata retirement in the kernel fixture without
releasing the service receipt. The corrected setup explicitly sends
Release and retires the metadata profile while preserving the open file.
The test records logical flush completion only. It cannot locate a native
DMA completion, power-loss persistence or a live scheduler race.

### Loss and wakeup limits

The scheduler calls retire_vfs_process on task exit and exec retirement.
Remote caller rows predate metadata acknowledgement. The service life
check requires a non-exiting trusted owner with exact image generation,
incarnation, PID and endpoint ownership. A mismatch retires the registration
and abandons retained namespace work. Ordinary unaccepted work has a
five-second tick budget. On retirement the wakeup scan in
[the adapter](../../kernel/src/ipc/vfs_registration/wakeup.rs) visits
terminal file publications, checks pending IPC conflicts and makes a
blocked task ready. Where permitted a sibling adopts the orphaned waiter.
Wakeup and result consumption are separate. Native waiter-index recycling
and a registered but nonresponding service still need qualification.
Do not start a replacement against an unsettled writable lease.

Generation 2 is diagnostic only. The final Alpha candidate is 58f60fbbd,
generation 3. Later FD and registration harness changes compile only for
tests. [Build](vfs-lifecycle-01-evidence/build3.txt) and
[installed version](vfs-lifecycle-01-evidence/gen3-version.json) identify
the candidate. stage.py always marks isolated builds dirty. Its build ID
is cb3a372e2812fd5f7301c824ff12de2538df3cf9dd6e581edd7b03cff8cec2c0.
The opted-in isolated kernel test now injects 200 failures each in
descriptor installation and transfer-frame reservation. The former sees
the provisional epoch row and verifies restoration without a new FD.
The latter verifies an empty publication array before admitting a release.
No global OOM is induced.

## Generation 3 measurements (B1–B5)

The [numbered serial extract](vfs-lifecycle-01-evidence/gen3.txt) is from
one boot. The accompanying sync JSON joins full-log line numbers by PID,
incarnation and request, then checks terminal signal and parental data
verification. Files named gen2 or main are excluded. Results below report
the observed foreground activity. Each administrative inventory includes
the observing storagectl process. Background IPC includes reply waiters
outside VFS. Kernel and server samples were taken separately.

| Checkpoint | Observation | Status |
|---|---|---|
| 1 clean boot | Installed boot and boot-source markers. No synchronized owner heap sample. | PARTIAL |
| 2 service initialization | Trusted registration and isolated channel test. No service allocation baseline. | PARTIAL |
| 3 before mount | Device inventory, 38 owners with three FDs each. Worker tables empty. | PARTIAL |
| 4 after mount | Source 4 private mount visible. No immediate requested-byte sample. | PARTIAL |
| 5 before workload | Inventory at quick entry. 114 FDs. | PARTIAL |
| 6 during workload | Child inventories reach 118 with one service row. Busy unmount sees one description, handle, inode and 9-byte path. 15 inodes, 15 zones, five global handles, 193,464 bytes. | PARTIAL |
| 7 immediately after descriptor work | One empty orphan leaf retained at first unmount. 193,303 bytes, four global handles and 14 inodes and zones each. | PARTIAL |
| 8 after caller termination | Terminal events and parent verification. No atomic FD and heap receipt per exit. | PARTIAL |
| 9 detached completion | Exact service reply receipts. Controller subphase unobserved. | PARTIAL |
| 10 cleanup settlement | Compare final mounted inventory, descriptions, references, stat, file, detached and close slots with pre-workload entries. | PARTIAL |
| 11 cache quiescence | No MINIX data cache. Release receipts report zero mapping users. No separate global cache or allocator-capacity sample. | PARTIAL |
| 12 after unmount | All 100 ordinary releases returned to 192,232 bytes. | PASS |
| 13 after remount | 99 subsequent ordinary release entries at 193,247 bytes. No live inode pin. | PASS |
| 14 after desktop startup | 128 FDs and 192,262 requested bytes after each of three unmounts. The 204-byte difference remains unexplained. | PARTIAL |
| 15 orderly shutdown preparation | 114 FDs at last two inventories. Zero service rows, references, stat, file, detached or close slots. Pre-S5 lease vacant, zero pending blocks, mappings, retained data and flush obligations. | PASS |

[Owner comparison](vfs-lifecycle-01-evidence/owner-delta.txt) finds one
additional service relative to the 03B TTY. sunlight-docserv owns three
FDs at PID 37 on this boot. The live parent keeps its alias during the
child's three-stream start. That accounts for four additional entries.
During the busy rejection the 217-byte increase over clean mounted state
matches the native Arc, path and orphan leaf. Ordinary remounts reproduce
the clean 1,015-byte mount cost with no staircase in the post-release samples.

The native posix loop completed 1,000 cycles in 329,770 guest ms. It opened
independent descriptions, duplicated and closed aliases, linked, renamed,
unlinked, recreated, truncated and verified old and new bytes. The parent
also verified FD 199 after each of 100 independent UID 0 children reported
bad descriptor on attempted close. Overlap retained the last unlinked
reference across busy unmount. Five exact UTF-8 filenames were copied in
both directions with guarded publication. No writable FAT32 transfer was
attempted.

All 101 generation 3 main-boot lease settlements report 20,480 bytes of
retained controller storage and zero pending work and mappings. All 101
post-release samples, including shutdown, agree. The 1,319 kernel
inventories have zero dormant worker entries. These are point samples.
Zero sampled detached requests can coexist with observed detached replies.

[Exact SYNC join](vfs-lifecycle-01-evidence/gen3-sync.json) covers 1,001
child deaths. 394 were queued, 168 dispatched without reply and subsequently
settled with errno zero, 309 dispatched and already terminal, and 130 had
no pending SYNC. No unverified retirements or signal exits remain. The
309 terminal entries were still present when the caller retired. The
marker alone omits the reply errno. They count as terminal before
consumption, with no assertion about exact durable timing. Each parent
verified the child's byte through a fresh handle before cleanup. The child
timing loop uses a delay and is unsuitable for selecting a particular
device phase. Only the hosted cases deterministically select those phases.

### Offline and cold verification (B2–B5)

After confirmed S5, the [host check](vfs-lifecycle-01-evidence/gen3-offline.txt)
found no qcow2 errors. The GPT and installation record matched and the
extracted FAT32 ESP passed fsck.fat -n and the five-file manifest check.
The [preserved partition](vfs-lifecycle-01-evidence/fsck.txt) is
`media/orderly.img` in the isolated VM directory. It passed fsck.minix
-fls without repair. Its SHA-256 is
c4237e92d7970a64662626b51279b811106bcfba04ad292cb427a5d2d087c937.

The Linux [native3b](vfs-lifecycle-01-evidence/native3b.txt) check
compared expected bytes, exact names, link counts and allocation maps.
It found 14 allocated inodes, 14 data zones, no indirect zones and zero
allocated zero-link inodes. The [writecopy03b](vfs-lifecycle-01-evidence/writecopy03b.txt)
run wrote, synchronized, renamed, linked and remounted a disposable copy
read-only. Its extra inode and zone were expected. Both preserved the
original digest. These results establish orderly interoperability only.

The [first cold session](vfs-lifecycle-01-evidence/cold-interruption.txt)
was interrupted by host SIGTERM while typing another command after 64
denial rounds. No S5 or final statistics were recorded for that session.
The system, sentinel and test disk hashes matched their stopped pre-boot
values. The partition compared equal to orderly.img. The interrupted run
is excluded from totals and gives no crash-consistency credit.

### Independent callers (B5)

The [completed cold session](vfs-lifecycle-01-evidence/auth.txt) verified
keep.txt and all five byte names under UID 0. Reading ref yielded native.
An independent UID/GID 1000 desktop and TTY session ran four storagectl
processes with 32 rounds each. All 128 rounds rejected read, write-open,
link traversal, lstat, readlink, chmod and mkdir with Access. Chown was
Unsupported and earns no authorization credit. Mount and unmount returned
-1. An additional command used the actual live mount ID and failed.
Copy-out failed, the destination could not be opened and ordinary tmpfs
directory creation and removal succeeded. No test-disk writes occurred.
All stopped image hashes matched. Two signal exits in the auth log are
wayland and sunlight-pulse during session teardown, excluded from SYNC
counts. That shutdown sample had two global handles, 193,197 bytes before
release and 192,182 after. The difference from four-handle TTY inventories
has no complete owner breakdown.

### Storage observations (B4)

The main QMP interval covers foreground work before shutdown. Test-disk
deltas were 1,306,388 reads, 71,503 writes and 79,071 flushes with no
failed or invalid operations. These exclude boot and final S5. Explicit
SYNC workload adds flushes without writes. The hosted barrier trace also
shows five writes and five flushes for write3. Preserve ordering and
investigate the cost in MINIX-05.

The [fault configuration](vfs-lifecycle-01-evidence/read.conf) is external
to the guest. The known 18-byte payload was compared at byte 1,119,232
of the raw disk. QEMU blkdebug failed every read of LBA 2186.
[Serial receipts](vfs-lifecycle-01-evidence/errors.txt) show 200 exact
terminal DeviceStatus(1) errors with retired mappings. The native client
checked raw EIO and 18 unchanged 0xa5 bytes on each call. QMP counted 200
failed reads, zero writes and three flushes. Explicit detach succeeded,
with 114 FDs, no worker entries, zero service references and no pending
block work. All stopped hashes matched. The errors reflect terminal device status.
Transport timeouts were not injected.

| Native error cut | Status | Limit |
|---|---|---|
| Data read | PASS | Exact VirtIO status, client, completion, settlement and unchanged media |
| Write, allocation, metadata, directory mutation | NOT_RUN | No isolated native fenced-volume disposal protocol exercised |
| Flush, SYNC, unmount or orphan cleanup | NOT_RUN | An unresolved writable lease can refuse orderly S5. No forced shutdown to bypass that barrier. |
| Lost completion, uncertain DMA | NOT_RUN | No live controller timeout injected |

No hosted memory disk result substitutes for these native cuts. A safe
disposable controller fixture needs an independently verified drain or
terminal retirement path that preserves the failed medium for inspection.

### Desktop comparison (B2)

[One boot](vfs-lifecycle-01-evidence/desktop.txt) measured root TTY,
started the root desktop, returned to the retained TTY and repeated the
same mount, read and removal three times. The 114 to 128 increase matches
two sunlight-vortex-shell processes (48 and 50 with three FDs each),
wayland (49 with four) and sunlight-pulse (51 with four). Both signal
exits in the desktop join belong to the latter two during shutdown.
All 13 inventories have zero worker FDs and service references. Each
release has four global handles and no remaining mount handle or mapping.

The TTY heap moved from 193,073 to 192,058 bytes at release. The desktop
moved from 193,277 to 192,262 on all three releases. Both differences
equal 1,015. The extra 204 bytes appear across desktop activation even
without a cold boot or name-copy workload. They persist after removal
of the MINIX mount. The experiment narrows the interval but cannot name
the allocating object. The three equal samples cannot waive this gap.
The historical 2,075 bytes remain unreconstructable. Measure allocation
owners across session activation and background-service quiescence before
admission.

## MINIX-04 admission

**BLOCKED. VFS-LIFECYCLE-01 is PARTIAL.** A passing hosted check or
isolated slice does not close its parent gate. The 30-minute combined
final run is NOT_RUN because the required focused gates have not passed.
No earlier workload contributes to a final sustained result.

| Mandatory gate | Status | Evidence or remaining prerequisite |
|---|---|---|
| Final-close cleanup (B1) | PARTIAL | Live saturation with simultaneous exits, backend OOM, interrupted close and missing owner reply |
| Resource ownership (B2) | PARTIAL | Per-allocation, lease credit and stale-owner attribution |
| Resource settlement (B2) | PARTIAL | Missing synchronized census and unexplained desktop heap |
| Cancellation boundaries (B3) | PARTIAL | Native device execution, post-barrier and final-close rendezvous |
| Detached completion (B3) | PARTIAL | Native error and service loss during detached work |
| Request identity (B5) | PARTIAL | Native PID reuse, waiter recycling and late old-generation replies |
| Independent-process authorization (B5) | PARTIAL | Cross-user descriptor handoff, pending request ownership and supplementary groups |
| Native storage-error propagation (B4) | PARTIAL | Write and metadata faults, publication, cleanup and uncertain completion |
| Synchronization error handling (B4) | PARTIAL | Native failed flush, SYNC, unmount and settlement |
| Offline filesystem integrity (B4) | PASS | Orderly partition and ESP, Linux read and disposable write |
| Host-image integrity (B4) | PASS | Stopped qcow2 checks and unchanged guard |
| Final-generation native regression (B1–B5) | PARTIAL | List of deterministic cuts incomplete. Sustained run NOT_RUN |

All five starting blockers remain PARTIAL. No production-readiness or
crash-recovery claim follows from this work.

| Separate limitation | Status | Isolation boundary |
|---|---|---|
| FAT32 guarded publication | BLOCKED | No FAT32 transfer target. The system ESP is checked offline. Preserve refusal of unsafe fallback. |
| UI-TEXT-01A | PARTIAL | File bytes and link targets were verified independently. Rendering remains outside storage evidence. |
| Historical qcow2 incident | BLOCKED | Different image and UUID. Passing stopped checks cannot reconstruct the incident. |
| VMware storage drivers | BLOCKED | Only the isolated QEMU legacy VirtIO path was exercised. |
| Utilities | FAIL | Matching pre-change mock failures and timeouts are listed individually. Native storage checks use storagectl and independent Linux checks. |

The dedicated guest is stopped. The numbered serial selections retain
original log line numbers. Full logs and the isolated images remain local.
The evidence manifest covers the tracked receipts. The per-boot .sha256
files refer to local full serial logs. QMP deltas use stats3 for the
main candidate and named intervals for later boots. The first cold boot
has only a starting sample.
