# SUNLIGHT-TOP-02 — Native Ratatui system monitor

The candidate is a separate native binary, `sunlight-top-ratatui`. The
ordinary image still packages legacy Top at its existing paths. The
candidate is read only: process termination and priority changes are
outside this milestone. The [results ledger](sunlight-top-02-results.json)
and `target/top-02/` retain successful and incomplete attempts.

## Build and ownership

From the repository root:

```sh
RUSTFLAGS="-C link-arg=-T$PWD/services/user-space.ld" \
  cargo build --locked --offline -p sunlight-top --bin sunlight-top-ratatui \
  --features ratatui-native --target tools/targets/x86_64-sunlightos.json \
  -Z build-std=core,alloc -Z json-target-spec --release
```

Put the ELF on disposable native media and run it from Terminal. The
native gate uses `/mnt/TOP2.ELF`. An optional `--viewport=COLSxROWS` caps
the rendered area within the measured TTY size. The executable uses the
TOP-01 aligned entry, reclaiming Sunlight allocator, and ANSI backend
with Ratatui Core 0.1.2 defaults disabled. It is a static native ELF
built with core and alloc. Ratatui owns the two cell buffers and their
diff; the view formats visible rows directly into those cells.
The default feature graph has no Ratatui edge.

The original ABI 3–6 producer and shared reader remain in place.
`sunlight-telemetry::Monitor` adds publication status, interval validity
and group-leader identity to the same reader used by legacy Top and
graphical Tasks Monitor. Both existing consumers retain the original
`Telemetry::poll()` behavior. Timezone service owns conversion to local
time; the view does not derive local time from uptime or the RTC.

## Behavior and accounting

Compact layouts stack CPU, physical memory and the process table. Wider
layouts place CPU and memory alongside each other and expand the table.
Below 52×16, the view asks for more space. Column pages retain PID and
name while exposing additional metrics. The palette matches the dark
desktop theme and can cycle through RGB, indexed and ANSI 16 colors.
The glyph toggle uses either single-cell box and block symbols or ASCII.
Names are sanitized to single-cell text.

| Action | Keys |
|---|---|
| Select, page, jump | Arrows, PageUp/PageDown, Home/End; also `j/k`, `K/J`, `g/G` |
| Column pages | Left/Right or `[/]` |
| Help, find, filter | F1 or `?`, F3 or `/`, F4 or `f` |
| Tree, sort | F5 or `t`, F6 or `s` |
| Pause, refresh, quit | Space, `R`, `Q` |
| CPU pages, history, palette, glyphs | `1`, `h`, `c`, `a` |

Search jumps to the next PID, name or App ID match. A blank filter clears
the restriction. Unknown metrics sort after measured metrics. Selection
follows the observed leader PID and generation. Tree view uses ABI6
links among observed leaders with an older parent; unresolved
relationships stay at the root. The ABI does not publish parent
generation or subsecond uptime. The tested graphical Terminal forwards
arrows and printable aliases. It does not forward general F-keys,
Home/End or Page keys to foreground programs; the candidate decodes
those sequences when a terminal supplies them.

CPU percentages use the shared active and elapsed counters. Process CPU
uses machine capacity across logical CPUs. Initial intervals and
unavailable metrics show N/A. The process count is the observed grouped
census, marked with a plus when the raw census reaches its slot limit.
No general per-process Nice value is published. The mapped column counts
present virtual mappings, not private residents. A measured zero shared
count stays zero; a modern all-zero row is ambiguous and stays N/A.

Tracked capacity is managed RAM plus measured pinned boot bytes.
Tracked resident is managed RAM minus free plus those same pinned
bytes. System Shared is unique physical backing from the ledger and is
never a sum of process Shared values. Kernel core, heap and stacks are
combined; page tables stay separate. RAMFS data is separate from
unmeasured metadata. Cache requires the ledger's ownership flag, and
swap logical and physical zRAM backing stay separate.

The one-second cadence uses absolute monotonic boundaries and skips
missed turns. Native input waits block until data or the next boundary;
geometry is checked during updates and input. The view retains bounded
history and indices. Cell buffers cap at 200×70, and the backend batches
ANSI runs into a 16 KiB buffer with writes up to 4 KiB. A resize may
clear the alternate screen; a normal refresh only writes changed runs.
An unchanged draw emits no bytes. Pause stops sampling and painting
unless a key or resize calls for it; manual refresh works while paused.
Exit resets attributes, leaves the alternate screen and shows the cursor.

## Qualification

The focused host suite passed 67 tests: four monitor render/input tests,
15 shared reader tests and 48 TTY tests. The renderer exercised 80×24,
100×30, 120×40, 160×50, 40×12 and 1×1, short writes, resize and silence
on repeated frames. Release builds succeeded for the candidate, legacy
Top and graphical Tasks Monitor.

The final ELF captured all four requested layouts and the 40×12 fallback
in `tcg-7`. The exact sizes use the viewport cap inside a maximized
native Terminal. A separate live resize changed the real window size
from 97×24 to a capped 200×52 without restarting the candidate.
The same run records the highlighted selection, Private sort, the
filter reduced to one matching row, RGB, indexed and ANSI 16 palettes,
Unicode and ASCII rendering, and the restored shell prompt. All six
candidate launches reaped on normal quit. See the
[evidence index](../../target/top-02/README.md) for raw captures.

The native replays used two QEMU TCG vCPUs, snapshot disks and periodic
clock admission. This environment does not expose KVM. The older relay
and separately retained IDLE-04C instrumented image are distinct
software and observer cohorts. Neither supplies paired KVM performance
for this renderer. QMP reads stable telemetry at both ends of each
window. Named task deltas match PID and generation and use total guest
machine capacity, as do the aggregate percentages.

| IDLE-04C counter image | Guest | Top | SunShell | Terminal | Display | PTY broker |
|---|---:|---:|---:|---:|---:|---:|
| Idle prompt | 46.44% | — | 0.000% | 0.61% | 35.73% | 0.36% |
| Live candidate | 28.23% | 0.164% | 0.013% | 1.14% | 17.49% | 0.41% |
| Paused candidate | 24.80% | 0.004% | 0.000% | 1.31% | 11.19% | 0.58% |

Ambient Display load varied materially. These totals do not establish a
renderer speedup. The older image exhibited high shell and PTY broker
residency even while the renderer was paused. That is consistent with
the independently diagnosed TOP-01 foreground relay and does not
belong to Ratatui's task CPU. The IDLE-04C image's event-driven relay
remains independent of TOP-02.

The diagnostic candidate accepted sequence 100, also captured in
`tcg-relay-1/top_live-end.bin`. It recorded 3,244,032 private bytes,
20,480 shared bytes and 3,264,512 mapped bytes for PID 44, generation
102. The 97×24 process had 202,792 bytes of allocator peak backing and
three live allocations, separate from total private resident bytes.
Through pause, 11 scheduled turns emitted 10,500 renderer bytes and
11 writes: 955 bytes and one write per scheduled turn, including the
first frame. There were zero allocations on those turns; startup
allocated three objects before the first turn. The next ten paused
turns added zero bytes, writes, draws or allocations. The 200×52
resize in `tcg-4` reached 941,728 bytes of peak backing.

In 7.998 live guest seconds the diagnostic PTY broker observed 286
master reads, eight slave writes and zero slave reads, or 35.76, 1.00
and 0 operations per one-second refresh interval. In 7.998 paused
seconds it observed 335 master reads and zero slave writes or reads.
These are downstream broker operations. The ledger keeps the app
write counters separate. The probe binary predates the history glyph
and PID-reuse selection refinements; it measured the same refresh and
relay plumbing.

In the final boot, Top's pause receipt matched raw sequence 78. The
graphical Tasks capture has independently bracketed snapshots ending
at sequence 342. Both views show 88.7 MiB RAMFS and 234.3 MiB kernel
memory; the two raw ledgers agree at 93,057,024 and 245,682,176 bytes.
VFS PID 3/generation 25 retained 96,571,392 private, 4,096 shared and
96,575,488 mapped bytes at both endpoints. The Display process's
shared and mapped counts changed between endpoints, so those rows
cannot be used as a parity match. The host regression also verifies
that both readers produce the same CPU basis points from the same
inputs. Tasks does not report its exact accepted sequence; this
correlation does not establish identical instantaneous CPU labels.

Production enablement stays held. KVM performance, exact
same-publication graphical CPU parity, physical function-key
delivery and forced termination recovery remain unqualified.
