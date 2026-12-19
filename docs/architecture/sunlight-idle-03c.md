# SUNLIGHT-IDLE-03C — VFS production qualification, 19 December 2026

**Production withheld. SUNLIGHT-IDLE-04 blocked.** Ordinary pending copied
operations drained correctly. A loaded native playback launch returned an
unexplained I/O error before frame zero. The successful replay cannot clear
that failure. Controlled device delay also exposed a kernel panic on both
implementations, before shutdown could be requested. Neither finding
demonstrates a defect in event notification. Preserve the candidate and
MemoryDB correction; no production change is justified by this evidence.

[Machine ledger](sunlight-idle-03c-results.json). Paths below are relative
to `target/idle-03c/` unless specified. See [03](sunlight-idle-03.md),
[03A](sunlight-idle-03a.md) and [03B](sunlight-idle-03b.md) for the
original gates, implementation and retained controls. No full matrix rerun.

## Acceptance matrix

| Original gate | Decision and scope |
|---|---|
| Genuine blocking | Pass. Ordinary receive path, retained diagnostic and fresh blocked VFS observation; below 1% under desktop traffic. |
| Median read | Pass. 1,024 matched reads per implementation in 03B: event 0.621 ms vs polling 0.685 ms, within the 10% allowance. |
| Tail | Quiet pass: P99 2.228 vs 4.467 ms. Historical 23.17 ms remains unexplained; no loaded parity claim. |
| Request ordering | Pass exercised serialized work, client sequence and data checks. No global FIFO or saturation fairness claim. |
| Wake correctness | Pass exercised copied work and retained registration orderings. No evidence of lost notification in the delayed cohort. |
| Storage completion | Normal FAT completion passes. Delayed device settlement fails on both images; independent storage limitation. |
| Pending shutdown | Pass for accepted reads, write awaiting storage-backed reply, concurrent closes and ordinary settlement. No credit for a demonstrably outstanding VirtIO sector at entry. |
| Filesystem compatibility | FAT read/write/file sync and retained tmpfs integrity pass. Protected-state persistence failed independently. Loaded application I/O failure remains unclassified. |
| Responsiveness | Desktop, native file workflow and completed playback pass; failed launch remains open. |
| Resource settlement | Pass normal S5; no credit for panic fixtures. |

The mandatory change-specific requirements are blocking without loss of
progress, ordering and completion, safe shutdown, compatible supported
operations, responsiveness and settlement. The unclassified application
failure prevents compatibility sign-off. Device-delay containment needs
storage-owner resolution; do not count the historical failure as a wake
regression. Scheduler performance, exact diagnostic subdivisions, the old
tail, persistence topology and one historical late frame are independent
follow-ups, not additional latency gates.

## Shutdown with accepted work

`probe/src/main.rs` uses fresh 64 MiB FAT BOOT and MEDIA images, three
readers and one writer. Each opens and completes initial work before an
authenticated IPC handshake. The writer calls file sync. The parent performs
a separate read and close and invokes ordinary PowerCtl(0). No delay or
queue count substitutes for the observed overlap. In each run the **last
parent read consume** precedes entry and SETTLE_SHUTDOWN Submit follows
entry and the inventory. Every crossing operation was queued before the
lower bound and replied after the upper bound. The write had already been
pulled; the three reads were waiting. This is stronger than an open-FD census.

| Run | Entry bracket, guest ns | Crossing write / reads | Worker reads / writes / sync |
|---|---|---|---|
| pending1 | 11872377820–11880530707 | 1380 / 1381–1383 | 238 / 3 / 1 |
| device1 | 12117608573–12127391685 | 1423 / 1424–1426 | 281 / 3 / 1 |

Each row also has four successful opens, verified by subsequent use.
All listed reads, writes and sync calls have successful reply and consume;
zero of these accepted operations were cancelled. No system-wide
cancellation counter exists. Further attempts returning Err(Failed) after
the shutdown gate were not counted as accepted. The gate in
`kernel/src/ipc/vfs_registration/file.rs` rejects new ordinary work but
allows close, abort and settlement. Workers closed and were reaped during
drain. In pending1 the writer closed before the other readers finished;
the trace does not timestamp process exit. Kernel-origin CLOSE replies
1388/1389 carried errno 9, despite successful application close returns.
These are asynchronous teardown acknowledgements without a caller result;
the trace lacks tokens to distinguish retirement races. Do not count them
as successful service closes. The final inventory independently proves
release. Retain 03B's eight killed and reaped workers separately.

Both entry inventories: four descriptions/four refs, two active unresolved
leases, zero pending blocks, mappings, transport and flush flags or retained
data. The inventory takes the same TEST lock as synchronous native block
execution. It cannot identify the device state at the earlier PowerCtl
instruction. In pending1 write 1380 spans pull 11872361589 to reply
11884608801 ns, with nested block reads before and after settlement submit.
The device1 QEMU serial/block trace did not establish a single sector
spanning entry. No separate deferred device-completion claim.

Both leases synchronized and released; pre-S5 zero descriptions, refs,
pending work and unresolved obligations, two Vacant parents, 40,960 bytes
boot DMA retained, zero reclaimed. The storage adapter runs in VFS;
the service acknowledged settlement and the kernel wrote ACPI S5.
The protocol does not await separate storage or VFS process exits.
Diagnostic QEMU used -no-shutdown to save the trace then QMP quit;
ordinary final1 exited naturally. Each closed image passed read-only
fsck and exact comparison of 12,288 written bytes plus unchanged suffix
of the 512 KiB file. This checks orderly persistence, not power-loss
atomicity. See each `reconcile.json`, serial.log, trace.bin and results.json;
stage keys 1/2/4/5/6/7 mean submit/queued/pull/reply/ready/consume.

### Device delay boundary

`device2` (event trace) and `delay-poll` (ordinary polling), fresh MEDIA
limited to 40 write IOPS, both panicked at `kernel/src/vfs_n1i_test.rs:50`
in PID 3: “write did not settle; DMA remains pinned”. The existing bounded
write poll exhausted and fenced transport before the writer handshake.
No S5, recovery or durability credit. Both fixture pairs retired. This
reproduces independently of the new wake path; the images differ in
instrumentation. Preserve the fault logs; do not widen the poll bound.

## Publication to pull

Reused the two unsaturated 03B four-client traces in
`target/idle-03b/live-kvm/{stress-p,stress-trace}`. For each of the 36
10–30 ms reads dominated by acquisition, intersect Queued→Pull with
nonoverlapping owner Pull→Reply intervals and separately with paired
owner BlockBegin→BlockEnd read syscalls. **All 36** spent at least 97.8%
of that interval inside other service requests. Summed request time:
345.938 ms waiting, 342.629 ms overlapping other service, including
288.797 ms in read syscalls. Concurrent waiters can count the same
wall time. See `tails.json` and `analyze_c.py`.

The immediate cause is residence behind serialized service. Syscall
time includes scheduling. The remainder cannot be assigned to host
preemption, coalescing or dispatch. Queued marks publication with
freshness; already running/ready owners need no new transition.
ServiceReady is owner-scoped, Dispatch records execution, Pull marks
selection, and nested reads establish processing underway. No separate
notification generation, lock acquisition or userspace function-entry
timestamp exists. Retained quiet 512/512 had unique direct ready events,
maximum publication→ready 5.022 µs. No wake or drain correction.

## SUNLIGHT-SCHED-PERF-01

All 13 four-client reads over 30 ms were dominated by post-reply dispatch.
Ready→execution was 35.995–74.636 ms versus quiet n=512 median 0.034,
P99 0.247 and maximum 1.439 ms. Another 35–75 pulls occurred per gap.
`scheduler.json` and the ledger list each request, ready and execution
ns/ticks, recording CPU, queued core and execution CPU. The ready hook
records placement after wake, not continuous runnable residency. No
complete runqueue, intervening state or host per-request attribution.
03B host vCPU wait totals 8.01/46.39 ms cover broader windows.
Investigate guest and host dispatch together separately; no policy change.

## SUNLIGHT-STORAGE-PERSISTENCE-01

`persist.py` cloned byte-identical SUNSTATE and SUNAUX masters for
`ordinary` (polling) and `candidate` (event); both PC KVM2, 2048 MiB.
Both RUN.SH scripts stopped at mkdir /state/users/0, exit 11, “cannot
create directory”. Both mounted protected /boot and unprotected /mnt,
not protected /state. The native final1 probe independently returned
NoEntry for /state/users and mkdir /state/users/0. The shell alone
does not expose numeric errno. In-session KV worked, S5 settled and
closed-image mtype could not find sunlight-kv/kv.store on either image.

The integrated harness's protected_boot calls inspect_mounts, which
first requires protected /state. Native preparation creates /users for
a protected /state target specifically. The ordinary topology cannot
qualify that contract. Persistence remains failed, with no differential
regression. Separately establish the supported state image/attachment
configuration and verify closed and rebooted records before claiming
persistence. No formatting, authority or synchronization fix inferred.

## Multimedia

Historical vl30r frame 22: deadline 10493333334 ns, observed 10540000000,
interval 79.835 ms, measured source I/O zero, wait-to-publish 74.838 ms,
commit 2.228 ms. No specific read explains the miss. Wait includes
scheduling; it is not evidence of a display defect.

Matched WIDE.AVI 640×360/30, unchanged player and probes, quiet and
concurrent FAT reader (`traced`, `loaded-traced`): 150 submissions each,
zero missed intervals, P95/max 40.026/40.797 and 40.111/40.577 ms.
Each had 109 traced reads. Dispatch instrumentation filters callers by
name, so the additional HR06.ELF filename pair used unchanged player bytes.
`alias-traced` and `alias-loaded2` joined all 109 reads each; median/max
ready→dispatch 0.029/2.013 and 0.035/3.978 ms. Neither missed an interval.
First loaded alias attempt `alias-loaded-traced` exited 101 with Io(Failed)
before playback; no failure trace captured, so the failing request and
cause are unknown. Keep this separate from frame timing.

See *-timing.json for deadlines, submission cycles, intervals, commit
durations and read timestamps. Buffered refill timestamps are unavailable;
coarse frame clock and calibrated TSC do not justify exact read joins.
Retain 03B WAV/Ogg/MP3 quiet and loaded EOF, zero sampled underruns.

## Final ordinary release

`final1/results.json` matches the 03B event-1 ISO SHA-256. PC BIOS,
KVM2, 2048 MiB, VirtIO 2D 1280×800, damage-only, TSC, LAPIC one-shot,
corrected MemoryDB. Wallpaper +5 to +20 s: VFS 0.277%, MemoryDB 0.000%,
guest 8.988%, host vCPU 10.353% of two-core capacity. Retain 03B
0.254% VFS and 0.000% MemoryDB separately. See `idle.json` and
`final1/tasks.png` (native blocked PID 3, supplementary only).

Tasks and Terminal launched; first 4 KiB FAT read after one second of
client silence took 0.960 ms. Native probe saved, file-synced, closed,
reopened and verified 4096 bytes, enumerated four entries and changed
directory to /mnt. Directory sync returned Failed. This used an existing
file and identical input bytes; changed-data persistence is proved by
the pending runs. PID 44 exited zero and reaped; clean inventory and
natural S5 exit zero. No GUI picker or full desktop teardown claim.
No commit, push or IDLE-04 work.
