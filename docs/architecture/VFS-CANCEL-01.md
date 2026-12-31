# VFS-CANCEL-01 · Native cancellation and completion

**Final-close CLOSED · Resource accounting CLOSED · Native cancellation BLOCKED · MINIX-04 BLOCKED**

[Results](VFS-CANCEL-01-results.json) · [Evidence checksums](vfs-cancel-01-evidence/SHA256SUMS) · [Accounting addendum](VFS-ACCOUNTING-01-addendum.md)

Request 224 survived its issuer, returned a successful SYNC receipt and
settled. This closes the missing accounting checkpoint. The installed
fixture cannot locate that exit relative to a particular device command
or the last barrier. No production defect or final-close regression was
confirmed. Changes add two hosted regressions, evidence and documentation.
MINIX remains experimental. Installer defaults, ABI, service ownership,
barriers, identity limits and kernel stack paths are unchanged.

## Review and scope

The initial clean tree was 4c829c5c9 with no subsequent changes.
Verified the inventories for [03B](MINIX-03B.md) (33),
[01](VFS-LIFECYCLE-01.md) (81), [01A](VFS-LIFECYCLE-01A.md) (30),
[01B](VFS-LIFECYCLE-01B.md) (47) and [accounting](VFS-ACCOUNTING-01.md)
(50). Preserve 03B's 1,037 queued cancellations and 422 detached successes,
01's separate 168 native successes and deterministic hosted cuts,
01A's receipt retry and quarantine, and 01B's terminal withdrawal.
01B retains 12/12 gates, 17,000 ordinary closes, 3,400 pairs, 13,600
injections, 217/217 stable releases and 12,368 bytes of selected stack
reservations. These totals exclude this run.

## Copied channel contract

[libc](../../sunlight-libc/src/lib.rs) file_sync enters native syscall
153, sys_file_sync and sync_service_file in the [dispatcher](../../kernel/src/arch/x86_64/syscall.rs).
The continuation uses the descriptor table issuer and original epoch.
[Wire operations](../../ipc/src/vfs_rpc/file_transport.rs) use a bounded
frame. The [registration runtime](../../kernel/src/ipc/vfs_registration/file.rs)
owns Publication and the scheduler owns the wait. See the [channel](../ipc/vfs-file-channel.md).
The [Ring 3 dispatcher](../../services/vfs_server/src/runtime.rs) delegates
SYNC to [open descriptions](../../services/vfs_server/src/open.rs).
The lease path below applies to writable VirtIO MINIX in this configuration.

| Boundary | Custody and references | Cancellation, caller and media | Completion and release condition |
|---|---|---|---|
| Creation | Calling thread, FD slot, token or path receipt and syscall arguments | Validation can fail locally before any media operation | Kernel drops temporary input or admits a publication |
| Admission | Scheduler parks issuer atomically with bounded slot, ID, caller image and registration | Eligible queued work may expire or retire without execution. Live failed continuation returns EIO | Runtime takes failed result or removes retired slot. Final release stays charged |
| Dispatch | Authenticated NEXT borrows reserved copy scratch. Runtime retains request | Single-delivery dispatch marks pending before copyout. Failed copyout can fail mutation before execution. Caller still waits if successful | Exact failed CLOSE copyout restores same delivery. No automatic mutation replay |
| Service execution | Ring 3 holds token, Arc, filesystem lock or namespace view and staged sectors | Retirement detaches accepted mutation. Service can change namespace or data | Owner finishes once or exact withdrawal contains loss |
| Device operation | Lease authority holds ticket and range. Controller owns queue and bounce storage | Caller exit cannot free DMA. Submitted writes may apply | Transport drains and authority consumes completion or fences uncertainty |
| Operation completion | Driver and service classify bytes, errno and required follow-up | Failure may follow applied sectors. No implied rollback or caller wake | Finish all required barriers and cleanup for that operation |
| Required durability | Writer and lease own flush transition and controller receipt | No successful persistent SYNC before completed barrier. Caller may already be gone | Confirm flush and account success or fence and report error |
| Reply publication | Kernel validates registration, caller, request ID, operation and applicable dispatch state | Live result wakes eligible continuation. Detached result has no recipient. Media unchanged by delivery itself | Retain live result for consumption. Reap detached SYNC or compensate successful uninstalled OPEN |
| Consumption | Exact eligible continuation takes one result and performs copyout or installation | Failed copyout cannot undo a mutation. No second consumption | Drop frame or retain necessary compensating release |
| Settlement | Kernel, Ring 3, lease and controller settle their own references | Process reaping alone says nothing about outstanding work | Owner retirement can drain after detached completion. Verify slots, handles, pins, staging, lease and flush independently |

Rows describe obligations. A writer can interleave sector submissions
and barriers before producing its operation result. No global atomic
snapshot or separate scheduler state per row is implied.

### Operation rules

| Category | Before execution | Once handed to the service |
|---|---|---|
| READ, PREAD, directory reads and metadata queries | Ordinary queued calls can be dropped | A discarded result cannot retract a shared cursor advance. PREAD is positional. Discard stale replies. Copied stat uses its own pending table |
| WRITE, TRUNCATE, OPEN, namespace and guarded mutations | Queued cancellation is possible | Preserve dispatched work including OPEN that may create or truncate. Complete or contain. Never repeat to resolve ambiguity |
| SYNC and DIR_SYNC | Same queue budget | Retain to terminal outcome. Native file_sync requires write access. Volatile finish is a separate contract |
| Alias, transfer, OPEN installation and final CLOSE | Alias release consumes a slot. Last proxy exchanges its credit for a duty | Preserve compensation and tail credit. Kernel-origin receipt cannot wake a later syscall. An identical CLOSE receipt may be resubmitted once. Second refusal withdraws the service |
| Storage inventory, preparation, publication and unmount | Inventory may expire. Cancel eligible preparation through its storage protocol | Publication requires its authenticated handshake. UNMOUNT_STORAGE is retained as a mutation. Busy keeps pins. Clean release requires barrier and lease retirement |
| Backing acquire and release | Drop unused reservation when safe | Track mapping lifetime and explicit release acknowledgement even for late acquisition |

The five-second tick budget excludes an outstanding dispatched mutation,
owed CLOSE and compensation. TRANSFER waiting behind a mutation gets
its budget refreshed. A failed slot can have replied=true. The flag
alone gives no errno or durability proof. Exact withdrawal preserves a
completed non-OPEN mutation result, invalidates unusable tokens and
fails unresolved live work. Detached slots can disappear on withdrawal
without proof of success. Committed parent loss still requires quarantine.
Do not infer cross-user authorization from identity matching. VFS-AUTH-01
must qualify delegation, reuse and revocation separately.

### Storage completion

[MINIX change and barrier](../../sunlight-fs/src/minix/writer.rs) stage
the change before submission and preserve per-purpose barriers. The
explicit counter advances only after successful device flush for a live
writer. [Native attachment](../../services/vfs_server/src/directory/attachment/native.rs)
uses lease control 0x103. The [binding](../../kernel/src/vfs_n1j_test.rs)
checks owner and generation and requests a flush. [try_barrier](../../kernel/src/vfs_n1i_test.rs)
starts the ticket, checks drain and outstanding state, confirms typed
VirtIO flush and VirtualBarrier through the prior generation, then
completes the authority transition. Lost or uncertain completion cannot
certify durable success. Keep write and flush fault qualification in
STORAGE-ERROR-01. This virtual barrier and an orderly cold read give
no crash or physical power-loss guarantee.

## Candidate and procedure

Only tests, host tools and documentation differ from the installed
52336dab8 payload through this milestone. Reused the verified generation
2 diagnostic installation with both SUNLIGHT_MINIX_RW and
SUNLIGHT_VFS_LIFECYCLE_TEST set to 1. The build manifest retains dirty=true.
[Run](vfs-cancel-01-evidence/run-version.json) and
[cold](vfs-cancel-01-evidence/cold-version.json) expected, installed and
running build IDs agree at a1b1c75c8d1f49d07b2c224eb18f116da9b04f25133668ca96d16ac3c350171a.
Running hashes are boot markers. ESP and staging hashes were read separately.

* [Before](vfs-cancel-01-evidence/before.txt) shows 189 GiB available,
  VM a42b197b-c114-4145-bff8-a9fdb7bfb884 in .vfs-lifecycle-01.accounting,
  installation 1431a452-6a67-413b-bf3d-4af52f511d4c, IDE system disk,
  read-only guard and source 4 on parent 3, PARTUUID
  87F4AE80-8AA5-4F51-894F-8EA307C48902. All initial media hashes match
  accounting's cold inspection. Its original serial remains in target/accounting.
* Hold running.lock, start Q35 BIOS paused with 4096 MiB, two max TCG
  CPUs, no network and two legacy VirtIO disks. Check UUID and compare
  [run](vfs-cancel-01-evidence/run-qmp.json) and [cold](vfs-cancel-01-evidence/cold-qmp.json)
  paths, formats, write protection and directsync with the accounting
  cold configuration before cont. Check installation marker and dev.sh
  version after both payload markers. No other VM or image deployment.
* Use the existing QMP Guest and installed TTY. Inventory, mount 4 at
  /mnt/minix-test, check KEEP and inventory mounts. The bounded invocation
  of the existing [killone](../../sunlight-utils/src/bin/storagectl/minix.rs)
  fixture received execution approval this run. Allow up to 12 isolated
  attempts with mounts after each, stopping on first detached receipt.
  The fixture terminates only its own syncpeer. Four attempts sufficed.
  Recheck devices, detach and inspect before the separate release series.
* Run tools/minix/settlement.py on target/cancel/run.serial with
  run-version.json, first without flags, then with --series and --resources
  separately. Repeat --resources on cold.serial with cold-version.json.
  Full local serial hashes are in the resulting JSON. Numbered excerpts
  preserve original line references. [Negative replays](vfs-cancel-01-evidence/negative.txt)
  rejected a changed reply ID and a missing lease settlement.

## Native observations and cancellation matrix

[Serial](vfs-cancel-01-evidence/run.txt) · [Joined identities](vfs-cancel-01-evidence/summary.json) · [Settlement](vfs-cancel-01-evidence/detached.txt)

| PID / incarnation / SYNC | Retirement | Evidence |
|---|---|---|
| 48 / 97 / 115 | queued | Neither dispatched nor replied. Prior write remains observable |
| 51 / 100 / 150 and 54 / 103 / 179 | dispatched and terminal | Both replied before retirement. No individual result code logged |
| 57 / 106 / 224 | dispatched and unreplied | Retirement line 14903, terminal 14906, reap 14910, successful detached reply 14913, parent verification 14920 |

All four had status 137 and verified data. No unmatched signal or
retirement. The ten-millisecond delay is a sampling opportunity.
NEXT and REPLY bracket an interval containing multiple possible stages.
The fixture has no supported hold or correlated per-command trace inside
that interval. QMP totals, boot self-tests and memory-disk callbacks
cannot locate a native retirement within it.

| Mandatory gate | Status | Observation or gap |
|---|---|---|
| Request lifecycle contract | PASS | Ownership and operation rules above |
| Pre-dispatch behavior | PASS | 115 and existing queue and CLOSE regressions |
| Service execution | PARTIAL | 224 accepted. No observation inside the handler at retirement |
| Device execution | NOT_RUN | No identified outstanding command at retirement |
| Operation completion | PARTIAL | Terminal outcomes observed. No post-device, pre-barrier cut |
| Durability completion | PARTIAL | Successful SYNC and teardown barriers. No retirement held after required flush before reply |
| Reply lifecycle | PARTIAL | Pre-reply outstanding and post-publication terminal states observed. No isolated completed-before-publication cut or native stale injection |
| Detached completion | PASS | Exact successful SYNC join. Detached error and owner loss during detached work remain unobserved natively |
| Resource settlement | PASS | See accounting addendum |
| Focused native endurance | NOT_RUN | Required deterministic cuts remain open. No ten-minute credit from accounting |
| Independent offline integrity | PASS | Stopped checks and cold boot below |

**Native cancellation BLOCKED.** A supported native rendezvous needs
to associate the publication with service entry, an outstanding ticket,
device completion, successful last flush and a held result before REPLY.
Record issuer retirement at each cut and verify the corresponding result,
late delivery, cleanup and bytes. Repeating the delay cannot establish these cuts.

## Regression and independent integrity

[Hosted](vfs-cancel-01-evidence/hosted.txt) offline x86_64-unknown-linux-gnu,
rustc 1.98.0-nightly 8954863c8. Use cargo test on the tools/tests/fd-description
manifest (25), tools/test_vfs_registration_host.py with vfs_c2e_candidate
(167 including ignored memory disk tests) and tools/minix/rw.sh with
MINIX_FIXTURES pointing at the checked empty and reference images.
FS 163, IPC 207, service 116 plus three explicit MINIX tests, immutable
four, writable 22 and isolated heap one give **708** distinct passes.
The new [tests](../../kernel/src/ipc/vfs_registration/file_tests.rs)
check expired queue EIO, wake and same-token reuse, plus detached error
after deadline, wrong identities, duplicate rejection and retirement.
An initial test omitted rescheduling after expiry and got Busy. It now
checks the wake and models dispatch back to Running before reissuing.
No production change or relaxed assertion.

[Regression](vfs-cancel-01-evidence/regression.txt) ·
[Release cohorts](vfs-cancel-01-evidence/series.json) ·
[Censuses](vfs-cancel-01-evidence/resources.json)

After remount, one release command completed 1,000 ordinary CLOSEs,
200 overlapping release pairs, 800 injections, 200 compensations and
50 child exits. Pairs exercise pressure within one client. They do
not establish simultaneous cancellation by two issuers. Three other
EBADF acknowledgements in the workload boot and four on cold boot
receive no success credit. The cycles command performed 100 writable
remounts. All 101 explicit releases and mounted S5 returned to 192,058
bytes. Pre-shutdown cumulative QMP counters include boot and setup.

The 9-bit identity space provides eight slots with 64 tags each.
Two protected mounts leave 384 installations. Setup, remount and cycles
used 102, leaving 282 after settlement. Cold used one, leaving 383.
Occupied slots temporarily hide their remaining tags. Removal cannot
refund a used tag. MINIX-04 must count setup and recovery per registry,
split longer series across fresh boots or wait for VFS-MOUNT-ID-01.
A fresh boot per crash trial fits this limit.

[Post-S5](vfs-cancel-01-evidence/post.txt) ·
[Cold serial](vfs-cancel-01-evidence/cold-serial.txt) ·
[Cold census](vfs-cancel-01-evidence/cold-resources.json) ·
[Final inspection](vfs-cancel-01-evidence/cold.txt) ·
[Payloads](vfs-cancel-01-evidence/payloads.tsv)

While stopped, run qemu-img check, sfdisk --verify, vm_install.layout
and verify_esp including fsck.fat -n and five hashes. Extract 16,384
sectors from 2,048 and run fsck.minix -fls and tools/minix/verify.sh
native3b read-only. Each inspection found 14 inodes, 14 data zones,
zero indirect zones and zero allocated zero-link inodes. All nine
single-zone inode, zone, size and SHA-256 records matched the accounting
cold TSV at all three inspections. Cold read KEEP, five UTF-8 names
and native via ref, detached and reached S5. Metadata changed the test
disk digest during workload. System, guard and test hashes matched
between the last two inspections. VM stopped, media preserved, no repair.

**MINIX-04 BLOCKED** pending native cancellation, storage failures,
independent synchronization and authorization gates and MINIX-ADMISSION-01.
No integrated endurance or crash qualification here.
