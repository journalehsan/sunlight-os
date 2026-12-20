# SUNLIGHT-TOP-01 — Native system monitor audit

The primary performance defect is in **SunShell's foreground PTY relay**.
The monitor blocks on native input readiness between refreshes, yet the
shell repeatedly checks its stdout, sends a PTY input request, checks child
exit, and yields when none progressed. The matching idle prompt parks on a
deferred PTY input reply. The change of shell state explains why a terminal
can be inexpensive at the prompt and expensive with a sleeping foreground
application. Reducing screen output is useful, but does not close this
performance defect. The native Ratatui prototype reproduced the load with
an unchanged screen.

The other correctness issue is independent: the existing Top `MEM` column
and its memory sort use **mapped user virtual bytes**. The graphical Tasks
Monitor uses private resident physical bytes for its **Private** column
and shows separate **Shared** and **Mapped** columns. Neither a mapped
total nor a sum of shared rows is a unique physical total.

This is an audit and isolated prototype. No production application, kernel,
scheduler, timer, service behavior, or process permission was changed.
The machine-readable [results](sunlight-top-01-results.json) retain every
attempt, stable endpoint samples, individual named task deltas and omissions.
Screenshots, run scripts and prototype source are under `target/top-01/`.

## Measurement and provenance

The ordinary release control ISO/ELF comes from the retained no-trace
SUNLIGHT-SCHED-PERF-01 build. The audit checks the ELF build ID against
the running kernel and the control's frozen Top, shared reader, Tasks,
Terminal, TTY, PTY and VFS sources against the checkout at measurement
setup. Later concurrent IPC, Display, Terminal and Tasks edits were
preserved and are outside the booted artifact. The ordinary
control has eager stacks and embedded resources, damage-only composition,
event-driven VFS, and the corrected parked MemoryDB failure path; persistent
MemoryDB startup is not exercised. Each boot uses PC BIOS, KVM2, 2 GiB,
VirtIO GPU 2D, 1280×800, the production automatic clock policy, disabled
networking and fresh snapshot-mode copies of the same disks. Exact masks,
boot receipts and file hashes are in the raw run records. TSC/one-shot
admission is checked separately from GUI success; automatic periodic
fallbacks do not silently enter the matched one-shot cohort. Host overlap,
where recorded, and differing masks limit small-effect inference. There
was no foreground network, disk benchmark, or intentional background load.

Each window takes one QMP scanout before its opening endpoint, then two
sequence-verified ABI6 snapshots via QMP and two host schedstat brackets.
There is no guest sampling process and neither monitor is the observer.
Guest percentages divide the residency delta by the summed online-core
elapsed delta. Per-task percentages use the same denominator and match
`(PID, generation)` at both endpoints; short-lived and out-of-census
tasks cannot be attributed there. Host vCPU percentages divide KVM thread
runtime by host elapsed time times two. Host and guest clocks and accounting
charge different work. The residual between named task deltas and guest
busy is intentionally unattributed. Kernel service time can be charged
in task context. Idle exits, context switches and timer callbacks are
recorded separately from wakeups. The no-trace image does not publish
scheduler/IPC wake counts; zero in those raw slots means disabled.

Five independent 10-second one-shot comparisons reproduce the effect.
CPU is percent of the two-vCPU machine; these are paired same-boot
endpoint deltas. `gui-2` qualified the A–C windows before an unrelated
later Terminal relaunch automation failure.

| Boot | A guest / host | B guest / host | C guest / host | C − B guest pp | H guest / host | I guest / host |
|---|---:|---:|---:|---:|---:|---:|
| `top-a` | 6.36 / 6.98 | 4.79 / 5.77 | 78.69 / 99.28 | +73.90 | 6.75 / 7.66 | 4.99 / 5.83 |
| `top-f` | 6.02 / 6.86 | 11.28 / 12.78 | 78.31 / 99.43 | +67.03 | 10.07 / 10.99 | 5.89 / 6.93 |
| `gui-2` | 4.09 / 4.83 | 6.95 / 7.54 | 77.93 / 97.87 | +70.98 | 5.14 / 5.96 | 3.95 / 4.76 |
| `gui-3` | 4.68 / 5.22 | 6.83 / 7.55 | 78.24 / 98.63 | +71.42 | 7.23 / 7.95 | 4.86 / 5.54 |
| `gui-cover-1` | 4.15 / 4.75 | 5.47 / 6.04 | 78.29 / 99.18 | +72.82 | 5.03 / 5.78 | 3.22 / 3.79 |

| Named task | B, idle Terminal range | C, Top running range |
|---|---:|---:|
| Top | Absent | 0.0075–0.0106% |
| Terminal | 0.50–1.14% | 0.61–0.89% |
| SunShell (`sshl129`) | 0.00% | 32.48–33.12% |
| `pty_server` | 0.22–0.48% | 31.34–32.27% |
| `tty_server` | 0.46–1.00% | 0.43–0.71% |
| `sunlight-display` | 0.63–1.55% | 0.72–0.98% |
| VFS | 0.06–0.17% | 0.09–0.11% |

SunShell and PTY together account for 63.82–65.35 percentage points
of machine capacity while Top is running. The guest's total effect
was 67.03–73.90 points; small positive or negative B→C differences
elsewhere cannot rank the minor components consistently. Host saturation
near 100% is separate evidence, not a reason to force the guest sum to
100%. Post-quit CPU returned to idle-Terminal ranges. After Terminal
close the shell and window processes were reaped, with the desktop back
near its own baseline. Across the isolated graphical Tasks windows,
**3.78–5.18% guest, 4.44–6.35% host, 0.25–0.34% for Tasks**.
Those graphical results are close to settled ambient CPU;
no small incremental estimate is claimed from them.

The `gui-cover-1` sequence exercised all nine states with 10-second
windows:

| State | Guest % | Host vCPU % | Shell % | PTY service % | Window check |
|---|---:|---:|---:|---:|---|
| D: graphical Tasks alone | 5.11 | 5.37 | Absent | 0.00 | No Terminal process in the endpoints. |
| E: both, Top in front | 78.56 | 99.41 | 33.02 | 32.09 | Both windows and process identities visible. |
| F: Top fully covered | 78.54 | 99.15 | 32.91 | 31.93 | Tasks maximized over Terminal. |
| G: Terminal minimized | 78.18 | 98.80 | 32.94 | 32.03 | Terminal minimized via its titlebar; subsequent activation restores the same child. |

The `gui-3` sequence reproduced high load in E/G. Its F used partial
coverage, and its E host/guest divergence and Display CPU were appreciable.
Separate screenshots and the same PID/generation through E–G establish
that the process continued running behind the GUI. H and I were taken
before the second Terminal launch, so Tasks did not contaminate the
post-close baseline.

The source-identical renderer with bounded counters built as a separate
native executable (`legacy-wire`). Over one launch through normal exit
it attempted 13 scheduled acquisitions, accepted 9, and drew 15 times
(initial draw and sort key included). It emitted **59,047 bytes using
31 write syscalls** including enter/exit; excluding those control
writes, about **3,935 bytes per render** and 29 writes for 15 renders.
There were 13 input timeouts and 2 readiness-driven reads, no allocation
or free calls, and no repeated whole-screen erase. This counts the
child's actual output and sampling attempts; it excludes the shell's
OSC bytes and PTY server protocol traffic. There is no measurement of
exact terminal cell deltas in this old renderer.

Exact PTY broker read/write rates, wakeups, Terminal repaint counts,
Display commit/composition counts and per-window pixel damage rates
are not present in the ordinary artifact. The ledger retains real
context-switch and idle-exit rates and marks the missing counters null.
An app stdout system call, a PTY request, a Terminal repaint and a
Display composition cannot be treated as one event. Counting each stage
requires a separate bounded observer at those boundaries. These gaps
limit minor-component attribution, not the matched foreground relay
diagnosis.

The retained [IDLE-04](sunlight-idle-04.md) report distinguishes guest and
host CPU and other ambient work. [IDLE-04B](sunlight-idle-04b.md) qualified
the idle prompt fix and explicitly left foreground relay polling in place.
No SUNLIGHT-IDLE-04C report was found in this checkout; MEMORY-04C is a
different milestone. [MEMORY-03](sunlight-memory-03.md) separates heap
capacity, live request size and resident memory. [MEMORY-04](sunlight-memory-04.md)
separates tracked ownership and installed memory; [MEMORY-05A](sunlight-memory-05a.md)
establishes measured boot-resource backing outside the allocator and the
correct conservation equation. [SCHED-PERF-01](sunlight-sched-perf-01.md)
establishes the clock/dispatch controls and the bounds on short latency
claims. None of those historical observations are substituted for new
TOP-01 readings.

## Complete application path

1. SunShell starts `/bin/top` or `/usr/bin/top` as a native foreground
   child on the existing controlling TTY. Top maps the global telemetry
   page once, reads winsize, enters the alternate screen, hides the cursor,
   and paints immediately. `Telemetry::init` validates the mapping but
   leaves a default snapshot; the initial paint does not by itself prove a
   useful sample was accepted. The one-time powerd name lookup and status
   call are synchronous inside header rendering; they are not per-refresh
   calls. PWR can stay unknown after a first failure.
2. Keyboard input runs through the keyboard/TTY broker, Display focus, Terminal
   raw app mode, PTY master write, the shell's slave read and then the child's
   kernel TTY stdin ring. Top uses [native_poll](../../ipc/src/lib.rs#L6193)
   with a finite relative timeout computed from its monotonic refresh target.
   [The kernel](../../kernel/src/arch/x86_64/syscall.rs#L9489) tests readiness
   and registers the waiter under its scheduler lock. Top reads one byte
   after readiness, with no `O_NONBLOCK` loop or continuous yield. A readable
   zero-byte read currently returns `None`; a stronger backend must distinguish
   EOF, terminal cancellation and empty input. Top treats a leading ESC as
   quit, so native arrow escape sequences are not safe navigation there.
   Under the historical [refresh liveness note](../terminal/top-refresh-liveness.md)
   the empty raw read used to block before the refresh check; that is not
   the loop executed here.
3. At one-second targets it queries winsize and calls `Telemetry::poll`.
   The kernel publishes independently; Top does not ask the kernel to
   enumerate per refresh. The bounded sequence reader copies fixed fields,
   at most 64 raw task slots, and core/accounting counters; it removes
   finished rows, computes deltas, aggregates thread groups and reuses
   fixed-size arrays. It can reject a stable publication less than a
   second after the prior accepted publication. Top redraws regardless;
   an accepted data update and a repaint are distinct. Each recognized key
   reuses the current snapshot and may repaint without acquiring telemetry.
4. The view insertsorts all visible candidates using a stack index array
   (up to 64 slots, worst case quadratic), formats only the visible rows
   with integer/byte scratch arrays, and appends CUP, SGR and end-of-line
   erase codes into a stack buffer of 16 KiB. The buffer can flush early
   if full. It repaints the header, full visible table, spare rows and
   footer every time, including stale frames. It does **not** issue a full
   screen erase on each refresh; the cost is rewriting/erasing across the
   view. Each `write` syscall is at most 4 KiB and retries the unwritten
   suffix; the canvas flush is not a guarantee of one syscall or paint.
   The normal path has fixed arrays and no intentional per-frame heap
   allocations. It installs a 256 KiB BSS bump heap with a no-op free;
   mapping/backing and actual allocator use are separate questions.
5. [The foreground relay](../../sunshell/src/main.rs#L3782) polls
   `tty_stdout_pull`, synchronous `READ_SLAVE`, and `try_waitpid`;
   on no progress it calls `process_yield` and repeats. `READ_SLAVE`
   traverses authenticated PTY service dispatch even when empty. Shell
   output uses bulk PTY writes where possible, with bounded backpressure
   handling. The idle-prompt branch instead calls `WAIT_SLAVE_READABLE`,
   where [pty_server](../../services/pty_server/src/main.rs#L856) can defer
   the reply. Replacing the foreground wait with that one source alone
   would strand child stdout and child exit; keeping a periodic empty
   relay would leave an avoidable floor. No current production relay
   behavior is changed here.
6. [Terminal](../../services/sunlight-terminal/src/main.rs#L1128) drains
   PTY master output with bounded per-turn work, removes shell OSC state
   messages, parses the VT stream and updates its grid. Grid-cell caching
   bounds painting, but streams which touch many cells can still incur
   parsing, grid work, painting, UI commits and composition. UI tick/input
   wakes and Display commits are distinct. Covering/minimizing a window
   cannot be assumed to park the foreground child or shell relay.
7. Normal exit sends cursor-show and alternate-screen-leave then exits.
   The shell drains final output, restores foreground scope, emits app-done
   and republishes the prompt. The audit distinguishes child reaping,
   shell prompt recovery, Terminal close, and whole-guest shutdown.

## Telemetry agreement

Both programs already use [sunlight-telemetry](../../sunlight-telemetry/src/lib.rs).
The shared reader accepts versions 3–6. At the same pair of publications
they use the same CPU arithmetic; their independently selected publications
need not show the same instantaneous value. Both default to one second;
Tasks accepts 1–60 seconds and pause/manual refresh, gates refresh on new
data, and exposes a degraded state. Top has a fixed cadence and keeps the
old snapshot and full render when a poll rejects an update.

| Metric | Top | Tasks Monitor and audit interpretation |
|---|---|---|
| Total CPU / idle | Shared aggregate busy and complement; two decimal places. Bar takes integer percent. | Same values; drops trailing fractional digits and uses `<0.1%` for positive sub-tenth values. ABI ≥4 uses Σ busy / Σ elapsed; older fallback sums visible task deltas / capacity, with limited coverage. First sample is a baseline and should render N/A. |
| Per-core CPU | Count only. | Per-logical-core busy/elapsed, current task, timer and switch fields. Topology retains synthetic/fallback fields; do not infer physical cores or exact hardware affinity from these. |
| Process CPU | Same basis points, two fractional digits; default descending sort. | Same machine denominator: elapsed × logical CPUs; one saturated thread on KVM2 is near 50%. Same shared thread-group aggregation, PID/generation deltas, saturating subtraction. No lifetime charge to a new generation. |
| Identity / names / hierarchy | PID, PPID, task name; highlights own PID; ASCII byte width/truncation, column sort. | PID/name plus app executable identity in details/filter/grouping, parent tree, selected identity validation. Numeric display PID is not a stable key. Compare PID and generation and preserve owning TGID. |
| Process and thread counts | `tasks` is the post-filter raw table population; max 64 and no finished rows. | Same compact population in overview, active task count from memory ledger when present, thread counts/details from ABI ≥5 and grouping. Table count is not a complete system census if capped, nor inherently a count of distinct applications. |
| Process state | running / ready / blocked / done. | Same shared collapsed state model with its own textual labels; raw distinctions and finished rows are filtered. |
| Nice | Not displayed. | Cores view displays sampled **current task** nice, not a general per-process nice field in ABI. Never infer a missing row's nice. |
| Uptime | Kernel uptime rendered with seconds. | Same system uptime shown as hours/minutes; selected process uptime in seconds (native v6 u64 tail; v5 u32 legacy; unavailable earlier). |
| Private physical | Missing. | ABI ≥5 private bytes and details/history; exclusive physical process mappings per accounting class. |
| Shared physical | Missing. | ABI ≥5 shared bytes for that address space; a frame may appear in several rows. Unique shared ownership comes from the physical ledger, never the row sum. |
| Mapped virtual | `MEM` and `m` sort are `mem_pages × 4 KiB`, rounded down in human units. | Explicit mapped column, distinct sort key. Producer sets legacy `mem_pages = metrics.mapped_bytes / 4096`; positive proof below. Mapped here means **present user mappings including aliases**; not total reserved address space or RSS. |
| Installed RAM | No. | No installed-total badge. `installed_bytes` is separate in the ledger; neither summary gauge claims to measure it. |
| Allocator managed / aggregate physical | Legacy PMM fallback; otherwise tracked used / capacity. | Same data when valid, different fallback condition for denominator (`usable_bytes > 0` vs Top's managed guard). Gauge is floor basis points from KiB, labels use binary units and Tasks spells them KiB/MiB/GiB; Top shortens suffixes and uses whole percentage for bar fill. |
| Kernel allocations | Missing. | Core + heap + kernel stacks together; page tables separate. Physical ownership classes, not per-allocator requested bytes. |
| RAMFS | Missing. | File data plus metadata only where measured; sentinel must remain unavailable. |
| Pinned boot resource backing | Included in tracked total when measured, unlabeled. | Same helpers plus `Boot` breakdown only when measured and greater than zero. Do not fold separately pinned backing into PMM used, RAMFS data, or cache a second time. |
| Page tables | Missing. | Separate physical ledger category. |
| Filesystem cache | Missing. | Shows filesystem and other reclaimable cache combined; respect ownership flag, no residual-as-cache estimate. |
| Graphics | GPU count only. | Displays graphics + device DMA accounting, potentially partial. GPU enumeration is not GPU utilization or graphics memory. |
| Swap / zRAM | Legacy logical used blocks in KiB and compressed bytes rounded up to KiB, or “none” when the logical value is zero. | Breakdown shows zRAM physical bytes, not logical usage, compression ratio, swap capacity, or disk activity. Preserve distinction between disabled, unavailable and measured zero. |
| Free / available | No explicit field. | Shows managed free. Neither publishes a reliable reclaimability-adjusted “available” value. |
| Extra fields | GPU count, dormant local time field, one-time power profile, cumulative ABI network bytes. | No equivalent live panels for network or power. Net counters cover the producer's accounting hooks; current fixture has no traffic. Do not label them global throughput or infer temperatures, disks or hardware counters. |

The [producer](../../kernel/src/telemetry.rs#L658) and
[Top renderer](../../sunlight-top/src/ui/table.rs#L90) confirm the memory
mismatch independently of visual rounding. The raw ABI6 example in
`pilot-3/C_top_visible-end.bin` has Terminal PID 42: 19,771,392 private
bytes, 2,093,056 shared bytes, 21,864,448 mapped bytes. `mem_pages` is
5,338, so Top's input is 21,352 KiB mapped; Tasks' private input is 19,308
KiB. TTY server supplies a second clear case: 16,076,800 private vs
20,193,280 mapped bytes. Values are from the same publication, not a
comparison of asynchronously updated labels.

## Reuse the current shared library

Keep the mapped-page reader and native no-std types in `sunlight-telemetry`.
Extend it additively with a caller-owned `Sampler` and a renderer-neutral
view model. Return `Fresh(epoch, sequence, sampled_at)`, `Unchanged`,
`Busy`, or `Unavailable`; retain the prior stable sample with its age.
Use a fixed bounded task index keyed by PID/generation and a distinct
process identity keyed by the validated group leader, plus stable sort
tie-breaks. Expose task, group and core scopes, count/truncation metadata,
typed byte categories, basis points and integer uptime. Stateless
formatters write into caller buffers and share labels/rounding conventions.
Keep sorting/presentation policy explicit so changing Top's default
column does not change Tasks Monitor's compatibility or its actions.

Differentiate a valid zero from missing, first interval, a new identity,
discontinuity, and partial accounting. Preserve current saturating deltas
for old callers; for a new API rebase on changed boot/counter epoch,
changed capacity or regression rather than displaying a huge spike.
Handle sequence wrap with equality/validated snapshots, not a simple
greater-than test. Treat 64-bit runtime rollover as a discontinuity unless
the producer defines wrapped semantics. Preserve legacy v3–v6 ABI offsets,
the v6 uptime tail, and generation, stale and minimum interval semantics
for existing callers. Do not change the kernel publisher or add a
telemetry daemon. Version-aware optional fields and unit/identity tests
should precede switching either UI.

The resident summary remains
`(managed - free + measured_pinned_boot) / (managed + measured_pinned_boot)`.
Show installed and managed independently, and preserve flags, unclassified
bytes, and conservation in any detailed view. No RAMFS, GPU, cache or
private ownership correction is needed to make the CPU target pass.

## Ratatui and the native backend

The upstream [0.30 release notes](https://ratatui.rs/highlights/v030/) and
crates.io registry metadata were fetched for this audit. At retrieval the
latest non-yanked releases were `ratatui 0.30.2`, `ratatui-core 0.1.2`,
`ratatui-widgets 0.3.2` (declared Rust 1.88). Raw index metadata, lockfile,
feature tree and exact build logs are archived. Both the umbrella crate
with all defaults disabled and the split core/widgets graph compiled with
`-Z build-std=core,alloc` against the actual `x86_64-sunlightos.json`.
The isolated executable uses the split graph, the native linker script,
and a reclaiming Sunlight allocator. It runs as a native ELF with no
Helios and no upstream platform backend. The broader native Rust std
overlay exists but is unnecessary for this use. The x86-64 SunlightOS
target enables SSE2; the first isolated ELF entered a Rust C function
directly at the kernel's 16-aligned stack and faulted on an aligned SSE
store. An assembly entry aligns the stack and uses a normal call. The
corrected image's independent native launch and exit prove this is a
startup ABI requirement, not an unsolved library compile blocker.

Keep core/widgets defaults disabled. Umbrella defaults enable Crossterm,
layout caching, calendar, macros and underline support. Crossterm,
Termion, Termwiz and Termina are optional upstream integrations which
bring std and platform I/O expectations; none was required or qualified.
Widgets' default calendar pulls `time`. Core's optional layouts cache,
serde, scrolling-region option, palette and atomic fallback are not
needed. The resolved Unicode width, segmentation and truncation code is
allocation compatible and builds without std; width assumptions are still
a native **terminal** correctness constraint. The graph includes
compact strings, layout constraints and normal build-host proc macros.
Build-host std does not imply an ELF runtime dependency.

The prototype uses a Ratatui terminal with two cell buffers, native
winsize, a batched ANSI encoder, and `native_poll` for ASCII/arrow inputs.
It renders amber title, charcoal background, activity gauges, sparkline,
private-memory table, highlighted row and shortcut footer. The emitted
delta already coalesces adjacent cells with the same style; a backend
flush drains a bounded syscall chunk at a time. Only the initial/resize
path clears. Ratatui's generic cursor-position query here returns a
local cursor position, not a measured terminal reply. This prototype
does not implement arbitrary colors/modifiers, mouse, SIGWINCH or a
reentrant backend. It is a diagnostic, not a public backend contract.

The first accepted native run (`prototype-2`) captured static and live
windows at 97×24. The first frame touched 2,328 cells. The subsequent
static phase had 18 empty draws by the pre-live counter receipt
(22 draws including startup, selection and glyph interactions), with
no cell writes on empty diff. After switching to live, the remaining
18 draws added **2,310 bytes, 12 writes and 149 changed cells** without
another clear; six additional draws had no diff. That segment includes
the mode change and 17 cadence attempts, 12 accepted. Bytes and writes
are stage deltas, with approximately **193 bytes per nonempty draw**,
not PTY packet sizes. Window CPU was **78.42% static / 78.12% live**
for the guest, **95.53% / 98.64%** for host vCPUs, and **0.105% /
0.042%** for the prototype. Terminal was **1.16% / 0.72%**. Both
induced the same shell/PTY load order; differential rendering is not
a substitute for the relay wait.

The prototype ELF is 360,136 bytes vs 54,456 for the archived release
Top (different native target/link and diagnostic provenance). At
97×24 its reclaiming arena has 1,048,576 bytes of heap capacity, with
394,656 bytes of observed peak backing for live allocations and three
live allocations at receipt. Exact maximum live **object count** was
not instrumented. Despite zero output, static draws allocate:
42,347 allocations and 42,344 frees at the first receipt; the next
18 draws added 34,980 of each. No production heap sizing claim follows
from this prototype. After the static window a real Down key reached
the input checkpoint within **152.3 ms host upper bound** (includes
the harness's 150 ms key pacing; no sub-frame or input-to-photon claim).
The before/after scanout shows the selected row moved. Native reaps
for both launches preserve the ordinary foreground lifecycle; the
first isolated alignment fault remains in the ledger. The static
snapshot uses a first-sample zero for CPU in this diagnostic; a real
screen must display N/A until a valid CPU delta exists.

`resize-3` maximized the native prototype from **97×24 to 139×32**,
observed one resize-driven clear/new frame and reaped both prototype
launches, Terminal and SunShell. Peak live allocation backing reached
**576,024 bytes** in the larger viewport. `top-resize-1` also shows the
original Top repaint at the wider geometry, then return to the shell
after `q`. The `P_exit.png`, `H_terminal_after_top.png`, and closed
desktop captures verify normal visible restoration; 48 host TTY tests
also cover alternate-screen/cursor state and 13 shared telemetry tests
cover the reader. No forced termination path or arbitrary blink phase
is inferred from the still screenshots.

## Native terminal capability matrix

| Capability | Classification | Evidence and practical boundary |
|---|---|---|
| ANSI SGR / 16 color | Supported | Terminal grid implements SGR normal/bright palette; native glyph fixture includes indexed palette entry 11. |
| 256 color / true color | Supported | Native colored charts and glyph scanout, grid tests for `38/48;5` and `38/48;2`. |
| Cursor positioning / visibility | Supported | CUP drives widgets and legacy views. DEC 25 implemented, in native alternate screen normal quit. Cursor blink phase prevents arbitrary-frame invisibility from being proof by itself. |
| Screen clearing / alternate buffer | Supported | ED/EL in grid; 47/1047/1049 alternate behavior; preserved shell surface and exit prompt in captures. |
| Partial screen updates | Supported | Positioned updates and cached grid rendering; narrow selected-row and small changing-data deltas. No implied pixel-damage counter at Display. |
| Unicode | Partially supported | UTF-8 decode and selected font/synthetic glyphs; not arbitrary scripts, grapheme shaping, or fallback. |
| Box drawing / blocks / Braille | Partially supported / Partially supported / Supported | Native glyph fixture and `paint_terminal_symbol`. Light/rounded lines, full/half blocks and Braille render; some fractional blocks show fallback glyphs. Use a known supported graph symbol set. |
| Wide / combining characters | Unsupported for aligned tables | Grid advances one scalar per cell and lacks a Ratatui-compatible wide/combining model; native probe includes CJK and decomposed accent. Keep ASCII process names and known one-cell symbols until qualified. |
| Resize / size discovery | Partially supported / Supported | Terminal publishes grid geometry through PTY; app can query both cell and pixel dimensions. No qualified native push to a foreground fd; refresh/key winsize checks only. |
| Keyboard navigation | Partially supported | Raw graphical mode translates arrows; the prototype consumes Down. Legacy Top treats ESC as exit, uses j/k/g/G for movement. Other navigation keys require specific qualification. |
| Function keys | Unsupported for general app use | Graphical translation table has arrows, Return, Tab and Backspace; no F-key encoder there. Desktop global shortcuts may intercept some keys. |
| Mouse reporting | Unsupported for TUI app | Graphical mouse is for Terminal/desktop selection, wheel and chrome. No VT mouse report mode is consumed here. |
| Raw input mode | Partially supported | Foreground OSC/session mode gives immediate app bytes; not generic POSIX termios raw-mode configuration. Native libc guards the API and terminal operation; PTY role and foreground authorization remain in force. |
| Restoration on exit | Supported for normal quit | Alternate leave, SGR reset in prototype, prompt restoration and child reaping. Forced kill/crash restoration cannot rely on child cleanup; cancellation and shell repair require separate qualification. |

## Proposed terminal interface

| Cells | Layout |
|---|---|
| 80×24 | Compact: 1 title, 3 CPU/RAM/status lines, 1 table header, 17–18 scrolling rows, 1 footer. PID/state/CPU/private/name prioritized; PPID, shared and mapped in details. Optional graph trades two table rows. |
| 100×30 | Standard: stacked 2-line CPU history and memory summary above full-width process table. Include PPID if space permits; hide shared/mapped by default. |
| 120×40 | Two summary columns (CPU history and physical memory), a per-core strip on demand, process table using remaining height. Separate physical and mapped columns when enabled. |
| 160×50 | Horizontal CPU/core and memory panels plus optional details pane; full process table with selectable fields. Expand history length only up to its fixed bound. Geometry support here is a design target, not the observed desktop viewport. |

`1` toggles per-core CPU; paginate/panel-wrap on small terminals. Enter
opens a selected process detail panel on wide terminals or a full-page
view on compact terminals. `m` opens the detailed memory view with
disjoint ownership, counters and N/A labels. `?` opens a modal-like help
overlay with the actual keys; Escape dismisses an overlay, and `q`
exits at the root. Use arrows, j/k, page controls where delivered and
g/G fallbacks. Keep selection and scroll anchor across polls by identity,
move to the nearest remaining visible row when one exits, and avoid
retargeting a recycled PID. `/` searches names/PIDs, a filter menu
controls criteria, and sortable headers have keyboard equivalents and
stable tie-breaks. Parent tree uses observed PPID with missing parent,
cycle and truncation handling; app grouping is a separate mode. A
settings action controls one-second default and supported 1–60 s periods;
turning graphs off does not change accounting. No new kill/nice controls.

## Event loop and separate relay gap

```text
startup: validate tty + winsize; acquire one sample/baseline; draw once
loop:
    service bounded ready input; update local view without touching telemetry
    on accepted resize (or bounded geometry check): resize buffers once
    when monotonic deadline is due:
        advance absolute deadline by whole periods; skip missed periods
        attempt one bounded telemetry acquisition
        update derived view/history only on a fresh publication
    if visible state changed: compute/update cells; batch changed runs; drain
    block on fd 0 until next deadline (or validated resize readiness)
exit: drain restoration bytes; return foreground ownership through shell
```

Use the already-supported `native_poll` readable controlling-TTY/pipe
primitive with the remaining timeout derived from an absolute monotonic
deadline. It rounds finite waits to existing scheduler ticks; this audit
does not change production timer policy. Reads after readiness can block
under competing readers, so keep one owner and distinguish EOF, hangup,
cancellation and errors. Buffer incomplete escapes across reads with
length/time bounds. A native resize notification could later be exposed
through a coalesced descriptor event, with the latest winsize and
delivery generation; until then poll geometry only on the refresh/input
boundary. POSIX `poll`/select adapters and `ipc_recv_until(ep, abs_ns)`
do not supply a common TTY, PTY, IPC and process-exit wait set. Use the
endpoint receive only for endpoint-owned designs; it cannot by itself
wake on fd 0. Nor is indefinite blocking PTY input safe for the shell's
multi-source relay.

The missing primitive for end-to-end idle is a **foreground relay wait
that wakes for child stdout, authenticated PTY slave input, child
exit/cancel, and closure**. Prefer composing existing ownership paths
and deferred reply support with coalesced readiness, with registration
and recheck ordered to avoid a lost wake. One willing shell owner and a
bounded wake are enough; no new continuously running service. If a
kernel-side readiness handle is ultimately needed, scope it to the
privileged ring/lifecycle event, with user-space still owning routing
and policy. Maintain ACL, session generations, peer closure, full-buffer
drain, fairness, sideband OSC ordering, raw escapes and graceful
termination. Qualify this as a separate bounded change before claiming
a system-wide idle win.

Ratatui's generic frame builder still allocates when it does not emit
bytes. Production should skip unchanged renders, reuse format buffers
or render a lean table into Ratatui cells, bound the sidebar and viewport,
and keep at most e.g. 120 samples per core (about 15 KiB for 64 cores
with u16 basis points), plus fixed row/index storage. Estimate cell
storage as `2 × columns × rows × size_of::<Cell>()` before styles,
layout scratch, widgets and output batching; configure a geometry cap
from heap high-water at the four target sizes, not by extrapolating a
native 97×24 frame without headroom. Output buffers are bounded and
shared between frames. No output when nothing changes, one normal
bounded batch on small changes and at most one acquired publication
per configured interval are practical app-local goals. The measured
relay dominates the system-wide target of less than +1 percentage point
on KVM2; that target is unachieved for either renderer.

## Decisions

| Gate | Decision |
|---|---|
| 1. Current performance | Foreground shell/PTY relay is the primary induced load; Top's own rendering/window refresh and Terminal/Display costs are secondary. |
| 2. Shared telemetry | Ready to extend `sunlight-telemetry`. Require typed missing metrics, identical epoch/identity policy, and fixture tests for exact physical categories and row-vs-system accounting before changing UI semantics. |
| 3. Native Ratatui | Pass for pinned core/widgets and disabled-default umbrella on the actual native target; app runtime passes with explicit ABI entry. No Crossterm dependency. |
| 4. Custom terminal backend | Prototype ready for a restricted native ANSI/ASCII interface. Final use requires short-write/closure, restoration, key decoder and width qualification. |
| 5. Differential rendering | Native proof of no output on unchanged draws and small batches on change. Rendering allocations and downstream paint/commit attribution remain measurable work. |
| 6. Event-driven refresh | Native app-level input-or-timeout supported now; immediate resize and end-to-end blocking require the additional readiness boundaries above. |
| 7. SUNLIGHT-TOP-02 | Ready for shared API and isolated UI/backend implementation. Performance qualification and production replacement remain blocked by foreground relay readiness and the missing end-to-end measurements. No implementation of TOP-02 is part of this audit. |
