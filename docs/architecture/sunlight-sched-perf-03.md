# SUNLIGHT-SCHED-PERF-03 — Round Robin quantum and interactive latency

December 20, 2026. Continuation of [PERF-01](sunlight-sched-perf-01.md) and
[PERF-02](sunlight-sched-perf-02.md). The [machine ledger](sunlight-sched-perf-03-results.json)
and [raw evidence](../../target/sched-perf-03/README.md) keep historical measurements,
new matched boots, rejected attempts and incomplete observations distinct. The
production scheduler, timers and service policy were left in place.

## Actual scheduling model

The active scheduler is [Round Robin](../../kernel/src/sched/mod.rs#L133).
It grants `1 + floor(burst_score × 7 / 1024)` ticks when starting a fresh turn.
A new process or thread starts with score 256: **2 ticks (20 ms)**.
A sustained worker can converge to **8 ticks (80 ms)**; the minimum is
**1 tick (10 ms)**. This is an adaptive range rather than a fixed default or a
maximum wall time. [Budget](../../kernel/src/sched/mod.rs#L237) ·
[Initial score](../../kernel/src/process/mod.rs#L739) ·
[Turn accounting](../../kernel/src/sched/mod.rs#L1260).
At score 0–1024, the nominal tick transitions are at 147, 293, 439, 586,
732, 878 and 1024. Closing a turn updates the burst score by one quarter of
the difference (rounded toward the new sample). The sample saturates at 20 ms
of charged service. The separate 5–50 tick BORE formula includes a nice
modifier but does not select or charge the live RR turns.

| Native nice (all supported values) | Fresh RR budget: initial / min–max | FIFO visit charge and priority |
| --- | --- | --- |
| −10, −9, −8, −7, −6, −5, −4, −3, −2, −1, 0 | 2 / 1–8 ticks; 20 / 10–80 ms | No positive-nice visit charge; a pending wake may bypass only a strictly worse nice incumbent. |
| 1, 2, 3 | Same | Charge 1, or 2 above burst score 768; visit threshold −3. |
| 4, 5, 6, 7 | Same | Charge 2, or 4 above score 768; visit threshold −2. |
| 8, 9, 10 | Same | Charge 3, or 6 above score 768; visit threshold −1. |

[Native nice syscalls](../../kernel/src/arch/x86_64/syscall.rs#L6554) clamp to
−10…10; non-root callers cannot raise priority or change another UID's task.
Positive nice can defer a visit. A skip repays the charge plus one point, and
after more than 100 logical ticks since last run the skip check is waived.
This limits one admission rule; it does not bound time before a visit, a pin,
or a delayed dispatch opportunity. At most four consecutive priority bypasses
occur before FIFO progress is required. A carried turn skips a repeat visit
charge. Nice therefore affects share and latency without directly scaling the
nominal RR slice. [FIFO admission](../../kernel/src/sched/mod.rs#L1732) ·
[Strict-nice wake check](../../kernel/src/sched/mod.rs#L1837).

| Transition | Live behavior |
| --- | --- |
| Voluntary block or yield | A completed block, yield or exit retires the entitlement. Time charged until the outgoing execution cut can include a blocked syscall's kernel tail. A ready-before-park race can nudge a still-owned task; a wait-state transition or a notification is not itself a fresh dispatch. [Slice](../../kernel/src/sched/quantum.rs) · [Deschedule](../../kernel/src/sched/mod.rs#L2020) |
| Priority interruption | When the incumbent is still Running and unexpired, a strictly better nice wake can carry the same frozen budget, consumed service and callback charge. Keep at least 1 ms calibrated residual, or at least one fallback callback tick. By default reinsert ahead of the local FIFO; opt-in `rr_carry_tail` changes placement but was excluded. Expiration and ordinary rotation reinsert at the tail. [Credit](../../kernel/src/sched/quantum.rs#L15) · [Reinsertion](../../kernel/src/sched/mod.rs#L2053) |
| IPC delivery or deadline wake | Reply/direct delivery resolves transport ownership and then the waiter becomes Ready. Absolute sleep and receive expiration validate the indexed heap owner and wait generation; the timed-out receive detaches its endpoint waiter before completion. Neither path replenishes a prior slice. A still-owned context requests a dispatch check on its owner; detached tasks queue once, then get a fresh turn if selected. [IPC wake](../../kernel/src/sched/mod.rs#L2439) · [Reply](../../kernel/src/ipc/mod.rs#L1971) · [Deadline finish](../../kernel/src/sched/sleep.rs#L303) |
| Ordering, affinity and migration | `queued_on_core` witnesses unique membership. Admission can prefer a CPU; a detached wake chooses the smallest `queue length + incumbent` allowed by `cpu_mask`, with CPU-order ties. Selection validates Ready, affinity, context and remote stack ownership; a pinned entry can be deferred. An idle or exhausted picker can steal from the backlogged queues with a try-lock, up to half the backlog and at most 32 candidates. It skips victim queues of one entry or less. Wake placement and theft can migrate detached tasks; aging does not migrate a running task, and queued credit travels with the task. [Placement](../../kernel/src/sched/mod.rs#L568) · [Enqueue](../../kernel/src/sched/mod.rs#L845) · [Steal](../../kernel/src/sched/mod.rs#L1535) |
| Local / remote intent | Only the target consumes its reschedule bit. A local request can be consumed at an eligible IRQ or an existing safe post-SYSRET park boundary. A remote request can also publish a coalesced LAPIC IPI delivery obligation, flushed outside shared guards. Retained priority intent can request a subsequent interrupt even if the peer never blocks. A received interrupt causes reevaluation; equal-nice Ready alone cannot displace a still-eligible unexpired incumbent. [Intent](../../kernel/src/sched/requests.rs) · [Delivery](../../kernel/src/sched/mod.rs#L4514) · [IRQ](../../kernel/src/arch/x86_64/interrupts.rs#L1060) |
| Logical accounting / hardware | BSP timekeeping advances at logical 100 Hz, using elapsed qualified time when available, and can advance multiple boundaries at one callback. AP LAPIC callbacks are periodic near 100 Hz but never advance global logical time. Production BSP LAPIC one-shot admits a qualified source and programs the next eligible deadline or maintenance edge. A deadline-only IRQ can expire a wait and schedule pending intent without charging a fallback slice tick or advancing the ordinary tick branch. Calibrated slice expiration charges elapsed execution fragments; fallback charges delivered scheduler callbacks. Neither mode creates a per-turn alarm. An expired slice is observed only at a scheduling opportunity. [Timekeeper](../../kernel/src/timekeeping.rs#L71) · [IRQ branches](../../kernel/src/arch/x86_64/interrupts.rs#L1128) · [Admission](../../kernel/src/arch/x86_64/clock_event/selection.rs#L85) |

`init` launches `sunlightd`, which declares `niced.service` as a simple root
unit with scheduler-control and lifecycle capabilities, on-failure restart
and a three-second restart delay. The daemon maps read-only telemetry, publishes
`niced`, and blocks between IPC messages with a one-second maintenance timeout.
Its in-memory rules apply by exact process name when a configured task first
appears in telemetry. Defaults: `timer_server`, `tty_server`, `sshl`,
`net_server` and `sunlight-niced` at −5; `pty_server`, `sunlight-kbd`,
`sunlight-terminal`, `sunlight-mouse`, `display_server`, `audiod` and
`vfs_server` at −10. All current entries are protected and have watchdog
period zero by default. Configured unprotected entries could receive a +2
penalty above 85% average over 10 s, starting after a five-second grace,
with a 30 s escalating cooldown; recovery checks every 15 s below 30% and
steps toward original nice by one. Protect skips that logic; an arbitrary
unconfigured app does not become a monitored entry merely by using CPU. The
watchdog and daemon set-nice protocol stay in userspace. Check the serial
identity of each actual service rather than inferring a setting from its unit
alias. [Startup](../../services/sunlightd/src/main.rs#L474) ·
[Daemon](../../services/sunlight-niced/src/main.rs#L70) ·
[Defaults](../../services/sunlight-niced/src/config.rs#L83) ·
[Monitor](../../services/sunlight-niced/src/monitor.rs#L173).

## Historical wait accounting

PERF-02's all-mixed Ready-to-selection P95/P99 were 86.95/224.88 ms
(1,280/1,728 joins), versus 214.60/254.98 ms for the 356 completely loaded
joins. PERF-01's 192 all-mixed joins had P95/P99 87.58/238.68 ms. None of
these samples is pooled with PERF-03. The following reconstructs retained
CPU 0 events. All times are in ms from Ready except the paid service columns.

| PERF-02 waiter | Eligible ahead | Nominal incumbent remainder | Worker PID and observed expiration time | Worker service after Ready | Other charged service | Unallocated interval | Wait |
| --- | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| PID 54, wait 52 | 4 | 75.613 | 57 @ 84.890; 58 @ 174.882; 55 @ 264.882 | 262.886 | 2.104 | .344 | 265.334 |
| PID 54, wait 51 | 3 | 75.298 | 57 @ 84.694; 58 @ 174.690; 55 @ 264.691 | 263.824 | .741 | .129 | 264.694 |
| PID 54, wait 53 | 3 | 75.182 | 57 @ 84.473; 58 @ 174.467; 55 @ 264.462 | 262.779 | 1.423 | .262 | 264.465 |
| PID 44, spare-core smoke wait 24 | 5 | 65.155 | 48 @ 74.776; 45 @ 154.760; 47 @ 234.747 | 233.840 | .866 | .131 | 234.837 |

For wait 52 the three completed charges are **88.077, 89.523 and
89.673 ms**, each with nominal budget 80 ms. Subtract about 4.387 ms
already charged to 57 at enqueue. The 17 selections of these workers are
fragments or distinct successor turns; carrying never adds service credit.
Short service dispatches occurred before, between and after the worker
turns; PID 1 consumed 0.439 ms before the waiter's first recorded FIFO
admission. The measured 63.35 µs of intersecting IRQ scheduler lock waits
is a separate cut, can overlap charged elapsed time, and must not be added
again. The longest gap between recorded dispatch checks was 30.00 ms;
the other waits contain gaps up to 90.00 ms while the incumbent still
owned the CPU. The residual is an approximate balance between distinct
instrumentation cuts: budget remaining was sampled at enqueue, not at
Ready; it absorbs short intervals between charge boundaries, including
parts of scheduler and IRQ handling. It cannot be attributed to host stalls,
and a small residual does not prove continuous host vCPU execution. The
machine ledger retains each completed charge and intermediate service receipt.

## Experiment and measurements

The four arms boot the same symbol-bearing release ELF through otherwise
identical ISO settings on PC BIOS KVM with 2 GiB, VirtIO GPU at 1280×800,
ordinary embedded resources and eager stacks. Explicit boot tokens set a cap
`min(adaptive_ticks, 5 / 2 / 1)` for 50/20/10 ms respectively. Missing token
uses the ordinary adaptive formula; invalid or duplicate tokens select
adaptive and publish an invalid receipt. Both runtime selection and the
cost counters exist only under the isolated `sched_perf_03` build cfg.
Neither the kernel in the working tree nor ordinary builds accept the
diagnostic token. The inherited PERF-02 tracing cfg is on in every arm.

50 ms keeps the first four smaller tiers and collapses 50–80 ms to 50.
20 ms keeps the 10 ms tier and collapses all others to 20. 10 ms removes
burst differentiation in turn length. These are caps, not fixed quanta or
an increase in interrupt cadence. The adaptive score and counter rules still
run on actual charge and effective budget; in particular `q / 2` is zero at
one tick, and full 10 ms turns can converge below the heavy-burst visit
threshold. The nice API, strict-lower-nice bypass, visit and aging formulas
are unchanged; realized CPU distribution need not match across caps. The
raw result must be checked for that effect. Calibrated 10 ms can still
survive across a hardware edge until another dispatch opportunity; a
sub-10 ms cap would require a different accounting granularity and was
not tried. All measured IRQ rates are observational; timer frequency was
never programmed from a quantum setting.

The primary native sleeper uses the same PERF-02 probe throughout: three
four-worker phases per boot, each with 192 absolute sleeps at a nominal
5 ms delay. Keep only waits from submission through return wholly inside
the common worker interval. Join one deadline pop, Ready event, selection,
preparation and first fenced userspace TSC by deadline and task lifetime.
Each phase must admit four workers, return all 192 IDs and reap the
worker and parent lifetimes. Qualification also checks build ID, admitted
TSC/backend, no clock transition, fault status, VFS settlement and S5.
Report nearest-rank percentiles and per-phase variation. These repeated
samples are clustered within per-boot placements and are not independent
trials. Ring overwrite may preferentially remove early loaded waits; the
ledger also shows the complete loaded due-to-userspace distribution and
a sensitivity range for missing dispatch values, zero to each wait's
due-to-userspace overshoot under the qualified clock. The latter is an
upper bound subject to the cross-clock conversion uncertainty, since the
same observation cannot run before Ready or return before selection.

`SP03_COST` brackets the Rust body of `schedule_tick` under the guard and
counts physical LAPIC timer and reschedule vector handler entries separately.
The body estimate excludes guard acquisition, IRQ trampolines, post-switch
restores and scheduling performed outside this body. It includes in-body
tracing and any host pause that lands inside a bracket. Reschedule vector
entries can include local deliveries (they are not a count of exclusively
remote IPIs). Guest context switches, idle and logical ticks use stable
telemetry snapshots with up to about one publication interval of edge lag.
Host Linux vCPU `schedstat` independently reports run time and runnable
delay at QMP brackets. These phase totals do not allocate host descheduling
to individual waits; no host delay is subtracted from guest TSC intervals.
Worker batch shares and Jain use identical work, not exact accounted CPU
service. Per-worker maximum progress gaps are bounds on observed lack of
progress that include syscall and host effects, not proven kernel starvation
intervals. They are retained per task in the ledger.

## KVM2 result and acceptance

The 20 ms cap reduced loaded Ready-to-selection P95 by **59.4%** and P99
by **65.3%**. The 10 ms cap reduced them by **74.7%** and **79.4%**. Both
pass the latency target under the trace-loss sensitivity analysis. The 50 ms
cap improves P95 but misses P99. No profile qualifies for production.

The primary series admitted eight independent boots (two per arm), with six
phases and 1,152 completed sleep IDs per arm. Values below are milliseconds;
the last column is the P95/P99 of Ready to first observed userspace.

| Cap | Loaded joins / attempted | Ready → selection median | P95 | P99 | Max | Ready → userspace P95 / P99 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Adaptive | 216 / 497 | 84.73 | 174.72 | 244.05 | 264.76 | 174.75 / 244.06 |
| 50 ms | 249 / 769 | 54.83 | 64.16 | 167.42 | 174.86 | 64.19 / 167.44 |
| 20 ms | 517 / 1,130 | 20.69 | 70.95 | 84.65 | 88.95 | 70.97 / 84.68 |
| 10 ms | 726 / 1,147 | 14.41 | 44.14 | 50.27 | 73.37 | 44.19 / 50.29 |

Missing-dispatch bounds yield conservative minimum P95/P99 improvements of
60.8%/31.2% (50 ms), 55.4%/65.2% (20 ms) and 73.9%/78.1% (10 ms).
The 50 and 20 ms profiles' P95 ordering is nonmonotonic: the phase mix
contains different queue placements and completion counts. Neither the
pooled percentiles nor this sensitivity calculation are a confidence
interval for unrelated boots. The 50 ms P99 remains much higher. Faster
sleeper phases also finish more samples while the workers are still active;
pooling all waits would mix those samples with post-load returns. The report
uses the matched full-overlap cut and retains each phase distribution.

| Cap | Mixed switches/s | LAPIC timer IRQs/s | Reschedule vector IRQs/s | Measured scheduler body % | Short idle guest / host vCPU % | Longest observed mixed worker gap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Adaptive | 5,553 | 286 | 7,909 | 2.99 | 5.32 / 5.76 | 194.34 ms |
| 50 ms | 3,977 | 289 | 5,990 | 3.20 | 7.13 / 7.51 | 165.98 ms |
| 20 ms | 5,968 | 282 | 7,840 | 2.72 | 4.37 / 4.95 | 150.93 ms |
| 10 ms | 4,791 | 287 | 6,334 | 2.94 | 5.67 / 5.98 | 101.95 ms |

Rates use medians of six phases per cap; idle is the median of two 12 s
windows at matching boot age. Logical time rounds to 100 Hz in each arm
median. These short mixed measurements do not establish a general overhead
or idle regression bound. Positive/negative changes in switch and IRQ
rates include service and queue effects; they are not periodic timer rate
changes. Trace-enabled cost is charged-time estimation rather than exact
CPU work. Host vCPU measurements recorded runnable delay even in the
matched group; no per-wait host correction was possible.

The same host CPU mask was used for `isolation-adaptive-2`, `isolation-20-2`
and the later `isolation-10-3`. All three completed the four compute cohorts
and reaped their workers. Eight-second compute batch totals:

| Cap | 1 worker | 2 workers | 4 workers | 8 workers |
| --- | ---: | ---: | ---: | ---: |
| Adaptive | 373,784 | 627,744 | 652,368 | 718,776 |
| 20 ms | 381,232 (+2.0%) | 692,136 (+10.3%) | 580,088 (−11.1%) | 802,872 (+11.7%) |
| 10 ms | 514,704 (+37.7%) | 1,403,736 (+123.6%) | 1,257,304 (+92.7%) | 1,357,464 (+88.9%) |

The 20 ms four-worker result exceeds the <5% regression limit. The 10 ms
run was a later, unpaired observation: the large single-worker change alone
shows why sharing a CPU mask does not control placement and host conditions
across sessions. It does not qualify throughput. The 50 ms run used a
different mask. Equal-nice compute Jain was at least .9995 for adaptive and
20 ms; the 10 ms eight-worker cohort fell to .9412. In mixed phases Jain
also reflects unequal queue placements. Nice 0/5/10 worker progress shares
were 74.35/16.38/9.28% (adaptive), 71.10/18.55/10.36% (20 ms) and
58.40/27.87/13.73% (10 ms). The six-worker nice cohort's longest progress
gap was 798.5, 270.4 and 100.5 ms respectively. These cuts preserve observed
nice ordering but show different shares; they do not establish a starvation
bound or a scheduler-only cause for the fairness movement.

All accepted primary runs returned every deadline ID, reaped the probe
lifetimes, confirmed VFS settlement and reached S5. The matched isolation
pair also exercised 768 absolute receive timeouts, 768 quiet absolute
sleeps, and a synchronous peer round trip with checked labels and replies.
That evidence verifies the observed paths only; it does not cover all
deadline ownership races or prove that wakeups cannot be lost.

## Native controls and evidence limits

| Workload | Observation |
| --- | --- |
| Mixed synchronous IPC and compute | Adaptive and 50 ms settled on different host masks; 20 and 10 ms attempts failed clock admission. No paired compound comparison. |
| Four concurrent VFS readers | Separate same-mask guests read every requested byte: adaptive **55.96 MiB/s**, 20 ms **41.63 MiB/s** (−25.6%), 10 ms **20.39 MiB/s** (−63.6%). One boot per arm; workload placement and measured host CPU use differed. These regressions warrant paired repeats. |
| Analog Clock, loaded 30/60 Hz | The same native cadence fixture acknowledged all 240 and 480 submissions on adaptive and 20 ms; both guests reaped the fixture and settled. P95 submission lateness was **22.50/24.99 s** on adaptive and **5.88/21.27 s** at 20 ms. Neither maintained the requested cadence. This is cumulative software lateness under load, with compositor and wait time included; it measures neither scanout nor isolated dispatch. |
| Terminal input and output | The shell accepted commands and emitted probe output. The screen echo calibration failed to restore its patch after backspace; there is no qualified keystroke-to-visible-output comparison. |
| Window movement and resize | The requested controls stopped at clock admission; no matched move or resize observation. |
| Melody Mina under load | Both adaptive and 20 ms reached PCM initialization but timed out waiting for the playback receipt. The traces do not confirm playback or orderly app settlement. |
| MJPEG 320×240 at 24 FPS | The targeted attempt stopped at clock admission. |
| MJPEG 640×360 at 30 FPS | Adaptive reached EOF and reaped with 240 acknowledgements, only seven in the common worker overlap. The 20 ms guest failed clock admission. No loaded pair or cadence pass. |
| KVM1, KVM4 and periodic compatibility | Qualified TSC runs settled for KVM1 adaptive, KVM4 20 ms and KVM2 explicit periodic 10 ms. Other attempted arms did not pass clock admission, leaving no matched topology or compatibility comparison. |
| MEMORY-05C | The exact recorded ELF, ISO, resource and workload fixtures are absent. The primary comparisons retain embedded resources and eager stacks. |

The ledger inventories 54 guest manifests: 23 observed and 31 incomplete.
Of the incomplete runs, 26 stopped at clock admission, two missed the audio
receipt, and one each missed the clock completion checkpoint, the login
checkpoint or the Terminal echo calibration. The eight primary boots all
settled. Admissions and failures from other series cannot be pooled into
those boots. Earlier build and harness attempts are preserved in the raw
directory. Historical GUI observations do not substitute for independent
detachment and orderly close qualification.

| Acceptance gate | Decision |
| --- | --- |
| Loaded P95 and P99 both improve by at least 50% | Pass for 20 and 10 ms in the matched primary cohort, including trace-loss sensitivity. 50 ms fails P99. |
| CPU-bound throughput regression under 5% | 20 ms fails the observed four-worker comparison; 50 and 10 ms lack a controlled conclusion. |
| No material fairness regression | Equal-nice isolation is close for 20 ms, but nice shares moved. The 10 ms eight-worker Jain result and nice share shifts require repeat qualification. |
| No starvation or lost wakeups | All primary deadline IDs and exercised isolation ownership receipts completed. Per-task progress gaps are retained; no general starvation bound or universal wakeup guarantee was established. |
| No acceleration of logical accounting | Pass in the matched observations; the source cap does not reprogram the periodic timer. |
| No meaningful idle CPU regression | No increase observed at 20 ms; 10 ms was close to baseline and 50 ms was higher. Two short windows per arm are insufficient to clear the general gate. |
| No deadline ownership or lifecycle regression | The primary probes and matched adaptive/20 ms absolute deadlines, synchronous IPC and worker reap passed. The GUI close, playback and wider deadline/lifecycle matrix remain open. |

Keep **20 ms as the next diagnostic candidate**, with 10 ms as a latency
reference. Repeat paired compute and VFS runs with verified worker placement
and host occupancy, then complete the native desktop cadence and close
controls before considering production adoption. Quantum alone already
delivered the targeted dispatch improvement, so the current evidence does
not justify implementing a wakeup preference. Keep all profiles disabled
by default.

## Bounded wakeup design

Keep the quantum-only comparison separate from any new interactive admission
rule. Existing blocking and lower-nice transitions already provide explicit
ownership and coalesced notification points. If a retained wait misses an
eligible opportunity after genuine blocking, first distinguish a request that
never reached the target from an intentionally kept turn. The former calls
for proving the owner/request/receipt sequence at the safe boundary, not
for preferential scheduling.

If the remaining tail is predominately eligible equal-nice queue residence
and the quantum tradeoff is insufficient, test a bounded wake preference
in a separate milestone. Eligibility should attach to a real Running →
Blocked → Ready transition bound to the task lifetime and wait generation;
ordinary yields, immediate receives and duplicate wakes grant nothing. Treat
credit as a bounded share of an existing turn: preserve a displaced
incumbent's residual with the existing carry; cap the preference across
all borrowers on each CPU; force FIFO progress when out of credit; and
replenish only after ordinary FIFO service or a bounded elapsed interval.
Keep same-nice FIFO accounting and niced's strict-nice order, positive-nice
admission and controls. A per-task cap alone is insufficient when multiple
processes alternate rapid IPC; test repeated short requests, multiple peers,
cross-core migrations, continuously runnable workers and idle/no-peer cases.
No application-name admission rule, new timer or alternate scheduler is
necessary to test that design. No wake preference was implemented here.
