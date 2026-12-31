# VFS-LIFECYCLE-01A

**PARTIAL. Final-close admission remains BLOCKED. MINIX-04 remains BLOCKED.**

[Results](VFS-LIFECYCLE-01A-results.json) · [Receipts](vfs-lifecycle-01a-evidence/SHA256SUMS) · [Prior campaign](VFS-LIFECYCLE-01.md)

MINIX v3 remains experimental. Work began on clean 4addbef81. The changes
after 58f60fbbd through that tip were hosted harnesses, evidence and reporting.
Generation 3 of that installation is historical. No historical workloads count
toward these totals.

## Ownership and failure matrix

The native path is service_open → service_file → file_call → publish_file.
The kernel authenticates the endpoint and serializes descriptor handoff under
the scheduler, broker and registration locks. Ring 3 drain_files pulls bounded
batches and dispatch_file owns execution. The service table checks the caller
and token, consumes the row and releases the final Arc and mount pin. The
kernel validates the exact registration, caller, operation and ID on REPLY.

| Condition | Accountable owner and action | Terminal state or recovery |
|---|---|---|
| Request buffer reservation denied | Kernel leaves the publication vacant and the task runnable | Immediate failure, native EIO |
| MINIX handle path or service Arc denied | Ring 3 reserves path before generation change, drops provisional File on Arc failure | Immediate ENOMEM on tested read opens. No rollback guarantee for prior namespace changes |
| Kernel description or FD admission fails | FD table clears provisional row. OPEN retains its frame and ID for compensating CLOSE | Deferred until zero or EBADF acknowledgement. Internal 24 maps to native EIO |
| Rejected successful OPEN/DUP reply | Service consumes the provisional token | Immediate local release. A missing kernel completion remains a separate obligation |
| Nonfinal close, dup or mapping | Local references share the service identity | Immediate local decrement. Last reference owes one release |
| Explicit final close or displacement | Kernel consumes the slot once and publishes into the tail. No waiter | Deferred. Acceptance precedes backend settlement. Never retry by FD number |
| Issuer disappears | Publication survives. Address-space retirement also issues FileOwnerRetired after accepted work | Ring 3 sweeps remaining rows. A late CLOSE can see EBADF without a second backend release |
| NEXT copy fails before exposure | Kernel clears dispatched only on exact decoded identity | Deferred with same request ID. Ordinary queue deadline cannot drop it |
| CLOSE reply refused | Ring 3 repeats the same encoded receipt once. Kernel rejects stale completion | No re-execution for reserved releases. Twice refused leaves a charged dispatched slot until withdrawal. Compensations retain their existing redelivery policy |
| Missing registration or obsolete epoch | Reject new operations. Consumed native close can return EIO. Wake pending callers on exact withdrawal | Invalid remote identities retire. Local FD references expire on close or exit. No settlement inference |
| Owner dies with committed VirtIO lease | Revoke session, drain eligible transport after exact image retirement, keep parent reserved and block rebind for this boot | Offline inspection required even if controller becomes vacant. Uncertain DMA remains charged |
| Orphan reclamation or lease settlement fails | Ring 3 consumes the handle and latches writer failure | Fenced. Refuse mutations, sync and normal unmount. Preserve media for inspection |
| Orderly shutdown | Close new file admission except cleanup and shutdown work. Wait for lone settlement request and zero kernel rows. Check service rows and backing, barriers, mappings and lease release | Confirm S5 only on successful settlement. Failure or timeout gives no clean shutdown credit |

No transparent restart is supported. A live stalled dispatcher can stall an
accepted mutation indefinitely. The five-second queue budget applies to
eligible unaccepted work. There is no proof that an accepted write can be
safely cancelled. Do not retry a mutation on a replacement endpoint. Quiesce,
preserve the image and inspect it offline before a fresh boot and any writable
admission. The boot-local quarantine is volatile. Reboot alone establishes
no integrity. There is no automatic fence removal, repair or persistent journal.

## Capacity

A process table has 256 slots. Aliases share rows. For ordinary installation
the active epoch must have fewer than 64 live service description rows plus
queued tail releases before adding a row. At equality installation fails
and compensation reuses the OPEN slot. A confirmed release frees its credit.
The 64-row service table and the 16 handles per MINIX mount can constrain
admission earlier. Private OPEN has a 32-entry ceiling. Executable and private
reservations and compensation use the ordinary prefix. Thus at most 64
independent tail releases and 64 prefix publications can coexist. This is a
storage bound, not a promise of 128 simultaneous backend handles.

Ordinary publication and transfer cannot address the tail. Under scheduler
serialization a final reference exchanges a row for a release. The same
pending epoch/token coalesces. IDs leave 128 values for outstanding work.
The tail costs 26,112 static bytes plus the shared 4,272-byte dispatcher
scratch frame before alignment and locking. Tail buffers have zero capacity.
The opt-in second Runtime and temporary pressure frames are test costs.
Persistent orphan reclamation can still require filesystem staging and I/O.

## Corrections and diagnostic rejection

* 4c5140275 adds one immediate receipt retry and makes MINIX handle path
  allocation fallible. The hosted service test checks identical retry bytes,
  bounded refusal and a subsequent bad handle.
* 568ec1e50 keeps committed VirtIO parents unavailable to a successor on
  exact service withdrawal. The existing transport drain can clear a binding
  after a barrier without establishing filesystem teardown. A separate latch
  keeps legacy exclusion intact and prevents a clean shutdown claim.
* 66a0a0d33 added the installed fixture. [Diagnostic generation 1](vfs-lifecycle-01a-evidence/diag.txt)
  completed the workload but PID 1 changed from 3 to 44 occupied slots.
  Its measurements are excluded. [Stack reservations](vfs-lifecycle-01a-evidence/stack-diag.txt)
  on the nested injected failure path total 33,616 bytes before saved
  registers (dispatch, retention, file control, NEXT, failed copy, CLOSE
  construction and encoding). This exceeds the 32,768-byte stack. The
  fixture called failed copy handling inside NEXT, deeper than the normal
  syscall copyout failure. No individual overwrite was traced.
* 8d52c6586 encodes directly into the caller's reserved frame, zeros unused
  payload and compares canonical decoded identities without constructing
  a second wire frame. Wire format and caller authority are unchanged.

## Reproduction and evidence boundaries

Use the explicit networkless Alpha qualification configuration only. The
[preflight](vfs-lifecycle-01a-evidence/before.txt) includes capacity, VM
and installation UUIDs, generation-zero manifest, ESP file digests, stopped
qcow2, MINIX and raw-disk checks. A new 4 GiB installation from existing
installer media avoids deploying onto the preserved installation. Only
the guard and test **data** drives were copied. The starting partition
digest matches the previous orderly image. The daily VM, preserved archives
and VMware were excluded. No ISO build or cache cleanup.

Build using offline Cargo, tools/alpha-release.sh with SUNLIGHT_ARTIFACTS_ONLY,
SUNLIGHT_MINIX_RW and SUNLIGHT_VFS_LIFECYCLE_TEST set to 1. SUNLIGHT_DEV_HOME
is the ordinary fstab followed by the private row
`PARTUUID=87F4AE80-8AA5-4F51-894F-8EA307C48902 /mnt/minix-test minix3 rw,noauto,user-data=0`.
Use tools/minix/stage.py with explicit installation and revision, then
tools/vm/dev.sh deploy in the isolated root. The staging helper always
declares dirty. Compare expected, installed and running hashes using version.
Start Q35 BIOS paused with two TCG CPUs, 4096 MiB, IDE system disk, legacy
VirtIO guard and test, no networking. Check UUID, writable flags and
directsync on all drives via QMP before continuing. Use TTY with ordinary
storagectl commands. Keep the fixture exclusive to a single authorized
client in this isolated installation. No general memory exhaustion.

[Hosted receipts](vfs-lifecycle-01a-evidence/hosted.txt) cover offline
x86_64-unknown-linux-gnu. Run cargo test with the tools/tests/fd-description
manifest, tools/test_vfs_registration_host.py with MINIX_FIXTURES and
tools/minix/rw.sh with the same checked fixtures. Counts are 25, 164 and
512 respectively. The three ignored service tests ran separately. The
first FD harness compile exposed an unavailable host logging macro. The
serial call now compiles only for the native target. No hosted result earns
native credit.

The release command links six temporary names to keep.txt. Each round denies
request reservation, MINIX path storage, service Arc and kernel description
creation, then opens two independent rows, duplicates one and verifies the
surviving alias. Pressure uses real transfer admission to fill only empty
ordinary slots while the runtime lock excludes NEXT. The next transfer must
fail. The second release is published twice while the first is deferred.
The synthetic transfers are removed before unlocking. NEXT simulates a
pre-exposure copy failure on the second release. Its first reply is refused.
Both actual handles go through the installed service. The scheduling fixture
does not model 64 independent concurrent callers or a dead dispatcher.
Every fourth round a child exits with an open descriptor. Five additional
ordinary open/close pairs run per round.

Use tools/minix/settlement.py --releases with the full serial and version
JSON. Exclude boot-only Runtime markers, require a single successful workload
and match both release tokens, retry order, IDs, errno and all compensation
tokens. A removed withheld event in a diagnostic copy was rejected. Ticks
are sampled at 100 Hz. Zero means within a tick. Compensation timing starts
at OPEN publication. The boot fixture's own 13,000 replies have no latency
meaning for the live service.

## Final installed measurements

[Build](vfs-lifecycle-01a-evidence/build.txt) 8d52c6586, isolated generation
2, installation 36cab715-692f-4b53-8a8a-85c0ad3dc4d2. The two later changes
to settlement.py affect host analysis only. [Main identity](vfs-lifecycle-01a-evidence/main-version.json)
and [cold identity](vfs-lifecycle-01a-evidence/cold-version.json) match.
[Final stack reservations](vfs-lifecycle-01a-evidence/stack-final.txt)
on the same path sum to 12,368 bytes. These are selected prologue adjustments,
not a high-water trace. PID 1 held three FDs before and after the replay.
The extra three baseline FDs versus historical generation 3 belong to
[the USB mouse process](vfs-lifecycle-01a-evidence/owners.txt), which exited
in the historical boot.

| Final candidate gate | Status | Observation or boundary |
|---|---|---|
| Ownership and bounded admission | PASS | Both ranges, duplicate pending releases, exhausted credit and credit reuse covered |
| Ordinary and last-reference closure | PASS | 1,000 successful ordinary receipts, 200 aliases verified before last close |
| Integrated queue pressure | PASS | 200 full-prefix refusals with two simultaneous tail obligations each. Fillers removed before service dispatch |
| Concurrent settlement | PASS | 400 paired tokens acknowledged once. Same issuer, separate rows. No simultaneous multi-process exit claim |
| Native allocation cuts | PASS | 200 each at request reservation, path reserve, Arc construction and FD description allocation. All 200 failed installs compensated |
| Allocation-independent close transport | PASS | Empty tail buffers, in-place encoding, fixed-size replies. No allocator failure point in the wire encoder |
| Broader allocation and exit coverage | PARTIAL | No global allocator interception, forced FD-number exhaustion or simultaneous allocator denial during process teardown or persistent orphan staging |
| Interrupted delivery | PASS | 200 failed NEXT exposures, 200 refused first replies, identical IDs on successful retry |
| Process exit | PASS | 50 children reaped after leaving KEEP open. Separate overlap child retired the last unlinked handle |
| Orderly lifecycle | PASS | Two full S5 transitions, mounted and detached. 100 writable remounts. One settlement transition per boot |
| Temporary service unavailability | PARTIAL | Native transient delivery refusal, hosted queued expiry and withdrawal. No timed native dispatcher outage |
| Unexpected loss and fencing | PARTIAL | Hosted exact withdrawal, orphan and lease failures. Live committed-owner loss and the new rebind latch were not exercised |
| Restart | BLOCKED | No supported transparent restart or safe live handover of an unsettled writable volume |
| Resources | PARTIAL | Observed counts settle. No atomic cross-owner census or allocator attribution at every failure |
| Hosted regressions and ordinary check | PASS | 701 hosted tests across the three suites and successful kernel check |
| Native regressions | PARTIAL | All selected commands passed. Missing owner-loss boundary prevents full qualification |
| Offline integrity and cold readback | PASS | Both final stopped images checked, persistent payloads matched |
| Protected environments | PASS | Dedicated UUID, private paths, network disabled, unchanged read-only guard |
| Ten-minute endurance | NOT_RUN | Required deterministic service-loss and allocation conditions remain open |

The [numbered serial extract](vfs-lifecycle-01a-evidence/main.txt) and
[correlation output](vfs-lifecycle-01a-evidence/settlement.json) separate
the 1,600 zero-errno workload acknowledgements from unrelated traffic.
Three additional closes on the main boot returned EBADF for tokens 22,
1673 and 1677 around process retirement, outside the measured cohorts.
The earlier owner sweep can consume these rows. There is no independent
per-token sweep trace. They receive no successful close credit.

| Phase | Observed ownership and settlement |
|---|---|
| Baseline check and detach | 117 owner FDs including observer, zero worker FDs, rows, refs and pending file work. Four global handles. Heap 193,073 → 192,058 |
| Pressure | Each pair had 64 ordinary entries and two matching empty-buffer releases. This is the maximum observed pair count. The isolated channel separately reached 64 tail slots |
| Child entry and exit | All 50 child entry inventories had 120 FDs. After workload 117, zero service rows, refs, stat, file, detached and close slots |
| Busy unmount | 121 FDs, one kernel row and reference, one service row and description, one mount handle, inode reference and orphan. Nine path bytes, five global handles, 15 inodes and zones, 193,290 bytes. One file slot at child entry and one stat slot at rejection |
| Settled after overlap | No mount pin or orphan. 14 inodes and zones, four global handles and 193,129 bytes. The known empty orphan leaf retains 56 until unmount |
| Repeated unmount | All 102 main post-release samples, including baseline and shutdown, had four global handles and 192,058 requested bytes. The 1,015-byte clean mount cost recurred. No growth observed |
| S5 | Committed generation 102 before shutdown, vacant afterwards. Zero descriptions, refs, outstanding blocks, mappings, retained data and flush obligations. Controller reserve 20,480 bytes |
| Cold detach | 117 FDs, no worker entries, row, reference or pending VFS publication. Heap 192,058. S5 settled again |

The 192,058-byte baseline also appeared on the previous TTY control. The
historical main workflow retained different file names in tmpfs. No comparison
across unlike workloads substitutes for within-boot settlement. General IPC
reply waits include unrelated services. The [CPU samples](vfs-lifecycle-01a-evidence/main-cpu.txt)
are host PID, elapsed seconds, CPU seconds and lifetime percentage. During
the last 13 sampled seconds QEMU consumed about 17 CPU seconds. These include
emulation and serial logging. No guest utilization or endurance inference.
Paired acknowledgements took 0/1/2 ticks in 354/42/4 cases, ordinary ones
899/99/2 and compensations 4/170/26. These are coarse observations.

## Independent verification and remaining limits

After both S5 exits, qemu-img check, GPT validation, fsck.fat -n and
readback of the installation record and five ESP files passed. Extracted
MINIX partitions passed fsck.minix -fls without repair. The read-only Linux
native3b verifier checked names, link counts, contents and maps. Both had
14 allocated inodes, 14 data zones, no indirect zones and zero allocated
zero-link inodes. [Payload hashes](vfs-lifecycle-01a-evidence/payloads.tsv)
compare starting, main and cold phase, inode, first zone, size and SHA-256.
For these single-zone files read size at inode offset 8 and zone at 24,
with 64-byte records starting at 4096 and 1024-byte zones. All nine payloads
including the symlink matched. The [cold TTY](vfs-lifecycle-01a-evidence/cold.txt)
verified keep.txt, reopened five names and read native through ref.

The [main](vfs-lifecycle-01a-evidence/main-offline.txt) and
[cold](vfs-lifecycle-01a-evidence/cold-offline.txt) system, guard and test
disk digests agree. The stopped guest and full logs remain local. The main
pre-shutdown QMP test disk recorded 326,943 reads, 80 writes, 384 flushes
and no failed reads, writes or flushes. The guard recorded one refused write
and zero bytes written. That refusal and one sector write to each writable
drive already appear before login in the cold control and in the historical
stats3-before receipt. No crash-consistency inference follows.

An active committed-owner withdrawal makes normal clean S5 unavailable
by design. There is no supported transparent restart or independent clean
disposal path for such a guest. No forced poweroff was used to bypass that
barrier. A native controlled owner-loss drill with separately qualified
transport retirement and preserved failed media is still needed. The
live-hung-owner case, missing second receipt and allocation pressure during
teardown remain open. Final-close admission is therefore still blocked.
MINIX-04 also depends on the independent accounting, cancellation, storage
error, synchronization and authorization gates in the prior report.
