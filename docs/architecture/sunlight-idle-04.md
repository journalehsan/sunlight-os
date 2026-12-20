# SUNLIGHT-IDLE-04 — Residual desktop CPU and background activity

December 20, 2026. Three independent PC BIOS KVM2 boots with qualified TSC and
LAPIC one-shot measured **4.296–5.461%** guest CPU in the 180–240 second window
after desktop readiness (median **4.795%**, or **0.096 logical CPUs**). Host KVM
vCPU time was **4.730–6.038%** of two CPUs. The longer 60–240 second measurement
was **5.093–8.993%**; two boots had intervals with fewer counted timer callbacks
and a large guest-busy/host-run discrepancy. Below 5% is attainable in an
observed window. Sustained below 5% is unqualified.

The four leading settled consumers were **audiod, sunlightd, init and
tty_server**. The wallpaper worker also rereads the same desktop configuration
twice per half second, generating **20 VFS operations/s**. Opening Terminal
exposed a separate large PTY and shell load while the terminal was at a prompt.
MemoryDB remained parked before identity creation; the VFS diagnostic showed
no continuous empty receive polling. No production configuration or behavior
changed. See the [machine ledger](sunlight-idle-04-results.json); raw data,
commands, probes, screenshots and failed attempts are under `target/idle-04/`.

## Setup and accounting limits

- Ordinary audit image: ELF build ID `16a71c632d8d2473ccf8e153d7f7a0152f81c07a`,
  release, SHA-256 and boot command retained per run. The kernel release
  contains the existing VFS boot/qualification capabilities (serial feature
  list is truncated); the primary has neither the CPU audit nor demand-stack
  diagnostics. Ordinary event-driven VFS is in use for runtime file traffic.
  Display retains damage-only composition. No Tasks Monitor in the primary.
- PC BIOS, two guest vCPUs, KVM host CPU with invariant TSC presented, VirtIO
  GPU 2D at 1280×800 confirmed by display log and QMP pixels, 2,048 MiB guest
  RAM, **eager-backed 2 MiB native main stacks**, ordinary startup swap
  policy (one ZRAM pool, 1,753 MiB logical, 448,780 KiB physical budget).
  Page accounting and actual ZRAM backing are recorded per sample. q35/OVMF,
  demand-backed memory, coarse/periodic clocks, diagnostic builds and varied
  vCPU counts have separate rows. No network device; Intel HDA with a null
  audio backend except on the WAV capture runs. Fresh disposable BOOT/MEDIA
  FAT fixtures with QEMU snapshot overlays. No persistence or shutdown credit
  from these runs. The host had 16 logical CPUs and concurrent workspace work.
  Most small guests used host affinity; the ledger records exact CPU sets.
- Read the kernel telemetry page with QMP `memsave` at the ELF section address
  using an even, unchanged sequence. The collector does not launch a guest
  agent or run Tasks Monitor. Each reading is an already-published snapshot;
  the snapshots can lag wall time by a publication interval, especially at
  login. Read host per-thread `/proc/<qemu>/task/*/schedstat` at the sample
  boundaries. Serial CPU, IPC and filesystem counters come from a separate
  instrumented release which writes additional serial data.
- Guest capacity = sum of elapsed per-core accounting intervals. Guest busy
  = capacity minus idle residency. Host vCPU% = KVM thread scheduled time
  divided by elapsed host wall time × guest vCPUs. Host machine% includes all
  QEMU threads and uses 16 host logical CPUs as the denominator. Also report
  equivalent CPUs (seconds of execution per elapsed second).
- Sum task runtime across stable PID/generation pairs. This is scheduled
  execution charged to the task, including some syscall/interrupt time. New
  and disappeared rows, publication skew, idle accounting boundaries and host
  descheduling outside HLT can affect the residual. It is not a kernel CPU
  estimate. The ABI caps the census at 64 rows and does not isolate ring 3,
  exclusive ring 0, ISR/scheduler time, idle-loop instructions, per-task
  per-core runtime, per-task dispatches or integrated runnable/blocked time.
  End states and diagnostic wakeups indicate blocking behavior without
  measuring how long each task was blocked.

## Primary boot windows

Readiness is Vortex's successful wallpaper decode. Percentages are percentages
of two-vCPU guest capacity. The final column measures guest capacity outside
HLT; the terminal return window has the shell reaped and the Terminal window
still present. That is not a return to an empty desktop.

| Run | Login → ready | Ready → 30 s | 30–60 s | 120–180 s | 180–240 s | 60–240 s | After shell exit |
|---|---:|---:|---:|---:|---:|---:|---:|
| p2b | 37.09 | 6.85 | 7.84 | 5.65 | 4.79 | 5.09 | 9.45 |
| p4 | 41.84 | 8.48 | 5.73 | 15.74 | 5.46 | 8.99 | 9.17 |
| p5 | 22.59 | 4.59 | 4.95 | 13.45 | 4.30 | 7.59 | 5.74 |

The high intervals have host vCPU readings of 7.10% and 5.62%, with
approximately 93–94 BSP and 92–93 AP scheduler timer callbacks/s while logical
ticks still advanced at 100/s. The similarly anomalous observer samples remain
in the ledger. A specific source of the measurement discrepancy is unproven.
Use the 180–240 second windows for the settled ranking and show the longer
windows as variability, not as an optimization result. IDLE-03C's 8.988%
guest, 10.353% host, 0.277% VFS and 0.000% MemoryDB were a 15-second
predecessor sample, without matched host load or boot age. No before/after
speedup is attributable to this audit.

| Run | Guest busy | Matched task | Residual | Idle core 0 / 1 | Host KVM | All QEMU (2 CPU denominator) |
|---|---:|---:|---:|---:|---:|---:|
| p2b | 4.795% | 4.219% | 0.576% | 94.73% / 95.68% | 5.269% | 6.016% |
| p4 | 5.461% | 4.802% | 0.659% | 94.00% / 95.08% | 6.038% | 6.973% |
| p5 | 4.296% | 3.778% | 0.518% | 95.21% / 96.19% | 4.730% | 5.471% |

### Complete settled task census

Representative ordinary boot p2b, 180–240 s, all 36 rows. Vortex and Dialog
thread rows are included separately. The JSON also retains the other two
rankings and diagnostic per-task wake and timeout counts.

| PID | Task | Charged ms | Guest CPU % | Final state |
|---:|---|---:|---:|---|
| 22 | audiod | 863.946 | 0.720 | ready |
| 12 | sunlightd | 861.082 | 0.718 | suspended |
| 1 | init | 788.669 | 0.657 | suspended |
| 4 | tty_server | 744.509 | 0.620 | ready |
| 6 | timer_server | 339.014 | 0.283 | suspended |
| 38 | Vortex UI | 287.548 | 0.240 | suspended |
| 37 | Account broker | 279.731 | 0.233 | ready |
| 24 | Display | 205.303 | 0.171 | suspended |
| 3 | vfs_server | 196.377 | 0.164 | suspended |
| 35 | sessiond | 191.319 | 0.159 | suspended |
| 26 | mezzo | 126.571 | 0.105 | suspended |
| 40 | Vortex wallpaper worker | 96.519 | 0.080 | suspended |
| 33 | sunlight-gpu-comp | 22.200 | 0.018 | suspended |
| 20 | thermald | 13.178 | 0.011 | suspended |
| 8 | sunlight-mouse | 8.925 | 0.007 | suspended |
| 23 | sunlight-kv | 8.135 | 0.007 | suspended |
| 13 | timezone_service | 7.611 | 0.006 | suspended |
| 15 | niced | 6.962 | 0.006 | suspended |
| 18 | gcd | 6.190 | 0.005 | suspended |
| 14 | networkd | 3.718 | 0.003 | suspended |
| 17 | powerd | 3.515 | 0.003 | suspended |
| 28 | net_server | 1.288 | 0.001 | suspended |
| 34 | timed | 0.263 | <0.001 | suspended |
| 7 | sunlight-kbd | 0 | 0 | suspended |
| 11 | deviced | 0 | 0 | suspended |
| 16 | resolved | 0 | 0 | suspended |
| 19 | uac_service | 0 | 0 | suspended |
| 21 | sunlight-sm | 0 | 0 | suspended |
| 25 | sunlight-clipd | 0 | 0 | suspended |
| 27 | pty_server | 0 | 0 | suspended |
| 29 | sunlight-dialogd | 0 | 0 | suspended |
| 30 | sunlight-dialogd worker | 0 | 0 | blocked timer |
| 31 | rand_service | 0 | 0 | suspended |
| 32 | sunlight-tls | 0 | 0 | suspended |
| 36 | wiseowl-memorydb | 0 | 0 | suspended |
| 39 | wayland | 0 | 0 | blocked IPC |

## Timer, deadlines and cross-service activity

The three final windows contain **1,078–1,122 context switches/s** and
**456–486 idle entries/exits/s** across both cores. Logical time advances
100 ticks/s, with approximately **100 BSP and 99.9 AP scheduler timer
callbacks/s**. The telemetry field named `timer_irqs` is populated from
`core.timer_ticks`. [The LAPIC handler](../../kernel/src/arch/x86_64/interrupts.rs#L1128)
can expire a BSP one-shot deadline before calling the scheduler's tick
counter. Therefore these numbers do not enumerate all physical timer IRQs
on the BSP. Subtracting the logical tick rate does not recover the extra
interrupts. Total deadline arms, interrupt-level expirations, ISR cost,
remote reschedule IPIs and exclusive scheduler cost are unavailable in the
captured release ABI; numeric zero in gated counter slots means unavailable.

The opt-in diagnostic has real scheduler entry, wake and IPC counters.
In the periodic fallback short run (`diag1`, seconds 8–38), queue telemetry
counted **242.68 enqueues/s**, **242.68 dequeues/s**, and **310.57 aggregate
deadline expirations/s**. These are implementation counters, not a
request/response pair rate; `ipc` in the task ledger includes notification
and wake activity, including timed receive paths. Audiod had about **95
receive expirations/s**, TTY **94**, sunlightd **19** and timer_server about
**96 delivered wakes/s** with no receive expirations. Telemetry shows real
suspended tasks even where timeout loops wake frequently. Infra CPU can be
bounded by task shares; this is insufficient to break the residual into
timer dispatch, syscall, exclusive scheduler or interrupt work.

## Vortex filesystem attribution

The short diagnostic run joined PID 40 to Vortex's worker thread and counted
**600** completed file requests in **29.995 s**: 120 OPEN, 120 FSTAT,
240 READ and 120 CLOSE. Each 500 ms receive timeout wakes the worker, which
calls both `load_desktop_config` and `load_desktop_icon_overrides` against
`/root/.config/sunlight/desktop.toml`. Each reader opens, obtains length,
reads content and reaches EOF, then closes. The comparison of parsed
configuration, dimensions and icon overrides occurs after both reads.
Same path, independent parses; it is not polling the wallpaper image itself.
No new decode was observed in the idle window, consistent with unchanged
effective results. The opcode counters do not record returned bytes or
per-open result codes. They cannot independently prove byte equality.

The UI thread occasionally has the same four opcodes in a full file read.
In `diag1` it contributed 90 completions in 30 seconds. The source has
a separate locale refresh while the panel's minute is divisible by five;
its condition re-evaluates as seconds change. This is a source candidate for
the bursts, not an independently captured pathname. The ordinary settled
Vortex shares were **0.240% UI + 0.080% worker** (p2b). Diagnostic VFS
spent **215.48 ms total** in the same 29.995 seconds (**0.359%** of KVM2);
that includes Vortex and any other server work. The workload accounts for
most counted file requests, but the induced VFS execution time is not
separately measured. No IRQ, device I/O or storage flush should be inferred
from these completions. VFS empty-try and empty-hint reported rates were zero
at the diagnostic counter's integer-rate resolution.

Future work can read config once and share the bytes. A complete fix needs
a generation/change notification from an authorized config owner and from
Display for size changes, plus an initial sync and recovery from lost
notifications or service restart. Existing process lifecycle and display
notifications cover lifecycle and size edges; there is no demonstrated
VFS subscription for arbitrary replacement of this file. An existing
publisher can be extended for known writers; preserve compatibility with
external edits. Keep publication/retirement and wallpaper work off the
display thread. No watcher or poll behavior was changed.

## Service loop inventory and roadmap

Per-task percentages refer to p2b. Wake rates refer to the separate periodic
diagnostic. A missing rate should not be inferred from a single final state.

| Priority and owner | Observed execution and source path | Proposed follow-up, complexity and validation |
|---|---|---|
| 1. TTY / PTY | TTY 0.620%; about 102 wakes/s, of which 94 receive expirations. [TTY](../../services/tty_server/src/main.rs#L2433) tries an empty receive, does maintenance, then waits 10 ms; session query every 250 ms. With an otherwise static Terminal at the prompt, PTY plus shell accounted for 64.9% in p2b. The load fell after shell exit. A per-task cause inside PTY/shell remains unproven. | Medium/high: trace the PTY request/reply loop and wait semantics first. Use readiness/exit events and a real deadline for the remaining clock/foreground work. Verify input ordering, focus, shell foreground ownership, no missed exits, prompt idle and interactive throughput together. |
| 2. audiod | 0.720%; ~96 wakes/s, almost all timeout. [Audio engine](../../services/sunlight-audiod/src/main.rs#L355) checks capture lease/output and services the DMA descriptor ring every 8 ms. With HDA active, advancing DMA and filling output remain necessary until an idle state is qualified. | Medium/high: separate active/capture/system-sound work from idle eligibility; validate start latency, lease expiry, audio output, mute/volume and underruns on both HDA and ES1371. Track this in audio performance work. |
| 3. init / sunlightd | 0.657% / 0.718%; about 119 / 136 wakes/s. [init](../../services/init/src/main.rs#L455) serves the nameserver plus bootstrap monitoring; sunlightd polls exits, dependency startup and idle demand before its [receive deadline](../../services/sunlightd/src/main.rs#L2405), capped at 50 ms. Most init wakes are not its 100 ms receive timeout. | Medium: trace repeated lookups/exit polling per caller, keep genuine block for passive nameserver work, use exit/dependency signals and an absolute next maintenance deadline. Qualify restart, PID/generation, dependency order and lookup tails. |
| 4. Vortex / VFS | 0.320% Vortex combined, 0.164% VFS. Wallpaper rereads dominate counted VFS operations. [Vortex Tick](../../services/sunlight-vortex-shell/src/main.rs#L9661) also checks the app registry (250 ms), clock (1 s), network (5 s), audio (2 s), and UI state. The panel, dock, Start Menu and calendar/notification popovers share the UI task. | Low for one read/parse path; medium for notifications. Keep dirty-state checks and compare operation classes, VFS/Vortex CPU, first paint, edits/reload and panel/dock state changes. Check locale only on a true boundary or on change. |
| 5. Account / session | Account broker 0.233%: a 20 ms timeout runs expiry even with no configured provider. Sessiond 0.159% blocks indefinitely once no optional launch or lifecycle deadline is pending; TTY and other clients still query it. Mezzo 0.105% retains lifecycle/lock maintenance. | Medium: use the next valid expiry or genuine blocking for empty state. Retain authenticated lifecycle, expiry, logout/lock, generation and rollback semantics. |
| 6. Timer server | 0.283%; ~96 delivered wakes/s for the 100 Hz level-triggered sequence. [Timer server](../../services/timer_server/src/main.rs#L25) genuinely blocks; each tick provides a real accumulated value. | Medium/high: determine actual active consumers; consider on-demand tick retrieval only after ABI and compatibility review. Keep hardware/tick policy fixed. Compare delivered wakeups, kernel CPU, timing and input tails. |
| 7. Display / GUI observers | 0.171% base; event dispatch, zombie sweep and notification/overlay deadlines. [Display](../../services/sunlight-display/src/main.rs#L4556) caps the maintenance wait at 500 ms. [UI event polling](../../sunlight-ui/app.rs#L545) snapshots then sleeps on empty; a short timeout on the *call* can lose an already-popped input event. | Medium: verify notification delivery and reconcile app lifecycle, resize, close and snapshots before any change. Use pixel evidence plus damage, input and submission timings. |
| 8. Hardware/other | net_server 0.001%: initial blocking receive, 10 ms network loop after traffic; no NIC here. networkd 0.003% waits for timed discovery when needed, blocks otherwise. Timed <0.001% waits until sync due; no NTP peer in this fixture. Niced 0.006%, thermald 0.011% (about 1 Hz maintenance), powerd 0.003% and deviced 0% (receive/reply). Input and thermal servicing serve hardware needs; no basis to remove them. | Low priority in this topology. Re-evaluate when a NIC, sensors or audio capture are active. Honor necessary sampling and coalesce only redundant maintenance. |

KV, timezone, RNG, Wayland, UAC and clipboard show negligible settled shares;
clipboard parks with nothing to reclaim. Calendar and Reminders were not
resident in the primary census: their UI tick checks date/state when open,
and Vortex loads summary data on calendar popover work. This is not a
measurement of reminder delivery or durable KV replay.

## Secondary configurations

Each focused measurement uses the 23–38 s interval after readiness. One
run per row, so treat them as illustrations of normalization and observed
configuration, not a scaling curve. Larger guest percentages can fall while
the absolute execution demand rises. KVM8 and KVM12 admit TSC but select
periodic scheduling under the existing topology policy.

| Configuration | Stack backing | Clock event | Guest capacity % | Guest equivalent CPUs | Host KVM % of guest CPU count | All QEMU % of host |
|---|---|---|---:|---:|---:|---:|
| PC KVM1 | eager | one-shot | 7.469 | 0.075 | 7.187 | 0.545 |
| PC KVM4 | eager | one-shot | 4.209 | 0.168 | 3.785 | 1.060 |
| PC KVM8 | eager | periodic | 2.476 | 0.198 | 2.681 | 1.472 |
| PC KVM12 | eager | periodic | 1.418 | 0.170 | 1.785 | 1.470 |
| PC KVM2 override | eager | periodic | 5.246 | 0.105 | 5.671 | 0.815 |
| Q35 OVMF KVM2 | eager | one-shot | 4.781 | 0.096 | 4.820 | 0.682 |
| PC KVM2 retained demand image | demand | one-shot | 5.304 | 0.106 | 5.828 | 0.835 |

The demand-backed sample used the retained opt-in Memory-02 release
artifact and does not enter the eager cohort. The corresponding ordinary
fallback and instrumented captures remain separate. In `diag2`, 202.01 s
of contained serial windows recorded **19.94 wallpaper-worker ops/s**
and **0.97 UI ops/s**, with **899.55 ms** of whole VFS CPU (0.223%).
Over the diagnostic wake observation, Account expired its receive about
48.6 times/s, sessiond 19.5, Mezzo 19.6, and Display received about 10.3
wakes/s. This instrumented periodic run does not establish one-shot or
production CPU cost.

## Desktop observer

Out-of-band sampling continues in all states. Twelve-second windows in
`obs2` have screen evidence; `clock1` supplies independent clock controls.
The `obsclean` TSC replay supplies eight-second controls with a verified
Tasks Monitor close. Values are raw guest/host KVM %, so they include
incidental activity. The guest/host disagreements rule out subtracting
a single A value from every row to claim causal overhead.

| State | Guest / host KVM % | What can be concluded |
|---|---:|---|
| A. No Tasks Monitor | 10.87 / 10.93 | `obsclean`; audiod contributed 3.65% of guest capacity in this window. |
| B. Tasks Monitor visible | 9.55 / 8.17 | `obs2`: Tasks charged 0.75%; Display 1.96%. `obsclean`: 14.47 / 12.30. |
| C. Behind Files | 9.84 / 8.50 | Partially covered: monitor charged 0.78%; Files is a confounder. |
| D. Minimized | 9.89 / 7.97 | Hidden in screenshot, process present, charged 0.75%; Display dropped to 0.42%. |
| E. Tasks Monitor closed | 8.82 / 9.82 | `obsclean`: PID 41 reaped and absent during measurement. `obs2` close attempt remained inconclusive. |
| F. Static Terminal at prompt | 80.61 / 98.58 | PTY/shell dominated. The other three primary samples independently show this; the Terminal UI process alone does not account for it. |
| G. Static Files | 11.26 / 11.13 | `obsclean`: Files visible, Tasks reaped. No causal delta against a fluctuating baseline. |
| H. Files plus Terminal | 77.36 / 96.48 | Static display contents do not imply an inactive PTY; shell workload dominates. |
| I. Frozen clock probe | 76.07 / 87.24 | Local fixture snapshots one time value and retains native painting. Terminal behind it; no paired incremental estimate. |
| J. Native 1 Hz clock | 9.30 / 5.98 | Separate TSC/one-shot boot; no Terminal or Tasks. Display 0.62% vs 0.23% in its pre-clock desktop sample. |

`clock1` recorded normal native clock close, process cleanup and a bare
desktop again: **7.71%** guest and **5.15%** host-vCPU, compared with 6.82%
and 5.41% before launch. Audio bursts and guest/host skew prevent a tight
return-to-baseline claim; the app itself settled. `obs2` eventually reaped
both terminals, Files and Clock but still carried the hidden Tasks process.
Neither opacity nor closed state is inferred from a missing image alone.

## Audio baseline

Intel HDA, virtual 48 kHz stereo, three deterministic 105 s sine fixtures
encoded with WAV/PCM, Vorbis and MP3. Used the stock Melody Mina. The WAV
backend captures output independently. This cohort fell back to the periodic
clock; Terminal and its active PTY remain behind Mina. It is a workload
baseline under that background load. It does not qualify low-pressure
playback or infer effect size from overall utilization.

| Audio state (`audio2`) | Guest % | audiod % | Display % | VFS % |
|---|---:|---:|---:|---:|
| No client | 7.40 | 1.34 | 0.23 | 0.23 |
| Mina open, stopped | 80.10 | 1.28 | 2.07 | 1.26 |
| WAV | 94.82 | 13.92 | 16.74 | 12.00 |
| Pause input | 80.98 | 2.36 | 2.85 | 2.07 |
| Resumed WAV, visualizer visible | 93.95 | 14.52 | 12.61 | 11.71 |
| WAV behind Files | 89.41 | 11.57 | 9.98 | 19.25 |
| Minimize attempted | 87.13 | 9.94 | 11.26 | 22.87 |
| Vorbis | 97.54 | 17.33 | 13.10 | 0.34 |
| MP3 | 96.96 | 12.81 | 17.29 | 0.31 |
| After Mina closed (MP3) | 81.32 | 2.77 | 3.93 | 0.44 |

Melody Mina leader and worker timings are separate task rows in the ledger;
sum by name/group to compare the application. The picture confirms a
visible visualizer and partial coverage, but still shows Mina in the
attempted minimize frame. The pause attempt suppresses progress records and
the counters restart after resume, but an explicit paused-state receipt is
missing. Ordinary serial stream samples show 1,024 frames per write and steady
playback of about 48,000 consumption frames/s; approximately **47
accepted PCM chunks/s** while streaming. This is not a count of total IPC
requests, retries, hardware descriptors or physical DMA interrupts. The
consumed-frame counter advances through the HDA progress path. During one
WAV span, starvation samples reached **10** cumulative underruns.
The independent backend retained **11,781,293** PCM frames; 96 whole-second
blocks had a peak above 500 on the signed 16-bit scale. Early termination
left the RIFF sizes unset, so the check validated the format and counted
payload frames directly. It does not time-align those blocks to UI states.
After Mina cleanup the stream workload ceased and audiod fell toward its
stopped range; Terminal was still active. No clean all-app return or
unchanged-visualizer toggle comparison is claimed. No buffering, codec or
playback change was made.

## Representative probes

The ordinary TSC replay `bench1` ran synchronous IPC to a read-only probe
child, absolute 10 ms sleeps on an anchored schedule, and warm 4 KiB reads
checked against the first read from a disposable FAT fixture. It used the
same production kernel as the primary, with Terminal/PTY active. Its
medians (maxima in parentheses) were **0.148 ms (0.871)** IPC, **0.069 ms
(3.936)** absolute overshoot and **1.024 ms (5.309)** cached read. Child
spawn through authenticated hello took **76.2 ms** once. The corresponding
coarse replay has 10 ms quantization, so its median zeros are not latency
results. Native Terminal displayed its first frame in 110 ms in p2b; that
launch stamp is not input-to-present timing. The first standalone
submission attempt ran the older clock probe instead: one native submit
returned in **2.241 ms** and close/SHM/endpoint checks passed, but the
probe exited 1 after its clock arm failed. The matching damage probe
completed and reaped on TSC/one-shot (`submit`): 322 full submissions
at a median **0.187 ms** (max 4.938 ms) and 322 damage submissions at
**0.161 ms** (max 2.426 ms). These are client call acknowledgements in
the same release and probe, with Terminal active. They do not verify
pixels, presentation latency or an idle correction. `bench2` reached playback EOF after all
**120 frames** of the 320×240, 24 fps short MJPEG AVI, on the periodic
fallback. Audio probe evidence is given above. Historical VFS benchmark
tails, audio fixture duration, Display diagnostics and load conditions
differ; no workload improvement or cleared failure is inferred.

## Readiness

| Milestone | Decision |
|---|---|
| SUNLIGHT-IDLE-04A | Ready to scope targeted, independently qualified service changes: Vortex rereads and deadlines, supervisory churn, and a focused Terminal/PTY diagnosis. No implementation in this audit. |
| SUNLIGHT-IDLE-05 | Withhold. Need sustained matched CPU runs with fewer timing/accounting discrepancies, app open/close and responsiveness controls, timer attribution and unchanged reliability gates. |
| SUNLIGHT-AUDIO-PERF-01 | Justified for a separate diagnostic milestone: recurring idle HDA servicing and substantial active audio/display cost; require a non-PTY control and verified coverage/minimized playback. |
| SUNLIGHT-SCHED-PERF-01 | Justified only for measurement. Roughly 1.1k switches/s and >450 idle transitions/s warrant attribution. Existing data cannot isolate scheduling CPU or justify changing policy. |

The four largest settled task shares sum to 2.715 points in p2b but perform
useful work. Eliminating only waste and reducing induced wakeups makes
sustained below 5% plausible. There is no measured path to below 3%;
ordinary responsive work and periodic infrastructure remain. Require
near-zero inactive activity, no continuous empty receive, no unchanged
composition, and measurable latency parity. No arbitrary sleeps or priority
adjustment are proposed.

All [IDLE-03C](sunlight-idle-03c.md) and
[STORAGE-PERSISTENCE-02](sunlight-storage-persistence-02.md) decisions stand:
delayed FAT-write settlement panic with DMA pinned, historical loaded native
media `Io(Failed)` before frame zero, SunFS primary withheld, protected state
and native directory barriers unresolved, general app/document persistence
withheld, and MemoryDB durable integration blocked. Continued FAT boot use
retains its existing limited qualification. Later clean play or idle
observations do not clear any of these findings. VFS production approval
remains withheld. No commit or push.
