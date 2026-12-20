# SUNLIGHT-SCHED-PERF-01 — Scheduler performance and dispatch latency

December 20, 2026. Independent audit of the Round Robin scheduler. Preserve
the scheduler, quantum, nice, timer, IPC, memory, VFS and multimedia policies.
Results are scoped by the clock and lifecycle receipts for each guest.
See the [machine ledger](sunlight-sched-perf-01-results.json) and
[raw evidence and replay instructions](../../target/sched-perf-01/README.md).

**Finding:** The existing scheduler gives equal workers near-equal progress
in repeated ordinary KVM2 runs, but interactive foreground work can remain
Ready for tens or hundreds of milliseconds under contention. In a trace
covering all 192 mixed deadlines, Ready to selection reached **87.58 ms
P95** and **238.68 ms P99**. Selection preparation reached 12.23 µs P95.
This supports a focused dispatch investigation within Round Robin. It does
not establish a shared root cause for the previous IPC, Display and VFS
findings, or justify changing production policy. Clock, host and
instrumentation limits apply to the individual results below.

## Architecture at the audited revision

The kernel supplies execution, blocking, transport and hardware scheduling
mechanisms; ring 3 owns the service policy and protocol work. The live
selector is `SchedulerMode::RoundRobin`. BORE tier queues and their
5–50 tick formula remain in source and do not select ordinary tasks.
See [ownership boundaries](ownership-boundaries.md),
[RR slice policy](../kernel/rr-slice-policy.md) and the live
[scheduler](../../kernel/src/sched/mod.rs#L133).

```mermaid
flowchart LR
    Event["IPC, timer, I/O, signal or admission"] --> Owner["Validate lifetime and publish Ready under SCHEDULER"]
    Owner --> Live{"Context still owned by a CPU?"}
    Live -- yes --> Notify["Set owner CPU's reschedule request"]
    Live -- no --> Place["Choose allowed CPU; append to its FIFO"]
    Place --> Notify
    Notify --> Remote["Coalesced remote LAPIC request after guard release"]
    Notify --> Opportunity["Local IRQ, post-SYSRET park or scheduling boundary"]
    Remote --> Opportunity
    Opportunity --> Select["Consume local request; keep turn, select local FIFO or steal"]
    Select --> Switch["Transfer ownership; prepare VM, FPU, FS and stack"]
    Switch --> Resume["IRQ return or syscall continuation"]
    Resume --> User["First observed ring 3 progress"]
```

| Mechanism | Live ownership and behavior |
| --- | --- |
| Creation and admission | Native exec and spawn validate the executable, construct an address space and saved user frame, reserve task capacity and publish the child under the scheduler guard. A new child can start on a preferred CPU when its mask allows. Native threads reserve a generation-bound slot and borrow the live process address space; admission keeps their kernel stack and task identity separate. [Exec](../../kernel/src/arch/x86_64/syscall.rs#L4674), [thread admission](../../kernel/src/sched/thread_admission.rs#L203). |
| Ready placement | `queued_on_core` is the membership witness. Existing live ownership excludes insertion. Detached tasks choose the smallest `FIFO length + current task`, breaking ties in CPU order, among CPUs in `cpu_mask`. Rotation can requeue locally without sending another request. Targeted removal uses the owner queue and scans that FIFO. [Placement](../../kernel/src/sched/mod.rs#L568), [queue](../../kernel/src/sched/mod.rs#L845). |
| Per CPU dispatch | A global spin guard serializes process state. Each CPU also has a `CORE_STATES` guard over its FIFO, current task, turn and counters. The ordinary picker scans at most the local depth observed at entry, validating Ready state, affinity, context and physical stack ownership. An empty or exhausted local picker can steal from another core. There is no ordinary RR full process-table fallback picker. [Local picker](../../kernel/src/sched/mod.rs#L1732). |
| Stealing and migration | RR attempts a victim guard without blocking. It skips queues of length one or less, takes up to half the backlog with a maximum batch of 32, validates per-task eligibility and can return an invalid or physically pinned candidate to the victim. The thief consumes one candidate and can retain other valid entries in its own FIFO. No periodic all-core equalizer moves a running task. Repeated wake placement may migrate a task even without stealing. [Steal path](../../kernel/src/sched/mod.rs#L1535). |
| Nice and fairness | Among Ready local wake candidates, a strictly lower nice may interrupt the current unexpired turn. Four consecutive bypasses cap this path before FIFO must progress. The ordinary FIFO applies a visit charge to positive nice; repayment on skip and the elapsed 100 tick rescue limit repeated denial. Carried turns skip that visit charge; default carry is to the front. `rr_carry_tail` is optional and excluded here. `niced` sets user-space service policy through the kernel nice API; it does not own dispatch. [Wake priority](../../kernel/src/sched/mod.rs#L1837), [niced](../../services/sunlight-niced/src/main.rs#L70). |
| Quantum | RR maps the burst EMA to `1 + floor(score * 7 / 1024)` ticks, nominally 10 to 80 ms. The EMA has one quarter weight on the completed turn, with the two tick service sample clamped. Calibrated time is elapsed charged time accumulated over fragments, including kernel time while the task still owns its CPU. A forced interruption carries the old residual if at least 1 ms remains (at least one callback tick in coarse mode). Nice affects admission and wake priority separately from the RR quantum formula. An expired turn becomes selectable at the next available scheduling point; nominal duration is no wall clock bound. [Quantum](../../kernel/src/sched/quantum.rs), [accounting](../../kernel/src/sched/mod.rs#L1260). |
| Blocking, yielding, park | Blocking publishes the corresponding wait state and drops ready membership; a current stack can remain physically live through kernel continuation and park. A voluntary yield gives up the turn. The native copied file/TTY and related retry paths use the existing deferred post-SYSRET interrupt where applicable. A live wake nudges the owner; a detached wake queues once. [State](../../kernel/src/sched/mod.rs#L1326), [wake](../../kernel/src/sched/mod.rs#L2439), [park](../../kernel/src/sched/mod.rs#L4596). |
| Notification and idle | The request mask is per target; intent is distinct from a delivery obligation. Remote sends coalesce and flush outside scheduler and IPC guards. An IPI receipt causes re-evaluation and can retain the current turn. The idle loop records HLT residency with IRQs masked at entry and closes the interval before scheduling at interrupt entry. This is guest idle accounting, independent of host vCPU descheduling. [Requests](../../kernel/src/sched/requests.rs), [flush](../../kernel/src/sched/mod.rs#L4608), [idle clock](../../kernel/src/sched/accounting.rs#L29). |
| IPC resumption | Request, receive and reply validate the transport lifetime. A synchronous caller can park, and a reply can wake it under the scheduler guard. Direct delivery to a waiting endpoint transfers the message or reply ownership, while CPU ownership still follows scheduler rules. VFS copied publications use a different queue: event-driven notification wakes the owner to pull, reply publishes completion, and the client consumes it on continuation. [IDLE-03A route](sunlight-idle-03a.md#request-and-reply-path), [HR-06A ownership](sunlight-time-hr-06a.md#ownership-and-locks). |
| Deadline expiration | Native sleep and absolute receive share the BSP-owned indexed heap (512 entries, service budget 32). Remove matches the live owner and wait generation; receive timeout detaches its endpoint waiter before completion. Existing rules keep the wake and ownership transitions separate. Legacy IPC timeouts, signals and applicable I/O waits retain their existing paths. [Heap and wake](../../kernel/src/sched/sleep.rs#L315). |
| Lifecycle | Exit marks terminal state and status, resolves/retire waits under existing ownership, wakes the parent or watcher, and pivots away from the outgoing stack. Reap occurs only when references, stack pin and address-space ownership allow it. Scheduler boundary and periodic maintenance both provide reap opportunities. PID/generation or incarnation, rather than slot alone, identifies a lifetime. [Reap](../../kernel/src/sched/mod.rs#L3418), [exit](../../kernel/src/sched/mod.rs#L4705). |

The BSP owns global **logical 100 Hz** time. The timekeeper advances from
elapsed calibrated time where available, so delayed IRQs may advance several
logical boundaries without replaying every handler. Periodic LAPIC is the
early and fallback owner; production one-shot on admitted configurations
programs the BSP's earliest qualified deadline or next maintenance boundary.
AP LAPIC callbacks remain per core. A deadline-only BSP event can expire
waiters, request dispatch and switch tasks. It does not execute the ordinary
logical tick branch or charge an extra callback tick to the slice. In
calibrated mode, elapsed execution can already be expired at an intervening
IPI or deadline opportunity. In coarse mode the delivered logical timer
callbacks are the available slice accounting signal. The 10 ms logical
unit, physical IRQ cadence, eligible dispatch opportunities, nominal turn
budget and actual run time are separate quantities.
[IRQ handling](../../kernel/src/arch/x86_64/interrupts.rs#L1128),
[production clock decision](sunlight-time-hr-05f.md#ordinary-release).

## Historical controls

Each historical observation keeps its original workload, counter and clock;
none is included in a new sample population.

| Report and ledger | Prior evidence and what it establishes |
| --- | --- |
| [TIME-HR-04B](sunlight-time-hr-04b.md) · [JSON](sunlight-time-hr-04b-results.json) | Periodic splitload mixed P95 Ready to Running 90.31 ms (KVM2), 70.29 ms (KVM4), vs 4.84/4.76 ms detection. Timer guard P95 wait and hold were tens of microseconds: that measured lock section was not the whole tail. |
| [TIME-HR-05F](sunlight-time-hr-05f.md) · [JSON](sunlight-time-hr-05f-results.json) | Qualified production one-shot, explicit periodic override and safe fallback. A 300 s OVMF2 run kept logical time near 100 Hz despite 275,208 native waits. Qualification was not a dispatch latency ceiling. |
| [TIME-HR-06A](sunlight-time-hr-06a.md) · [JSON](sunlight-time-hr-06a-results.json) | Under four compute workers and two producers, median submitted to receiver return was 169.8/170.0 ms in auto/override. This includes delivery and actual execution. The new single peer microbench has different load and endpoint populations. |
| [DISPLAY-LATENCY-01](sunlight-display-latency-01.md) · [JSON](sunlight-display-latency-01-results.json) | Ready to observed submit return median 11.045 ms, P95 13.493 ms in that traced build. Prior scene work overlaps queue time; current composition may overlap the client's post-reply interval. The new ordinary damage-only image cannot be treated as the same composition workload. |
| [IDLE-03A](sunlight-idle-03a.md) · [JSON](sunlight-idle-03a-results.json) | Ordinary event publication replaced reliance on the next periodic owner scan for parked copied VFS requests. Publication, owner dispatch, reply and client resumption are separate. |
| [IDLE-03B](sunlight-idle-03b.md) · [JSON](sunlight-idle-03b-results.json) | All 13 traced four-client reads over 30 ms were dominated by post-reply dispatch. Other 10–30 ms reads were dominated by publication to pull. Neither observation was a complete CPU ownership trace. |
| [IDLE-03C](sunlight-idle-03c.md) · [JSON](sunlight-idle-03c-results.json) | The same 13 waits spent 35.995–74.636 ms Ready to dispatch; quiet P99 .247 ms. This follow-up preserved the exact requests rather than retesting them as a new cohort. |
| [IDLE-04](sunlight-idle-04.md) · [JSON](sunlight-idle-04-results.json) | Settled 180–240 s guest CPU 4.296–5.461%; VFS and parked MemoryDB distinct from wallpaper file traffic, audiod, sunlightd, init and TTY. Use boot-age matched comparisons; the new shorter windows do not requalify sustained idle CPU. |
| [MEMORY-05C](sunlight-memory-05c.md) · [JSON](sunlight-memory-05c-results.json) | Four mixed readers lost 16–23% in three release pairs. One 32 KiB archive-only diagnostic read spent 10.73 ms of 12.61 ms after reply and before consume. Traced single-reader direction reversed release direction in some cases, so neither the provider microbenchmark nor a selected dispatch tail explains the aggregate regression. |

## Measurement contract

The main release arms use a retained ordinary image and a frozen, isolated
source snapshot for the matched control and trace builds. Kernel scheduler,
syscall and timer sources were checked against the audited tree. The normal
control has the same build setup as the diagnostic arm without the diagnostic
Rust cfg. Release identity is checked against `KBUILD`; QEMU args, hashes,
FAT fixture identities, firmware, CPU masks, clock admission, process exit
and shutdown receipts are preserved. Only release, PC BIOS, 2 GiB, KVM2,
VirtIO GPU 2D at 1280×800, eager stack, ordinary embedded resources and
qualified TSC/one-shot windows count toward the principal controls. VFS
uses the event-driven path and the MemoryDB service has the established
blocking failure behavior on this ordinary fixture; this is not a healthy
persistent MemoryDB test. Terminal is present in timed foreground probes
and absent from the settled idle window.

The trace build wraps the existing scheduler spin guard with sampled TSC
measurements and delegates to exactly the same lock, try-lock and unlock
operations. The wrapper counts acquisitions, snapshots lock state on sampled
attempts, and records the wait and hold boundaries. The busy flag is an
instantaneous contention indicator; a lock can change between observation
and acquisition. A successful try-lock has a count but no duration.
Generated callsite categories are source attribution, not exclusive system
call attribution: nested work in a guard, shared timer/deadline acquisition
and unmatched sites are distinguished in raw rows. Hold time excludes the
unlock instruction and can include interruption or host descheduling.
One in 32 calls per CPU/category were sampled in the first build and one
in 128 in the later builds. Per CPU buffers of 16,384 rows roll over; near-cut
publication can be incomplete, and a wrap within a window stays visible.
No diagnostic serial writes occur for individual kernel events. The guest
probe prints buffered records after its timed batch; its logging/settlement
can still affect outer CPU snapshots. No diagnostic syscall or transport
ABI was added. Code under `target/` is only used in the isolated builds.

```mermaid
sequenceDiagram
    participant P as Probe userspace
    participant K as Kernel / wake owner
    participant S as Scheduler
    participant C as Selected CPU
    P->>K: Submit / wait (request ID or absolute deadline)
    K->>K: Detect event and publish Ready
    K->>S: Append or nudge live owner
    S->>C: Select task and prepare context
    C->>C: Unlock, pivot and restore; resume continuation
    C-->>P: First fenced TSC probe point
```

`Prepared` is a Rust checkpoint with runtime charged to the selected task.
It precedes guard release, notification flush, stack pivot and return. The
capture cannot split architectural return from continuation and the first
observed ring 3 instruction. Report `selection → prepared` and `prepared →
first observed userspace` with that boundary, and keep stage quantiles
separate. Deadline joins in the second trace match the public absolute
deadline and task lifetime. Synchronous peer replies verify message ID,
badge and return order; a ring match also requires one unambiguous client
queue/selection/preparation sequence in the reply-to-return window.
Task placement traces use PID and incarnation and distinguish queue CPU
from pick CPU. An observed other HLT CPU with a matching affinity bit is an
opportunity for investigation; the trace does not independently prove
the task's pin cleared or the CPU could have accepted that entry.

Guest phase distributions use minimum, arithmetic median of the middle
sample(s), nearest rank P90/P95/P99 and maximum. Awakened userspace records
fenced TSC; same-boot TSC slope is from the KVM capability receipt, with PIT
calibration separately retained. Cross-core TSC comparisons are admitted
only on a qualified source. Timer overshoot uses the guest public monotonic
clock; the timestamp after the first TSC read includes the time query.
QMP telemetry uses a stable even sequence. Publication can lag wall time
by a tick of telemetry (nominally one second); short phases can share a
snapshot. Linux per-thread schedstat and `/proc/stat` are read around the
snapshot in the host monotonic domain. They are aggregate window bounds,
not a guest event-to-host vCPU timeline. The host had 16 logical CPUs and
other work; comparisons retain the actual affinity and wall interval.

## Dispatch and synchronization

The principal release controls are independent clean boots of the same
artifacts. Elapsed values below are milliseconds. Each row is its own
cohort; summed quantiles would misrepresent the paths.

| Clock / workload | Run | n | Min | Median | P90 | P95 | P99 | Max |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| One-shot, 5 ms sleep overshoot | control-p1 | 768 | .053 | .130 | .301 | .440 | 1.381 | 5.820 |
| One-shot, 5 ms sleep overshoot | control-p2 | 768 | .039 | .079 | .175 | .201 | .443 | 4.935 |
| One-shot, 5 ms receive deadline overshoot | control-p1 | 768 | .058 | .184 | 2.000 | 4.127 | 12.256 | 52.782 |
| One-shot, 5 ms receive deadline overshoot | control-p2 | 768 | .037 | .093 | .211 | .273 | .903 | 7.897 |
| One-shot, peer IPC round trip | control-p1 | 768 | .065 | .128 | .165 | .246 | .476 | 3.435 |
| One-shot, peer IPC round trip | control-p2 | 768 | .076 | .151 | .201 | .313 | .572 | 9.053 |
| One-shot, batches of 64 scalar calls per call | control-p1 | 768 | .006 | .012 | .013 | .013 | .024 | .033 |
| One-shot, batches of 64 scalar calls per call | control-p2 | 768 | .005 | .011 | .012 | .013 | .019 | .032 |
| Mixed sleep, whole wait inside four-worker overlap | control-p1 | 92 | 40.534 | 84.297 | 87.770 | 90.589 | 96.328 | 96.328 |
| Mixed sleep, whole wait inside four-worker overlap | control-p2 | 49 | 75.839 | 164.901 | 175.169 | 175.212 | 184.867 | 184.867 |
| HR-06A exact probe, coarse fallback | hr06-replay-auto | 160 | 0 | 170.000 | 180.000 | 180.000 | 190.000 | 190.000 |
| HR-06A exact probe, admitted one-shot | hr06-replay-oneshot-r2 | 160 | .714 | 87.214 | 249.866 | 263.569 | 270.003 | 270.027 |

Both HR-06A replays returned all 160 IDs in FIFO order per sender. The old
170 ms median repeated under fallback; its one-shot counterpart still has
a large delivery tail but a materially lower median. These are single
replays on different host CPU masks, without a kernel join. They confirm
the loaded delivery problem class and do not attribute a one-shot speedup
or the delivery tail to one stage.

The mixed trace below correlates each deadline with the same task and
absolute due time. All 192 joins are present, including later samples after
the workers finished. In the same run, 81 waits lay wholly inside the
common four-worker progress interval (overshoot median 82.28 ms, P95
223.93 ms, max 264.86 ms). Raw joined rows let readers follow individual
outliers. Values below are µs.

| Measured cut | n | Min | Median | P90 | P95 | P99 | Max |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Due → detection clock sample | 192 | 12.58 | 25.27 | 4200.92 | 4442.29 | 4652.36 | 5014.38 |
| Deadline pop hook → wake initiation | 192 | 1.10 | 1.28 | 2.06 | 2.35 | 3.09 | 3.21 |
| Wake initiation → Ready | 192 | 1.13 | 1.29 | 1.97 | 2.34 | 3.32 | 4.03 |
| Ready → selection | 192 | 5.50 | 100.16 | 84761.74 | 87581.54 | 238683.98 | 264758.86 |
| Selection → prepared | 192 | 6.19 | 6.93 | 10.78 | 12.23 | 17.12 | 27.59 |
| Prepared → first observed userspace | 192 | 11.25 | 17.72 | 179.51 | 283.60 | 673.77 | 16927.33 |
| Due → observed userspace monotonic receipt | 192 | 59.03 | 215.43 | 85646.57 | 90354.39 | 238738.10 | 264855.20 |

Ready → queue placement was a 1.38 µs median (2.56 µs P95), a subset of
Ready → selection. The due-time clock sample and the TSC pop hook are
different cuts. An end-to-end event-to-Ready value with an exact shared
arrival timestamp, an independently timed architectural resumption, and
the per-event target IPI receipt are unavailable. The last row measures
the full public monotonic interval independently. Do not add these rows.

The no-compute v3 windows retained 166/768 sleep and 177/768 receive
timeout joins after ring loss. Ready → selection median/P95 was
9.15/100.64 µs for sleep and 11.66/110.39 µs for receive. These are retained
subsets, not a substitute for the release distributions above. For peer
IPC, v1 joined 722/768 and v3 583/768 client replies with no ring wrap in
those windows; a missing or ambiguous join includes paths without the
separate enqueue/pick sequence. V3 peer queue → selection P95 was
54.91 µs and prepared → userspace P95 11.28 µs. V1 peer round-trip P95
507.59 µs versus 246.23 and 312.68 µs without diagnostics on the same
host mask; the probe itself therefore has measurable observer cost or
run variability in that path. In the same comparison v1 sleep P95 was
449.95 µs versus 440.06 and 201.23 µs, and v1 four-worker aggregate was
269,656 batches versus 276,000 and 272,816. No uniform correction factor
is justified. The two consecutive userspace timestamp reads cost about
28–33 ns median on that host mask and 17 ns in the v3 run; that estimates
the clock-read floor, not kernel hook cost. Trace coverage and the
one-per-CPU/category sampler can favor repeated call patterns.

The v3 mixed outer window captured about 1.05 million guard acquisitions.
The samples cover whole outer windows, including foreground setup and
teardown. Here are the largest acquired classes and the smaller
observable classes; times are the **sum actually sampled**, not a total
extrapolated from the sampling rate.

| Mixed-window source class | Acquisitions | Timed | Already busy | Wait sum (ms) | Hold sum (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Scalar/general, including hot current-task lookups | 979132 | 7649 | 1585 | 6.03 | 14.82 |
| Other/interrupt, including unmatched callsites | 51444 | 403 | 141 | .35 | 10.18 |
| Timer maintenance and expiration shared | 4683 | 37 | 8 | .02 | .41 |
| Memory management | 11339 | 89 | 27 | .13 | .21 |
| IPC request/wait | 2111 | 16 | 3 | .01 | .04 |
| Launch | 806 | 6 | 2 | <.01 | .01 |

No direct acquisition sample was attributed to sleep, reply/completion or
exit/reap in that cut; their paths can share locks with other classes.
Counts in those slots are not evidence that the operations do no scheduler
work. Try-lock failures were zero at the **global** guard wrapper in this
cut; this does not count failed victim `CORE_STATES` try-locks. Classified
scalar/general and the unresolved interrupt bucket dominate sampled
cumulative cost. The narrow retained scalar/general samples had median/P95
wait 35 ns/3.50 µs and hold 164 ns/5.13 µs. The mixed scheduling path's
outgoing accounting P95 was 9.40 µs, selection queue work P95 2.39 µs,
and the pop hook through Ready most often took only a few µs. Those
brackets overlap held sections and do not establish exclusive CPU costs.
Rare long timings may include host descheduling. The data do not show
an individual guard acquisition stretching across the large mixed
Ready tails.

## Placement, fairness and host controls

| Qualified configuration | Idle window guest busy CPU seconds / normalized utilization | Four-worker guest busy CPU seconds / normalized utilization | Longest worker progress gap |
| --- | --- | --- | --- |
| BIOS KVM1 | .71 / 5.93% | 9.59 / 95.88% | 274.54 ms |
| BIOS KVM2 release repeats | 2.64–3.63 / 6.61–9.08% | 17.93–18.48 / 89.64–92.41% | 100.89–115.27 ms |
| BIOS KVM4 | 1.19 / 2.48% | 33.05 / 82.64% | 13.92 ms |
| Q35 OVMF KVM2 | .93 / 3.84% | 17.95 / 89.75% | 94.12 ms |

Idle sampling in the KVM2 repeats was 20 s; the secondary idle windows
were 12 s. Work windows are around 10 s, including setup/settlement and
8 s of worker progress. KVM1, KVM4 and OVMF comparisons each have one
qualified run. Host masks contain both faster cores with SMT and separate
efficiency cores, so raw cross-mask work rates do not measure scheduler
scalability. BIOS KVM8 ran the clock admission check but fell back and
did not run timed work as one-shot. Eight workers did run on KVM2. An
admitted periodic override gave sleep/receive P95 of 5.37/5.34 ms and mixed
fully overlapped P95 of 92.53 ms. Across the ordinary and diagnostic
windows, guest logical tick rates were approximately 100 Hz; AP/BSP
physical callback totals do not count every deadline IRQ separately.
Together with branch ownership and the prior HR-05F deadline stress run,
there is no evidence that added deadline interrupts advance logical
accounting faster. These outer snapshots do not separately count every
deadline-only preemption or prove invariant per-task slice charge.

The first trace captured 2,233 four-worker enqueue→selection pairs
without wrap, median .145 ms, P95 83.50 ms, P99 91.29 ms, max 115.00 ms.
The second trace retained 2,130 pairs and an 84.54 ms P95 with wrap;
the third retained 2,072 pairs with P95 40.20 ms and P99 180.10 ms.
These aggregate tracked selections combine short requeues and rotating
tasks. The exact mixed deadline joins above separate foreground wakes
from that population. Under eight KVM2 workers, the first trace's P95
was 180.23 ms; the two ordinary repeats saw per-worker maximum progress
gaps of 264–305 ms and near-equal cumulative work (Jain index .99967–.99980).
All admitted workers produced progress, including nice 10. Four-worker
ordinary batches totaled 272,816–276,000 versus 291,768–310,496 from two
workers on the same KVM2 host mask. That is a throughput/responsiveness
tradeoff under oversubscription, independent of aggregate fairness.

Nice 0/5/10 produced 82.8–91.0k, 17.9–20.8k and 9.5–11.7k batches
per worker respectively in the two release controls. Longest per-worker
gaps were roughly 150–179, 445–455 and 800–824 ms. This establishes an
ordering and continued progress, not a fixed nice share or starvation
guarantee. Traced four-worker outgoing budget was usually seven or eight
ticks. In the v3 retained four-worker rows the long-running worker at
PID 52 had 1,418 observed outgoing boundaries, 86 expired and 1,331
eligible to carry; median charged turn through each boundary was 38.36 ms
and P95 79.78 ms (max 90.01 ms). The charged turn includes earlier
fragments and must not be summed as execution or mistaken for one
uninterrupted slice. Worker progress gaps are bounds between observed
instructions, including execution and time off CPU. Fully lossless,
per-task uninterrupted execution durations and voluntary block frequencies
remain open. For example, the v3 trace does not sample every dispatch
boundary of every background service.

The four-worker queues had median depth seven at a traced enqueue
across the three captures, v1 P95 nine and max ten. Four-worker release
busy seconds per CPU were close (9.27/9.21 and 9.01/8.92). V1 recorded
16 cross-CPU consecutive tracked selections in four-worker work and
52 in the eight-worker work; rotations do not imply every move was a
steal. V3 saw three observed overlapping HLT pairs in the four-worker
cut (max 5.20 µs) and 82 in mixed (max 89.55 µs) with a matching
affinity bit. None in those retained cuts exceeded 1 ms. That is a lower
bound on observed pairs, with partial capture; HLT is not proof a task
could move there. No sustained eligible-idle queue violation is
established. The ledger separates source CPU, queue CPU, affinity, depth,
pick CPU and the enqueue notify flag. V3 mixed outer-window counts were
65,838 local and 19,430 remote calls to `request_reschedule_on`;
51,384 flushed IPIs include other request sources, such as the deferred
park path. These counts cannot yield a coalescing ratio or a per-wakeup
IPI rate. They warrant measuring which notifications actually cause a
switch.

The KVM2 v3 mixed window had about 20.71 host vCPU execution seconds,
79.37 ms reported aggregate host runnable delay, and approximately 19.13
guest busy CPU seconds in the publication bracket. The ordinary KVM2
four-worker windows had about 19.73–19.87 execution seconds and
1.28–15.44 ms host runnable delay. In contrast the KVM4 secondary
four-worker window accumulated about 5.22 s host runnable delay,
reinforcing the need to record the host. Linux schedstat was read on the
existing host configuration; its totals and telemetry windows are
asynchronous and no event has an aligned host trace. A measured guest
queue interval describes the task's guest state throughout elapsed wall
time. It proves where the task waited, but does not assign every
microsecond to guest policy or rule out host interference.

The no-cfg v3 counterpart `control-p3` used the same faster host mask,
fixture, phase order, and 15 s idle window. Its peer IPC P95 was
216.35 µs versus v3's 246.40 µs, and its empty sleep P95 was 111.51 µs
versus 154.08 µs. Four-worker totals were 828,216 vs 1,283,104 batches;
the equal-nice v3 cohort distributed work unevenly (the busiest worker
completed 636,472 batches vs 210,328–218,208). Both measurements ran
the same probe binary. There is appreciable run and probe variability:
the faster aggregate is not a speedup from tracing, and the traced
imbalance does not override the ordinary repeated fairness results.

## Service communication and resource configuration

The minimal peer exchange deliberately does negligible server work: each
of the 768 successful round trips contains one client call, one server
receive and one reply. The first receive can be prearmed; a completed
receipt alone does not prove each operation parked. In the quiet
release runs, client submit → server observation median was
63–72 µs, its userspace server work bracket about 0.03 µs, and reply
issue → observed client return median 71–86 µs. These cuts exclude
each other per request. The tiny userspace bracket leaves most elapsed
time in transport, kernel execution and dispatch. Queued client resumes
do include measurable wait; the accounting does not partition all
transport execution from scheduler delay. Do not infer two context
switches or a migration from a synchronous exchange.

| Path | Current audit and attribution boundary |
| --- | --- |
| Client → VFS → client | Four readers delivered every byte and observed exact per-reader syscall counts. The issue/return interval includes all 4 KiB copied exchanges, VFS serialization, and both participants' execution. Only IDLE-03B/03C and MEMORY-05C join VFS publication, server pull, reply and client consume; they show that specific tails had different dominant stages. The current read runs lack a provider/request-to-dispatch join. |
| Client → Display → client | Timed MJPEG events include Display poll/call returns and the copy-completed callback before commit IPC. A successful call return and scanout are distinct; neither yields a separate reply-to-client distribution. The separate DISPLAY-LATENCY-01 client wait remains credible for its traced conditions; a matched release replication is still open. |
| Client → audiod → client | Audio playback sampled submitted, buffered and consumed frames and underruns while the hardware service path ran. The receipt does not correlate an individual RPC, DMA refill, scheduler wake or client return. Do not infer an audio dispatch budget from steady buffers. |
| Terminal → PTY → shell | Terminal handles Display/input and master-side transport; the parked shell wakes for slave input. Foreground output may take the child TTY relay route. See [IDLE-04B](sunlight-idle-04b.md) for separate Terminal, broker and shell counters after prompt blocking. The current key/scanout bounds and command receipts do not identify all route-specific wakeups, switches or migrations. |
| Multi-service | Timed MJPEG launched from Terminal exercises filesystem reads and Display; Melody Mina also exercises decode/stream submission and audiod. Lifecycle and output pass in qualified quiet runs. Shared identifiers across VFS, Display, PTY and audio do not exist in this evidence. |

The resource sweep preserved the MEMORY-05C four mixed sequential/random
reader shape. It uses one measured bundled wallpaper file as provider
coverage rather than reproducing every path and chunk mix from that
milestone. In the admitted same-mask p4 pair (module first), both sizes
completed 384 application reads (96 per reader) with 6,144 and 24,576
equal read syscall counts respectively. All four readers overlapped
during the measured work.

| Pair and read size | Embedded MiB/s | Module MiB/s | Module delta | Embedded / module read P95 |
| --- | ---: | ---: | ---: | ---: |
| p4, 64 KiB | 83.60 | 70.29 | −15.9% | 3.82 / 4.56 ms |
| p4, 256 KiB | 65.79 | 41.79 | −36.5% | 22.95 / 38.20 ms |
| p5, 64 KiB | 56.01 | 45.46 | −18.8% | 7.16 / 7.10 ms |
| p5, 256 KiB | 60.47 | 30.85 | −49.0% | 20.34 / 64.91 ms |

The same-mask p5 pair reversed start order (embedded first), completed
the same work, and reproduced the direction. Absolute throughput varied
between pairs, including a 64 KiB throughput loss without a worse
per-read P95 in p5. The separate qualified embedded p1 reached
53.57/48.81 MiB/s on a different mask; do not pool dissimilar runs.
Identical bytes and call counts do not
identify extra CPU work, blocked time or ready queue residence. The
coarse telemetry windows contain fixed fixture quiet time and buffered
result writes independently of the active ~0.3–2.3 s read overlap.
The evidence does not classify the module regression as a scheduler
problem or support changing default packaging. The required next
comparison pairs release throughput with the same request's owner
execution, blocked intervals, queue residence, provider work, and
host vCPU delay.

## Multimedia and interaction

The admitted quiet desktop completed 320×240 at 24 FPS (192 distinct
frame acknowledgements at EOF) and 640×360 at 30 FPS (240). Application
PTS-relative submission timestamps use the app's millisecond clock,
which has a visible 10 ms grid even in these admitted guests; this is
not the kernel deadline probe clock. Submission lateness
median/P95/max was 5.00/8.33/10.00 ms (320) and
3.33/13.33/26.67 ms (640). The 640 frame inter-submission P95 was
40 ms. The ledger keeps the full frame and wait API distributions and
their observation boundary: app acknowledgement does not establish
when the physical display presented a frame. There were seven playback
underrun samples per WAV/MP3 stream in the qualified quiet run, all
zero, with a QEMU null sink driving emulated HDA. This is not acoustic
output or a proof of sustained audio latency. Clock reached a visible
window and reaped normally after close; no frame cadence or missed
animation interval is inferred from its static capture.

In the admitted quiet Terminal run, 10 of 16 injected key presses
reached an exact scanout patch identified by typing and then erasing
the same glyph. The median QMP time from host injection to the last
absent-observation lower bound was 37.10 ms; the median time to the
first matching response upper bound was 52.96 ms (range
22.17–92.78 ms). Six probes missed the bounded exact match;
they remain missing, so the successful subset does not characterize
command response tails. Each bound includes QMP/scanout observation
limits and does not isolate keyboard, PTY, shell, scheduler or
Display execution. No comparable loaded echo cut was collected.

Loaded media starts and failures are retained separately. For the
640×360 fallback replay the app launch path began under four workers,
but playback starts at guest 53.160 s, after the worker deadline
52.970 s. Its 240 EOF frames therefore do not qualify as loaded
playback. A loaded result needs explicit overlap between the timed
media interval and actual worker progress, not only successful
worker and app receipts in the same guest. The admitted **wide loaded
r3** replay used a longer compute window and has explicit overlap:
12 of 240 submissions inside the four-worker progress interval
(37.225–71.178 s). All frames reached EOF, but the full phase had
1.03 s minimum, 15.05 s median and 16.61 s P95 lateness relative to its
original playback clock, versus 13.33 ms P95 in the quiet wide run.
The large elapsed delay survives past the end of load as schedule
slippage against that original clock. Treat this as one partial
loaded reproduction, not a steady-state P95 for 240 frames under load.
No separate video dispatch and I/O breakdown was collected. The
coarse main loaded replay submitted 0 of 192 frames in the proven
overlap. Quiet and coarse WAV/MP3 samples remain separate. No loaded
audio IRQ or wake-to-playback correlation is claimed.

## Ranked follow-ups and independent readiness

1. Examine Ready residence on the existing dispatch path. Repeat the
   mixed trace with compact, loss-free records for actual owner pin
   release, FIFO position, observed requests, carry, priority bypass
   and per-target IPI receipt. Correlate those with the reported long
   waits before tuning any wake or dispatch policy.
2. Attribute and reduce high-frequency scheduler guard traffic where
   the caller does not need shared mutable state. Separate current-task
   lookup, interrupts, real IPC reply/exit paths and shared timer
   maintenance in the sampling map. Measure cumulative cost and keep
   existing lock and lifetime guarantees before considering a change.
3. Break down repeated dispatch and deadline opportunities by whether
   they retain the same task, park, expire a turn, or produce a useful
   context switch. Measure notification publish/claim/deliver rather
   than inferring efficiency from unmatched counters. Re-run with
   host per-vCPU running and runnable intervals aligned to guest time.
4. Join copied VFS, Display, audiod and PTY requests at both ends.
   Once reply-to-Ready and Ready-to-client execution are independently
   measured, test one low-risk dispatch opportunity at a time. The
   current peer workload does not justify changing IPC ABI or reply
   ownership.
5. Consider ready queue or idle placement changes only if the refined
   trace shows a costly queue operation or prolonged wait alongside an
   eligible idle CPU. Queue selection is typically microseconds here.
   A policy experiment in `niced` should measure foreground service
   progress and worker fairness separately; avoid global priority changes.

| Readiness gate | Decision |
| --- | --- |
| Scheduler synchronization optimization | **Ready for a scoped measurement and optimization experiment** on a demonstrated hot acquisition, once the unresolved sites are isolated. No evidence for a broad lock redesign. |
| Wakeup and dispatch optimization | **Ready for a focused experiment.** Prioritize the Ready tail and verify exact owner/notification causality. Preserve RR and existing policy until paired controls establish improvement. |
| SMP placement optimization | **Gated.** More vCPUs reduced gaps in a secondary comparison, but no prolonged eligible-idle placement failure was established. Need confirmed eligibility, idle residency and aligned host observations. |
| IPC performance optimization | **Ready for targeted attribution.** Historical service tails plus the peer cuts justify isolating particular request paths. Production scheduler or IPC changes unqualified. |
| Userspace niced policy improvements | **Ready for offline policy evaluation.** Nice ordering and progress were measured; no new service classes, values or defaults qualify. |
| MEMORY-05D resource module requalification | **Gated.** The material release differences remain; provider and scheduler costs are not separated. Keep opt-in status. |
| AUDIO-PERF-01 | **Ready as a separate diagnostic milestone.** Historical idle DMA servicing and current quiet playback justify a matched loaded/capture/idle matrix; no new buffering or driver behavior qualifies. |
| MEDIA-04C | **Gated for performance qualification.** Quiet paths reaped and one loaded wide run showed severe app-level lateness in a partial overlap. Need full matched playback overlap, both formats and end-to-end dispatch joins. |

This audit stops at SUNLIGHT-SCHED-PERF-01. There are no production changes
or commits. Failed clock, fixture, media, host and diagnostic attempts
remain in the evidence catalog. This is not a boot gate for untested
hardware, a guarantee for every service, or a broad scheduler
replacement proposal.
