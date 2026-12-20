# SUNLIGHT-IDLE-04A — Wallpaper worker and background services

December 20, 2026. The wallpaper worker now reads one snapshot of
`/root/.config/sunlight/desktop.toml`, parses only changed bytes, and decodes
only when the effective wallpaper or target dimensions change. The native
diagnostic recorded **8.00 VFS completions/s**, down from **about 20/s** in
IDLE-04. Sustainable system-wide CPU below 5% is a separate qualification.
See the [results ledger](sunlight-idle-04a-results.json) and
`target/idle-04a/` for screenshots, boot commands, serial, raw telemetry,
build logs, and retained failures.

## Wallpaper configuration and presentation

The old worker called two loaders every 500 ms. Each opened the same file,
queried file size, read the contents, read EOF, and closed. One loader
parsed the desktop section and the other parsed icon overrides. Only after
both reads and parses did the worker compare effective values. For a short
unchanged config this was four opens, four file stat queries, eight reads,
four closes and four section parses per second. The image loader and desktop
invalidation were dormant in that unchanged case. Session startup also
loaded both sections on the UI thread before the worker read them again.

- The worker now owns the initial read. If its thread cannot start, the
  existing synchronous startup fallback reads the same snapshot and prepares
  the initial wallpaper. The desktop section still has its 1024-byte
  interpretation limit; icons still have 4096 bytes. The reader no longer
  needs an FSTAT to allocate a read buffer.
- Preferences writes through the existing temporary-file rename. After the
  rename succeeds, it sends a best effort call to `vortex.desktop-config`.
  The worker replies before reading. The message carries no pixels, path,
  or write authority. It can only advance the read deadline; a burst is
  coalesced to at most one filesystem scan per 50 ms.
- The worker parks in the existing absolute IPC receive primitive between
  scans. The timeout retains the previous 500 ms observation cadence for
  direct edits, same-size in-place writes, atomic replacements, and lost
  hints. No file or VFS generation is documented that can detect all these
  writes. The existing notification wait/send stubs are not a working event
  transport. Session lifecycle and Display events cannot observe a file
  edit. A stat-only cache could miss edits, so the compatibility read retains
  an exact byte comparison. Endpoint loss does not discard the timed scan.
- An icon-only change publishes icons without decoding or swapping the image.
  An identical read and a text-only no-op publish nothing. A changed image
  uses the existing one-result mailbox, cover scaling and retired mapping
  reuse. The UI owns adoption and the draw; the worker owns expensive
  preparation and retirement. Missing or corrupt selections resolve to the
  existing solid background. An allocation failure keeps the displayed image
  and waits for an effective wallpaper/size change as before.
- On session replacement, the new worker starts from a fresh snapshot and
  the session's native endpoint lifetime bounds the hint registration.
  Size signals still come from the UI's canvas. This milestone does not
  watch image contents independently at an unchanged selected path; the old
  worker also keyed the image by selection and target dimensions.

In `diag-final`, 30.001 s of fully contained VFS reports captured 60 opens,
120 reads, 60 closes and zero worker FSTATs. There was one initial parse and
decode for the whole boot and no repeated parse, decode or mailbox-driven
wallpaper invalidation after that. These are VFS completions; they do not
count physical I/O or separate induced VFS runtime. The periodic diagnostic
clock is outside the ordinary one-shot CPU cohort.

## Supervision

| Owner | Required work and wait | Finding and decision |
|---|---|---|
| sunlightd | Starts enabled units after dependency registration; observes managed exits and reaps when waitable; applies restart policy; reconciles on-demand generation, waiters, dependencies, and idle deadlines. IPC wakes immediately. The receive timeout remains the earliest known idle timer capped at 50 ms; exits from all spawn paths and dependency readiness do not have a complete subscription. Startup and feature-specific gates still run in their original order. | Removed the extra empty `IpcReply` before each receive. The original wrapper submitted it after the real reply was already committed or when there was no current target. Also skip a second lookup of the same exact dependency in `After` after satisfying `Requires`. Neither change removes an exit scan, deadline, reply, or reaping obligation. |
| init | Owns boot service starts and the nameserver. Services can register and resolve while boot is still draining requests. In the main loop, the VFS stat qualification settles once ready; the manager grant is checked on a 100 ms monotonic schedule alongside incoming nameserver traffic. Its monitor distinguishes registration, exiting, exact reap, bounded restart and exhaustion. Kernel reap identity and registry capability liveness both matter. | No independently safe change to the active maintenance schedule. The low receive-expiration count under traffic does not show an excessive timeout poll. An indefinite receive could strand the manager monitor while the registry is quiet. |

The baseline diagnosis ranked audiod, sunlightd, init, and tty_server above
the wallpaper worker. The final periodic diagnostic sees about 136
sunlightd wake records/s, of which 19.4 are legacy receive expirations,
and 116.5 init wakes/s with 0.17 expirations/s. A wake counter also includes
IPC handoffs and calls made by the service; it is not a count of useful work
completed. In particular, a no-target reply syscall is saved work even if
it rarely triggers a wake. There is no direct count of useful startup probes,
exits or recovered units per wake in this trace. The diagnostic does not
establish a reduction in sunlightd or init wake frequency.

The source still shows that the UI's five-minute locale refresh can recheck
as seconds change within the boundary minute. No additional UI change was
made: the IDLE-04 VFS trace does not contain pathnames for those UI requests.
Audio device work, PTY and shell load, dispatch, and storage persistence
remain independent work. No clock, scheduler, kernel, compositor, priority,
permissions, memory policy, or storage changes belong to this patch.

## Qualification limits

Ordinary release runs use the retained IDLE-04 baseline image and a current
release candidate, both PC BIOS KVM2 with VirtIO 2D, 1280×800, 2048 MiB,
eager main stacks and embedded resources. The installed memory profile and
resource *mode* match; the build contains concurrent repository changes,
including accounting and packaged tools. The exact artifacts and ABI readings
are in the ledger. This is not an isolated build-to-build CPU causal estimate.
The diagnostic VFS count is much more direct because the worker performs the
same known file operation sequence. Instrumentation runs are kept separate.

The collector compares sequence-checked guest telemetry and host KVM
thread scheduled time. The timer counter is the scheduler callback count,
not a physical interrupt counter. Per-service execution includes work charged
in syscalls; guest busy and host vCPU utilization can diverge. The ledger retains
the individual 30 s bins and overlapping 60/180 s windows, ranked processes,
idle residency and raw counts. Failed clock admissions preserve ordinary
periodic fallback and contribute no primary result.

The standalone variants apply the same preserved concurrent source patch
to an isolated archive of HEAD. Their first build lacked two prebuilt
embedded fixtures. The next images panicked before userspace; the archive
under `target/` inherited the repository Cargo configuration and passed
the linker script twice, leaving the image end reference at the start.
The corrected build supplies the ordinary rustflags once. The failed
build and boot receipts remain in the evidence directory.

IDLE-03C's loaded playback I/O failure, shared delayed-write panic, and
protected-state persistence classification remain open and independent.
Normal S5 on a disposable clean fixture does not clear those findings.

## Changes and evidence

| File | Change |
|---|---|
| `sunlight-wallpaper/src/lib.rs` | Share the existing desktop-section limit and hint protocol. |
| `services/sunlight-control-panel/src/main.rs` | Send the hint after a successful Preferences save. |
| `services/sunlight-vortex-shell/src/{main.rs,wallpaper_worker.rs}` | One reader, raw snapshot cache, bounded IPC wait, independent image and icon publication. |
| `services/sunlightd/src/main.rs` | Remove redundant reply and duplicate dependency lookup. |

Ordinary and diagnostic releases built. The wallpaper, IPC and service
libraries, Preferences, sessiond, and Display test results are recorded in
the ledger. Vortex's existing sidebar assertion failed in the full desktop
suite; the other 68 Vortex tests passed. The unfiltered SDK test attempt
stalled in the secret-store tests; 127 passed with that module filtered.

<!-- REPORT:BEGIN -->

## Matched primary captures

IDLE-04's original three settled samples were **4.30–5.46%** with a
**4.79%** median. Those measurements remain unchanged. A1/A2b/A3 below
are fresh boots of the retained ordinary image for this comparison.

Guest CPU is shown as percent of two vCPUs. The last column is host KVM
scheduled time over the same 180–240 s window, normalized to two vCPUs.
Each baseline/candidate pair reused its CPU affinity: A1/F1 on 5,7,9,
A2b/F2 on 0,2 and A3/F3 on 1,3. A2 and the prefinal D1 failed one-shot
admission and remain separate. Prefinal D2/D3 used an earlier clock API
in the worker and are excluded from the final cohort.

| Boot | Ready→30 s | 30–60 s | 120–180 s | 180–240 s | 60–240 s | KVM 180–240 s |
|---|---:|---:|---:|---:|---:|---:|
| A1 | 9.83 | 9.15 | 8.44 | 6.72 | 7.77 | 7.59 |
| A2b | 4.95 | 4.36 | 8.21 | 4.04 | 5.84 | 4.41 |
| A3 | 6.06 | 5.99 | 4.71 | 5.66 | 5.09 | 6.13 |
| F1 | 8.19 | 5.34 | 4.39 | 4.25 | 5.85 | 4.81 |
| F2 | 5.99 | 3.80 | 5.17 | 5.25 | 4.99 | 5.67 |
| F3 | 5.44 | 6.19 | 5.02 | 5.92 | 5.42 | 6.43 |

The final-window median was **5.66% → 5.25%** guest and **6.13% → 5.67%**
host KVM. Two of three matched final windows rose; neither median supports a
system-wide causal claim. F1 at 60–360 s measured **5.593% guest and 5.572%
host** over 300.25 guest seconds. Its ten 30 s guest windows were **12.91,
4.84, 4.44, 4.33, 4.25, 4.25, 4.54, 4.66, 4.58 and 7.06%**. The sustained
average was 7.59% on A1, with different short spikes. Keep the full span:
eight below-target intervals do not qualify the two above-target intervals
or the average. F1 core idle was 93.97/94.85%; there were about 1,057
context switches/s and 199 aggregate scheduler timer callbacks/s.

| Task, 180–240 s | A median (min–max) guest % | D median (min–max) guest % |
|---|---:|---:|
| Vortex (UI and wallpaper) | 0.323 (0.258–0.386) | 0.309 (0.255–0.311) |
| VFS | 0.184 (0.132–0.274) | 0.094 (0.080–0.140) |
| sunlightd | 0.874 (0.596–0.999) | 0.790 (0.631–0.887) |
| init | 0.804 (0.538–0.906) | 0.736 (0.585–0.832) |
| Display | 0.178 (0.156–0.205) | 0.182 (0.175–0.208) |
| MemoryDB | 0.000 | 0.000 |
| audiod | 0.841 (0.602–1.068) | 0.802 (0.673–0.910) |
| tty_server | 0.741 (0.519–0.847) | 0.708 (0.535–0.790) |

The bounded attribution run used one boot per variant, all on CPUs
5,7,9 with TSC and LAPIC one-shot. This is the same 23–38 s window after
first wallpaper decode in each boot. All values are percent of two-vCPU
capacity. It is an early comparison and should not be pooled with settled
samples.

| Variant | Guest | Host KVM | Vortex | VFS | sunlightd | init | Display | MemoryDB | audiod |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| A: retained IDLE-04 | 7.19 | 8.41 | 0.43 | 0.32 | 1.04 | 0.96 | 0.21 | 0.00 | 1.15 |
| B: wallpaper only | 5.80 | 6.60 | 0.31 | 0.10 | 0.87 | 0.79 | 0.19 | 0.00 | 0.98 |
| C: sunlightd only | 5.24 | 6.32 | 0.32 | 0.19 | 0.77 | 0.74 | 0.18 | 0.00 | 0.83 |
| D: combined | 7.10 | 8.35 | 0.35 | 0.12 | 1.05 | 0.96 | 0.24 | 0.00 | 1.21 |

VFS charged time was lowest in the variants with the wallpaper correction.
The short-window sunlightd result and whole-guest results vary with boot
and do not justify adding the apparent individual savings. The direct
file operation counts below provide stronger attribution.

The separate periodic diagnostic replay counted *exactly* 600 baseline
completions in about 30 seconds: 120 each OPEN/FSTAT/CLOSE and 240 READ.
The candidate removes 360 (60%). Worker wake counters fell **18.0 → 8.0/s**;
these count handoffs as well as timed waits. Legacy receive expiries do not
count absolute receive expiries. Whole VFS charged time was 136 → 52 ms in
the contained windows; this is not a measurement of the CPU caused by the
wallpaper path alone. Manager wakes were 136.2 → 136.0/s; init was
112.1 → 116.5/s. Aggregate enqueue/dequeue were about 243/s in both,
and deadline expiry was 312.3 → 311.1/s. These results preserve VFS blocking
and MemoryDB parking; audiod, sunlightd, init and tty_server remain the
major settled consumers.

## Native functional and platform evidence

- `ui3` confirms Preferences applies Wallpaper 1, Wallpaper 2, Wallpaper 2
  again, and Wallpaper 1. Three changed selections decoded once each; the
  repeated selection decoded zero times and the exposed region was unchanged.
  Returning to Wallpaper 1 matched its earlier exposed pixels and the
  background remained after Preferences reaped. The three host QMP input
  to visible screenshot observations were **616, 1,067 and 916 ms**;
  these include click dwell, decode, QMP sampling and host scheduling.
  `ui1` missed the Apply button and `ui2` matched a partial serial write.
  The later `ui3` drag assertion also failed; the wallpaper receipts
  precede that assertion.
- `external-final` uses native VFS writes, both rename and same-size
  overwrite, with no Preferences hint. The first observation after the
  commit receipt was **844–1,343 ms** for valid image updates and **128 ms**
  for missing-file fallback. Invalid bytes reached the same fallback.
  Icon-only edits and their removal did not re-decode; the diagnostic
  recorded eight snapshot parses, six load attempts, and four decodes
  including startup. Retained screenshots compare an exposed region;
  they do not certify every desktop pixel under every window placement.
- `restart2` logged normal logout and recreated the shell. The exposed
  background matched after relogin. Its Start Menu coordinates landed on
  Files rather than requesting shutdown. The separate `power` run launched
  the existing native S5 probe through Terminal, observed VFS settlement,
  and exited QEMU with status 0. No shutdown credit from a QMP quit.
- Three Files runs recorded **212–373 ms** from host launch submission
  to the visible receipt after **75 s** idle (130–140 ms in the guest's
  launch trace). `apps-final` exercised the launcher, Desktop navigation,
  drag, minimize, Dock restore, and normal close and reap. Earlier pixel
  comparisons included the cursor. The final Files run passed the exposed
  background comparison, then failed to match Calculator's trace name;
  `calculator` separately verified its first visible frame (90 ms in the
  guest's launch trace), close, and return to the desktop. These observations
  do not establish first-input tail parity against baseline.
- F1 retained 587,780 KiB system used at 60 and 360 s with zero ZRAM
  backing. In `cycles`, seven changed selections decoded once each
  and one re-selection decoded zero times. The visible observations
  took **659–1,381 ms**. Vortex mapped pages grew from 8,551 to 9,551
  for the first change, consistent with one 1280×800 RGBA buffer, and
  stayed at 9,551 through the remaining changes and Preferences close.
  System used memory rose 28 KiB between the first and last changed
  samples. Mapped pages are not private physical residency; the sample
  does not establish zero global growth or behavior under pressure.

KVM1, KVM4, periodic override, and Q35/OVMF KVM2 all reached the desktop at
1280×800 and captured a 23–38 s window. Guest/host KVM percentages were
13.39/13.84, 6.32/7.30, 9.34/9.95, and 6.20/6.84 respectively. KVM1 and
KVM4 fell back to periodic because TSC was not admitted on those boots.
The override and fallback are separate from the TSC/one-shot Q35 sample.
These focused checks do not imply platform-wide readiness.

## Decisions

1. **Wallpaper correctness:** Pass for the native selection, external edits,
   fallback, restart, and ordinary shutdown cases exercised. Full screen
   restoration, prolonged edit-churn memory, and endpoint failure injection
   remain outside the verified evidence.
2. **Background service correctness:** The reply and lookup changes have
   source, build, hosted lifecycle and native ordinary control evidence:
   `service-native` ran status and two consecutive managed restarts of niced.
   The prior children reaped, with runtime PIDs 17 → 45 → 48, and the guest
   entered ACPI S5. Supervisor fault and automatic recovery were not rerun.
   Init is unchanged.
3. **Sustained CPU:** Withhold both the below-5% objective and the below-3%
   stretch target.
4. **SUNLIGHT-IDLE-04B:** Ready for scoped useful-work attribution, especially
   manager dependency/liveness traffic and its nameserver callers. Preserve
   reaping deadlines and qualify recovery before changing them.
5. **SUNLIGHT-AUDIO-PERF-01:** Ready for separate diagnostic work on HDA idle
   eligibility, setup/capture leases, underflow and first playback latency.
6. **SUNLIGHT-SCHED-PERF-01:** Ready for measurement only. Reconcile
   guest/host run time, dispatch and timer callback gaps; do not infer lost
   IRQs from the callback fields.
7. **SUNLIGHT-IDLE-05:** Withhold. Sustained CPU and remaining qualification
   gates are open.

<!-- REPORT:END -->
