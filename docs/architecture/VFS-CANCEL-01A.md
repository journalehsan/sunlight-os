# VFS-CANCEL-01A · Native lifecycle observations

**Native cancellation BLOCKED.** The installed guest returned a successful detached SYNC
receipt for request 243 after reaping its issuer. None of the three mandatory storage
timings can be located in the trace. Ten-minute endurance is **NOT_RUN**.

[Results](VFS-CANCEL-01A-results.json) · [27 checksums](vfs-cancel-01a-evidence/SHA256SUMS) · [Prior report](VFS-CANCEL-01.md)

Final-close stays **CLOSED** and resource accounting stays **CLOSED, 15/15**.
MINIX-04 stays **BLOCKED**. No confirmed production defect. No changes to guest
code, ABI, stack reservations, barriers, authorization, experimental MINIX status
or installer defaults.

## Review and observation contract

Started at clean c787b93ab, the original report. [Rechecked inventories](vfs-cancel-01a-evidence/history.txt)
cover [03B](MINIX-03B.md) host integrity and retained releases,
[01](VFS-LIFECYCLE-01.md) copied ownership, [01A](VFS-LIFECYCLE-01A.md)
receipt retry and quarantine, [01B](VFS-LIFECYCLE-01B.md) terminal withdrawal,
[accounting](VFS-ACCOUNTING-01.md), its [closure](VFS-ACCOUNTING-01-addendum.md)
and [cancellation](VFS-CANCEL-01.md). No intervening guest changes.
The only changes under kernel, services, IPC and sunlight-fs between the recorded
build revision and initial HEAD were hosted tests.

Use the existing [copied channel](../ipc/vfs-file-channel.md) identity within one
verified boot. Preserve service endpoint, PID, incarnation, address-space generation
and epoch, caller PID and incarnation, operation and request ID. Keep lease, controller
command and covered write generation distinct. Give each observation a source,
serial line and available identity fields. An absent field stays unknown. Serial
order orders observations only. No global snapshot, unique device mapping from
temporal proximity, or delegation guarantee follows. Reuse, transfer and revocation
across users belong to VFS-AUTH-01.

| Boundary and authority | Native record and correlation | Capability, gap and minimal additional observation |
|---|---|---|
| Admission · [syscall 153](../../kernel/src/arch/x86_64/syscall.rs), sys_file_sync → sync_service_file | FD and issuer checked, scheduler park and Publication in kernel. No ordinary SYNC admission record | Record successful park with exact channel key |
| Dispatch · [file runtime](../../kernel/src/ipc/vfs_registration/file.rs), authenticated NEXT | MINIX-SYNC retire samples PID, incarnation, ID, dispatched and replied | Snapshot only. Record successful copyout separately from marking delivery |
| Execution · [Ring 3 dispatcher](../../services/vfs_server/src/runtime.rs), [open description](../../services/vfs_server/src/open.rs) | VFS-N1J authenticated owner and VFS-ACCT deltas. No per-SYNC entry | Record keyed handler entry and bind only its own device calls |
| Device outstanding · [lease control](../../kernel/src/vfs_n1j_test.rs) 0x101/102/103, [VirtIO](../../sunlight-virtio/src/blk.rs) | Acquisition identifies parent, source, extent, lease and registration epoch. QMP supplies totals | Need outstanding ticket and command generation at issuer retirement, with buffer and mapping custody |
| Device completed · [try_execute and try_barrier](../../kernel/src/vfs_n1i_test.rs) | Typed outcome and exact command checked internally. VFS-N1O settlement is lease-wide | Record typed completion against the request, distinct from authority completion |
| Filesystem result · Ring 3 operation return | No keyed result before file_reply. Parent data_verified covers its own checks | Record operation errno or byte count before encoding a reply |
| Required durability · [MINIX writer](../../sunlight-fs/src/minix/writer.rs) and [attachment](../../services/vfs_server/src/directory/attachment/native.rs) | Before/after barrier counters by mount and purpose. No per-request final barrier receipt | Bind successful VirtualBarrier through the prior generation and successful complete_flush to the writer's required purpose |
| Publication · kernel authenticated REPLY | MINIX-SYNC settled gives detached ID, PID, incarnation and errno. A replied flag can include failure | Record validated acceptance with disposition for live and detached cases |
| Caller completion · exact continuation | TTY exit and parent verification have no live SYNC ID | Record live consumption separately. No wake owed for a detached result |
| Detached completion · retirement, scheduler and kernel | retire → terminal with incarnation, process_reaped with PID, settled with exact tuple. Reaping can precede or follow reply | Join only unambiguous child lifetimes. Include service epoch directly on both SYNC records for multi-generation traces |
| Settlement · independent owners | VFS-ACCT, MINIX-CENSUS, VFS-N1O and VFS-SHUTDOWN check descriptions, pins, staging, leases, controller and S5 | Ordered cohort snapshots. Keep individual request completion separate from final drain |

The authority retains the ticket while the controller owns outstanding storage.
Caller retirement cannot release DMA. A failed operation may have applied sectors.
A live writer fences on failed flush, and advances the purpose counter only
after success. For explicit SYNC, the operation itself calls the barrier. A
completed data write, a completed flush command, accepted authority transition,
writer return and kernel reply are different facts. A SYNC alone need not issue
a data write. The parent performs its own sync and cleanup after child exit.

The existing [fixture](../../sunlight-utils/src/bin/storagectl/minix.rs) waits for
a visible write and sleeps 10 ms. It has no supported rendezvous inside the
handler. The lease call carries no copied file request ID. Control 0x105 is a
separate test path, rejected by the N1O guard. No alternate interruption
mechanism was used. Logging adjacent events or adding delay would still leave
ambiguous cuts. Qualification requires a trusted facility that directly observes
retirement with the same operation outstanding, after device completion before
filesystem completion, and after the last required barrier before publication,
on separate trials. Each needs a correlated terminal outcome and drain.
No available installed control establishes these conditions.

## Diagnostic change and cost

[settlement.py](../../tools/minix/settlement.py) adds optional offline
`--lifecycle` analysis to the existing checker. Use one complete serial and its
matching dev.sh version JSON. It checks build markers, one authenticated
registration, ordered acquisition, drain and release for every lease, first-lease
child intervals, unique PID reaps, detached receipts and the existing resource
matrix. Reused PIDs with ambiguous reaps, overlapping child intervals, duplicate
IDs, missing settled replies and changed epochs cannot earn credit. The
registration is boot context, never a reconstructed SYNC epoch. A child without
a retirement record supplies no cancellation evidence. Concurrent CLOSEs use
the separate `--series` join by epoch, token and request.

[Cost](vfs-cancel-01a-evidence/overhead.txt) for a single 1,467,432-byte log
was 64 ms default and 66 ms with the additional checks on this host. These
single timings measure offline processing only. Limits are 8 MiB, 100,000
newline delimiters and 12 verified children. The existing six SYNC lines took
458 bytes, cold zero. Accounting produced 999 records and 92,393 normalized
bytes. No new guest instructions, allocations, retained events, control surface
or scheduling points. Existing serial logging can perturb timing. No estimate
of uninstrumented device latency is claimed.

[Hosted receipts](vfs-cancel-01a-evidence/hosted.txt) · [New tests](../../tools/minix/test_settlement.py).
Offline x86_64-unknown-linux-gnu, rustc nightly 8954863c8. Cargo test with
tools/tests/fd-description manifest 25, tools/test_vfs_registration_host.py
with vfs_c2e_candidate and memory disk 167, tools/minix/rw.sh with verified
MINIX_FIXTURES FS 163, IPC 207, server 116 plus 3 ignored run separately,
immutable 4, writable 22, heap 1. **708 Rust passes** including allocation
failure, terminal refusal, fencing, stale reply and retained CLOSE cases.
Python unittest discovery in tools/minix adds **10 passes** including
interleaved IDs, missing receipts, errors, series bound and absent diagnostics.
Initial synthetic ready record omitted files. Corrected the fixture before
the final run. Hosted results give no native timing credit.

## Isolated candidate and cache finding

[Before](vfs-cancel-01a-evidence/before.txt) · [Run](vfs-cancel-01a-evidence/run-version.json) · [Cold](vfs-cancel-01a-evidence/cold-version.json)

Reused .vfs-lifecycle-01.accounting under running.lock, VM
a42b197b-c114-4145-bff8-a9fdb7bfb884, installation
1431a452-6a67-413b-bf3d-4af52f511d4c, generation 2, alpha-minix,
52336dab8 with recorded dirty=true, SUNLIGHT_MINIX_RW and
SUNLIGHT_VFS_LIFECYCLE_TEST enabled. Staging and ESP digests independently
match both boot markers. Build ID
`a1b1c75c8d1f49d07b2c224eb18f116da9b04f25133668ca96d16ac3c350171a`.
No rebuild or deployment. Host free space 189 GiB. Q35 BIOS, 4096 MiB,
two max TCG CPUs, no network, IDE qcow2 system, read-only guard, raw
VirtIO source 4 parent 3 PARTUUID 87F4AE80-8AA5-4F51-894F-8EA307C48902.

The previous directsync launch matched [paused](vfs-cancel-01a-evidence/run-paused.json)
and [cold paused](vfs-cancel-01a-evidence/cold-paused.json) checks.
[Live](vfs-cancel-01a-evidence/run-live.json) and [cold live](vfs-cancel-01a-evidence/cold-live.json)
both showed writeback true on the VirtIO disks after initialization. System
writeback stayed false. All three kept direct=true and no-flush=false.
The legacy driver accepts FLUSH and does not negotiate configurable WCE.
This configuration supports orderly explicit flush observation on a fixed raw
extent without qcow2 allocation changes on that extent. It cannot certify
write-through acknowledgements, crash persistence or physical durability.

Two preflights excluded. The [first](vfs-cancel-01a-evidence/preflight.json)
reached S5 before any test mount. Explicitly disabling config-wce, write-cache
and x-enable-wce-if-config-wce prevented required storage admission. The
binding requires flush support. No per-feature failure receipt identifies
the precise refusal. [Counters](vfs-cancel-01a-evidence/no-wce.json) showed
one system and one test boot write, no fixture lease. ACPI and login shutdown
did not settle this stalled boot. Approved QMP quit ended it. [Reinspection](vfs-cancel-01a-evidence/recheck.txt)
matched all original media hashes and integrity checks before reuse.
Both credited boots completed guest-requested S5. [Context](vfs-cancel-01a-evidence/context.txt)
includes the two preflights and full local serial digests.

## Native results

[Numbered serial](vfs-cancel-01a-evidence/run-serial.txt) · [Join](vfs-cancel-01a-evidence/lifecycle.json) · [Detached census](vfs-cancel-01a-evidence/detached.txt)

At the installed TTY, inventory, mount 4 at /mnt/minix-test, check KEEP and
list mounts. The approved bounded killone series stopped at the first detached
receipt after five attempts, each followed by inventory. Registration endpoint
1, service PID 3 incarnation 50 address space generation 25 epoch 1, lease 1.

| PID / incarnation / ID | Observed retirement and result |
|---|---|
| 48 / 97 / 102 and 51 / 100 / 131 | Undispatched and unreplied. Prior write remains visible |
| 54 / 103 / 162 and 57 / 106 / 206 | Dispatched and terminal. Individual errno unavailable |
| 60 / 109 / 243 | Dispatched unreplied line 14992, terminal 14995, reaped 14999, accepted detached errno 0 at 15002, parent verified 15009 |

All five children exited 137. No matched child received a second receipt.
The final attempt moved from 117 owner descriptors to 121 with one proxy
row, reference and file slot, then back to 117. Service files went 2/2 →
1/1 → 0/0. Those observations bracket work and cannot identify the precise
FD count at retirement. Both boots retained the xHCI mouse service that
exited in the prior 114 baseline, consistent with three standard descriptors.
No per-process FD split is claimed. The 50 release children coincided with
50 inventories at 120. Every ordinary detach had 117 owner and zero worker
descriptors, rows, refs, stat/file slots, detached requests and owed closes.
Five detach samples included an unrelated or unattributed IPC call, with
zero file slots. Final controller pending, mapping users, retained data and
flush obligations were zero. Fixed queue and bounce reservation 20,480 bytes.

First mount explicit barrier count 72, unmount 0 → 1, no fencing, staging,
orphan or inode references. [After SYNC](vfs-cancel-01a-evidence/after-sync.json)
143 cumulative test flushes. [Before shutdown](vfs-cancel-01a-evidence/run-end.json)
328,468 reads, 107 writes, 482 flushes including boot. No individual durability
credit from these counts.

After detach and remount, [release receipts](vfs-cancel-01a-evidence/release.txt)
and [series](vfs-cancel-01a-evidence/series.json) cover 1,000 ordinary CLOSEs,
200 overlapping pairs in one client, 800 faults, 200 compensations and
50 child exits. No simultaneous multi-issuer cancellation claim. Four
separate EBADF acknowledgements per boot excluded. Same 01B stack path
and 12,368 selected reservation bytes by unchanged binary. All 101 ordinary
releases and mounted S5 returned from 193,073 to 192,058 bytes with four
global handles. Nine-bit IDs, eight slots, 64 incarnations per slot and two
protected mounts leave 384 installations. Setup plus remount plus 100 cycles
used 102, leaving 282. Cold used one, leaving 383. Unmount refunds none.

[Post-S5](vfs-cancel-01a-evidence/post.txt) · [Cold serial](vfs-cancel-01a-evidence/cold-serial.txt) · [Cold census](vfs-cancel-01a-evidence/cold-resources.json) · [Final](vfs-cancel-01a-evidence/cold.txt) · [Payloads](vfs-cancel-01a-evidence/payloads.tsv)

While stopped run qemu-img check, sfdisk --verify, vm_install.layout and
verify_esp with fsck.fat -n and five hashes. Extract 16,384 sectors from 2,048,
run fsck.minix -fls and tools/minix/verify.sh native3b read-only. Each
inspection found 14 inodes, 14 data zones, zero indirect zones and zero
allocated zero-link inodes. All nine inode, size, first zone and payload
hashes matched the previous cold TSV. Cold reopened KEEP, five UTF-8 names
and ref, detached and reached S5. Test disk changed across workload and
matched byte-for-byte across cold inspection. System and guard hashes
unchanged. VM stopped, original media preserved without repair.

## Admission

| Mandatory gate | Status | Basis or remaining requirement |
|---|---|---|
| Request lifecycle contract | PASS | Sources and ownership above |
| Pre-dispatch qualification | PASS | 102 and 131 plus queue regressions |
| Service execution boundary | PARTIAL | Accepted work, no handler state at retirement |
| Device-execution cancellation | BLOCKED | No outstanding command joined to retirement |
| Post-device cancellation | BLOCKED | No typed completion before independently observed filesystem result at retirement |
| Post-durability cancellation | BLOCKED | No keyed last barrier before retirement and publication |
| Reply lifecycle | PARTIAL | Detached success and terminal flags, no isolated completed result before REPLY or native stale injection |
| Detached completion | PASS | 243, success only. Detached error and owner loss unqualified natively |
| Resource settlement | PASS | Ordered release and S5 |
| Diagnostic overhead and retention | PASS | Bounded offline change |
| Ten-minute final-candidate endurance | NOT_RUN | Mandatory cancellation cuts blocked |
| Independent offline integrity | PASS | Stopped checks and cold verification |

**Native cancellation BLOCKED** pending the direct observations above and then
ten-minute endurance. **MINIX-04 BLOCKED** independently requires storage error,
synchronization, authorization and MINIX-ADMISSION-01 gates. Leave native write
and flush fault qualification to STORAGE-ERROR-01, mount scalability to
VFS-MOUNT-ID-01, integrated 30 minutes to MINIX-ADMISSION-01 and abrupt loss to
MINIX-04.
