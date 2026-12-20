# SUNLIGHT-IDLE-04C — Event-driven foreground shell and PTY relay

This milestone replaces the graphical SunShell's foreground polling loop
with a blocking wait across the PTY broker and the child TTY rings. The
PTY broker still owns its two byte queues, endpoint roles, size and close
policy. The kernel combines readiness with child lifecycle under its
existing scheduler lock. The shell still moves bytes and restores the
prompt. See the [results ledger](sunlight-idle-04c-results.json) and
`target/idle-04c/` for the measurements and rejection records.

## Attribution

[IDLE-04B](sunlight-idle-04b.md) removed about 2,758 empty slave reads
per second at the prompt by deferring one authenticated readable wait
in the PTY service. [TOP-01](sunlight-top-01.md) found that starting Top
added 67.03–73.90 guest CPU percentage points in five matched KVM2
short windows. The child itself cost 0.0075–0.0106% of two-vCPU
capacity. The shell and PTY broker accounted for 63.82–65.35 points
together. Covered and minimized Terminal still reproduced the load.
The Ratatui prototype reproduced it with an unchanged screen.

| Stage | Owner and live mechanism |
|---|---|
| Key and control dispatch | Keyboard service decodes the hardware event, TTY routes desktop input, Display selects the focused window, and Terminal obtains the queued event via its window snapshot. Terminal edits a prompt locally; app mode sends encoded input to the PTY master. |
| Keyboard delivery | PTY master write feeds the broker input FIFO. SunShell drains the slave through the authenticated role and pushes into the child's kernel TTY stdin ring. The child's normal fd read or poll sees that ring. Fixed native VINTR remains broker-controlled and cancels the existing foreground scope. |
| Output | Child fd writes publish to its kernel TTY stdout ring. SunShell drains it into a bounded scratch buffer and writes to the PTY broker, using the existing 4 KiB shared page when available. Terminal drains the master and parses the output and shell OSC messages in order. |
| Repaint and commit | Terminal advances window state, shell liveness, master drain and caret checks in its existing tick. It draws changed state and uses the existing full client commit. Display acknowledges, clips and composes. A commit acknowledgement does not count compositor passes, visible pixel changes or scanout. |
| Completion and closure | Native group termination retains wait status for the parent. SunShell reaps direct pipeline stages, drains the output, cancels remaining scoped descendants on scope completion and restores the prompt. PTY/Terminal closure follows existing hangup authority and wakes the relay. |

Before the change, each no-progress turn pulled child stdout, issued
`READ_SLAVE`, probed `try_waitpid`, and yielded. Sleeping in that loop
would impose a latency/CPU tradeoff even for a static child. The prompt's
deferred reply cannot express child exit, stdout or input-ring space.
Native fd poll already blocks with a producer-serialized check, but has
no descriptor for broker-owned readiness or for the child's wait status.
IPC notification stubs and debug FastLane interfaces do not provide a
production join for these sources.

## Readiness contract

The two additive operations extend the established Foreground syscall.
No existing PTY opcode, descriptor, TTY data path, or waitpid result
changes.

* `WAIT` accepts an interest mask from a bound shell that owns an active
  foreground scope. Under the scheduler lock it combines broker levels,
  one coalesced control hint, the kernel TTY ring levels, waitable direct
  child completion and scope cancellation. Closure is always included.
  If none is ready it parks on the existing I/O state with no deadline.
  Replay rechecks the levels; an unrelated wake neither consumes data nor
  returns false readiness.
* `PUBLISH` accepts only the trusted PTY broker. It selects the bound
  shell by broker incarnation, PTY session and generation, and slave
  process incarnation. The broker publishes on relevant transitions
  after committing its queue update and before replying. It seeds at
  bind and invalidates the old binding on replacement or close. Broker
  exit marks associated waits closed; Terminal owner death still follows
  the broker's existing owner sweep.
* A child write from an empty stdout ring or read from a full stdin
  ring wakes an interested relay. Group exit goes through the existing
  parent notification path. A child must match both parent incarnation
  and foreground scope. A resize hint wakes once; size remains
  authoritative through the existing winsize query. It does not add
  a signal-frame ABI.
* The shell holds at most 64 input and 4,096 output bytes between
  operations. A short acceptance retains the unwritten suffix. A full
  destination changes the interest for that direction without blocking
  the opposite one. Completion drains output before app-done and the
  next prompt. Pipeline status comes from the last stage even if it
  exits first. Cancellation preserves the existing prompt and exit
  status policy.

The worker has no periodic deadline or explicit empty-loop yield. The
legacy synchronous IPC wrapper can yield while a real broker call is in
flight; this is distinguishable from the removed empty-read loop.
The idle prompt still uses the IDLE-04B deferred reply. The independent
Terminal/Display tick and 50 ms PTY owner check remain. The Terminal
SunApp startup geometry wait, legacy TTY console driver, scheduler
policy, quantum and timer frequencies are unchanged.

## Verification and performance

The ordinary comparison image uses the release kernel, production
automatic clock choice, native document viewer, eager stacks, embedded
resources, and no new counter feature. Guests use PC BIOS, host KVM,
2 GiB, VirtIO GPU 2D at 1280×800, and disposable copies of the same
BOOT and MEDIA fixtures. The KVM2 primary cohort admits boots that start
with TSC and LAPIC one-shot. The production configuration can retire
that clock during a long run. Refused attempts and the forced periodic
control are preserved separately. The workload pairs use the same boot, visible
Terminal prompt, and an indefinitely blocked native stdin fixture or
the existing native Top. The release comparison does not substitute
instrumented CPU percentages. QMP verifies the kernel identity and
the ABI6 telemetry sequence; host vCPU runtime and guest residency are
reported separately. Named task deltas match PID and generation.

The short workload matrix covers desktop, idle prompt, static child,
Top, Top minimized and fully covered, static Ratatui, and continuously
producing native output. The independent counter image separates
returned master/slave requests, empty operations, actual bytes,
kernel ring transfers, wait returns, parks, event and signal wakes,
yield calls, child probes, and Terminal's acknowledged frame commits.
Counter samples are cumulative, read just after the telemetry endpoint;
they do not count wall-clock sleep calls, paint stores, or actual
composition. The foreground wait has no timer request by construction.
A window that starts after a park can correctly record zero parks,
zero waits and zero wakes throughout the contained interval.

Native console coverage uses the authenticated PTY suite. It verifies
exact streams through 1 MiB with fast and paced readers, concurrent
sessions, blocking/nonblocking writes, closure with a pending reader
or writer, Ctrl+C including pipelines and descendants, and 100
foreground launch/exit cycles with one shell and three descriptors
between launches. A duplex probe verifies escape input while the
viewer is withholding all output drain. A hidden child is not
assumed to be parked: the screenshot, child receipt and OS task
identity are independent observations.

The historical scripting failure used predicates from the previous
restricted capture poll API. The current native poll permits positive
timeouts and empty fd sets, reports writer readiness, ignores negative
fds, returns hangup at EOF, and caps the descriptor count at 256.
The corrected assertions execute that contract and verify a zero-byte
read after writer close. The suite passed its capture, substitution,
and 100-cycle descriptor/heap checks, then reached a separate fixture
expecting the old `cd /absent` error text. Its stderr redirection
contains the current error text. That overall scripting suite remains
failed; no production scripting or error message behavior was changed.

### Five-minute comparisons on the final image

The final-image cohorts use a fresh boot for each workload so every
sample stays on one-shot. Each cohort keeps the image, fixture hashes
and host CPU set fixed. Workload order rotates across cohorts, and the
harness rejects a fallback through the final telemetry snapshot.
Separate boots can still vary in guest background activity.

| KVM2 cohort | Idle prompt | Static delta | Top delta | Static SunShell delta |
|---|---:|---:|---:|---:|
| fixed-a | 8.60% | −0.06 pp | −0.66 pp | 0.000 pp |
| fixed-b | 10.93% | −0.01 pp | −0.10 pp | 0.000 pp |
| fixed-c | 10.96% | +0.77 pp | +0.33 pp | 0.000 pp |

Top meets the +2 pp target in all three fixed-clock comparisons. The
static workload meets the +0.5 pp aggregate target in two of three.
In fixed-c, Vortex Shell accounted for +0.457 pp, Audio for +0.120,
Terminal for +0.095, and the PTY broker for +0.013. The relay's
measured process cost was zero. These process deltas describe where
CPU time was spent; they do not establish why desktop background work
varied. The original same-boot automatic-clock comparison and the
direct counters provide independent checks on the relay itself.

### Same-boot automatic-clock comparisons

The prompt, static and Top windows are 300 seconds each. Desktop was
sampled separately for 20 seconds. Deltas are guest CPU percentage
points for the full two-vCPU guest, relative to the visible prompt.

| KVM2 run | Desktop | Idle prompt | Static delta | Top delta | Static clock window | Top clock window |
|---|---:|---:|---:|---:|---|---|
| settled-3 | 3.46% | 6.34% | +0.09 | +0.05 | One-shot | Crossed fallback |
| settled-4 | 7.04% | 8.90% | −0.82 | +0.01 | Crossed fallback | Periodic |
| settled-5 | 5.28% | 8.85% | +0.19 | +0.53 | Crossed fallback | Periodic |

All three production automatic-clock comparisons are within both
numerical targets. Each prompt window stayed one-shot. All three
guests retired the TSC source and switched the BSP to periodic later
in the boot. The ledger brackets each fallback with adjacent Vortex
monotonic timestamps and reports each window's clock classification.
Only the first static pair stayed on the same backend throughout;
none of the three Top pairs did. These results do not establish a
five-minute CPU target under a fixed one-shot backend.

Static SunShell added 0.000 CPU points at the telemetry resolution
in all three pairs. With Top, the shell added 0.010–0.020 points,
the broker 0.039–0.066, and Top itself used 0.010–0.014% of total guest
CPU. At the prompt, Terminal used 0.68–0.92% and Display used
0.80–1.41%. The short KVM1 and KVM4 controls added +0.48/+0.08 and
−0.65/−0.06 points for static/Top respectively. The short forced
periodic control added +1.55/+3.03 aggregate points; it did not
meet the primary numerical targets.

The same-boot five-minute build differs from the final ordinary image by the
shell's input routing condition when child exit and key readiness
arrive together. Settled workload interests are the same. The final
ordinary image independently passed the short GUI scenario and the
final native test image passed the PTY suite.

### Counter attribution

The following results use the optional diagnostic build. CPU percentages
are of total KVM2 guest capacity. Prompt, static and visible Top use seven
seconds; the remaining non-desktop rows use 20 seconds. Counts can be
compared directly only across windows of the same duration.

| Workload | Guest CPU | Empty master reads | Empty slave reads | Relay returns | Parks / event wakes | Shell yields | Terminal commit acks |
|---|---:|---:|---:|---:|---:|---:|---:|
| Desktop | 4.38% | 0 | 0 | 0 | 0 / 0 | 0 | 0 |
| Idle prompt | 8.29% | 349 | 0 | 0 | 0 / 0 | 0 | 13 |
| Static foreground | 8.38% | 346 | 0 | 0 | 0 / 0 | 0 | 13 |
| Native Top | 8.75% | 370 | 0 | 14 | 7 / 7 | 14 | 7 |
| Top minimized | 8.43% | 1,052 | 0 | 40 | 20 / 20 | 40 | 20 |
| Top covered by Tasks | 9.82% | 1,054 | 0 | 40 | 20 / 20 | 40 | 20 |
| Ratatui after first frame | 8.85% | 993 | 0 | 0 | 0 / 0 | 0 | 0 |
| Continuous output | 46.34% | 133 | 0 | 11,501 | 4,059 / 4,059 | 11,500 | 1,864 |

Top forwarded 28,897 bytes in the seven-second window and its shell
used 0.015% of guest CPU. Continuous output forwarded 29,507,584 bytes
to the broker; 29,503,488 of those bytes were read on the master
side during the sample. The aggregate byte difference is within one
buffer and the independent 1 MiB tests check exact data. Continuous
output did incur 4,297 would-block slave write attempts. The relay
waits for usable space before retrying and continues serving the
opposite direction. The steady-state master still makes about 50
empty reads per second. Prompt caret commits, covered-window work,
and the cost of presentation remain visible independently of the
removed slave polling.

The interaction trace observed two master writes, two slave reads and
two TTY pushes for four input bytes (`x` plus Down), with two relay
wakes and no empty slave read. Ctrl+C produced one cancellation, one
child-exit readiness result and one waitpid probe. Top's normal quit
produced one child-exit readiness result and one waitpid probe, with
14 final bytes pulled from child stdout in that sample. Resize produced
one control-ready result. The Alt+F4 trace used the existing signal
wake and forced-exit path before a closure result could return; the
kernel reap and PTY destruction receipts verify settlement, and the
native tests also exercise explicit PTY peer close.

### Output and lifecycle evidence

In nine native KVM2 writes of the same 1 MiB fixture, median time to
the last accepted child write went from 670 ms on the retained TOP-01
image to 640 ms in the candidate (4.7% higher median throughput).
This spans PTY backpressure and measures child completion of the write;
it does not measure the final repaint or scanout. The images come from
different builds, so this is a regression check with a shared workload.
Native byte-for-byte tests verify the complete stream independently.
The additional duplex test asserts that the three-byte Left sequence
and `q` are received before the viewer starts draining the 16 KiB
stream, and that neither stream duplicates or loses bytes.

Ten input receipts per image measured a median of 20.01 ms on the
retained baseline and 19.62 ms on the final image (maxima 22.46 ms
and 23.34 ms). Both samples stayed one-shot and used different host
CPU sets. Timing starts at QMP key submission and ends at the guest's
serial receipt. The retained baseline timed out waiting for Ctrl+C
cleanup after its samples; the final image completed the scenario.
Two final-image attempts that booted directly into periodic were
retained outside this latency comparison.

KVM GUI receipts verify ordinary input, Down, Ctrl+C, normal exit and
relaunch, and resize to 139×32 from 97×24. The active-child Alt+F4
case checks Terminal and child reaping and PTY teardown. The 100-cycle
test asserts live process and descriptor counts on each cycle; it is
not a global census of private shared memory. The forced periodic,
KVM1, and KVM4 controls also completed input, exit, relaunch and
closure. No physical input-to-pixel measurement was made.
