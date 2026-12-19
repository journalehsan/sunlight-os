# SUNLIGHT-IDLE-03A — Event-driven VFS wakeup

## Decision

Keep IDLE-03's blocking VFS loop. Wake an eligible parked receiver when a new
synchronous copied file operation is committed, and use the existing local
post-SYSRET park boundary. The periodic scan remains for retry and lifecycle
work. Six matched release-configuration PC BIOS KVM2 candidate guests stayed
below 1% settled VFS CPU and completed ACPI S5. The pooled 4 KiB median meets the
recovery target; tails and repeatability do not. Production and IDLE-04
readiness remain blocked.

## Request and reply path

1. [`sunlight_libc::read`](../../sunlight-libc/src/lib.rs#L269) sets the
   descriptor, destination and length and enters native `READ`. The fixture
   brackets the userspace call, not just the kernel leg.
   [`sys_read_with_nonblocking`](../../kernel/src/arch/x86_64/syscall.rs#L12875)
   checks descriptor rights, resolves the bound token and authority, caps each
   copy at `IO_BYTES`, and routes to `service_file`. The shared Linux
   service-descriptor path uses the same copied transport.
2. [`service_file`](../../kernel/src/arch/x86_64/syscall.rs#L7471) takes
   scheduler/capability guards and goes through `file_call`. The
   [publication](../../kernel/src/ipc/vfs_registration/file.rs#L575) validates
   identity, capability, epoch, operation and request bounds. The fixed
   publication slot records the request ID, operation, copy buffer and
   continuation. The caller is blocked and removed from the runnable queue
   before the scheduler guard is released. `Pending` rewinds the syscall for
   replay; it does not return an incomplete read to the application.
3. The copied publication table is **not** the ordinary endpoint FIFO. The
   service waits on its ordinary receive endpoint, but the VFS
   [receive hook](../../kernel/src/ipc/vfs_registration/wakeup.rs#L126)
   synthesizes a level hint (`CONTROL_WAKEUP`) after the ordinary FIFO check.
   It neither copies the request nor acknowledges it. The old
   [BSP housekeeping scan](../../kernel/src/ipc/mod.rs#L2402) discovered
   already-blocked owners. A receiver that entered receive itself could see
   work before the tick, but only if that owner had not already consumed its
   hint during this tick.
4. New publication now discovers the exact registered owner under scheduler
   serialization. A legacy receiver is made ready, not handed a reply; it
   re-enters receive and performs the final FIFO/readiness check. An absolute
   waiter uses [ordinary FIFO-first delivery](../../kernel/src/ipc/mod.rs#L921)
   to finish the existing wait, with its existing deadline rules.
   [`wake_terminal`](../../kernel/src/ipc/mod.rs#L1343) and
   [ready placement](../../kernel/src/sched/mod.rs#L956) retain existing
   eligibility, CPU selection and remote reschedule rules. The local park
   [posts the existing F3 boundary](../../kernel/src/sched/mod.rs#L4596);
   becoming runnable and actually dispatching remain distinct.
5. The VFS [service loop](../../services/vfs_server/src/main.rs#L289) drains a
   bounded turn. [`drain_files`](../../services/vfs_server/src/main.rs#L810)
   calls copied `file_next`; the kernel selects eligible work and copies it
   out without losing it on a failed copy. The
   [userspace dispatcher](../../services/vfs_server/src/runtime.rs#L515)
   checks epoch and descriptor ownership, performs the namespace/filesystem
   read, then calls copied `file_reply`. tmpfs/EOF need no native sector call.
   Ordinary FAT goes through the userspace storage adapter and the authenticated
   [native block syscall](../../kernel/src/vfs_n1j_test.rs#L795); the reply
   follows storage completion. An existing feature-gated deferred storage
   dispatcher can accept the frame instead; this patch does not alter its
   completion, cancellation, lease or settlement protocol.
6. [`reply_file`](../../kernel/src/ipc/vfs_registration/file.rs#L1318)
   validates the reply and caller correlation before publishing the terminal
   buffer. It readies the live blocked caller, or handles a detached result
   under the existing retirement/compensation rules. Existing housekeeping
   covers deferred caller wake conditions. After scheduling, the replayed
   syscall takes that exact completion, advances the offset through its
   existing path, copies to the user buffer, and returns via SYSRET. A successful
   wake hint, NEXT, storage completion, reply, and client return are distinct
   events.

## What was tick-coalesced and why

The two barriers were independent: an idle owner could only be found by the
BSP VFS scan, and the final receive check could reject otherwise pullable work
because `last_wake_tick` already matched. Hint consumption marks all epochs of
the exact owner, including retained epochs. History (`9bbde6b28`,
`a6df28cc3`) shows this arrangement bounded repeats when a copy/reply failed
and kept arbitration for control, stat, ready file and draining work
serialized. It was not a namespace validity, mutation-ordering, deadline or
ownership rule. The hint is not an independently queued IPC message.
`wake_terminal` already made an eligible parked owner runnable, but the old
local blocked syscall set only a reschedule bit; it did not post the existing
post-SYSRET boundary. Both gaps can add time; a 10 ms observation alone cannot
separate them.

IDLE-03's discarded handoff trial inserted userspace yields after successful
stat/file completions. Median 4 KiB improved from 9.91 to 3.37 ms, but enumeration
still took about 9.83 ms and the sequential transfer took 621 ms. After a
completion the yield can change dispatch order, but cannot discover work while
VFS is asleep or make a spent hint available. See the preserved
`target/idle-03/{blocking,handoff}.rs` and IDLE-03 report. No equivalent yield
trial is used here.

## Correction and invariants

- Attach one internal fresh-hint bit to accepted synchronous copied publications.
  Use the same eligibility selector as NEXT, including caller, mutation and
  shutdown gates. Consume freshness on successful NEXT or on the owner hint.
  Rejected NEXT and outstanding replays retain the bounded next-tick retry.
- Posting more work while the owner is ready or executing does not send it
  another wake. The final receive check observes fresh eligible work before
  parking. Publication and check-to-park serialize on the existing scheduler
  lock. Absolute delivery drops the registration lock before taking the IPC
  shard; ordinary FIFO priority is unchanged.
- A notification does not expand capacity, authorize a request, move
  filesystem execution, or certify that a request will succeed. Asynchronous
  teardown/transfer, retained lifecycle obligations, dedicated path stat,
  and follow-up work which becomes eligible only after a gate changes retain
  the scan. [Path stat](../../kernel/src/arch/x86_64/syscall.rs#L12493) uses
  dedicated `stat_path_call` and its historical local reschedule behavior;
  descriptor stat takes the copied file path.
- Existing blocking receive and FIFO-first absolute delivery were reused.
  Reply-and-wait only closes a service-side gap and cannot signal an owner
  already asleep on this separate publication table. An ordinary IPC message
  for every file would use queue space and duplicate state. Neither is needed.
- No syscall, policy, quantum, allocation capacity, interrupt frequency,
  rights, namespace, compositor, MemoryDB or multimedia behavior changes.
  Production changes: `kernel/src/ipc/vfs_registration/{file,wakeup}.rs`
  and `kernel/src/arch/x86_64/syscall.rs`. Tests:
  `kernel/src/ipc/vfs_registration/wakeup_tests.rs`. Default-off diagnostics:
  `kernel/Cargo.toml`, `kernel/src/ipc/vfs_registration.rs`,
  `kernel/src/ipc/vfs_registration/wake_trace.rs`, gated hook sites in
  `kernel/src/arch/x86_64/syscall.rs`, `kernel/src/ipc/vfs_registration/`
  and `kernel/src/sched/mod.rs`.

## Timing and workload evidence

TIME-HR-04 and 04B establish that an absolute receive deadline is not a
periodic poll; TIME-HR-05D/E/F separate the eligible LAPIC event backend from
the logical 100 Hz scheduling boundary; TIME-HR-06A and 06A.4 establish the
qualified native monotonic clock and the retained coarse fallback. The primary
runs actually report TSC and LAPIC one-shot. The default-off trace uses
kernel monotonic timestamps, a bounded preallocated record array with publish
sequence, and QMP readout after the workload. It does not serial-log per
request. The trace joins top-level read IDs with publication, pull, reply and
consume; a single dispatcher and the non-overlapping pull/reply interval
attribute internal block calls, not raw device interrupt times. The client
fixture measures the complete userspace syscall; a trace return probe is just
before architectural return.

In `isolation-trace-02`, 913 of 928 completed copied reads reached NEXT in
the publication tick (680 cross-CPU, 248 same-CPU across the sample). Queue
residence median/P95/P99/max was 0.101/0.180/0.225/1.579 ms; phase bucket
medians stayed at 0.093–0.125 ms across the 10 ms boundary. For 911 observed
direct wakes, queue-to-ready was 0.0017 ms median; ready-to-running 0.0166 ms;
service dispatch-to-NEXT 0.0723 ms. Pull-to-reply was 0.026 ms across the
mixed sample (0.728 ms P95). The 448 backed reads spent 0.379 ms median
aggregated in block syscalls; 480 empty/tmpfs reads had no block spans.
Reply-to-consume was 0.028 ms median; consume-to-before-return 0.0025 ms.
Trace-03 also joined all 928 client ready/dispatch records: reply entry to
client ready 0.0018 ms median, client ready to dispatch 0.0118 ms median
(0.0741 ms P95), ready to consume 0.0313 ms median. In this repeat 921 of
928 pulls were in the publication tick and queue residence was 0.106 ms
median. Tick IDs show the real scheduling boundary; phase buckets use
monotonic time modulo 10 ms as a nominal phase proxy, not recorded IRQ edges.
Neither trace shows a systematic 10 ms wait in the corrected copied read path.
Historical tick-blocked same-mode latency and the preserved stat control
support the notification/local-dispatch attribution, but the old build was
not instrumented to quantify each old leg individually. Neither normal storage
completion nor client return in the isolated trace accounts for 10 ms.

The initial 16,384-record traces saturated before the probe; retain them as
incomplete. Trace-02 captured 60,433 records without saturation. One small
overhead check comparing traced/untraced isolated guests gave FAT 4 KiB
medians 0.561/0.553 ms, VFS CPU 0.242%/0.237% and guest CPU 7.38%/7.35%;
capture saturation and single-run variance limit this overhead estimate.
The complete trace-03 run gave 0.690 ms, 0.285% and 8.12% respectively
against the same untraced run; the difference includes run-to-run variation
and cannot be wholly attributed to instrumentation.

| Isolation (native, 32 samples unless noted) | Median ms | P95 ms |
|---|---:|---:|
| Ordinary blocking IPC round trip | 0.101 | 0.200 |
| Existing absolute receive round trip | 0.096 | 0.165 |
| Empty-file 4 KiB request | 0.146 | 0.178 |
| tmpfs path stat / descriptor stat | 9.902 / 0.175 | 10.540 / 0.240 |
| FAT path stat / descriptor stat | 9.849 / 0.267 | 10.416 / 0.399 |
| tmpfs 64 B / 512 B / 4 KiB / 16 KiB / 64 KiB | 0.157 / 0.144 / 0.157 / 0.663 / 2.800 | 0.231 / 0.205 / 0.186 / 0.898 / 3.541 |
| FAT 64 B / 512 B / 4 KiB / 16 KiB / 64 KiB | 0.310 / 0.300 / 0.553 / 2.717 / 11.937 | 0.450 / 0.440 / 0.908 / 3.830 / 14.073 |
| FAT repeat offset / random offset / open-read-close | 0.576 / 0.736 / 0.865 | 0.690 / 1.085 / 1.236 |
| Three FAT clients, 384 combined requests | 1.150 | 2.538 |

64 KiB has eight samples; 16/64 KiB are exact-read loops over the existing
4 KiB copy limit, not single large syscalls. Separate open/close timings are
recorded in the ledger. Ordinary and absolute IPC are controls on their own
endpoints, not claims of native VFS absolute-mode coverage. Ordinary RAM root
is seeded tmpfs, not the compatibility RAMFS driver; no RAMFS or SunFS result.
Same-offset FAT still reaches the native block path; no distinguished page
cache hit, cold cache eviction or physical device measurement.

## Matched release runs

PC BIOS KVM2, VirtIO GPU 2D, 1280×800, ordinary damage-only desktop, no Tasks
Monitor; corrected MemoryDB. Six fresh event guests plus one archived polling
and one archived tick-blocking guest were newly booted with the same probe and
disposable media fixture. These are three release configuration families,
not three transport toggles rebuilt from an identical revision. Comparable
fixture, clock and display mode are checked; eight guests partially overlapped
on the host, so per-guest variation and reference sample counts matter.
Historical results are not included in fresh distributions.

| Fresh quiet 4 KiB | n | Median ms | P95 ms | P99 ms | Max ms |
|---|---:|---:|---:|---:|---:|
| Polling reference | 32 | 3.743 | 6.114 | 10.967 | 10.967 |
| Tick-blocking reference | 32 | 10.237 | 22.836 | 24.254 | 24.254 |
| Event-driven pooled | 192 | 1.424 | 8.935 | 23.172 | 29.036 |

Candidate guest medians were 6.838, 3.211, 1.319, 1.861, 1.095 and 0.802 ms.
The pooled 1.424 ms beats both the fresh polling threshold (4.117 ms) and the
historical 1.628 ms threshold (1.48 ms × 1.10). The P95 and P99 regress
against fresh polling; the maximum also exceeds fresh tick blocking. Do not
promote the pooled median to a tail or per-guest guarantee. Quiet sequential
median 1.518 MiB/s versus 0.711 polling and 0.290 tick-blocking in this run;
historical IDLE-03 reference was 1.80 versus 0.40 MiB/s. The candidate span
was about 0.58–3.70 MiB/s; no claim of sustained historic throughput parity.
The primary probe's 1/10/60-second first requests are **path stat**, not first
reads, and still show the separate tick-limited route. Other primary
distributions, mixed runs, FNV-1a fixture hash checks, and per-run
spread are in the ledger. Correctness is not inferred from timing alone.

An additional matched replay opens the same FAT file before sleeping and
times the first 4 KiB read after each client-quiet interval. One sample per
duration and build, not tail evidence or a guarantee of desktop-wide silence.
All three guests matched the first-read data checksum and completed S5.

| First 4 KiB read (ms) | 1 s | 10 s | 60 s |
|---|---:|---:|---:|
| Polling reference | 1.391 | 2.332 | 3.641 |
| Tick-blocking reference | 9.410 | 9.824 | 2.077 |
| Event-driven | 1.221 | 2.410 | 1.084 |

| Settled 60–90 s | VFS CPU % | Guest busy % | Host vCPU % |
|---|---:|---:|---:|
| Fresh polling | 45.64 | 52.98 | 53.07 |
| Fresh tick blocking | 0.151 | 8.22 | 8.81 |
| Candidate range | 0.130–0.691 | 3.75–15.27 | 4.43–6.59 |

MemoryDB remained at 0.00%. Per-core idle residency derives from the recorded
per-core busy counters; guest and host sampling are separate clocks and not
identical accounting domains. VFS was ordinarily blocked at the sampled
endpoint snapshot; run state is not substituted for CPU accounting. Primary
candidate logical ticks were about 100/s, aggregate timer interrupts 187–200/s,
context switches 1,012–1,098/s; the fresh blocking run had approximately
200 interrupts/s and 1,050 switches/s. These are machine-wide rates. No
ordinary-build counters separate empty receives, VFS-only dispatches or
attempted/delivered remote IPIs. Targeted route and queue coalescing are covered
by trace and tests; no blanket storm bound is claimed for saturation.

## Correctness and compatibility

- Host registration adapter: 158 passed (includes new same-tick freshness,
  waiter/check-to-park orderings, multiple queues, no repeated hint after pull,
  old-epoch and dead-caller controls). Deadline-boundary tests: 3 passed.
  Host IPC: 194 passed; VFS service: 109 passed and one unchanged failure.
  Existing retirement, deferred completion, generation, queue capacity,
  cancellation and teardown tests are retained. Tests of serialized orderings
  are not simultaneous native fault injection.
- The one IDLE-03 regression failure,
  `boot_root_seed_precedes_registration_and_writable_service_publication`,
  reproduces alone on archived pre-IDLE-03 `0b71b1158` and on the candidate:
  `file_channel.rs:111` unwraps `None` on the first `RESOLVE_PATH` (test
  call at line 566). Pre-existing relative to blocking; underlying host-fixture
  versus behavior cause was not established. No unrelated patch.
- Native VFS: Terminal launched on the ordinary desktop; single and
  concurrent clients read and reaped, test media hash matched, and permitted
  tmpfs create/write/rename/unlink plus denied path controls behaved as
  expected. Normal FAT completion was traced, and all eight primary guests
  reached S5 with normal lease sync/release, zero live descriptions and vacant
  counters. A forced pending transport during shutdown, native endpoint/owner
  death at the wake edge, hot removal, and overnight indefinite idle were not
  demonstrated. The existing integrated storage harness also ran in TCG2
  on the candidate and IDLE-03 reference. Both passed in-session KV get/put
  and independent Helios and reached S5 with zero unresolved obligations.
  Both failed the shared workload at `mkdir /state/users/0`, observed
  `/state` without a protected storage attachment, failed the paired
  capacity/StorageCtl checks, and could not find the KV file on the closed
  state image. In-session KV is not persistence. This topology/fixture
  limitation reproduces unchanged and does not qualify a live remount or
  storage withdrawal. No permission, admission or storage repair attempted.
- Focused app probes verified Files and Edit visible and captured the
  populated `/tmp` Open dialog. The initial scripted switch from Files to
  Edit timed out; a reordered retry rendered all three but later failed to
  reacquire Terminal focus, so neither app-only harness earned S5 credit.
  No completed picker selection, editor save/reopen, full navigation or
  repeated app closure qualification.
- Focused KVM1, KVM4, Q35/OVMF KVM2, KVM2 periodic override, and masked KVM2
  coarse fallback all reached ordinary desktop/Terminal and clean S5.
  KVM1/KVM4/OVMF selected coarse fallback in these runs; only the explicit
  periodic override retained qualified TSC with periodic LAPIC. TCG2 is
  functional corroboration only, not high-resolution performance evidence.
- Unmodified Melody/Mina played WAV, Ogg Vorbis and MP3 to observed EOF,
  with zero sampled underruns and normal player/worker exit; last sampled
  positions were 5826, 1813 and 5825 ms. The wall observation included
  startup/drain (12.14, 8.12, 12.14 s); it is not media duration or a refill
  measurement. Unmodified AVI probe submitted 120/150 frames for 320×240
  MJPEG/24 and 640×360 MJPEG/30 in 5.000 s guest time each, with matched
  replies/settlement. Frame interval median/P95/max: 40.10/50.23/50.60 and
  30.29/40.45/40.99 ms. File-backed probe I/O medians 1.56/1.51 ms versus
  comparable earlier probe medians 10.79/8.07 ms; these are extraction I/O
  spans, not per-syscall VFS time, isolated buffered refill, or physical
  presentation. Audio per-refill and correlated VFS latency are unmeasured.
  Multimedia harness cleanup is separate from the S5 matrix.

## Qualification Gates

| Gate | Decision |
|---|---|
| VFS wakeup correctness | Passed for ordinary observed requests and deterministic registration orderings; full native lifecycle matrix remains open. |
| Idle CPU preservation | VFS below 1% in 6/6; guest busy varied around baseline, host corroborates low idle cost. |
| Read latency recovery | Pooled median passed; tails, across-run consistency, and sustained historical throughput parity not qualified. |
| Storage completion correctness | Ordinary FAT and normal shutdown settlement passed; forced deferred/pending lifecycle remains open. |
| Production readiness | Blocked. |
| SUNLIGHT-IDLE-04 readiness | Blocked; no milestone promotion. |

See [the machine-readable ledger](sunlight-idle-03a-results.json) and
`target/idle-03a/` for boot and serial logs, images/identities, QMP snapshots,
measurements, trace dumps, test outputs, and the disposable harness. IDLE-01,
02 and 03 evidence is retained separately.
