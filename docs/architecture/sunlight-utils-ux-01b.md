# SUNLIGHT-UTILS-UX-01B — native ls

The installed multicall applet now detects stdout and PTY geometry with
sunlight-tui native output. No framebuffer or Ratatui feature is required.
The existing V1 loop advances by records including hidden entries, reads
through EOF and retains VFS order. Each page fits at most 170 minimum
24-byte records in 4096 bytes. Column maxima are computed across that page
in row order, with two spaces between cells and one spare cell at the
right edge. A name wider than the viewport occupies a single column and
wraps in Terminal. No byte slicing or ellipsis. Widths may change between
pages. The formatter uses fixed stack storage, a 1024-byte output buffer
and no directory-sized allocation. No stat, content or clock requests.

## Contract

- Original last operand, default /, -l, -a, -F, directory slashes,
  hidden filtering, read failure 1 and broken pipe 0 retained. The old
  access diagnostic went to stdout. It now goes to stderr; this is an
  intentional error-stream correction. Successful default redirection
  still uses the original byte writer, including synthetic mode strings
  only for legacy redirected -l. Those are not reliable metadata.
- -A excludes dot and dot-dot, -h formats long sizes in binary units,
  -1 and -C select rows or columns. --plain suppresses color and defaults
  to one column. --color=auto|always|never follows shared policy; nonempty
  NO_COLOR disables auto. Interactive control and bidi overrides are
  escaped. Redirected default names are raw.
- V1 exposes file/directory, size and name. Interactive -l shows the type,
  right-aligned size and name. No mode bits, owner, group, link count or
  mtime are supplied, so no permission colors or local dates are claimed.
  Extension hints are case insensitive; directories override extensions.
  Extensionless binaries cannot be identified from these rows. The shared
  classifier returns an unused icon hint. No icons emitted.
- No global reverse, size/time sort or directory grouping: page-local
  sorting would be incorrect. No -d operand-stat mode. Unknown switches
  remain ignored. No change to the single-directory operand model.

## Evidence

See [results](sunlight-utils-ux-01b-results.json) and local
`target/utils-ux-01b/` (release.sh, run.py, audit.sh, perf.sh, collect.py,
per-attempt run.json, serial.log and screenshots). KVM2 release, pc,
clockevent=auto, disposable media. Baseline is PATH-02 final; modern is
the default build. The separate pilot build uses SUNLIGHT_TERMINAL_FONT_PILOT=1.
The two failed pilot launches on the ordinary image and intermediate
resize attempts remain recorded. Width comes from the guest winsize probe,
not a requested window size. Screenshot indices 0–9 are ls /, /bin,
/usr/bin, /usr/sbin, -l, -la, -lh, /mnt/demo, -la /mnt/demo and a repeat.
The demo uses extension fixtures, not playable media. Completion captures
show Tab after ls /usr/bi. The harness verifies Alt+F4 detachment, reap
and PTY destruction, then launches another Terminal to request shutdown.

| Before | After |
|---|---|
| [MiniType root](../../target/utils-ux-01b/screenshots/baseline-px0-0.png) | [MiniType root](../../target/utils-ux-01b/screenshots/modern-mini-px0-0.png) |
| [Demo](../../target/utils-ux-01b/screenshots/baseline-px0-7.png) | [Demo](../../target/utils-ux-01b/screenshots/modern-mini-px0-7.png) |
| [Long](../../target/utils-ux-01b/screenshots/baseline-px0-8.png) | [Long](../../target/utils-ux-01b/screenshots/modern-mini-px0-8.png) |

[Fira 14 wide](../../target/utils-ux-01b/screenshots/fira14-px14-8.png) ·
[Fira 16 narrow](../../target/utils-ux-01b/screenshots/fira16-px16-7.png) ·
[80 columns](../../target/utils-ux-01b/screenshots/adjust80-px0-7.png) ·
[120 columns](../../target/utils-ux-01b/screenshots/grid120-px0-7.png)

Five focused ls and eight TUI host tests passed. Host V1 exact-byte cases
cover 0, 1, 16, 49, 128, 512, 1024 and 4096 entries with shared prefixes,
spaces and Persian text. The broad utility run had failures outside ls
and was terminated after comm and regex hangs (host.log). Native wc
confirmed 128 and 512 tmpfs, 1024 and 4096 FAT. The first tmpfs export
label collided with /tmp; n51 is the corrected receipt. Native counts are
not independent full-directory identity proofs. Root (100 bytes) and
mixed (455 bytes including the long pair and Persian name) matched
baseline hashes. Both ls | cat runs gave the existing missing-operand
diagnostic: native cat has no stdin mode. This gate remains open.

## Cost and decisions

Multicall release artifact 164400 → 197168 bytes. Native V1 calls
including EOF: 2/5/8/30 for 128/512/1024/4096. Plain redirect still
submits one row per name. Root pipe measured 100 bytes plain and 244
forced ANSI. Three native 4096-file script brackets per mode, milliseconds:
baseline plain 4180/2240/2370; modern plain 2470/2530/2380; modern forced
color 2580/1980/1080. Discard old color samples: the old parser treated
letters as flags, showing 4098 rows. Brackets include launch, file writes,
scheduling and timestamp helper overhead; guests overlapped. No speedup
claim. Direct startup, first write latency, transport IPC, actual write
syscalls and allocator peak were not instrumented. Reap, zero descriptions
and refs, VFS settlement and S5 are separate receipts in the ledger.

Interactive color is implemented and visually exercised; full acceptance
remains open for cat and performance instrumentation. Long format is
ready only for the V1 fields. Classification is reusable as a hint.
TERMINAL-ICON-01 and UX-01C tree/icon integration remain deferred.
Other utilities require their own compatibility and qualification gates.
