# SUNLIGHT-UTILS-UX-03 — sysfetch

SunShell owns both interactive and pipeline dispatch. The HTTP downloader
`fetch` is separate. No new executable, installer entry, login invocation,
background work, kernel policy, desktop default or prompt change. The old
builtin ignored options, used a 1 KiB buffer with unchecked formatting
results, always queried networking, assumed eth0/24 and supplied fallback DNS.
It had no structured output contract. The screenshot baseline shows these
assumptions even on a guest with no NIC.

## Snapshot and presentation

- Account identity comes from the shell's UID lookup, hostname from one
  bounded read of /etc/hostname. Shell package identity, existing OS/kernel
  constants and workspace version, architecture and optional build source
  use the existing build path. Kernel version is the synchronized package
  version, not a separately queried running-kernel version.
- CPUID brand and scheduler online CPU count describe logical processors.
  The topology helper synthesizes cores; no physical count is inferred.
  SysInfo supplies uptime and logical swap. The lazy, process-local read-only
  telemetry mapping reads just the memory ledger under its sequence protocol,
  with three bounded attempts. Tracked resident = managed minus free plus
  measured pinned boot, divided by managed plus measured pinned boot.
  No per-task RSS, shared or compressed pages are added. TUI ratio uses
  bytes before rounding; 601/1751 MiB independently gives 34.32%, shown
  as 34%. Zero swap capacity is disabled; absent data is N/A. No reliable
  mounted-volume capacity source was identified; no storage meter.
- Terminal reports its title and selected font via bounded inherited hints,
  preserving symbol negotiation. Graphical sessions query display_server for
  resolution and backend. Desktop and theme require session environment
  hints and were absent on the captured system. No desktop is presumed.
  These strings are presentation hints, not trusted identities.
- Full mode consults local device metadata (interface kind and link),
  GETIP_LIVE and resolved's configuration, with live DNS fallback. No
  outbound request. The isolated guests had no NIC; assigned-IP behavior
  and a named network interface were not verified.
- The PNG was available; the named ANSI file was absent. Static 39 by 36
  half-cell masks, sampled down to 21 columns where needed, produce the
  sunrise without image processing. TUI roles, width, active_cells, ratio,
  duration, byte formatting and Material V1 supply the presentation.
  RGB, indexed, basic ANSI and unstyled Unicode paths preserve the terminal
  background. Two rows of terminal SGR swatches use the active palette.
  MiniType's unsupported heavy meter was replaced with a light line.
  Classic ASCII uses the previous nine rows. Values continue on aligned
  lines; narrow screens omit side art. One bounded render goes to the
  existing long-output transport. No Ratatui dependency in sysfetch.

## Command contract

`--help` wins. Last choice wins within compact/full, no-logo/logo-only,
color and icon groups. ASCII selects the classic logo and ASCII marks.
Plain overrides logo, icons and color. Privacy suppresses identity, build
source, network and environment-derived session hints. It does not hide
the shell's own separate prompt. Color auto respects nonempty NO_COLOR;
always overrides auto. Auto icons require a negotiated profile; always
is an explicit terminal override. Ordinary redirected and piped output
is unstyled key/value text. Logo-only skips information collection.

## Qualification

[Results](sunlight-utils-ux-03-results.json) and local evidence under
[target/utils-ux-03](../../target/utils-ux-03/) include serial logs, image
hashes and actual screendumps. See [comparison](../../target/utils-ux-03/comparisons/reference-vs-native.png)
and [desktop with Top](../../target/utils-ux-03/screenshots/show2-px14-desktop.png).
The comparison juxtaposes the supplied PNG and unmodified guest capture.

- 57 hosted tests passed: `cargo test --offline --target x86_64-unknown-linux-gnu --no-default-features -p sunshell -p sunlight-tui -p sunlight-telemetry --lib`.
  Width checks cover 54, 80, 97, 100, 120, 139 and 160 columns across four
  depths. This is not seven separate native geometry measurements.
- KVM2, automatic production clockevent, ordinary scheduling, 1280x800,
  fresh disks. Original and modes2: Fira 14 symbol pilot, maximized,
  including repeated execution, full, privacy, ASCII, compact, logo-only,
  monochrome, plain, pipe to cat and redirection to /tmp/output.txt with
  readback. Mini2: ordinary MiniType, Ctrl+Q. Four: KVM4 Fira 16 narrow.
  Efi2: Q35 OVMF. Pilot windows use Alt+F4. The harness checks window
  detachment, PTY destruction and reaping before shutdown in a new Terminal.
  Show2 ran existing Top in a second Terminal. Earlier show missed focus,
  efi used an incompatible split firmware image, and initial console
  selections failed. Retained attempts are not passes.

The first authenticated text console run (tty3) clipped the colored logo:
tty_server accepts an initial 16 bytes and 64 drain replies, 1,040 bytes
in total. SunShell now reuses the same snapshot for compact monochrome
ASCII if the console reply exceeds this limit. The fresh release2 runs
tty4 and mini3 passed, including prompt restoration, settlement and S5.
The final shell is 609,456 bytes (+61,032). The pilot measurements below
precede the console-only fallback.

## Performance

Seven KVM2 invocations per instrumented image. Calibrated TSC medians
from builtin entry after logging, including first invocation. First output
means first accepted PTY write; complete means return from PTY submission,
not visible frame latency. Retrieval includes option and capability work.
Allocator counters surround the builtin and transport, not parsing. The
heap peak is process lifetime high water, unchanged within each sample.

| Metric | Original | Revised |
| --- | ---: | ---: |
| Retrieval µs | 1057 | 4247 |
| Buffered and ready µs | 1074 | 4324 |
| First acceptance µs | 1237 | 4496 |
| Complete µs | 1237 | 4496 |
| Bytes / PTY attempts | 732 / 1 | 3933 / 1 |
| Allocations / peak bytes | 2 / 27888 | 0 / 32112 |
| Uninstrumented sshl bytes | 548424 | 609208 |

Builds overlapped some runs; scheduling noise and the extra display query
are not isolated. Shell spawn request to spawned was 20 vs 30 ms for
original and modes2, coarse individual observations, not a startup
non-regression proof. No snapshot at startup. The built-in is active on
explicit invocation. Keep automatic login display and SUNSHELL-UX-01
prompt activation deferred; do not run this snapshot on each prompt.
