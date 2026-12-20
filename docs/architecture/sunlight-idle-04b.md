# SUNLIGHT-IDLE-04B — Terminal, PTY and shell idle activity

December 20, 2026. SunShell now blocks at a graphical Terminal prompt until
the PTY slave has input or its peer closes. The PTY broker keeps serving its
other clients while the shell waits. See the [results ledger](sunlight-idle-04b-results.json)
and `target/idle-04b/` for the measurements, raw serial and QMP evidence,
build receipts, and failed attempts.

## Native execution path

| Owner | Live path and source |
|---|---|
| Launch and PTY allocation | The desktop launcher starts [Terminal](../../services/sunlight-terminal/src/main.rs#L2816). A tab advances its bounded create/mode/attach/spawn sequence in [advance_pending_spawn](../../services/sunlight-terminal/src/main.rs#L1498). Terminal holds master and control authority. The numbered `sshl` gets bound slave authority and a foreground session; the session handle includes a slot generation. The broker owns both fixed FIFOs and publishes authoritative terminal dimensions. |
| Keyboard and editing | The keyboard service decodes device input. [TTY routes desktop input](../../services/tty_server/src/main.rs#L2430) to Display. Display queues keys to the focused window; [Window snapshots](../../sunlight-ui/app.rs#L545) pop keys and return geometry, focus and close state. Terminal edits prompt input, cursor and history locally and [submits the line](../../services/sunlight-terminal/src/main.rs#L1301) to the master in order. In foreground app mode it forwards keys and escape sequences immediately. A key painted in the footer need not traverse the PTY. |
| Broker transport | [WRITE_MASTER](../../services/pty_server/src/main.rs#L1150) feeds the slave's input FIFO; slave output feeds the master. Inline transport carries up to eight bytes; bulk slave write/master read uses a bounded, validated SHM mapping and carries up to 4 KiB per request. The broker checks role and caller as well as the slot generation. Native VINTR dispatches existing foreground cancellation. |
| Shell and descendants | [SunShell](../../sunshell/src/main.rs#L3703) builds user/environment state and emits its welcome and OSC prompt once. It runs builtins in the shell and relays a foreground child's kernel TTY output ring to the PTY, and PTY input to the child's TTY input ring. That relay polls child completion and drains final output before publishing app-done and the next prompt. Prompt idle has no recurring environment reconstruction, periodic filesystem reads, or child status checks in the shell. |
| Output and scrollback | [Terminal's Tick](../../services/sunlight-terminal/src/main.rs#L2623) advances tab setup/geometry, checks shell exit, and drains the active tab plus one background tab in round-robin order. It routes OSC control to the footer and text to the terminal grid and scrollback. Empty reads stop the drain before parsing or rendering. A real output burst selects the existing faster drain cadence briefly. |
| Resize, render and close | Display returns a replacement mapping on resize; Terminal recalculates the grid and publishes new dimensions through the control role. [Window::run_with](../../sunlight-ui/app.rs#L1062) presents a legacy frame on dirty updates. Closing a tab/session drives peer hangup and foreground cancellation. Display's last-window exit can reap Terminal first, after which the broker reaps the dead owner's session. `tty_server` itself also hosts the independent TTY-first login/VT and command loop; its existing 10 ms maintenance and 250 ms desktop session query remain. |
| Helios | Terminal SunApp startup uses the same numbered shell and PTY. A resolved terminal bundle runs as a foreground child after nonzero pixel geometry is available. The [Linux winsize ABI](../../kernel/src/arch/x86_64/syscall.rs#L12144) uses native terminal geometry; this change touches neither Linux syscall dispatch nor the foreground relay. Linux signal-frame delivery is a separate capability. |

The original shell called [READ_SLAVE](../../sunshell/src/main.rs#L3503) from
the main loop even at a prompt. An empty reply caused another foreground
state check, yield and retry. This makes the broker runnable too, including
its owner liveness scan, and generates scheduler/IPC traffic. Terminal has
a separate 16 ms Display snapshot and master drain loop when idle. It also
calls `try_waitpid` for running shells and checks the caret phase. PTY input
waiting does not remove those polls, the TTY server's own terminal/desktop
maintenance, or foreground child relay polls.

## Waiting and rendering decisions

The new bound-slave `WAIT_SLAVE_READABLE` operation checks input under the
same serialized broker ownership as writes and close. If the ring is empty,
the broker defers the reply on the existing kernel IPC mechanism. There is
at most one read waiter per session; the separate writable waiter remains.
A successful master write wakes the reader only when there is actual data;
master close leaves buffered data readable, and closing/replacing the slave,
closing the session or retiring the owner releases the wait. The readiness
reply consumes no bytes and pins no bulk mapping. Caller termination cannot
discard input by cancelling a readiness reply. The broker completes the
registered IPC token and keeps the generation check on the subsequent
ordinary read. There are no new scheduler or timer policies.

The old nonblocking read opcode and lifecycle behavior remain available.
Blocking the foreground relay on PTY input alone would strand child stdout
and completion. A true idle GUI wait also needs a production readiness
protocol covering Display snapshots and close/resize, PTY output and shell
exit, with a deadline for blink and pending state. A bare `ipc_recv_until`
supplies the deadline, not the other wake sources. The existing Display
`deadline_clock` subscription is a single-window diagnostic. A short
deadline on the destructive Display event poll can lose an already-popped
key. The broker retains its pre-existing 50 ms live-session owner sweep;
TTY server and child relay retain their established maintenance.

The focused caret already derives its phase from absolute monotonic time
divided into 530 ms intervals. It requests a redraw only on a phase change
while a caret can be shown. A 530 ms deadline could replace frequent phase
checks once the loop has reliable input, output and close wakeups; using
that as a standalone UI timeout would delay those events. Terminal's
viewport caches unchanged cells, but its view still draws the tab strip and
footer, then publishes the full 900×580 client. Composition receives the
visible client region through the legacy damage path. Dirty regions can
merge, be clipped by geometry, or promote to a full frame on the graphics
path. A changed pixel count, UI write count, submitted area, compositor
damage and VirtIO transfer are distinct metrics.

[DISPLAY-LATENCY-05](sunlight-display-latency-05.md) demonstrated partial
publication with a stable-source oracle, but holds production app migration.
A caret-only publication could reduce the damage to old and new ink if the
client also restricts its actual writes and respects surface generation,
initialization and retry rules. An IPC acknowledgement does not provide an
immutable surface or grant reuse. This milestone leaves publication and
visual cadence unchanged.

## Measurement contract

Ordinary captures use disposable PC BIOS KVM2 guests with 2,048 MiB and the
same embedded resources and memory profile, VirtIO GPU 2D at 1280×800,
unchanged damage-only Display, event-driven VFS, parked MemoryDB and the
current IDLE-04A code. The primary cohorts require qualified TSC and LAPIC
one-shot; the ledger retains fallback boots separately. The counter builds
are separate from production comparisons. Captures use the already
published telemetry page, an even verified sequence, and host
`/proc/<qemu>/task/*/schedstat` samples for KVM threads. Guest and host
percentages use guest vCPU capacity as denominator. Guest residency can
diverge from host actual runtime, including long intervals already observed
in IDLE-04/04A; preserve both rather than silently substituting one.

Window state and shell count are checked against screenshots, launch
receipts, and stable PID/generation pairs. A child observed after exit is
not credited as idle. Scheduler switches and wake counters record guest
activities, and the published timer fields count callbacks rather than
enumerating all one-shot interrupts. Rates absent from ordinary telemetry
are not treated as zero. Counter builds report broker requests, attempts that
returned `WOULD_BLOCK`, receive timeouts, and bytes read; deferred empty
readiness registration is not an empty read loop.

## Idle CPU, traffic and scaling

Three 20-second pairs reuse affinity within each pair. The two clean
pairs independently reduced visible prompt CPU from about **81% to 6–8%**.
The third corroborates the large reduction, but concurrent host work and
guest/host skew limit attribution of small deltas.

| Pair | Guest A → B, original | Guest A → B, candidate | Host KVM A → B, original | Host KVM A → B, candidate |
|---|---:|---:|---:|---:|
| replay2 | 4.73 → 81.11% | 5.57 → 7.86% | 5.31 → 98.28% | 6.06 → 8.40% |
| replay3 | 4.32 → 81.39% | 3.69 → 6.07% | 4.64 → 98.65% | 4.44 → 6.67% |
| original-third / candidate-matrix2 | 4.83 → 80.64% | 7.79 → 13.91% | 5.65 → 98.81% | 7.77 → 10.84% |

Original B in replay2/3 attributed 30.29–30.44 points to shell,
33.71–34.15 to PTY, 0.97–0.99 to Terminal, 0.88–0.89 to TTY,
1.24–1.48 to Display and 0.12–0.13 to VFS. Candidate B recorded zero
charged shell time, 0.27–0.36 PTY, 0.66–0.81 Terminal, 0.57–0.78 TTY,
0.82–1.12 Display and 0.07–0.12 VFS. The incremental candidate cost in
the clean pairs was **2.29 and 2.38 guest percentage points/session**
(2.34 and 2.23 host points). After closing, candidate I was 6.08/6.08
and 4.65/5.01 guest/host, with no remaining Terminal or shell.

The B windows of the separately instrumented broker counted **2,757.9
empty slave reads/s** in the original and **0/s** in the corrected build.
Empty master reads persisted at **45.3 → 46.0/s**. All broker requests fell
from 2,803.2 to 46.0/s. The corrected idle interval starts after the wait
registration, so its count of new readiness calls is zero; it does not
mean no wait was armed. Diagnostic shell wake/IPC counts and charged
runtime remained constant across the corrected window. The broker still
handled master reads and 0.39 receive timeouts/s in that window; when no
terminal exists it can receive with no deadline. Use the diagnostic ledger
for VFS operations, IPC counters, per-task wake counts and precise interval
bounds. Keep the trial that accidentally embedded the original shell out
of the correction cohort.

The same diagnostics report aggregate enqueue roughly 3,011 → 333/s,
broker wake records 2,090 → 46/s, and shell wake records 2,686 → 0/s.
TTY remained at about 98–99 wakes/s. The counters have different contained
windows. Wakes are distinct from request, timeout and physical IRQ counts.

The state matrices used different host affinities; all guest settings match.

| State, 20 s matrix | Sessions | Original guest / host % | Candidate guest / host % | Candidate guest / host points per session vs A |
|---|---:|---:|---:|---:|
| A — desktop | 0 | 7.23 / 7.37 | 7.79 / 7.77 | — |
| B — visible | 1 | 80.56 / 87.93 | 13.91 / 10.84 | 6.12 / 3.08 |
| C — covered by maximized Files | 1 | 80.06 / 89.72 | 15.00 / 10.38 | 7.21 / 2.61 |
| D — minimized | 1 | 76.09 / 66.79 | 16.67 / 9.13 | 8.88 / 1.37 |
| E — two tabs | 2 | 93.24 / 93.83 | 13.29 / 8.64 | 2.75 / 0.44 |
| F — four tabs | 4 | 99.61 / 97.27 | 18.87 / 11.60 | 2.77 / 0.96 |
| H — after command | 1 | 76.65 / 52.03 | 21.00 / 9.38 | 13.22 / 1.62 |

The original saturates with multiple tabs, so its incremental cost is
nonlinear on two vCPUs. The candidate kept every measured prompt shell
parked. The UI services only two tabs per tick and shares one focused
cursor per window. The measured per-session host cost varies and the short
guest measurements have host/accounting skew, so a linear scaling claim
is unwarranted. Files contributes to C; the table does not assign all
of C − A to Terminal.

G was attempted with six tabs in one window plus a second native Terminal
launch. The desktop launcher enforces a single instance, and the shell's
second-launch route recorded a process startup without a visible window.
One candidate exited with status 129 after the originating command.
Those attempts are not eight-session samples and do not show exhaustion of
the broker's 16 slots. No change to launcher or foreground policy was made.

The candidate also completed a five-minute A and five-minute B on the same
boot. Raw guest/host means were **9.29%/7.50%** in A and **12.91%/10.79%**
in B. The resulting deltas are **3.62 guest / 3.29 host points**. The ten
30-second intervals give:

| State | Guest min / median / P95 / max | Host KVM min / median / P95 / max |
|---|---:|---:|
| A | 6.03 / 7.44 / 18.08 / 18.08% | 6.36 / 7.15 / 8.99 / 8.99% |
| B | 9.55 / 12.79 / 17.79 / 17.79% | 9.18 / 10.48 / 12.96 / 12.96% |

A five-minute original comparison was attempted but failed one-shot clock
admission. The candidate sustained runs confirm the
remaining cost and do not imply full A/B thermal or host-load equivalence.
Fourteen separate caret changes observed in a focused candidate window
each touched 180 screen pixels (9×20), about **0.034%** of the 522,000-pixel
client publication area. The screenshots bound final visible differences;
they do not count paint stores or transfers. Since the sampling cadence
varied, these observations do not replace the source's 530 ms toggle cadence.
In a separate candidate run with VirtIO tracing, the 15-second A/B/I
intervals contained 15/47/18 transfer commands and the same number of
flushes. All A and I flushes covered 1280×800. B contained 18 full-screen
flushes and 29 flushes at the Terminal's 900×580 bounds (25, 82), consistent
with the caret's 530 ms cadence. No device cursor update command appeared
in any of the three intervals. The transfer trace gives resource IDs; the
rectangle comes from the paired flush. These are aggregate software
backend observations, without a direct scanout or per-transfer byte count.

## Interaction, output and settlement

Native QMP input and software-visible screenshots verified launch, prompt,
typing after prolonged idle, backspace, left/right cursor movement, history,
command repetition, geometry changes, minimize and restore, tab creation,
normal shell exit, window closure and relaunch. The original and candidate
GUI timing harnesses did reach natural shell exit and compositor closure;
their final assertion expected an explicit PTY destroy while the actual
path retired it through owner death. Both failures and the release receipts
remain on disk. The bounded screenshots and command receipts do not prove
every physical key event arrives exactly once.

First key: host QMP submission to first screenshot showing the local
footer glyph, milliseconds. `n=3` per cell; nearest-rank P95 equals max.
This includes QMP screenshot latency and host contention. Terminal
handles these prompt keystrokes locally, so the measured step does not
time the PTY, shell, or physical scanout.

| Idle | Original median / P95 / max | Candidate median / P95 / max |
|---|---:|---:|
| 1 s | 376 / 388 / 388 | 458 / 813 / 813 |
| 10 s | 379 / 393 / 393 | 393 / 564 / 564 |
| 60 s | 705 / 866 / 866 | 706 / 836 / 836 |

Those tails and the lack of segmented stage timestamps do not establish
latency parity. In both GUI arms, `cat` exited zero and the tail marker
was observed for deterministic 1 KiB, 16 KiB, 64 KiB and 1 MiB files.
Submit-to-receipt-plus-OCR durations, respectively, were 4.83, 5.80,
4.84 and 10.81 s original, versus 9.68, 7.44, 6.36 and 17.10 s candidate.
These include expensive host image capture and OCR; neither throughput
parity nor whole-stream integrity follows from them. The size, tail and
foreground completion evidence, scrollback screenshots, and the separate
native integrity suite are indexed separately. Per-request rendering
counts, app heap allocation cadence and private scrollback residency were
not available from the ordinary image.

The existing native PTY liveness suite did pass from the authenticated
native TTY console. It checked byte order and counts, slow and
nonblocking consumers, concurrent sessions, EOF and hangup. Its fast
4 KiB reader observed 1 KiB / 16 KiB / 64 KiB / 1 MiB in 50 / 40 / 40 /
120 ms, with 5 / 8 / 20 / 260 successful reads (including control
payloads). Its paced 257-byte reader took 40 / 120 / 340 / 5,210 ms.
Those counters use 10 ms time bins, test-controlled drain rates, and no
graphical repaint. They establish corrected transport integrity, while
an independent matched throughput comparison remains open. Running the
suite inside another graphical PTY hit the nested slave's startup boundary;
the console replay is the valid gate. The separate native scripting suite
reached an assertion named `native capture poll bounds` and returned 1;
no baseline isolation or fix is claimed for that assertion.

Two healthy guests completed **25 launch/close cycles each** through the
pinned Terminal icon. In 26 cycles the shell was exited explicitly;
window close exercised blocked-shell hangup in the other 24. All 50 have
broker release and process cleanup receipts for both processes. Both
guests returned to the original 36 resident task rows and **587,812 KiB**
used memory. This is aggregate memory and reap evidence; it does not
prove private FD, endpoint or SHM reachability counts. A separate
`s5-replay` guest reported bounded VFS settlement and ordinary ACPI S5.

KVM1, KVM4, periodic override and Q35/OVMF KVM2 ran launch, a command,
prompt idle, exit and closure. These are platform smokes rather than
latency or scaling qualifications. Helios Btop drew in Terminal via the
existing foreground bridge, exited normally on `q`, and the window
settled. The hosted regression total is **691 checks passed**
(PTY 12, IPC and its integration target 203, Terminal 28, SunShell 28,
UI with app support 293, libc 127), plus the separate hosted TTY status
gate. A blanket hosted attempt for the freestanding TTY and SunShell
binaries hit duplicate panic handlers. The libc suite was rerun with
three unrelated secret-store tests filtered after the original run
stalled. Ordinary and counter-enabled release images built and booted.

## Decisions

1. **Terminal idle efficiency:** Partial. The pathological slave poll is
   gone; the 0.5-point one-visible-session target is not met. Window event
   snapshots, master reads, caret presentation and broker lifecycle
   account for remaining activity.
2. **PTY blocking correctness:** Scoped pass for the prompt path, FIFO
   and authority checks, repeated closure and native hangup. Foreground
   relay blocking and general GUI readiness remain separate gaps.
3. **Shell interaction compatibility:** Pass for the ordinary prompt,
   command and Helios workflows exercised; other native test coverage
   remains subject to its independent results.
4. **Interactive latency:** Withhold parity. The observed local glyph
   tails include screenshot overhead; the PTY/output stage tails were
   not isolated.
5. **Production readiness:** Hold milestone-wide acceptance. Residual
   idle cost, throughput parity, full notification coverage and the
   individual evidence gaps are still open.
6. **Partial damage migration:** Hold. The measured caret footprint
   justifies a future app-specific candidate after replacement and
   stable-source qualification.
7. **SUNLIGHT-IDLE-05:** Hold. This improvement does not establish the
   sustained desktop or unqualified predecessor readiness gates.

## File notifications

IDLE-04A establishes a compatibility need to observe direct and atomic
external edits and lost hints. The remaining bounded fallback costs about
eight VFS completions/s and does no parse or decode when bytes match.
That is a concrete consumer for a future authenticated path-change service,
but is insufficient by itself to justify a general filesystem notification
mechanism. Scope that independently with multiple consumers, rename and
same-size write semantics, authority, overflow/recovery, and measured
benefit. No notification work or storage approval is part of IDLE-04B.
The historical FAT settlement panic, loaded native media read failure,
SunFS promotion hold and durable state/MemoryDB gates from IDLE-03C and
IDLE-04 stay open.
