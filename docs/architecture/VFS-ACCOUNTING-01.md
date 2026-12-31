# VFS-ACCOUNTING-01 · Resource ownership and accounting

**Final-close CLOSED · Resource accounting BLOCKED · MINIX-04 BLOCKED**

[Results](VFS-ACCOUNTING-01-results.json) · [Checksums](vfs-accounting-01-evidence/SHA256SUMS)

## Scope and comparable baselines

The checkout was clean at a05a02e55. After 1287ffdf3, a9fbf687a,
1fe28ce84 and 68724c77c changed receipt analysis and a05a02e55 recorded
the outcome. The four historical evidence inventories verified (33, 81, 30 and 47 entries). Preserve
[01B](VFS-LIFECYCLE-01B.md) generation 2, its 703 tests, 200 denied
teardowns, 17,000 ordinary closes, 3,400 pairs, 13,600 cuts, 215 remounts,
631.219 seconds, 217 equal samples, offline inspection and cold boot as
a distinct qualification. No cancellation, authorization, write failure
or crash admission follows from this work.

| Historical source | Comparable boundary within that source |
|---|---|
| [03B](MINIX-03B.md) bea87de2f generation 2 | Owner tables 111 before and after workload, 125 with desktop. Main 200 remounts at 193,247 and 201 releases at 192,232. Cold desktop and TTY comparison at four handles gave +204. A fifth handle coincided with +152. |
| [01](VFS-LIFECYCLE-01.md) 58f60fbbd generation 3 | Main workload after filesystem history, 99 clean mounted entries at 193,247 and 100 releases at 192,232. First populated orphan tree adds 56. In a separate desktop boot TTY 114 and 193,073 → 192,058, desktop 128 and 193,277 → 192,262. |
| [01A](VFS-LIFECYCLE-01A.md) 8d52c6586 generation 2 | 117 including observer, four handles, 193,073 → 192,058. |
| [01B](VFS-LIFECYCLE-01B.md) 1287ffdf3 generation 2 | 114 including observer after USB mouse exit, four handles, same clean release delta of 1,015. |

The equal 192,232 at the second desktop mkdir is incidental. Do not subtract main and desktop boots to assign an owner. The 03A
2,075-byte observation lacks synchronized allocation, handle, namespace
and session history. No reconstruction or repair of that historical image.
Its Files workflow is distinct from the clean desktop comparison.

## Canonical ownership and measurement matrix

Read each row as an independent view. The native syscall path samples
[physical task tables](../../kernel/src/arch/x86_64/syscall.rs) and
[registration](../../kernel/src/ipc/vfs_registration.rs) after completion.
The [service](../../services/vfs_server/src/main.rs) serializes dispatch.
Its [release samples](../../services/vfs_server/src/directory/attachment/native.rs)
straddle backend removal. These observations are ordered, not atomic.

| Resource and creation | Acquisition and current owner | Release, failure and settlement | Measurement and limits |
|---|---|---|---|
| Process FD on OPEN or DUP | [FdTable](../../kernel/src/process/fd_table.rs) slot in effective group owner's table. Alias retains description | Close, replacement, exec where applicable or reap consumes slot. Failed installation unwinds or compensates remote token | MINIX-FD by PID at device enumeration, owner_fds on inventory or unmount includes observer. Table capacity survives empty slots |
| Worker table on task creation | Shared lookup uses owner table. Dormant private entries stay with worker | Physical teardown must release private entries even if dormant | worker_fds counts physical entries outside owners. Never multiply effective table by thread count |
| Local open description and service proxy | Description ID carries alias references. Service row retains epoch and token | Last alias releases locally and transfers remote duty. Stale proxy may return EIO and still consume FD | description_counts in harness, service_rows and refs at native boundary. Proxy refs do not count backend opens |
| Ring 3 open and handle | Registration file table records caller and token, shared Arc<File> holds backend pin. Legacy handles can exist independently | CLOSE or authenticated retirement consumes row. Last Arc releases file. Refused receipt cannot execute CLOSE twice | file_census sums rows and distinct Arcs **within each registration table**. Global backend handle count includes other routes. Never add these views |
| Inode and orphan | Backend open slot pins inode independently of directory links. Unlink can transfer last ownership to open file | Last close takes slot before reclamation. Failed orphan staging fences writer and preserves unresolved obligation | MINIX opens, distinct inodes, path capacity, staged sectors and orphan diagnostics. Offline bitmap and link checks measure persistence |
| Mount, namespace and path receipts | Ring 3 installation binds slot, path, source and incarnation. Handles and retained directory references can block detach | Busy preserves ownership. Successful removal drops backend and path. Failed lease settlement cannot certify clean release | Mount ID, global and per-mount handles, namespace tests, vacant-slot budget. Live count excludes retired tags |
| IPC call and copied requests | Scheduler tracks call and reply wait. [Publication](../../kernel/src/ipc/vfs_registration/file.rs) owns bounded request and issuer identity until NEXT, reply and consumption | Pre-dispatch cancellation can discard eligible work. Accepted mutation needs authenticated completion or terminal containment | ipc_calls and ipc_reply_waits are broader than stat_slots and file_slots. Queue deadline does not bound accepted mutation |
| Detached or failed continuation | Runtime retains dispatched work across caller death. Exact live issuer consumes terminal failure after withdrawal | Completion reaps detached work, owner loss invalidates epoch. Never infer successful mutation from missing issuer | detached is a subset of file_slots. Match request, incarnation and reply for timing |
| Cleanup duties | Final proxy release transfers credit to tail. Failed install can use original OPEN frame | Service executes once, retries identical receipt once. Second refusal exits service and withdraws epoch. Uncertain storage remains quarantined | closes counts unreplied obligations within file_slots. 64 ordinary, 64 tail, 64 combined description/tail credits per epoch. Reserved scratch is separate |
| Block operation and mapping | Lease authority admits parent operation. Transport owns queue and DMA through hardware completion. Address space owns mapped pages | Drain command and release mappings before retirement. Lost committed owner leaves parent fenced even after drain | pending_blocks, transport_pending, mapping_users, retained_data and unresolved. No inference about all system mappings |
| Controller reserve | [VirtIO diagnostic](../../kernel/src/vfs_n1j_test.rs) charges four queue pages and one bounce page per retained controller | Survives idle and lease detach for controller lifetime. Uncertain DMA stays charged | (QUEUE_PAGES + 1) × 4,096 = 20,480 for measured parent. Neither per request nor VFS heap |
| Flush and writer staging | Ring 3 writer owns transaction, lease tracks pending flush and controller completes it | Discard failed pre-submission work or fence uncertain outcome. Successful final barrier and lease retirement required | before/after barrier categories, staged payload and flush_pending. Orphan barriers overlap writer categories |
| Heap and frames | [Kernel heap](../../kernel/src/memory/heap.rs) charges allocator use. [PMM](../../kernel/src/memory/accounting.rs) measures physical classes. [libc](../../sunlight-libc/src/alloc.rs) tracks service requested bytes and backing | Free on object drop or image destruction. Free blocks can remain mapped. Shared pages have multiple views | Kernel reusable equals free. Requested Vec capacity includes unused slots, excludes allocator padding. Backing, metadata, PMM frames and requested bytes overlap |
| Caches and reservations | tmpfs directory chunks hold 16 entries, names own separate buffers. PageIndex uses frames. MINIX orphan set owns tree nodes | Empty trailing chunks drop, outer capacity can persist within mount quota. Removed names can stay until last handle. Tree drops with mount | tmpfs defaults 4,096 inodes, 4,096-byte paths and 64 MiB payload quota. [Isolated heap test](../../sunlight-fs/tests/minix_heap.rs) measures one 56-byte empty leaf after 1,000 serial cycles, not a universal bound for populated trees |

## Desktop attribution

[Control](vfs-accounting-01-evidence/control.txt) and
[diagnostic boot](vfs-accounting-01-evidence/desktop.txt) each ran the
same comparison internally. At the installed root TTY enumerate devices,
mount 4 at /mnt/minix-test, check KEEP, detach and enumerate. Use Ctrl+F2
and authenticate Desktop, wait for the shell, return through Ctrl+F1
with TTY retained and repeat. Both boots independently gave 114 → 128
owner descriptors, 193,073 → 193,277 mounted and 192,058 → 192,262
detached at four backend handles. The instrumented inventory identified
PIDs 48 and 50 (Vortex, three each), 49 (Wayland, four) and 51 (Pulse,
four). One desktop inventory caught one file publication. The next had
zero. Ordinary IPC waits varied independently. No persistent desktop
service file row was required to produce the change.

| Ordered operation in generation 2 | Requested bytes after | Dynamic name bytes after | Ownership |
|---|---:|---:|---|
| Clean TTY detach | 192,058 | 170 | Four unrelated global handles remain |
| Session runtime CREATE (IPC label 18) | 192,193 | 209 | 96 vector bytes plus 39 runtime name bytes |
| MKDIR (file op 19) | 192,205 | 221 | /root/.theme |
| MKDIR | 192,232 | 248 | /root/.theme/sunlight-theme |
| MKDIR | 192,262 | 278 | /root/.theme/sunlight-theme/qt |
| Desktop detach | 192,262 | 278 | Same active names and vector |
| Session runtime RETIRE (IPC label 19) | 192,223 | 239 | Empty vector retains 96, three home directories retain 69 |

The [service handler](../../services/vfs_server/src/main.rs) records
the authenticated session ID, epoch and UID. First push reserves four
24-byte tuples. RETIRE removes the matching row after gateway shutdown.
Capacity survives for reuse until VFS exit. This single-desktop run
never exceeded one live row. The [broker](../../kernel/src/capability/sessions.rs)
limits live sessions to 16. With successful retirement and no stale rows,
doubling from four to sixteen caps tuple space at 384 bytes. There is no
independent hard cap in the Vec. A failed runtime retirement must keep its
obligation visible. Do not extrapolate this bound to arbitrary accumulated
unretired owners or service loss.

[Sessiond](../../services/sunlight-sessiond/src/main.rs) requests the
UID directory and a per-generation cookie. Root uses 11 bytes for
/run/user/0 and initially 28 for the cookie path, with two decimal u64
fields of up to 20 digits each. Root's two names therefore cost at most
77 bytes per single live generation. Cookie contents and page-index
storage use separate pages. The [theme provisioner](../../services/sunlight-vortex-shell/src/main.rs)
issues exactly the three corresponding 0700 mkdir calls. These are live
tmpfs metadata for user settings until removal or filesystem destruction.
Repeated provisioning accepts existing directories. The path lengths
give 69 bytes once for this home, bounded generally by tmpfs quota and
path length. No name or secret was logged. Attribution uses operation
codes, byte increments, source, hosted path replay and retirement.

**204 = 96 + 39 + 69**. [Twenty complete cycles](vfs-accounting-01-evidence/desktop.json)
used the normal shelf logout and confirmation. Each had SHELL_READY, four
distinct process reaps, retirement and LOGOUT. Eight released 39 bytes,
twelve released 40 as the decimal suffix widened. All twenty returned to
192,223 with zero runtime rows, zero service files and two mounts.
The TTY remained available through Ctrl+F1. After the last logout an
attempted census went to the login form. Returning to TTY before repeating
the command yielded the actual receipt. No failed login counted as a cycle.
The analyzer rejected a copy missing PID 48's reap. The 2,075-byte
historical change did not recur here.

## Mount capacity and VFS-MOUNT-ID-01 — Mount Identity Lifecycle and Long-Running Scalability

[Install and lookup](../../sunlight-fs/src/vfs.rs) reserve two handle
kind bits, 21 local bits (16 generation and 5 slot) and nine mount bits.
Eight simultaneous slots start with tags 0 through 7. A successful install
consumes the current tag and advances its cursor by eight. Local mount ID
is tag + 1. The storage token also carries registration identity. Removal
releases occupancy and the mount object but never rewinds the cursor.
Vacant slot i contributes 1 + floor((511 − next[i])/8) if next[i] ≤ 511,
otherwise zero. A mounted slot contributes zero to this particular budget,
even if it has future tags after removal. Hence the instantaneous count
can jump down by 64 at mount and up by 63 at the first detach.

[Preflight](../../sunlight-fs/src/vfs/attachment.rs) rejects exhaustion
before [lease acquisition](../../services/vfs_server/src/directory/attachment/native.rs).
The older eight-bit ceiling was changed by 55ecf855c in [03A](MINIX-03A.md). The 512 possible incarnations are partitioned by slot. Two protected
mounts leave 384 installations across the other six slots in this guest.
The [disposable run](vfs-accounting-01-evidence/cap.txt) mounted once
and invoked cycles four times. Three groups succeeded, the fourth
detached ID 512 and could not install number 385. Internal
Filesystem(TooManyOpenFiles) maps to PREPARE errno 5 and storagectl
exit 1. Inventory and S5 still succeeded. No old handle was revived.

This is a scalability limit, independent of free heap, FD pressure and
device type. A desktop with removable media or server cycling volumes
can permanently exhaust a boot's eligible slots. There is no supported
live reset in this configuration. Orderly reboot creates a fresh VFS.
Other occupied slots, prior mounts and additional attachments reduce
the available workload. MINIX-04 must budget every successful installation
including setup and recovery per boot or wait for VFS-MOUNT-ID-01.
Do not assume 384 remounts after the first mount. Follow-up must preserve
stale file handles, namespace pins, storage tokens and issuer epochs
across reuse and prove behavior at generation wrap. No capacity or
identity change here.

## Diagnostic boundary and cost

[Sampler](../../services/vfs_server/src/accounting.rs) runs only in the
copied storage service with both SUNLIGHT_MINIX_RW and
SUNLIGHT_VFS_LIFECYCLE_TEST set to 1. It samples libc after dispatch.
There is no hook in alloc, free or teardown, no new IPC operation and
no pointer, filename, content or credential in the added serial output.
The first 512 changed non-checkpoint observations, plus explicit ready,
storage and session receipts, use a 256-byte stack string. No history is
kept in guest memory. The left heap value is the preceding sample even
after logging is capped. The initial zero is a sentinel. A retention
drain may cover more than one operation. These are boundary measurements,
not an allocation log or continuous peak monitor.

[Measured cost](vfs-accounting-01-evidence/overhead.txt) from a release
service relink with strip disabled, matching the installed service .text
SHA-256, is 3,003 bytes for the sampler body, two eight-byte static counters,
544 bytes of immediate stack reservation plus five register pushes. The
body size excludes call sites and shared formatters. heap_stats takes the
existing heap lock and walks the free list. Emitted samples scan mount
slots, dynamic names and the file tables. Logging and emulation affect
elapsed times. No isolated CPU percentage is claimed. Desktop serial
cost was 567 records and 52,153 bytes including LF. No additional requested
heap at matched TTY and desktop releases. A separate release service
with both switches absent contained neither sampler symbols nor the log
marker. The whole service size difference includes other test fixtures.
The ordinary kernel check passed. The ordinary configuration was not
deployed to the protected development guest.

The kernel [selected prologues](vfs-accounting-01-evidence/stack.txt)
still give 5,336 + 6,216 + 216 + 248 + 352 + 0 = 12,368 bytes along the
01B copy failure path. This excludes saved registers and interrupts.
No change to the ABI, release admission, lease rules or controller.
The only kernel source edit adds hosted assertions.

## Retention and comparable checkpoints

[Native layouts](vfs-accounting-01-evidence/layouts.txt) come from
cargo rustc for the bare-metal release service library with
vfs-c2e-candidate, vfs-c2i1-candidate, vfs-persistent-kv and
boot-resources, using -Zprint-type-sizes. Layout sums corroborate
the observations rather than identifying historical allocations by size.

| Boundary | Measured owner and settlement evidence |
|---|---|
| 1 Boot | BIOS installation and payload markers. No Ring 3 owner exists at kernel entry. An atomic cross-owner boot census is unavailable |
| 2 Core | Service ready at 188,455 requested bytes, 111 tmpfs **name bytes**, two mounts, no session or service file. Later two OPENs with 26 and 33 additional name bytes leave 188,514 after CLOSE. Names stay charged to tmpfs, no file rows |
| 3 TTY | Shell chdir and retained context add 56 bytes, consistent with policy Arc of a 40-byte DirectoryPair plus two reference counts. Pair pins root and cwd through replacement or retirement. Distinct from the orphan tree |
| 4 Before mount | 188,570 requested, 170 name bytes, no service file, 384 available identities. Root TTY descriptor inventory includes storagectl |
| 5 Mount | PREPARE to 193,073 with two published slots, then three after PUBLISH. The first 4,503 includes 3,488 bytes of reusable storage preparation capacity |
| 6 Before workload | KEEP checked, four global handles at release. Detach and mount again to isolate first-use costs |
| 7 During | [Example](vfs-accounting-01-evidence/det.txt) at 193,073 → 193,229 → 193,385, service rows/distinct descriptions 0/0 → 1/1 → 2/2. Alias retained access after first FD closed. Pressure reached 64 ordinary slots with two tail obligations |
| 8 Command completion | Each release command checked KEEP after removing six temporary hard links. Use the last dispatch and following inventory as brackets. TTY exit itself has no synchronous cross-owner heap sample |
| 9 Exit | 117 owner entries during child inventory. Example PID 49 exited with KEEP, 44 user frames and eight table frames reaped, retention drain dropped 193,234 → 193,073 and 1/1 → 0/0 |
| 10 Detached completion | Current hosted SYNC retained one detached mutation, no CLOSE obligation, then zero publications and one owner retirement event. Copied memory-disk cases cover dispatch through reply. Historical [native join](vfs-lifecycle-01-evidence/gen3-sync.json) separately records 168 detached successes. Zero sampled native slots alone cannot prove this transition |
| 11 Final CLOSE | Example token 25, request 173, failed NEXT and one rejected acknowledgement then errno zero, 1/1 → 0/0. Two 156-byte allocations unwind separately |
| 12 Quiescence | Repeated mount inventories and last settled dispatch before detach. No general cache drain API. No forced eviction or arbitrary sleep used as proof |
| 13 Unmount | Normal clean 193,073 → 192,058. Zero mount handles, inode refs, staged sectors and orphans. 14 inodes and 14 zones. Controller reservation stays charged |
| 14 Remount | Same 1,015-byte cost. Release IDs 3, 11, … advance even at equal heap and zero file rows |
| 15 Before desktop | Refer to same-boot TTY detach and device census, with preparation vector already warm |
| 16 Desktop | 128 entries, no worker entries. Name and session deltas above |
| 17 Logout | 114 entries at post-logout inventories. No service file or session row, 239 dynamic name bytes, 96 tuple capacity bytes |
| 18 Shutdown | S5 requires zero descriptions, proxy refs, pending blocks, transport work, mapping users, retained data and flush obligations, vacant parent and settled service. No post-image heap inference |

The [preparation vector](../../services/vfs_server/src/directory/attachment/native.rs)
holds a 24-byte caller, two u64 fields and a 3,448-byte Ready. Its
first allocation is one large element. A single writable parent and
serialized prepares in this fixture permit one live preparation. Removal
uses swap_remove. The allocation remains through detach for the service
lifetime. Larger configurations must budget simultaneous prepared leases.
The recurring 1,015 matches backend 864, device 104, lease Arc 24,
captured generation 8 and path 15. The native 152-byte description plus
a four-byte local path accounts for each pressured open. KEEP uses nine
path bytes. There is no need to clear a live reservation to obtain equality.

## Reproduction and isolation

* [Before](vfs-accounting-01-evidence/before-offline.txt), [control](vfs-accounting-01-evidence/control-offline.txt)
  and [build](vfs-accounting-01-evidence/build.txt) identify the fresh
  private 4 GiB installation in .vfs-lifecycle-01.accounting. Host free
  space was 191 GiB. VM a42b197b-c114-4145-bff8-a9fdb7bfb884,
  installation 1431a452-6a67-413b-bf3d-4af52f511d4c, data PARTUUID
  87F4AE80-8AA5-4F51-894F-8EA307C48902, sectors 2048–18431.
  Only disposable test and read-only guard data and existing installer
  media were copied. No installed system disk was cloned. Daily VM,
  VMware, historical media and installer defaults were left alone.
* Generation zero had an installation marker, a checked ESP matching
  extracted media and orderly S5. [No staged manifest or running digest](vfs-accounting-01-evidence/init-version.json)
  was available on the bootstrap image. It receives no qualification credit.
  Incrementally deploy the preserved 1287ffdf3 staging pair to establish
  a verifiable pre-candidate control. The [first control boot](vfs-accounting-01-evidence/control-failed.txt)
  stopped before service admission when storagectl could not open fstab.
  Paused and quit before any committed test mount. Both raw hashes were
  unchanged and qemu-img check passed. No S5 credit, cause unconfirmed.
  The repeat boot passed. Compare staged, installed and running hashes
  before the next deployment. These are kernel-reported payload markers
  and independent ESP digests, not live memory hashes.
* Build 52336dab8 offline via tools/alpha-release.sh with
  SUNLIGHT_ARTIFACTS_ONLY=1 and both diagnostic switches above. Set
  SUNLIGHT_DEV_HOME to the default fstab, newline and the exact last
  row in build.txt. Between control and diagnostic archives only fstab
  differs, by one trailing newline. Stage using tools/minix/stage.py
  with the selected isolated installation and revision. The helper
  conservatively marks dirty. Deploy using tools/vm/dev.sh deploy.
  Subsequent changes were tests, host tools and documentation.
* Use Q35 BIOS, two max TCG CPUs, 4096 MiB, no network, IDE system
  disk and two legacy VirtIO devices. Hold the installed running lock,
  start paused, validate QMP UUID and all three filenames, read-only
  flags and cache properties before cont. directsync means direct true,
  writeback false and no-flush false. Every credited boot matched the
  installation marker and dev.sh version. The capacity boot alone used
  cap.raw, byte-identical to test.raw before and after the run. Full
  serial logs and host transcripts are local under target/accounting.
  The shared QMP helper now selects the installed cursor's opaque pixels
  and uses raw frames for long moves. It does not change the guest UI.

## Hosted and deterministic results

[Hosted](vfs-accounting-01-evidence/hosted.txt) on offline
x86_64-unknown-linux-gnu totals **706** distinct passes. Run the
tools/tests/fd-description manifest (25), tools/test_vfs_registration_host.py
(165) and tools/minix/rw.sh with MINIX_FIXTURES set to the checked
directory. FS library 163, IPC 207, service 116 plus three explicit
ignored MINIX cases, immutable four, writable 22 and isolated heap one.
The focused final FS and registration runs replace their earlier counts.
Coverage includes shared-table reuse, alias and exit rollback, the
detached and CLOSE projections, pending completion and mapping cancellation,
ordered last-handle name reclamation, tree retention, repeated runtime
directory teardown and exhaustion with busy and stale IDs. Hosted
fixtures do not certify controller timing.

[Deterministic](vfs-accounting-01-evidence/det-series.json) and
[census](vfs-accounting-01-evidence/det-census.json) cover two release
commands and 101 remounts. The [client](../../sunlight-utils/src/bin/storagectl/minix.rs)
made 2,000 ordinary closes, 400 pressured pairs with alias checks, 1,600
injections and 100 child exits. All 102 explicit detaches and mounted S5
returned to four handles and 192,058 requested bytes. Five other EBADF
receipts occurred outside measured cohorts. Earlier owner retirement is
possible. They get no successful CLOSE credit. Paired tokens held by one
client and overlapping parent/child lifetimes do not demonstrate two
simultaneously exiting issuers.

Run tools/minix/settlement.py with each serial and its own version JSON.
Use --desktop for session correlation, --series for release cohorts and
--resources for clean mount, inode, barrier, lease, inventory and budget
checks. The resource analyzer rejects a trace missing release ID 512.
The counters are specific to this fixture. Do not apply its hard-coded
path, heap and topology expectations to unrelated installations.

Two additional hosted replays of the same three MINIX service tests
enabled the census assertions. The storage replay used vfs-c1e2-test
and the channel replay used vfs-c2e-candidate, vfs-c2i1-candidate and
vfs-persistent-kv. Both went from three rows sharing two descriptions
to one and then zero. Two handles referenced one inode, then one
handle remained through unlink and a refused unmount, then the fixture
returned to its original inode and zone counts. The hosted description
allocations were 136 and 160 bytes respectively. Neither is the native
152-byte layout. The [registration runtime](../../services/vfs_server/src/runtime.rs)
keeps up to four epoch entries, including retired policies for replay
protection. Each file table has 64 rows. Duplicated and inherited rows
can share an Arc across owners. Token uniqueness alone does not count
descriptions. The [kernel pools](../../kernel/src/process/fd_table.rs)
reuse vacant rows and can retain vector capacity after the live row
count drops. That capacity is outside the service heap.

## Focused endurance and integrity

The desktop, capacity, deterministic, pre-endurance and endurance boots
each reported the same generation 2 payload, 188,455 at service ready
and 193,073 → 192,058 at first clean release. The fifth measurement
preceded the monotonic timer. These boots share the same installation.
The capacity test used its separate identical data fixture.

[Elapsed](vfs-accounting-01-evidence/elapsed.txt) ·
[Release cohorts](vfs-accounting-01-evidence/end-series.json) ·
[Owner census](vfs-accounting-01-evidence/end-census.json) ·
[Block counters](vfs-accounting-01-evidence/blockstats.json)

After setup detach and remount, finish whole TTY groups until elapsed
host monotonic time exceeds 600 seconds. Each group runs storagectl
minix 4 release and storagectl mounts with a remount interval between
them. The first interval uses cycles (100), the other thirteen use
detach and mount. Timing includes command input and response. The
first release had already isolated first-use capacity before timing.
The boot-only isolated kernel Runtime receives no workload credit.

| Measurement | Result |
|---|---|
| Continuous interval | 622.106 s, 14 groups, one payload |
| Ordinary closes, pairs, fault injections | 14,000 / 2,800 / 11,200 |
| Child exits | 700 correlated. All 700 child inventories had 117 owner descriptors |
| Measured receipts | 22,400 errno zero including 2,800 compensations. Fifteen other EBADF receipts outside the cohorts receive no success credit |
| Remounts and consumption | 113 workload remounts. Setup plus workload used 115 identities. 269 left after S5 settlement |
| Release and quiescence | All 114 explicit detaches at 114 owner entries. All 115 releases including S5 at 192,058 bytes and four global handles |
| Sampled maxima | Two simultaneous service rows and two distinct descriptions, two tail obligations under 64 ordinary slots. No worker FD, proxy ref, stat, file, detached or pending CLOSE in the post-operation inventories. Peak between samples is not inferred |
| Diagnostic traffic | 1,717 added service records, 159,875 bytes including LF across the boot |
| Test disk deltas | 4,311,790 reads, 504 writes, 843 flushes. System and guard operation counts unchanged |

For [stopped inspection](vfs-accounting-01-evidence/end-offline.txt)
use qemu-img check, sfdisk --verify and vm_install.layout. Extract
the system ESP, run vm_install.verify_esp (fsck.fat -n and five hashes
plus manifest) and read the MINIX partition using dd with 512-byte
sectors, skip 2048 and count 16384. Run fsck.minix -fls without repair
and tools/minix/verify.sh in native3b mode with independent read-only
Linux. Compare [nine payloads](vfs-accounting-01-evidence/end-payloads.tsv)
including the symlink with [baseline](vfs-accounting-01-evidence/before-payloads.tsv)
and the 01B cold records. TSV columns are phase, inode, first zone,
size and SHA-256. For this single-zone fixture use inode offset
4096 + 64 × (inode − 1), size at +8 and zone at +24 in 1,024-byte units.
The census found 14 allocated inodes, 14 data zones, zero indirect zones
and no allocated zero-link inode. Metadata writes can change the raw
test disk digest relative to the starting image. No repair was run.

[Cold boot](vfs-accounting-01-evidence/cold.txt) verified KEEP,
five UTF-8 names and native through ref. It detached and reached S5.
[Repeat inspection](vfs-accounting-01-evidence/cold-offline.txt) and
[hashes](vfs-accounting-01-evidence/cold-payloads.tsv) passed. System,
data and guard digests were identical across the final two stopped
inspections. The guest is stopped with media preserved. This establishes
orderly persistence only.

## Admission

| Mandatory gate | Status | Evidence or gap |
|---|---|---|
| Resource ownership matrix | PASS | Creation, custody, retirement and measurement documented above |
| Descriptor accounting | PASS | 114/117 TTY and child, 128 desktop, 114 after logout. Worker entries zero |
| Open-description accounting | PASS | Hosted 3/2 → 1/1 → 0/0 and paired native 2/2 → 0/0 |
| Service reference accounting | PASS | Proxy references and registration rows settled independently |
| Pending request accounting | PARTIAL | Current hosted detached transition and native boundary counts. No current native receipt joined across detached completion |
| Cleanup obligation accounting | PASS | Tail retry, compensation, child reaping and barrier receipts |
| Mount and inode accounting | PASS | IDs, zero handle and inode pins, orphan and bitmap checks |
| Controller buffer attribution | PASS | Five retained pages per measured VirtIO controller |
| Desktop 204-byte difference | PASS | 96 tuple capacity, 39 session names, 69 home names |
| Current unexplained growth | PASS | No unexplained growth at measured comparable checkpoints |
| Legitimate retention | PASS | Named bounds for observed configurations and lifetimes |
| Mount identity ceiling | PASS | 384 releases with zero budget, then refused reservation. Scalability follow-up required |
| Focused native endurance | PASS | Whole groups through the ten-minute threshold on generation 2 |
| Independent offline integrity | PASS | Stopped host, ESP, MINIX, nine hashes and cold verification |
| Final-close regression | PASS | Exact release cohorts, hosted regression and unchanged selected stack reservations |

**Final-close admission CLOSED** for the 01B contract. No regression
identified. **Resource accounting admission BLOCKED** on the current
installed checkpoint after detached completion. Automatic approval review
rejected the proposed killed-child SYNC probe as cancellation work.
The isolated guest did not run that probe. To close this gap obtain
approval for a bounded fixture on the same payload and correlate one
accepted request across retirement, exact PID/incarnation and request
ID, terminal reply, owner cleanup and a post-completion census. Verify
the released lease and inspect the stopped medium. The hosted checks and
the earlier 01 native receipts cannot substitute for that installed
observation. No full cancellation timing matrix is required for this
specific accounting question.

**MINIX-04 remains BLOCKED** pending accounting, independent cancellation,
write and flush failure, synchronization and authorization gates and
MINIX-ADMISSION-01. The integrated 30-minute workload remains reserved.
No leak was established in the attributed 204 bytes. The historical
2,075 bytes remain unresolved separately. The mount limit is real and
must be budgeted. MINIX stays experimental and installer defaults are
unchanged.
