# SUNLIGHT-MONITOR-01 — Sunlight System Monitor

**PARTIAL · 2026-12-24.** Native implementation in the existing application.
[Machine-readable qualification](sunlight-monitor-01-results.json) distinguishes
the original release, intermediate candidate and final release. No terminal
Top UI, service policy, filesystem, network driver or shutdown deadline changes.

## Entry points and controls

Vortex launcher/search and the application registry use **System Monitor**;
the window and About use **Sunlight System Monitor**. The executable remains
`sunlight-tasks`, identity `tasks`. Run, previous shortcuts and installation
paths are unchanged. Display owns decorations, close and minimize. Ctrl+Q
requests orderly close; Alt+F4 follows Display. Ctrl+W is not quit.

- Ctrl+1…7: Overview, Applications, Processes, Performance, Services, System,
  Settings. Tab, arrows and Enter navigate the rail. Ctrl+B collapses it.
- Ctrl+P freezes the displayed sample and history, not any other task.
  F5 refreshes while live. Ctrl+-/= steps through 500 ms, 1 s (default),
  2 s and 5 s. Ctrl+T changes the local palette. The menu exposes common actions.
- Left/right on Performance changes CPU, Memory and Network. Overview cards
  link to available graphs. The Disk tile is deliberately unavailable.
- Ctrl+F searches processes or units. Processes supports column sorting,
  resizing, visibility, horizontal movement, Ctrl+G grouping/tree, context
  actions, Enter for properties and confirmed Delete. F6 toggles the previous
  detailed Tasks view including legacy columns, thresholds and core diagnostics.
- Services has independent scrolling, status filtering, sortable headers,
  keyboard selection and collapsible Details/Dependencies. No mutation buttons.

## Architecture and audit

Previously the no_std TasksApp was a dense process table plus memory, cores,
per-task history and detail views. Its selection, sorting, filtering, lifecycle
and column model remain in `services/sunlight-tasks/src/main.rs`, including
the legacy `.sunlight-tasks.columns` path. The new Dashboard App wraps it;
`dashboard/mod.rs` owns validation, layout tokens and grouping,
`controls.rs` routes events, `pages.rs` and `tables.rs` paint the current
view. No new application, sampling thread, worker stack, daemon or runtime
heap pool. The normal release uses demand-backed native stacks.

The UI uses sunlight-ui Canvas, VecFont roles, rounded native primitives,
symbolic line icons and a single light/dark Ink palette. The build script
rasterizes native application assets with the existing host SVG tooling; a
fallback covers IDs without a bundled icon. The terminal sysfetch sunset
and CPUID brand are shared via `sunlight-libc/src/system_profile.rs`.
System shows the packaged workspace version and target architecture (not
an independent kernel version query), processor, uptime, tracked RAM,
compressed swap, screen mode, GPU count and session USER when supplied.
No new hardware probes. The initial window targets 1100×720 constrained by
screen space; below 930 px the 202/228 px rail becomes 54 px. Narrow layouts
stack Overview cards and reduce visible processor columns. Below 610×396
client pixels a resize message replaces the dashboard. No fractional scaling
or persistent absolute geometry claim.

KV key `account:<uid>:M` packs a version, page, interval, rail visibility and
width preset, tab, local theme, column mask, process sort/direction and grouping
into four bytes. Validate before restoring; retain defaults if unavailable.
Write changed state on orderly close only. Reopening within a session was
tested, not durable persistence across shutdown.

### Sampling and graphs

Top and Tasks use the same sunlight-telemetry reader, validity rules, process
aggregation and MemoryView. Monitor::from_reader allows the existing UI timer
to own cadence rather than applying a second fixed polling delay. One v6
snapshot supplies system, task, CPU, memory and network counters per update;
unit and interface metadata are bounded separate IPC reads, **not** atomic
with that snapshot. Polling twice per second cannot increase the kernel's
roughly 1 Hz publication rate. No extrapolation. Pause and Display's minimized
event flag (bit 26 in the existing poll reply) skip periodic acquisition;
resume marks a break and rebases CPU. Timed waits remain for lifecycle input.
No general occlusion signal; active updates may repaint the entire client.

File Operations' transfer-local progress renderer in
`sunlight-ui/transfer_view.rs` is unchanged. It is not physical I/O.
`sunlight-ui/graph.rs` provides reusable History and Plot: a fixed ring,
timestamp replacement, clock-reset handling, configurable grid and opacity,
fixed or adaptive vertical scale and overlaid series. The monitor uses 128
points for a 60-second window including all reported logical processors up
to the telemetry bound. Samples map by nanosecond age, not index; resizing
doesn't resample. Vertical spans retain extrema landing on the same pixel.
None breaks a line. Labels, rates and compact mode belong to the caller.
No per-graph surface or per-frame history allocation.

- **CPU:** per core = Δbusy_ns / Δelapsed_ns. Overall = sum of busy deltas /
  sum of measured elapsed deltas, not the sum of listed tasks. Task share =
  Δruntime / (Δsample_time × logical CPUs). Values use 0…10,000 basis points.
  First observations, zero elapsed, changed topology, identity changes and
  invalid counters must not charge lifetime runtime into a frame. The benchmark
  below deliberately uses one logical CPU as denominator instead.
- **Memory:** tracked capacity = managed PMM + measured retained boot;
  resident = tracked − free. This is not advertised installed DIMM capacity.
  The physical bar requires consistent flags, zero conservation delta and a
  checked sum. Private unique, shared unique, kernel, RAMFS (data plus measured
  metadata), Other and free must reconcile; otherwise only resident/free is
  shown. Other includes page tables, real owned cache, graphics/DMA, physical
  zram, remaining ledger allocations and measured pinned boot. Their detail
  rows are not additive. Swap logical size is not resident size. Process
  shared/mapped columns are mappings, not additional unique physical pages or
  a commitment estimate. Thread-group memory is not summed per thread.
- **Network:** kernel frame accounting (record_net_rx/tx) supplies cumulative
  system bytes. networkd LIST_INTERFACES supplies first non-loopback context
  (up to four entries, 20 ms per lookup/call). RX/TX = checked Δbytes × 10⁹ /
  Δsample_ns, shared adaptive scale. First sample, reset, missing link,
  disconnect or changed interface key cause gaps. Counters are global, not
  proof of per-adapter traffic. Same-configuration replacement/restart without
  a counter change is not distinguishable. No MAC, gateway or DNS inference.
- **Storage:** mounts, filesystem metadata and logical transfer progress do
  not establish physical throughput. A minimal read-only block-owner interface
  needs a stable device ID, generation, monotonic timestamp, cumulative bytes
  and operation counts by direction, plus validity. Keep mount/partition joins
  separate. No Disk tab, fabricated zeros or speculative driver changes.

### Identities and authorization

An exact canonical ID or registry executable basename match in the telemetry
app_id field selects a display name/icon. A process name fallback in the
publisher means this is diagnostic metadata, not proof of ownership. Group
matching registry IDs only; sum known CPU and private values, propagate
missing values. Unknowns stay in Processes. Row drill-down opens a process
search, not a privileged group action. Scheduler blocked does not mean hung.
No verified window-owner handle for switch/graceful close; priority, full
session enumeration, and a complete authorized autostart inventory are not
provided by this integration. No Users or Startup placeholders.

End Task requires a live selection and second confirmation for the same
PID and generation. The user wrapper excludes self, PID 0/1 and zero
generation. Kill bit 62 requests a full address-space generation comparison
under the scheduler lock against the supplied telemetry generation. A reused
PID with a different generation, including an unrepresentable wide generation,
cannot match. This is an extra condition, not the privileged manager signal
flag; normal sender/target checks still apply. No bare PID retry.

`inventory.rs` uses sunlightd lifecycle LIST → STATUS by unit name. Both
existing embedded monitor paths get ServiceInspect, not management authority.
The service name, state/readiness, startup class, PID, restart counter and
generation come from replies. Display names humanize IDs. Selection follows
unit name across sorting and updates. A failed refresh leaves the old table
marked stale. Only the Services page requests inventory: up to 64 rows, 35 ms
lookup, 80 ms status/list budget, 25 ms individual calls. Selected direct
DEPENDENCIES (Requires, Wants, After and availability/skipped flags) are
bounded to 32 entries with a separate lookup and 50 ms loop budget. No
recursive walk. These are bounded synchronous calls; a slow manager can
still delay input. No descriptions, reverse dependencies or authorized
bounded logs are supplied. Start/stop/restart require an authorized broker
with essential-unit policy, dependency ordering, generation checks and
operation completion/pending semantics. No mutation path or pending state
exists here. Never use process termination or direct exec as service controls.

## Qualification

PASS means the stated observation was made, not that every path in a page
was exercised. All local artifacts below are under `target/monitor01/`.
Each guest directory contains its QEMU command, serial trace and scanout
captures. Original release `pre` precedes the edits. `candidate` precedes
the final grouping/label adjustments; `final` includes those changes.
`qualified` adds the client press/release guard. `release` additionally fixes
the Display maximized input origin and is the latest build in this run.
Do not conflate those builds. The JSON records the hashes and actual matrix.

### Hosted and release

PASS: baseline Tasks 14 and telemetry 16. Current Tasks 20, telemetry 16,
UI 296 plus 5 doctests, IPC 197, sunshell 38, Display 128 = **700 passed**,
seven ignored, no failures in the feature-enabled suites. Standalone Display
without sunlight-ui/app failed to compile the existing damage publication
test (E0599). With the required feature enabled the suite passed. Logs:
baseline-host.log, host4.log, ipc-shell.log, display-host.log and
display-app.log. Coverage includes telemetry identity/rebase, CPU, thread-group
memory, ledger conservation, process selection and sorting, service reply
decoding and filtering, application grouping, rates, preferences, core grid,
history rollover, clipping, peaks, gaps and overlays. The kernel capability
unit test is not included. No claim of comprehensive kernel or UI automation.

```sh
cargo test -p sunlight-tasks -p sunlight-telemetry -p sunlight-ui --target x86_64-unknown-linux-gnu
cargo test -p sunlight-ipc -p sunshell --lib --target x86_64-unknown-linux-gnu
cargo test -p sunlight-display --features sunlight-ui/app --target x86_64-unknown-linux-gnu
./tools/build.sh --release target/monitor01/repro
python3 tools/sunlight_monitor_gate.py target/monitor01/repro.iso target/monitor01/repro-tour --bios --tour --measure --seconds 30
python3 tools/sunlight_monitor_gate.py target/monitor01/repro.iso target/monitor01/repro-cycles --bios --cycles 30 --measure --seconds 3
```

Use fresh output names. The gate boots an optical image with no developer
disk, through desktop_tty_ux_gate.Guest. Offline unless --network (restricted
user network). Use --baseline with the previous ISO, --menu --workload for
Start and Files, --resize or --minimize restore with the default Run geometry.
No injected UI data. QMP screendump PNGs are guest scanouts, not mockups.

### Matched costs

SeaBIOS, 4 KVM vCPUs, 2 GiB, 1280×800, offline, ordinary Alpha release,
1 s default. One 30 s window per row after settling, not a statistical
distribution. Host = QEMU process CPU ticks / host monotonic time on a
one-core scale, not monitor CPU. Guest = matched PID:generation runtime
delta / v6 sample time delta on one logical CPU. Files qualification helpers
read stable guest telemetry and PMM via QMP at boundaries; private and
tracked resident MiB are endpoint values. Capture/OCR is outside the interval.

| Run / page | Guest % | Host % | Private MiB | Desktop tracked MiB |
|---|---:|---:|---:|---:|
| bench-old / desktop | — | 28.40 | — | 322.742 |
| bench-old / original | 0.976 | 29.83 | 1.254 | 326.398 |
| bench-old / closed | — | 26.70 | — | 322.742 |
| bench-new / desktop | — | 27.23 | — | 322.895 |
| bench-new / Overview | 0.827 | 29.63 | 1.617 | 327.402 |
| Applications | 0.789 | 29.00 | 1.617 | 327.402 |
| Processes | 1.025 | 31.37 | 1.617 | 327.402 |
| CPU | 0.792 | 29.53 | 1.617 | 327.402 |
| Memory | 0.883 | 30.13 | 1.617 | 327.402 |
| Services | 0.887 | 31.77 | 1.617 | 327.402 |
| Paused | 0.213 | 28.07 | 1.617 | 327.402 |
| Closed | — | 27.80 | — | 322.895 |
| restore / minimized (separate run) | 0.200 | 27.40 | 1.617 | 327.402 |

PARTIAL: Processes exceeds the 1% goal. Private cost increased 93 pages
(0.363 MiB). Desktop open cost over its own idle baseline rose from 3.656
to 4.508 MiB. Runner to visible on screen was 80 ms vs 70 ms in these
traces; this is not evidence of a repeatable speedup. No separate timer,
redraw, IPC frequency, worker stack high-water or first-paint timing.

### Resource and shutdown evidence

PASS for 30/30 ordinary closes on **each** of old-cycles and final-cycles.
The latter visits Overview, Processes, Performance and Services on repeated
opens. Each gate waits for window detachment, exit, reap, resource cleanup
and instance removal, then samples after 2.1 s. All 30 checkpoints in each
run have 38 tasks and no monitor. All 30 cleanup records in each run report
321 (old) or 414 (new) frames, 10 page tables, zero swap and zero IPC entries
cleared. This is not an independent census of endpoints, timers or VFS refs.

**PARTIAL: no plateau.** Original 322.742 → 322.855 MiB; redesign 322.887 →
323.000 MiB. Both add exactly one 4 KiB page per subsequent launch/close,
29 pages (116 KiB) after 30. This shared trend does not isolate ownership
to the monitor, Run, logging or another service. Preserve settlement.jsonl;
investigate via per-owner frame deltas before declaring leak-free operation.

PASS KVM ACPI S5: closed (cycles, final-cycles), Overview (final-overview),
Performance (dual), Services (eight), minimized (min-s5), paused (paused-s5).
Successful combinations include 1 CPU/512 MiB/800×600, 2/1024/1024×768,
4/2048/1280×800, 8/2048/1366×768, 12/2048/1920×1080 SeaBIOS and Q35 OVMF
2/1024/1280×720 plus 12/2048/1920×1080. Not a full Cartesian matrix.
TCG 2 CPU SeaBIOS with monitor closed passed (final-closed-tcg). TCG with
the monitor open is BLOCKED: tcg/serial.log reports application_drain_refused
and desktop settlement unconfirmed. No deadline extensions or forced S5.

### Native visual review

| Capture relative to evidence root | Observation |
|---|---|
| bench-old/original.png | Original Tasks table |
| final-apps/start-menu.png | Search and launch from Start |
| final-tour/overview.png, final-tour/light.png | Dark and light dashboard |
| final-apps/applications-launch.png | Files group and native icons |
| final-tour/processes.png, final-tour/properties.png | Table and selected process |
| final-tour/cpu.png, final-bios12/cpu.png | Overall and logical graphs |
| final-tour/memory.png, final-tour/network.png | Memory split and RX/TX |
| final-tour/services.png, final-tour/selected.png | Unit inventory and details |
| final-apps/filtered-dependencies.png | Real After and Wants edges |
| final-tour/system.png, final-tour/settings.png | System and settings |
| final-tour/paused.png, final-tour/reopened.png | Freeze and restored 500 ms preference |
| final-small/overview.png, final-1024/cpu.png, dual/shutdown-performance.png | Compact and intermediate layouts |
| final-apps/before-launch.png, files-running.png, cpu-launch.png, overview-launch.png, after-launch.png (same directory) | Real Files open/close workload |

The supplied files show Services (1), Overview (2) and CPU (3). The native
result retains the gold rail, identity strip, two-column tiles, CPU grid and
lower service inspector. Differences: Display chrome and native font metrics,
the sysfetch pixel sunset, fewer tabs and rows, actual lifecycle labels instead
of mock states, no fabricated activity or disabled management toolbar. Warm-up
graphs are mostly blank by design. The Files workload exposed duplicate app
rows; the registry grouping correction is visible in final-apps. Only a
handful of real foreground apps were available, not all catalog entries.

### Retained failures and next gate

The initial pre-existing injected/debug ISO attempts (baseline, bios-original)
are not release benchmarks. Earlier i440fx OVMF (ovmf), 512 MiB OVMF (small)
and a later 12 CPU OVMF attempt (final-large) did not reach login; the
successful Q35 and SeaBIOS runs do not erase these failures. The first tour
had a denied manager lookup, corrected with ServiceInspect. Alt+Tab did not
restore the minimized app in restore; dock used a wrong coordinate; dock2
verified the actual dock restore. final-resize exposed a release activating
Pause on maximize. The correction pairs client presses and releases and
ends column drags on the toolkit's left-button Click event. That alone did
not resolve qualified-resize: Display subtracted only titlebar height and
omitted the integrated panel. EVENT_POLL now uses the painted content rect.
PASS: release-resize/maximized-cpu.png stays live, maximized-paused.png and
maximized-resumed.png show deliberate pointer toggles, then S5 on Performance.
The earlier CPU benchmarks and 30-cycle matrix predate this input fix.

NOT_RUN: independent simultaneous Top comparison, controlled sustained CPU,
allocation, copy, audio or local traffic workloads, injected disconnects and
counter resets in-guest, destructive PID reuse races, arbitrary edge dragging,
full preference durability, exhaustive input and service timeout testing.
Prioritize the shared page-retention investigation and TCG open shutdown;
then repeat longer costs on the exact shipping build and add block-owner
telemetry. Inspect-only service behavior is intentional.

## Rollback

F6 is a diagnostic view, not a binary rollback. To revert, rebuild the
previous release from the matching source revision (baseline 4c7e8e9c3)
in an isolated checkout, or boot the retained pre.iso for comparison.
Revert only monitor-related hunks, including Display, IPC, signal guard,
capability, shared UI/profile and launcher changes, as one matched image.
Do not run the new monitor against an older kernel that ignores the
generation flag. The old view ignores the new KV key. No service policy or
storage migration needs reversing.
