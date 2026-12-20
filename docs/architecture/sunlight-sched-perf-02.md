# SUNLIGHT-SCHED-PERF-02 — Round Robin dispatch latency

December 20, 2026. Continuation of [PERF-01](sunlight-sched-perf-01.md).
The [results ledger](sunlight-sched-perf-02-results.json) and
[replay evidence](../../target/sched-perf-02/README.md) keep exact replays,
diagnostic builds, failed attempts, and historical measurements separate.
No production scheduler or service code was changed.

## What a dispatch wait measures

The deadline owner validates the generation and publishes Ready under
`SCHEDULER`. If a CPU already owns the context, the wake requests a pass
on that CPU; otherwise the scheduler appends to an eligible CPU's FIFO
and requests a pass there. A remote request is coalesced and flushed after
the guard. This is an intent to re-evaluate. A logical timer boundary, an
IPI handler entry, reaching the scheduler, starting a queue selection,
selecting the task, and observing it execute are six different cuts.

The [Round Robin selector](../../kernel/src/sched/mod.rs#L1892) leaves an
eligible running turn open when its slice has not expired and no strictly
better nice wake is eligible. Equal nice wakeups do not displace it. A
lower nice candidate can bypass FIFO under the existing cap. Positive
nice can defer admission on FIFO visits; a carried turn has already paid
its charge. The live RR formula is `1 + floor(burst_score × 7 / 1024)`
ticks, with a 10 ms logical tick. All nice levels use the same 10–80 ms
range; nice changes admission and priority wake decisions, and the
observed distribution can still differ by nice. The BORE 5–50 tick
formula is not an RR control. The first-turn budget also depends on the
initial burst score. The calibrated `Slice` charges elapsed time across
running fragments, including the kernel while a task still owns its
CPU. This is not an independent measurement of host execution.

Blocking, voluntary yield and exit retire the turn; wakeup does not
refill the old slice. A forced priority interruption may preserve a
residual of at least 1 ms (or one callback tick in coarse mode). The
default carried turn goes to the local front. There is no automatic
cross-core migration as the wait ages. Placement is least
`queue depth + current task` among the allowed CPUs, ties by CPU order;
an idle picker can attempt bounded theft. A remote stack pin can defer a
candidate independently of queue position, and a positive nice skip can
requeue an otherwise dispatchable candidate.

The BSP owns the logical 100 Hz sequence. Delayed timekeeper updates can
advance more than one logical boundary at one callback. AP timer callbacks
do not advance it. BSP deadline-only IRQs expire waits and can call the
selector when local intent is pending; they do not add a logical tick or
fallback slice charge. An IPC reply makes its recipient Ready and may
trigger an existing IPI or safe park boundary; delivery of a reply or
notification does not grant a new turn. An expired calibrated turn still
needs an eligible scheduling point to rotate.

For a stable equal-nice FIFO, the approximate wait is the running turn
remainder plus the service consumed by older eligible entries before
selection, plus time between eligibility and the next dispatch point.
At 70–80 ms per full compute turn, two such turns already amount to
140–160 ms. Blocking shortens that estimate; priority bypasses, nice
skips, a pin, work theft, placement changes and late scheduling points
can invalidate the static estimate. Tail explanation requires an
individual timeline.

## Historical controls

| Evidence | Relevant cut |
| --- | --- |
| [TIME-HR-04B](sunlight-time-hr-04b.md) | Periodic mixed KVM2/KVM4 P95 Ready to Running 90.31/70.29 ms. P95 detection 4.84/4.76 ms and measured timer phase-one lock wait 2.43/28.74 µs. These are separate distributions under a different timer owner. |
| [TIME-HR-05F](sunlight-time-hr-05f.md) | Qualified production LAPIC one-shot and rollback. The 300 s release sustained 275,208 native waits with logical cadence audited. It did not establish a tail ceiling. |
| [IDLE-03B](sunlight-idle-03b.md) | All 13 selected contended reads above 30 ms were dominated by post-reply dispatch. Other tail reads had a publication-to-pull component. The two paths require separate attribution. |
| [MEMORY-05C](sunlight-memory-05c.md) | Original sequential/random four-reader resource module throughput fell 22.9%, 19.3%, 16.2% in three pairs. One traced archive read had a long reply-to-consume gap; this did not establish an aggregate scheduler cause. |

The 192 PERF-01 joins remain in their original file. The initial 87.58 ms
P95, 238.68 ms P99, and 12.23 µs P95 context preparation are historical
measurements, not targets measured in new guests.

## Reproduced baseline

The unchanged PERF-01 trace image completed three exact KVM2 boots and
three additional boots with four mixed phases each. The original 192
observations are excluded from both aggregates. Values are milliseconds
except the last column. Percentiles use nearest rank; median uses the two
middle values when applicable.

| Population | Joined / attempted | Median | P95 | P99 | Max | Selection to prepared P95 (µs) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| PERF-01 historical | 192 / 192 | 0.100 | 87.58 | 238.68 | 264.76 | 12.23 |
| Three exact replays | 499 / 576 | 0.039 | 154.82 | 174.66 | 175.01 | 8.23 |
| Three extended replays | 2,013 / 2,304 | 0.060 | 166.56 | 234.57 | 267.37 | 7.68 |
| Detailed KVM2, all mixed waits | 1,280 / 1,728 | 0.041 | 86.95 | 224.88 | 265.33 | 7.06 |
| Detailed KVM2, wholly within worker overlap | 356 / — | 80.80 | 214.60 | 254.98 | 265.33 | 8.11 |

Exact per-run P95 was 160.12, 172.71 and 85.21 ms. Ring loss means
retained rows describe the joined sample, with no imputation. Extreme
waits in the repeated run reached the historical scale. The low median
in these aggregates mixes loaded waits and later quiet waits and does
not establish a sub-millisecond loaded dispatch median.

| Ready to selection (ms) | <1 | 1–5 | 5–10 | 10–20 | 20–50 | 50–100 | 100–200 | >200 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Exact replay | 380 | 1 | 0 | 0 | 1 | 87 | 30 | 0 |
| Extended replay | 1,381 | 2 | 4 | 2 | 16 | 460 | 102 | 46 |
| Detailed, all mixed waits | 909 | 3 | 2 | 1 | 7 | 300 | 39 | 19 |
| Detailed, wholly loaded | 0 | 1 | 1 | 0 | 1 | 296 | 38 | 19 |

The detailed boots, pooled within each boot, joined 425/439/416
samples, with P95 84.99/154.45/85.17 ms and P99
220.09/174.85/234.82 ms. 1,266 of the 1,280 joins had retained
timeline sequence coverage over the wait. Missing chains after ring
overwrite are not treated as fast observations. Ready-to-enqueue
P95 was 2.15 µs where the enqueue was observed.
The unchanged extended artifact independently joined 610 wholly loaded
waits: median 84.49 ms, P95 224.61 ms, P99 255.05 ms. Different
retention and observer behavior limit comparisons between trace builds.

In two accepted ordinary control boots, all six additional mixed phases
admitted four workers. P95 end-to-end sleep overshoot for wholly loaded
samples ranged from 86.53 to 224.69 ms. Across those phases one worker
repeatedly completed roughly three times as many batches as an individual
peer (Jain 0.754–0.761). In the compute-only phase with four workers,
Jain was 0.99982. The mixed split also occurred in the legacy trace; the
first two exact replays instead had near-equal worker progress and
longer sleeper waits. A 3+1 placement and a 2+2 placement can expose
different per-CPU queue residence and throughput even with equal nice.
Do not generalize pure compute fairness to the mixed load.

## A complete long wait

In the separate spare-core smoke, PID 44 (wait index 24, nice 0) was
enqueued on CPU 0 with five physically dispatchable entries ahead and
65.15 ms of nominal slice left for worker 48. The waiter stayed on
CPU 0 and was selected after **234.84 ms**. The
[full timeline](../../target/sched-perf-02/smoke-final/work-0-longest.json)
has both CPUs' retained events over this interval. CPU 1 was also
charging an independent compute worker; this is not a proved eligible
idle CPU. The trace saw 24 successive logical tick observations on the
BSP, 22 target dispatch checks, 18 entries to the selection path, 10
target IPI handling receipts and 24.34 µs of intersecting measured
interrupt guard acquisition. Notification counts refer to the target
CPU, not a one-to-one delivery receipt for this waiter.

| From Ready | Observed CPU 0 event |
| ---: | --- |
| 4.77, 14.77, 24.77 ms | Nice −5 service PID 6 preempts worker 48. Worker 48 resumes its carried entitlement after each short service turn. |
| 74.78 ms | Worker 48's charged 7-tick turn expires after about 79.36 ms of total charge. PID 36 executes briefly; worker 45 follows at 75.02 ms. |
| 104.77, 114.76, 124.77 ms | The same service interrupts worker 45, whose residual turn again resumes ahead of the FIFO. |
| 154.76 ms | Worker 45's charged turn expires after about 79.46 ms. PID 38 executes briefly; worker 47 follows at 154.88 ms. |
| 234.75 ms | Worker 47's charged turn expires after about 79.87 ms. PID 43 executes briefly. |
| 234.84 ms | First observed FIFO visit for PID 44 admits it. Selection, preparation and first observed userspace have separate timestamps. |

Static budget estimate: 65.15 ms remaining + two nominal 70 ms worker
turns ≈ 205 ms even before elapsed overshoot at the next eligible
boundary and service work. Replacing the nominal estimate with the
observed 74.78 ms until worker 48 yielded its entitlement and the next
two approximately 80 ms spans accounts for nearly all 234.84 ms.
Repeated worker selections in this case are fragments of the same
admitted turn, not a new quantum each time. The trace establishes the
guest ordering and accounting, not that the host ran the vCPU
continuously. Other top waits near the ring overwrite boundary retain
timestamps, while missing opportunity or migration fields remain null.

The three longest primary cases were consecutive expirations of PID 54
on CPU 0 in `trace-final-3/work-2`. The longest starts with four eligible
entries ahead and 75.61 ms of nominal budget left for worker 57.
Worker 57's turn ends at 84.89 ms, worker 58's at 174.88 ms, and
worker 55's at 264.88 ms. The waiter is picked at **265.33 ms**, after
one brief intervening task. The target records 27 logical tick
observations, 36 dispatch checks, 35 picker paths and 63.35 µs in
measured IRQ lock acquisition. The other two waits, 264.69 and
264.47 ms, have 3 eligible entries ahead, 27 logical tick observations
each, 15 and 28 picker paths, and 10.27 and 34.08 µs of measured
interrupt lock acquisition. None of the three shows a traced migration.
The [primary timeline file](../../target/sched-perf-02/trace-final-3/work-2-longest.json)
retains each incumbent, repeated selection, FIFO visit, notification and
preparation timestamp. Queue order and carried service account for
these cases; the trace does not allocate every microsecond of off-vCPU time.

## Workload controls

The same PERF-01 native probe ran quiet 5 ms absolute sleep, absolute IPC
receive timeout, synchronous IPC with checked IDs and replies, compute
cohorts of 1/2/4/8, nice 0/5/10, the four-worker sleeper control and
four concurrent VFS readers. Actual admitted workers are counted from
progress and reap receipts. A control attempt's four-reader phase hit
the probe's fixed 15 s collection cutoff; its preceding complete
phases are descriptive observations, separate from fully settled guests.
That attempt admitted 1/2/4/8 workers with 562,160 / 1,060,424 /
896,560 / 837,120 aggregate batches. Jain for equal workers was
1.00000 / 1.00000 / 0.99982 / 0.99983. Nice 0 workers completed
277,624–281,432 batches each, compared with 63,872–65,208 at nice 5
and 35,672–37,608 at nice 10 under that cohort. Mixed bursts vary with
queue placement; fairness, throughput and maximum progress gaps remain
separate controls. The per-worker trace distinguishes nominal budgets,
completed charged service, uninterrupted fragments and observed CPU
changes. Charging and guest telemetry may include host pauses.

The settled diagnostic isolation boot joined 739 quiet sleep and 703
absolute receive timeouts. Ready-to-selection P95 was 126 and 167 µs
respectively; end-to-end overshoot P95 was 196 and 322 µs. Quiet peer IPC
P95 was 213 µs round trip with no same-cut Ready join. The four-reader
64 KiB phase completed all reads at 77.50 MiB/s. Observed median nominal
budgets in the traced nice cohort were 7–8 ticks at nice 0, 7 at nice 5,
and 6–7 at nice 10; captured P95 uninterrupted fragments were about
9.7–29.8 ms across those workers. Short higher-priority interruptions
can split much longer charged turns; these distributions describe
fragments separately from the entitlement length.

The separate compound probe used two compute workers, one VFS reader,
a synchronous IPC pair and a 5 ms sleeper. Its qualified guest completed
and settled, with 121 deadline joins and 85.11 ms P95. It does not
replace the original sleeper-plus-four-worker baseline. The JSON
retains quiet and loaded sample counts and application timing.

New tasks use preferred placement; detached deadline wakeups use
least-loaded placement; IPC and I/O can nudge a live owner. For the
traced long waits, same-CPU FIFO residency and nontrivial incumbent
slices are evident. Quiet deadline and IPC receipt distributions do
not identify a scheduling class or predict loaded tails. There is
no matched per-class queue-residence ranking for filesystem waits,
physical input and background services; the VFS and input probes do
not supply the same task/operation join as the deadline sleeper.

## Desktop and multimedia

The initial quiet Terminal run showed exact-pixel QMP scanout echo
in 3 of 6 attempts, with first matching scan upper bounds of
26.94–72.48 ms from injection. The repeat matched 8 of 8, with a
67.45 ms median upper bound after echo calibration. This does not
isolate the very first key after idle. Quiet and four-worker Clock
launches showed a window and reaped on normal close. Launcher and
application receipts stop at software observation. There is no
matched scheduler join for loaded Terminal input, clock cadence,
window dragging, or native display submission. Physical presentation
was not measured.

Native Files opened `/mnt`, published its navigation-complete and window
receipts, and reaped on Escape. The combined desktop attempt remained
incomplete after that app reaped because its Calculator visibility
checkpoint timed out; the Files phase does not stand in for guest S5.
The focused Calculator retry from a clean desktop reported 60 ms from
the shell's launch request to the window visibility receipt, then
reaped on Escape. Its later Terminal launch timed out before shutdown;
guest settlement is unverified in that attempt. The Calculator serial
receipt is a software observation.

Unchanged WAV/MP3 playback produced seven sampled underrun values of
zero per format in the accepted quiet and loaded controls, and reaped.
The sample counter does not measure individual worker wakeups, DMA
submissions or all between-sample gaps. The verified MJPEG fixtures are
320×240 at 24 FPS and 640×360 at 30 FPS. The quiet videos acknowledged
192/240 frames and reached EOF. The initial 320×240 loaded launch
acknowledged 192 frames, but none of their submissions occurred inside
the common observed four-worker interval. That launch does not supply
a loaded frame comparison. A fresh run with the same player and
34 s worker window reached EOF with 192 acknowledgements and 13
submissions inside the common worker interval. P95 submission
lateness was 8.33 ms quiet, 13.55 s over the loaded replay, and
13.71 s over its small overlapping subset. Its P95 software
inter-submission gap was 970 ms. The 640×360 nominal loaded run
acknowledged 240 frames and reached EOF with 12 submissions inside the
four-worker overlap. Submission lateness P95 was 6.67 ms quiet and
17.42 s over the entire loaded run; partial overlap and the software
timing cut prevent attributing the difference to worker dispatch. The
report retains acknowledgement and ordinary reaping; it does not
claim presentation cadence, audio buffering, or historical media fixes.

## Resource and host controls

The exact [MEMORY-05C](sunlight-memory-05c.md) boot master, binaries and
synchronized probe are no longer present locally under their recorded
paths. A separate frozen embedded/module pair ran the PERF-01
four-reader wallpaper probe with identical operation counts and
access patterns across that pair. All four readers finished their 96
application reads at each size. Embedded vs module aggregate was
41.67 vs 44.36 MiB/s at 64 KiB and 44.36 vs 33.74 MiB/s at 256 KiB
(+6.5%, −23.9%). The ledger retains per-reader spans, the raw read
latency distribution and returned byte counts. That pair has no
independent VFS execution-clock or client dispatch decomposition;
it is a limited control, not a replacement for the historical
three matched pairs or proof of a scheduler cause.

Measured IRQ synchronization occupies only tens of microseconds of
the longest complete waits, despite many scheduling checks. The
trace cannot exclude other host delays, interrupt masking, or work
outside those acquisitions. Guest elapsed TSC and host vCPU execution
counters have different semantics. The primary runs used the original
host mask; the spare-core controls used separate masks and retained
coarse clock rejections. No performance conclusion pools those arms.

Linux reported nonzero per-thread runnable-delay deltas even though
`kernel.sched_schedstats` was 0. Across the nine detailed KVM2 mixed
phases, individual vCPU deltas ranged from 0.23 to 70.07 ms per roughly
10.4–10.8 s host phase. Measured vCPU execution was 98.15–98.91% of
the two-vCPU phase capacity. In the 256 KiB resource control, the
module guest accumulated about 2.35 s runnable delay per vCPU versus
roughly 2–3.5 ms on the embedded arm. That host imbalance materially
confounds the resource comparison. Phase summaries cannot assign
delay to one deadline or distinguish all non-running causes.

The rebuilt release control matched the trace release configuration
with the diagnostic cfg absent. Its three four-worker mixed phases
completed 926,424–1,132,848 batches versus 986,032–1,200,504 across the
nine detailed trace phases; switches and worker-gap distributions are
in the ledger. During matched short idle windows, guest busy CPU was
4.83% for that control and 2.63–3.65% across the trace boots. These
overlapping throughput ranges and differing placement cannot isolate
per-hook overhead or prove a throughput gain from observation. No
candidate performance change entered qualification.

## Secondary and regression checks

These are focused controls, not replicas of the primary host mask.

| Configuration | Observed result |
| --- | --- |
| PC KVM1 | Qualified TSC and one-shot; 133 mixed joins, aggregate phase P95 0.79 ms, four workers and S5. Most retained observations are outside sustained all-worker overlap; this is not a topology speedup. |
| PC KVM4 | Qualified TSC and one-shot; 187 joins, aggregate phase P95 86.11 ms, four workers and S5. |
| PC KVM8 | Booted and settled with four workers, coarse monotonic source and periodic fallback. Excluded from qualified TSC comparisons. |
| PC KVM2 explicit periodic override | Qualified TSC, periodic compatibility override; 126 joins, aggregate phase P95 81.93 ms, four workers and S5. |
| Q35 OVMF KVM2 | Initial attempt fell back. The fresh retry qualified TSC and one-shot, joined 110 waits (phase P95 85.50 ms), reaped the cohort and reached S5. |

Native process lifecycle, SMP, nice accounting, IPC, absolute sleep,
absolute receive, VFS read and desktop controls exercised both the
retained ordinary and rebuilt/diagnostic release configurations where
indicated by their individual receipts. The original guest-health
parser checked KBUILD identity, exceptions and per-vCPU S5 health
records. The boot panic in the first local trace artifacts came from
two inherited linker scripts resolving `__kernel_end` to
`__kernel_start`; the final isolated builds supply the original
script once and check the ELF symbols before boot. This was a harness
build fault, with no production memory or scheduler changes.

Host verification: 40 focused scheduler, handoff, foreground lifecycle,
runtime accounting and timekeeping cases; the queue publication probe;
22 scheduler, media and health runner tests; 20 deadline, boundary and
clock policy/recovery state cases; 194 IPC, 279 native UI, and 108 VFS
library passes. The scheduler service wrapper still lacks its
`BlockedOnDeadline` mock, and the clock device wrapper still lacks
`first_absolute_deadline`; those wrappers did not pass. The historical
VFS `boot_root_seed_precedes_registration_and_writable_service_publication`
failure reproduced. No new fault injection run is claimed for clock
recovery, nor does host testing replace native deadline ownership
qualification.

## Evidence contract

The exact replay boots the same PERF-01 v3 release diagnostic ELF and
ISO, boot and media masters, host CPU mask, 15 s settle and 15 s idle
window. It executes the unchanged 768 × 5 ms quiet deadline phase and the
192 × 5 ms mixed phase with four nice-0 workers, a common start 1.8 s
after setup, and an 8 s work interval. The extended replay repeats the
same mixed phase within each fresh guest; repeated phases in one guest
are not independent boots. A wait is wholly loaded only if its request
and first receipt fall inside all four workers' common observed progress
window and configured stop. Extra waits after that interval remain a
separate population in the results. The kernel, boot media and
`B.ELF` identities, QEMU version, complete flags, run history, clock
receipts and shutdown observations are in the raw ledgers.

The new diagnostic trace is restricted to an isolated source snapshot
and one explicit Rust cfg. It uses a sequence-published 32,768-row ring
per CPU, up to eight CPUs, and no per-event serial writes. It retains probe
task markers and captures ambient scheduler events while a tracked absolute
wait is Ready. The enqueue census examines at most 32 entries already
ahead; physical dispatchability at that instant does not imply nice
admission at a later visit. Per-row fields distinguish missing metadata
from zero. An interval with an overwritten or uncommitted sequence cannot
by itself prove the absence of an event. `start_charge` is a kernel
checkpoint and the fenced userspace timestamp is observed execution
after return. Neither is hardware presentation.

Trace instrumentation adds per-hook filtering and timestamps, targeted
FIFO census, and extra ring writes during a watched wait. It does not
replace the scheduler mutex or change notification, selection, timer or
slice policy. A lock span around the interrupt's actual acquisition
includes elapsed time before the lock receipt and any host interference
there. It does not cover all scheduler guard holders. The runner samples
`/proc` around phase boundaries and records whole-host load,
per-vCPU runtime and runnable-delay deltas. Host tracefs is not readable;
these snapshots cannot align host scheduling with an individual guest
deadline. Guest monotonic telemetry is sampled on a separate publication
cadence that can lag phase boundaries.

## Decision boundary

An implementation correction is justified only by repeated evidence of an
avoidable delay or cost with the same selection policy. The structural
review found places worth measuring: least-loaded placement scans eligible
cores, priority search traverses FIFO under a core guard, FIFO pops briefly
reacquire that guard, and carry placement removes an entry just inserted
at the tail. Merging these work items or eagerly rotating for equal-nice
wakes would confound causality. In particular, selecting an intermittent
task earlier than the current RR entitlement permits is wake policy work
for PERF-03.

| Decision | Disposition |
| --- | --- |
| 1. Dispatch implementation correctness | No correctness defect demonstrated in the joined intervals. FIFO picks, priority interruptions and carried turns explain observed ordering. This is scoped evidence, not a universal correctness proof. |
| 2. Identified latency causes | Multiple eligible incumbent/FIFO turns dominate representative 235–265 ms waits. Short higher-priority interruptions, elapsed-to-next-boundary overshoot and queue placement matter. Host delay remains unseparated. |
| 3. Round Robin implementation optimization | No independently measured implementation cost warrants an opt-in correction in this run. Keep global tick, quantum, queue order and nice unchanged. The 50% P95/P99 reduction was not demonstrated. |
| 4. Future wakeup policy | Proceed to policy investigation in PERF-03 only. Compare wake preemption rules against FIFO and carried-turn guarantees, mixed fairness, compute throughput and progress. Loaded 80.80/214.60/254.98 ms median/P95/P99 does not meet the stretch targets. |
| 5. SMP placement investigation | Focused follow-up justified by repeated 3+1 charge placement and uneven mixed progress. No sustained eligible-idle failure was established; validate workload-aware evidence without adding app-specific kernel classification. |
| 6. Userspace niced integration | Keep policy in ring 3. Existing nice differentiation observed; no integration change is qualified. |
| 7. MEMORY-05D | Hold production requalification. Existing throughput finding remains independent; repeat original resource readers with both client and VFS joins. |
| 8. AUDIO-PERF-01 | Ready as an independent diagnostic investigation. No claim of audio implementation or performance qualification. |
| 9. MEDIA-04C | Performance gate remains open. Need sustained overlap, per-operation dispatch and submission joins, and separately qualified presentation. |
