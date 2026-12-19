# SUNLIGHT-IDLE-03B — VFS tail latency attribution and production qualification

## Decision

Keep the IDLE-03A event-driven VFS path and the MemoryDB startup parking fix.
The quiet KVM2 release retest passes median and P99: 0.621 and 2.228 ms for
event-driven FAT reads versus 0.685 and 4.467 ms for polling. Tick blocking
still clusters near 10 ms. The historical 23.17 ms event P99 did not recur
in the quiet retest. Its requests were not individually traced, so their
cause remains unknown.

Multi-client tails are real. In two fresh four-client diagnostic runs, all
13 reads above 30 ms spent most of their time between client ready and
dispatch, after VFS had replied. A separate set of 10–30 ms reads spent
most of the interval from publication to VFS pull. Under contention the
existing owner-ready trace is not request-specific, so it cannot split this
interval into queue service, notification, readiness and dispatch for any
one client. Keep both findings open. No measured defect supports changing
the wakeup, drain policy, scheduler, or timers in this milestone.
Production and SUNLIGHT-IDLE-04 remain blocked.

## Method and release controls

Two independent PC BIOS KVM2 boots per implementation, run serially for the
primary comparison: historical polling from IDLE-02, historical tick blocking
from IDLE-03, and the IDLE-03A candidate. These are the retained matched
release configurations, not same-binary treatment arms. The ledger retains
artifact and probe hashes. All six confirmed TSC with LAPIC one-shot at the
existing logical 100 Hz and reached ACPI S5. All used the damage-only
desktop at 1280×800 with VirtIO GPU 2D and the MemoryDB idle correction.
QEMU and its vCPUs were restricted to host CPUs 0, 2, 4 and 6, without pinning
individual threads to individual cores or fixing frequency. Host was an
i7-1260P. The workload is a logged-in desktop with Terminal and ordinary
background services; it is not an otherwise task-free guest.

Each release boot used two fresh disposable FAT images, an identical
512 KiB input (SHA-256
`33bc8aab40703678c3ebe94d2dd8f2afff285dd901f9234e841e4679f8204fd5`),
and four full sequential passes using one descriptor, rewound between
passes. The native probe brackets each 4096-byte read with the qualified
monotonic clock; it checks byte count, tests the full file against independent
host FNV-1a 2398395845 each pass, and dumps measurements after the read loop.
The measured read interval excludes FNV and rewind. Throughput includes them.

All values below are milliseconds except count. Percentiles use nearest
rank, median uses the two middle values where applicable, and SD is the
population SD. At 1,024 measurements P99.9 is the second largest value:
show it as an order statistic, not a stable population estimate.

| Implementation / boot | n | Min | Median | P90 | P95 | P99 | P99.9 | Max | SD |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Polling 1 | 512 | .438 | .791 | 2.234 | 3.248 | 4.417 | — | 5.602 | .841 |
| Polling 2 | 512 | .392 | .590 | .826 | 1.647 | 5.034 | — | 8.253 | .740 |
| **Polling pooled** | **1024** | .392 | **.685** | 1.575 | 2.589 | **4.467** | 7.008 | 8.253 | .812 |
| Tick blocking 1 | 512 | .759 | 9.971 | 12.430 | 13.684 | 15.906 | — | 24.659 | 2.339 |
| Tick blocking 2 | 512 | .454 | 9.994 | 10.828 | 11.454 | 12.882 | — | 19.496 | 1.580 |
| **Tick blocking pooled** | **1024** | .454 | **9.985** | 11.548 | 12.733 | **15.664** | 19.496 | 24.659 | 1.996 |
| Event 1 | 512 | .427 | .596 | .743 | .855 | 2.228 | — | 2.584 | .264 |
| Event 2 | 512 | .430 | .654 | .865 | 1.145 | 2.184 | — | 2.562 | .287 |
| **Event pooled** | **1024** | .427 | **.621** | .813 | 1.017 | **2.228** | 2.562 | 2.584 | .278 |

Read-loop throughput was 5.33–5.94 MiB/s event-driven, 3.46–5.13 polling,
and 0.391–0.392 tick blocked. This qualifies the short single-client
fixture. IDLE-03A's overlapping guest measurements are retained separately
and do not enter the pooled statistics. Their host runqueue averages do
not identify the time spent by an individual request or support a claim
about frequency, thermals, host scheduling, or VFS.

## Request attribution and phase

Fresh diagnostic guests used the existing default-off 65,536-record
`vfs_wake_trace`. No normal image tracing or per-request serial logging
was added. The client PID, sequence and userspace time interval identify
one fully copied read; the kernel publication ID joins Submit, Queued,
Pull, Reply, ready and Consume. The pre-SYSRET return event and userspace
clock close the final span. For single-client samples, a unique owner
ready observation is joined by owner PID and ordering. For simultaneous
publications, the owner-level hint can cover multiple requests. Report
publication-to-pull intact rather than assigning a wake to the wrong read.

The analysis splits pull-to-reply into nested block syscalls and the
remainder. Block syscall spans include kernel and scheduling overhead;
they do not isolate device time or device interrupts. Pull and reply
publication bracket filesystem work, not separate userspace filesystem
function entries. The recorded ready and dispatch boundary does not measure
host vCPU execution at sub-request resolution. The machine ledger and each
`requests.jsonl` contain timestamps, CPU, tick, classifications, and spans
whose sum equals the complete userspace interval.

- Quiet diagnostic: 512/512 matched reads over two boots. All 512 had a
  unique direct owner-ready observation. Median publication-to-ready
  1.905–1.924 µs; largest 5.022 µs. 508/512 pulled in the publication
  tick. Same- and cross-CPU samples are retained separately. The maximum
  complete read was 2.297 ms; neither a 10 ms nor a 20 ms cluster appeared.
- Quiet nominal phase buckets use publication monotonic time modulo 10 ms;
  the actual tick comes from the trace. Median publication-to-pull per
  phase was 0.094–0.125 ms. Timer delivery can lag nominal phase. No timer
  frequency, quantum, or policy changed.
- Four-client diagnostic: separate boots on host CPUs 0,2,4,6 and 12–15,
  respectively. Each matched 1,024/1,024 reads without trace saturation.
  A synchronized start and delayed logging kept the serial sample dumps
  outside the measured windows. The release controls also showed tails
  (up to 16 ms P99 in one two-client stream and 42 ms in two four-client
  streams), but their dumps may overlap another client's reads.
  Neither control series is pooled with quiet production acceptance.
  An untraced four-client event replay reproduced a maximum of 82.788 ms,
  so the large tail does not require kernel trace instrumentation. Loaded
  polling and tick-blocking attempts selected coarse timers and were
  excluded; loaded tail parity across implementations is unqualified.
- Broad host schedstat counter deltas were 8.01 ms and 46.39 ms summed across
  the two vCPUs across the respective diagnostic workload windows.
  The former is smaller than any of that run's >30 ms ready-to-dispatch
  spans. These counters include launch and collection and are not a
  per-request host trace. They do not separate guest choosing other tasks
  from all effects of host execution, including preemption in KVM or
  host work not covered by the vCPU runqueue wait counter.

| Userspace range | Quiet n (two boots) | Four clients n (two boots) | Dominant measured stages under four clients |
|---|---:|---:|---|
| <1 ms | 494 | 2 | Block syscall spans: 2 |
| 1–2 ms | 16 | 132 | Block spans 74; publication→pull 58 |
| 2–5 ms | 2 | 1,584 | Publication→pull 1,569; block spans 11; pull→reply outside block spans 3; client ready→dispatch 1 |
| 5–10 ms | 0 | 277 | Publication→pull 265; client ready→dispatch 7; block spans 4; client dispatch→consume 1 |
| 10–15 ms | 0 | 31 | Publication→pull 28; client ready→dispatch 2; block spans 1 |
| 15–20 ms | 0 | 7 | Publication→pull 7 |
| 20–30 ms | 0 | 2 | Publication→pull 1; client ready→dispatch 1 |
| ≥30 ms | 0 | 13 | Client ready→dispatch 13 |

For example, request 1443 (P-core run) took 72.937 ms, including 69.249 ms
after client ready and before dispatch, 2.053 ms before VFS pull, and
0.467 ms inside block calls. Request 1987 (E-core run) took 83.225 ms,
including 74.636 ms in the same client dispatch span and 2.644 ms before
pull. Both reached VFS in the publication tick. Four-client queue residence
increases with contention, including later-tick pulls (221 and 315).
Neither distribution isolates a fixed 10/20 ms penalty. Investigate the
verified ready-to-dispatch gaps separately from the pre-pull queue tail.
Neither one gives permission to redesign the scheduler or change VFS
ordering or capacity.

### Seven retained later-tick requests

In IDLE-03A trace-03, seven of 928 reads crossed a single tick before pull
and none was among the slowest. The table uses the historical kernel
submit-to-consume scope. Each saw a ready transition within about 2 µs of
publication and dispatched before the observed tick crossing. Some
operations were dominated by service work, others by queue or client
resumption. Nothing here identifies the old 23.17 ms P99 requests.

| ID | Tick transition | CPU | Total ms | Largest outer span |
|---:|---|---|---:|---|
| 2619 | 2639→2640 | Same | .892 | Pull→reply .499 |
| 2422 | 2624→2625 | Same | .780 | Pull→reply .562 |
| 2607 | 2638→2639 | Cross | .738 | Pull→reply .516 |
| 2360 | 2621→2622 | Cross | .509 | Pull→reply .253 |
| 1861 | 2581→2582 | Cross | .388 | Publication→pull .325 |
| 2013 | 2584→2585 | Same | .350 | Reply→consume .198 |
| 1957 | 2583→2584 | Cross | .345 | Reply→consume .192 |

Trace-02 has 15 later-tick events. Its 2.132 ms maximum was dominated by
1.561 ms between owner dispatch and pull. The trace does not identify
which exact work the owner ran in that interval.

## Isolation and wakeup review

One quiet release cohort used FAT; the control guest compared tmpfs
(n=256, median .168 ms, P99 .462), two FAT readers (256 each, median
.771–.777 ms), four FAT readers (256 each, median 1.326–1.380), reuse at
the same FAT offset (n=128, median .515 ms), and first read after one
second of client silence (n=8, median 1.003 ms; desktop still active).
Repeated offsets do not prove a particular cache hit; their recorded
transport includes ordinary FAT. The same fixture exercised path stat.
Retained IDLE-03A isolation provides ordinary synchronous IPC and absolute
blocking receive round-trip controls (.101/.096 ms median), metadata,
open/read/close, random offsets, and separate empty-file, FAT and tmpfs
measurements. RAMFS as a distinct data backend and live SunFS remain
unmeasured. The Tasks Monitor retry verified the app visible, then ran
512 reads with Terminal in the foreground (median .874 ms, P99 3.621 ms,
max 13.504 ms). It does not establish that Tasks remained fully unoccluded.
A separate three-second CPU-only guest child overlapped all 512 FAT reads
(median .728 ms, P99 80.294 ms, max 85.668 ms). This was a release run
without per-request trace attribution. Neither one-boot control is pooled
with the quiet acceptance sample.

The ordinary VFS path drains bounded turns before waiting; the copied
request path does not create an ordinary endpoint message. A first copied
publication sets freshness and checks the live registered owner under
scheduler serialization. Empty queues do not trigger this wake. Running
and already runnable owners are not re-readied; pending ordinary replies
and nested pending calls retain eligibility guards. Multiple queued
publications remain visible; consuming a hint neither pulls nor replies.
Pull clears freshness. Pending deferred work and release retry retain the
existing 100 Hz safety path. Block completion can progress a continuation;
copied reply publication independently makes its client ready when eligible.
The ordinary FIFO is checked first, and VFS reply-and-wait is not fused
across the bounded file drain. No observed quiet notification cost justifies
changing those boundaries. The cross-client ordering trace does not
qualify long-run fairness or sustained throughput under saturation.

## Lifecycle and storage

In fresh native KVM2 `life-3`, an authenticated IPC handshake confirmed that
each child had opened its descriptor. The parent released its read/write
loop, terminated eight workers, collected exit status 137 for each, and
observed all eight reap, subsequent normal opens and closes, and removal
of each write test file. The exact process exit instant is not recorded by
the VFS trace; user timestamps bracket the kill call:

| Observable request state at kill entry | Result in complete capture |
|---|---|
| FAT reads 1136 and 1157: accepted, already pulled, no reply yet | Neither recorded a reply or consume before capture; children reaped |
| tmpfs write 1221: accepted, not yet pulled | No pull, reply or consume recorded; child reaped |
| tmpfs write 1245: accepted, replied once, client ready | No consume recorded; child reaped |

Other killed workers do not establish an exact in-flight boundary. After the
lifecycle workload the service reported zero descriptions and references
before and at S5. Both leases were vacant, with zero pending blocks,
mapping users, flushes, transport work, retained data and unresolved
obligations. The fixture retains 40,960 bytes of boot DMA, with zero
reclaimed; that is not zero DMA allocation. No native per-namespace
ownership watermark or generic cancellation counter is exposed. The
absence of a trace reply for a killed caller does not by itself prove an
individual storage flush, exact quiescence at kill time, or indefinite
zero retention. The first lifecycle fixture failed for a missing test
directory. The second boot was excluded for coarse clock admission;
both receipts are retained.

The 158-test host registration suite supplies deterministic pending
orderings: sibling close with a parked mutation, exact deferred
completion, cancellation before and after dispatch, late storage
completion/timeout, accepted sync surviving opener retirement, final
exit, close without a stale wake, unresolved releases, publication/reply
barrier, and repeated owner replacement. These test the relevant
serialized registration and ownership rules. The tests do not prove
native simultaneous same-client outstanding operations, injected
temporary native device delay, or shutdown admitted while work is still
pending. Shutdown after settlement was observed; forced-pending S5 remains
unqualified.

Ordinary native tmpfs verified 2 MiB sequential write/read against the
independent FNV-1a 1545051589, random access, linked offsets on a duplicated
descriptor, directory enumeration, creation, rename, reopen, truncate,
delete and negative stat. File sync returned `Unsupported` and directory
sync `Failed`, as in the prior release. FAT: ordinary sequential/reused,
random (retained isolation) and multi-client reads verified; this does not
qualify FAT mutation or persistence. The unchanged integrated storage
harness reproduced the TCG results on a fresh KVM2 fixture, including
failure at `mkdir /state/users/0`, failed protected state and StorageCtl
checks, and an absent KV file on the closed image. It passed in-session KV
and independent Helios and reached S5 with zero unresolved obligations.
The harness's `PASS persistent KV` marker covers in-session operations only.
No authority change or storage repair was made. SunFS's default host run has zero tests;
do not infer live mounting from builds.

## Multimedia and secondary verification

The existing player and video probe were unchanged. Quiet KVM MJPEG runs
submitted 120/150 frames at 320×240/24 and 640×360/30 and recorded clean
cleanup. The loaded replays ran an ordinary FAT reader during playback
and captured the default-off VFS trace. The 24 FPS loaded replay submitted
120 frames, missed zero frame intervals and had 106 traced playback read
completions (submit→consume P99 3.383 ms). The 30 FPS loaded replay
submitted 150, missed one interval and had 109 traced playback reads
(P99 6.094 ms). Quiet 24/30 FPS interval P95s were 50.33/40.13 ms; loaded
were 50.08/40.69 ms. The latter had a 79.84 ms maximum frame interval.
These record submitting and settling, not physical scanout. Initial loaded
runs completed playback but the harness required a normal worker exit;
the replays observed worker reap, including parent-close teardown.
Individual trace reads and frame timing are retained. A matching
buffer-refill boundary is unavailable, so a late frame is not assigned to a
VFS request without an exact join.

Fresh KVM2 quiet and loaded replays reached WAV, Ogg Vorbis and MP3 EOF
and closed normally, with zero sampled underruns across all tracks.
Maximum sampled producer gap was 50 ms quiet and 60 ms loaded. A separate
loaded WAV diagnostic joined 290 player or player-worker reads
(submit→consume median 1.740 ms, P99 12.931 ms, max 14.267 ms), with zero
sampled underruns. Producer gaps and periodic audio buffer levels are
not individual source refill timestamps. TCG receipts from the initial
03B pass also remain available separately.

Fresh KVM1, KVM4, periodic override, coarse fallback and Q35/OVMF KVM2
passed desktop/Terminal, native copied file open and verified reads, and
ACPI S5. Only their observed clock modes are credited; coarse runs are not
in the primary numbers. No new timing qualification is inferred from the
retained TCG guest. Full Files/Edit picker and application persistence
coverage remain open.

## Idle CPU and regressions

In the matched 5–20 s desktop settle windows, VFS was 45.59% polling,
0.116% tick-blocked and 0.254% event-driven; MemoryDB was 0.000% in all
three. Guest CPU was 52.56%, 7.57% and 7.33%; host vCPU 52.65%, 7.95%
and 8.42%. Event guest per-core idle was 92.06% and 93.28%; the guest
reported about 100 logical ticks and 200 timer interrupts per second. Task
percentages normalize across the two online cores. These are sample
windows with normal desktop requests, not a zero-client idle control.
The ordinary build does not expose exact VFS request arrivals, wake
counts, empty receive attempts or recurring allocation. The source uses
blocking receive; the prior diagnostic successfully bounded empty
receive attempts and VFS activity only in its sampled window. Unavailable
current counters are not reported as zero. No production code changed.

Fresh host receipts passed IPC 194, VFS registration 158, filesystem 147,
FAT 26, block 78, multimedia 38, audio 36, MemoryDB 86 and libc 127
(three historical secret-store filters). VFS server passed 109, with the
unchanged boot-root seed failure reproduced at the same source boundary
in the archived pre-IDLE-03 run. The focused process/scheduler harness
passed its first 40 state tests and handoff selector; its service probe
then failed to compile because its fixture enum lacks
`BlockedOnDeadline`. Do not count that suite as a pass. Ordinary and
diagnostic release builds and the initial 03B TCG smoke receipts are
retained. Boot hashes and QEMU/admission/shutdown receipts accompany
fresh runs.

| Decision | Status |
|---|---|
| VFS median latency | Pass for matched quiet release. |
| VFS tail latency | Pass against quiet polling controls. Multi-client queue/dispatch tails, sustained fairness and the old untraced tail remain open. |
| Event-driven wakeup correctness | Pass for ordinary copied work and deterministic wake orderings; no measured reason to change it. |
| Pending-work lifecycle | Partial. Native termination, reaping and post-work S5 pass; pending S5 and injected native delay remain open. |
| Storage compatibility | Partial. Native tmpfs integrity and FAT reads pass; supported native persistence, sync limitations and live SunFS remain open. |
| Production readiness | Blocked. |
| SUNLIGHT-IDLE-04 readiness | Blocked. |
| Separate scheduler performance investigation | Ready. Reproduce competing-client runs with matched polling/tick controls and per-vCPU host/guest dispatch correlation; investigate VFS publication-to-pull independently. |

The [JSON ledger](sunlight-idle-03b-results.json) records exact distributions,
attempt status, lifecycle IDs, regression outcomes and paths to raw evidence.
`target/idle-03b/live-kvm/` contains the replay probe, analysis scripts,
serial logs, screenshots and per-request ledgers. Earlier 03B artifacts
and incoming documents were preserved. No commit or push was made.
