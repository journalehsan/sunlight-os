# SUNLIGHT-TERMINAL-ICON-01

MiniType is still the default. Build with SUNLIGHT_TERMINAL_FONT_PILOT=1
and use Desktop Run: `terminal --symbols=14` (12, 14, 16 or 18).
`--font-pilot=14` remains the text-only Fira pilot. Run the standalone
sunlight-symbols ELF from disposable media, here `/mnt/i.elf`.
See the [registry](sunlight-symbol-registry.md), [measurements](sunlight-terminal-icon-01-results.json)
and [local captures](../../target/terminal-icon-01/screenshots/).

## Ownership and resource decision

TerminalGrid retains scalar widths, continuation and combining cells,
attributes, cursor and PTY geometry. The existing block/Powerline geometry
runs first. Otherwise Terminal looks up regular/bold Fira then the optional
single-weight subset, then MiniType (including supported Unicode and its
question-mark fallback). The subset has no overlap with either primary
cmap. No cross-cell shaping: sun-font advanced already uses Rustybuzz's
ttf-parser and ab_glyph_rasterizer. The mask uses the cell width as em,
centers ink horizontally and aligns its square to the existing baseline.
The clipped Canvas and opaque blend are shared with Fira. No extra advance.
One immutable embedded slice, one context per window across tabs/resizes,
shared 256-entry, 128 KiB accounted mask LRU. No per-tab font copy.
No new broad font discovery, PTY or shell behavior.

Terminal replaces stale SUNLIGHT_SYMBOLS at shell spawn using the existing
bounded environment transport. A full environment loses the hint rather
than dropping other values. SunShell already exports inherited values.
isatty checks each output; geometry, UTF-8 and TERM alone cannot negotiate
PUA. The TUI Glyph marks and width helpers remain independent. File style
continues to own type and suffix hints; source and link hints gain semantic
detail without changing roles. V1 rows cannot prove executable bits.
Production ls and the prompt do not emit these symbols.

| Candidate | Bytes / cmap | Decision |
| --- | --- | --- |
| Symbols Nerd Font Mono, FONT-01 survey | 2,610,012 / 10,624 | Too broad. Preserve applicable upstream component licenses and notices before reuse; mono advance alone does not prove fit. |
| Powerline | 0 new / 2 | Reuse existing solid triangles, no third-party font or new license. |
| Material Symbols Outlined | 10,178,540 / 4,174 | Apache 2.0; avoid full variable face. |
| Material Icons Regular | 356,840 / 2,226 | Static glyf outlines support the native rasterizer. Subset to 6,884 bytes / 55 mappings. |
| Desktop TGA resources | 0 imported | Fixed 32px login artwork lacks baseline and scalar mapping. Keep with desktop owners. |
| Original Sunlight font | unbuilt | Would need artwork, rights and small-size hinting. Defer until distinct marks justify maintenance. |

Unselected resources have no incremental runtime footprint here; no timing
or fit claim for them. TerminalSubset.ttf is a modified, unhinted subset
of MaterialIcons-Regular.ttf, Copyright 2018 Google, Inc. All Rights Reserved.
Redistribute with this modification notice, preserved attribution and
[Apache 2.0](../../SunlightEmpires.sunapp/Licenses/fonts/MaterialIcons-Apache-2.0.txt).
Retain applicable upstream notices. Regenerate from the repository root:

```sh
uv run --with fonttools pyftsubset assets/fonts/Material-Icons/MaterialIcons-Regular.ttf --unicodes=e430,e30a,e30d,e322,e1db,e63e,e30b,e1a4,e80e,e8b5,e7fd,e8e8,e86f,e8b8,e2c7,e2c8,e88a,e2c9,e24d,e8f5,e037,e157,e149,e1e0,e8d4,e335,e869,e894,e3ae,e80d,e242,e8f6,e3f4,e405,e04b,e415,e873,e167,e8f0,e41b,e5c3,e8b9,e429,e40a,e1bc,e5ca,e8b2,e160,e88e,e897,e898,e2c4,e2c6,e5cc,e315 --no-hinting --layout-features='' --output-file=assets/fonts/Material-Icons/TerminalSubset.ttf
```

## Qualification

Local evidence below is under target/terminal-icon-01. KVM2, ordinary
scheduler, clockevent=auto, VirtIO 1280×800, fresh guest disks. Build the
demo with the workspace native linker and demo feature:

```sh
RUSTFLAGS="-C link-arg=-T$PWD/services/user-space.ld" cargo build --offline --target tools/targets/x86_64-sunlightos.json -Z build-std=core,alloc -Z json-target-spec --release -p sunlight-tui --bin sunlight-symbols --no-default-features --features demo --locked --target-dir target/terminal-icon-01/native
bash target/terminal-icon-01/build.sh fresh
python3 target/terminal-icon-01/run.py fresh-gallery fresh 0 12 14 16 18
cargo test --offline --locked --target x86_64-unknown-linux-gnu --target-dir target/terminal-icon-01/host -p sunlight-terminal --features font-pilot -p sunlight-tty -p sunlight-tui --no-default-features
```

The local driver reuses FONT-01 media and UX-00 QMP helpers. Preserve run
names. Host tests: 106 passed including full subset bounds, no primary
collisions, both weights, grid and profile policy. Native screenshots:
[before](../../target/terminal-icon-01/screenshots/bytesbefore-px14-gallery.png),
[after](../../target/terminal-icon-01/screenshots/bytesafter-px14-gallery.png),
[overview](../../target/terminal-icon-01/review.jpg).
sizes covers MiniType ASCII and all four symbol sizes, repeated launch,
Alt+F4, PTY destruction, detachment and reap. The ruler stays aligned
across adjacent and padded icons. Light, dark, inverse, accented Greek/Latin,
regular and bold samples and continuous solid joins are visible. Fine
detail is small at 12 px. At 18 px and narrow widths early rows scroll
off; use resize2 wide for the complete gallery. No graphical selection
or clipboard path exists in this client; inverse is a sample only.

resize2 captured narrow and maximized output, 18 drag updates then
maximize, colored ls, pipeline, foreground legacy and Ratatui Top with
keyboard q, restored shell input and Alt+F4. probealigned and probelong
exercised Ctrl+Q at the returned prompt. Successful guests reached ACPI S5.
QMP input is not physical keyboard latency. Retained resize missed the
maximize button and did not settle on immediate Ctrl+Q after Top; no
claim that race is resolved. probe1 faulted at the disposable probe entry;
aligned the probe stack. probealigned's short timings quantized to zero.
Initial paired raw writes to /mnt provided no files. bytesbefore/bytesafter
instead exported /tmp via audit.sh; decode UX00 records stripping the NUL
after the path. All seven streams matched including the end sentinel;
ls /bin direct and via cat 1,093 bytes, echo via cat 9 bytes, gallery
auto/always redirected and piped 1,294 bytes each, ASCII without ESC.

## Costs and decisions

Matched release pilot images before/icons grew 12,288 bytes including
alignment and code. pairbase2 and pairicons2 used the same telemetry
image with symbols off/on, TSC one-shot, 8 s per phase after settling.
Terminal consumed 0.746/0.726% of two CPUs idle and 14.605/14.934%
during the same continuous text stream (+0.33 pp). Short observations,
not a speed claim or an icon-heavy scroll measurement. Private backing
20,586,496 bytes at all endpoints; these samples cannot isolate the face
or establish sharing across processes. Exit mask accounting 11,392/16,511
bytes after the galleries. resize2 reaped 5,026 user frames and 17 page
tables. No proof of peak memory or global allocator reclamation.

probelong batched 55,000 cold insertions, 4,125,000 warm lookups and
550,000 Canvas paints per size with the automatic 10 ms periodic fallback.
At 14 px: ~6.7 µs cold, ~53 ns warm, ~809k paints/s, 6,745 mask bytes.
Timing is coarse and subject to contention. FONT-01 ASCII's historical
11–35 µs and 141 ns used different glyphs and sizes. Forced eviction
re-missed the oldest key after 440 inserts, 45,176 accounted bytes.
No scanout throughput inference.

- SUNLIGHT-UTILS-UX-01C: ready for opt-in ls/tree trials with width and plain-stream gates.
- SUNLIGHT-UTILS-UX-03: ready for a labeled sysfetch preview; shared shapes need labels.
- SUNSHELL-UX-01: design only. Prompt editing, cursor mapping and lifecycle need separate qualification.
- Shared Sunlight Symbols: prototype only; qualify distinctive artwork, distribution notices, small-size legibility and cross-instance backing before general availability.
