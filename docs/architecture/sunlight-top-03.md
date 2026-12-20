# SUNLIGHT-TOP-03 — Native monitor design and parity

Legacy Top remains the production default. The opt-in no_std Ratatui
candidate passed the two-point CPU target in one matched KVM2 pair.
See [results](sunlight-top-03-results.json) and
[raw evidence](../../target/top-03/README.md).

## Reference and controls

Compare sunlight-top.png with target/top-03/screenshots/120x40.png,
wide.png and 80x24.png. The RGB palette follows the reference, including
the dark canvas, amber selected row and key labels, muted separators,
left CPU and right physical memory panels. Terminal owns chrome and
font metrics. Native cells use half blocks for meters, a thin segmented
RAM bar and v/^ direction marks. The sun clips in check/initial.png;
use * pending single-cell font support. The native graphical winsize
(pixel dimensions present) selects RGB and block glyphs; other terminals
start conservatively in ANSI16 ASCII. This is a profile heuristic, not
a negotiated color or font probe. p or C cycles RGB/256/16; a toggles ASCII.

? / f t s map to F1/3/4/5/6 for help, find, filter, tree and sort.
Enter applies, Esc cancels, blank filter clears. Use d in sort to reverse.
Arrows, j/k, PgUp/PgDn or K/J, g/G and [/] navigate. Space pauses,
r refreshes, q quits, m expands memory, c toggles core detail, 1 pages
cores and h shows history. Core rows are bounded and split into columns;
the native matrix tested two CPUs only. Physical function keys remain
dependent on Terminal. The view and theme modules are candidate-local.

## Accounting

Header counts use TaskStats before thread grouping, excluding zombies
from total. Running, ready and blocked are distinct. Process CPU uses
machine capacity and waits for a usable interval. TIME+ sums observed
group members' accumulated scheduler nanoseconds, displayed in minutes,
seconds and hundredths. Exited threads need not remain in this census.
Uptime is separate. MEM% divides private resident by tracked physical.
K/M/G are binary. PPID, threads, uptime and application ID are on another
page. Per-process NI and current CPU are omitted: core occupancy cannot
supply stable values for every row. Selection follows leader PID/generation.

Tracked is managed plus measured pinned boot backing; only managed free
is free. Reserved is informational. Shared is unique system backing;
row Shared can overlap, and Mapped measures virtual mappings. Kernel
combines image remainder/core, heap and stacks. The ABI cannot isolate
image alone. RAMFS includes separately measured metadata when present.
Other includes page tables, owned cache, graphics and DMA classes,
physical zRAM, other managed allocations, unclassified bytes and pinned
boot. The detail view breaks these out; logical swap is not physical.
Exact requires consistent and conserved flags, zero delta and a checked
sum. Otherwise only verified used/free proportions are drawn.

## Five-minute release measurements

Each row uses an independent snapshot, identical disks, IDLE-04C final
release, automatic timer selection, ordinary software Display, KVM2,
2 GiB and 1280×800. Concurrent guests used disjoint host CPU masks.
Host core classes and contention differ; these are single observations.
No one-shot retirement was observed. Percentages use summed core elapsed
time and PID/generation endpoint deltas. Do not infer savings between
different timer or host cohorts.

| Workload | Timer | Guest | Top | Shell | PTY | Terminal | Display |
|---|---|---:|---:|---:|---:|---:|---:|
| Desktop | periodic | 7.343 | — | — | 0 | — | 0.278 |
| Prompt | one-shot | 8.163 | — | 0 | 0.359 | 0.874 | 1.008 |
| Legacy | one-shot | 11.033 | 0.017 | 0.018 | 0.548 | 1.332 | 1.346 |
| Live | one-shot | 8.313 | 0.020 | 0.007 | 0.410 | 0.974 | 0.882 |
| Paused | one-shot | 10.710 | 0.008 | 0 | 0.487 | 1.095 | 1.249 |
| Minimized | periodic | 10.581 | 0.029 | 0.009 | 0.516 | 1.295 | 0.944 |

Live minus prompt was +0.1504 pp (limit +2). At 97×24 candidate private
residency was 2,469,888 bytes. Launch-to-exit counters include startup:
521,911 bytes and 310 writes over 306 scheduled turns (1,706 bytes,
1.01 writes/turn), zero timed allocations. Only 189 fresh samples were
accepted: the shared reader rejects intervals below one second even
when the absolute 1 Hz deadline fires. Pausing added no draws, bytes,
writes or allocations over 303 turns. Minimized still rendered.
Repeated host frames produced zero output.

Separate IDLE-04C counter image: 643 master reads, 12 slave writes,
zero slave reads in 12 live seconds; 496/0/0 in ten paused seconds.
Ten QMP Space submissions to post-render serial receipt took a median
18.80 ms. This includes observer delay, not physical input to scanout.

## Native verification and decisions

68 focused tests passed (16 telemetry, 4 candidate, 48 TTY). Native
release builds passed with TOP-02 candidate flags and ordinary service
flags for legacy and Tasks. matrix3 maximized 97×24 to 200×64; the
previous fixed heap panicked during growth. Adaptive backing peaked at
1,133,728 allocated bytes during resize, with an 8 MiB bound. Native
viewport caps exercised 80×24, 100×30, 120×40, 160×50, 200×60 and
40×12. Seven normal quits reaped and returned to the shell; restored.png
shows the prompt, subsequent commands worked. Exit resets attributes,
wrap, alternate screen and cursor visibility. Alt+F4 detached Terminal,
reaped Terminal and active child and destroyed the PTY. The 6.8 s
recording shows navigation and maximize. high/load.png shows CPU0 at
100% during a bounded compute loop. Earlier failures remain indexed.

Top accepted sequence 102. Tasks was bracketed at 110–116. Display
PID 24 generation 66 retained 15,638,528 private, 8,642,560 shared,
24,281,088 mapped bytes; tracked resident stayed 648,056,832 bytes.
Both screens show 618.0 MiB and 41 tasks. CPU labels differ (11.7%
versus 10.3%); host tests verify equal rates from identical inputs,
but Tasks does not publish its accepted sequence. The later tab shortcut
failed in probe; pointer-driven load runs succeeded separately.

- Production replacement: hold for identical-publication graphical
  verification, broader input/core coverage and repeat performance.
- SUNLIGHT-TUI-01: ready for scoped extraction of theme, units, bars,
  layout and footer after separating monitor-specific state.
- TERMINAL-FONT-01: needed for icon coverage and cell clipping.
- SUNLIGHT-UTILS-UX-01: ready for optional styling and unit helpers;
  ordinary utilities need no Ratatui dependency.
