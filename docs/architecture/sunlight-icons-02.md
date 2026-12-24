# SUNLIGHT-ICONS-02 — PARTIAL

Alpha now uses Tabler Outline provisionally in System Monitor. The selection
is reversible. See [raw results](sunlight-icons-02-results.json), the
[application contract](../design/sunlight-icon-system.md) and [ICONS-01](sunlight-icons-01.md).
No other desktop consumer migrated.

## Build and reproduce

Run serially from a prepared checkout with cached Alpha dependencies and
the pinned toolchain. Start with both icon variables unset. No network or
Python SVG preparation is required by the icon crate.

~~~sh
CARGO_NET_OFFLINE=true ./tools/build.sh --release target/icons02/production
SUNLIGHT_ICON_PROVIDER=legacy CARGO_NET_OFFLINE=true ./tools/build.sh --release target/icons02/rollback
SUNLIGHT_ICON_VIEWER=1 CARGO_NET_OFFLINE=true ./tools/build.sh --release target/icons02/viewer
~~~

Save target/x86_64-unknown-none/release/sunlight-tasks as the corresponding
output stem plus .tasks after **each** build. Run python3 tools/icons02_artifacts.py.
The kernel packaging recipe selects monitor-icons by default (explicit
SUNLIGHT_ICON_PROVIDER=tabler equivalent), no feature for legacy, and
icon-viewer for development, which takes precedence. Plain development
Monitor uses geometry; Run accepts sunlight-tasks tabler, regular, outlined
or icons as the argument after the command. The old embedded TGA path is
built only for legacy or comparison. No runtime switch in production.

## Generation and use

sunlight-icons/symbols.txt defines stable semantic IDs. Preserve order and
append under a category; use an explicit verified Tabler stem, never a guessed
codepoint. Add scoped theme names and optional aliases in colors.txt. Refresh
with uv run --offline --with fonttools python tools/prepare_icons.py /tmp/sl-tabler.tgz
using the pinned @tabler/icons 3.34.1 npm archive and cached fontTools.
Review mapping.lock and sources.sha256 together. Do not refresh on ordinary
builds. Production verifies its selected inputs only. Both Material faces
retain explicit Unpin gaps. No change to Terminal subsets or existing clients.

The first pack is packs/monitor.txt: physical size then exact symbols, plus
Applications aliases at 24 px. The MIME fallback is included at 24 px.
Bindings such as monitor::Overview_18 are generated from the declaration;
removing a used binding breaks compilation. The renderer also checks bounds
and returns false with a visible mark for unsupported calls. Never treat
a source mapping as proof that a given binary has that size. To add a second
consumer, give its Cargo build a separate pack selector and declaration using
the same generator, including its own color subset; the current default is
Monitor, not a universal desktop pack. The optional gallery feature adds
24 px production previews without Material data. Viewer builds add eight
sizes and both comparison faces. Cargo features unify within a build;
keep consumer packaging independent and inspect final artifacts.

resvg centers the native viewport with one uniform scale. Alpha is coverage,
not premultiplied foreground. Multiply by ink opacity with rounding and use
Canvas::blend_pixel. Intrinsic color assets are demultiplied once into straight
RGBA. Content and stride key deduplication, iteration follows declaration
order, and lookups return immutable slices. Theme, focus, hover, disabled,
warning and selection colors change only the supplied ink. No color variants,
heap cache, decoding, workers, invalidation or pressure handler. Cache limit
and icon paint allocations: zero by construction. Static data survives until
process exit. Changing scale selects a different physical pair or fails visibly.

## Storage decision

kernel/src/process/elf_loader.rs allocates owned 4 KiB frames for PT_LOAD,
including read-only content, and copies segment bytes. A second process has
its own copy. Monitor .rodata contains the pack; executable source is in the
kernel image. RAMFS registers command stubs, not a second copy of the ELF.
The SUNRES01 resource module was identical in all builds. Existing explicit
SHM mappings (including window buffers) do not deduplicate static ELF data.
A shared system mapping would need a trusted immutable exporter, page and
lifetime accounting, and a client mapping protocol. A hybrid adds that cost
while keeping local packs. Neither alternative was prototyped. Revisit when
multiple distinct clients have measured overlap. No daemon or VM changes.

## Art and identity

100 original Tabler SVGs, npm gitHead e8fcec66034d15fa893d4d3c740e584f8518ed44,
MIT, Paweł Kuna (see tabler/LICENSE). The outline catalog has device-floppy
but no floppy-and-pencil variant. SunlightOS extensions/save-as.svg uses
a floppy silhouette with a separate editing pencil, based on the Tabler
metaphor and released under the same MIT terms. Keep the upstream notice.
This is the 106th mapping, not a 107th ID or a claim of upstream artwork.
Save, Export, Download and Share remain distinct. The native viewer shows
the pencil on gold at 16–24 px. At 12–14 px some inner spaces are tight;
prefer 16+ for actions. No global stroke modification. The rail at 18 and
toolbar at 20 retain label alignment and contrast. Final optical choice open.

Modern Office Night 1.4.18 by DrMcC0y, GPL-3.0 per theme README, with original
AUTHORS and contributions preserved. The executable carries both notices
and AUTHORS. Per-file clearance remains separate. 57 curated entries with
scoped aliases, including stock representations for Writer, Calendar and Help.
Use Applications/tasks, sunlight-edit, help-center, files, terminal, calculator,
settings, calendar and writer; Places/home, desktop, documents, downloads,
pictures, music, videos, public, templates and trash; Devices/computer, disk,
usb, optical, network and volume; MIME/file, text/plain, image, audio, video,
application/pdf, application/zip, source and executable; Places/directory.
apps/48/plasma-browser-integration.svg targets absent ../22/plasma-browser-integration.svg.
No authoritative replacement or application consumer identified; obsolescence
unknown. Left untouched and unselected. Material Symbols 2.874 SHA-256
fb0d00bfa03507fe6712348604aea33741b41f97643e109ad4e582b1a15865b9 remains
BLOCKED: upstream history request returned HTTP 403 and no exact match was
established. Not packaged in the new production icon pack.

## Qualification

~~~sh
python3 tools/test_icons02_generation.py
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-icons -p sunlight-tasks --features sunlight-tasks/monitor-icons
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-icons --features gallery
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-icons -p sunlight-tasks --features sunlight-tasks/icon-viewer
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-terminal --features font-pilot
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-ui --features svg,app
python3 tools/icons02_measure.py target/icons02/production.iso target/icons02/new-production
python3 tools/icons02_measure.py target/icons02/rollback.iso target/icons02/new-legacy
python3 tools/icons02_measure.py target/icons01/final.iso target/icons02/new-comparison --comparison --cycles 5
python3 tools/sunlight_monitor_gate.py target/icons02/production.iso target/icons02/new-tour --bios --tour --resize --seconds 1
python3 tools/sunlight_icons_gate.py target/icons02/viewer.iso target/icons02/new-viewer --tour --inspect
~~~

Fresh output directories only. Local raw serial logs, launch.jsonl, pair.json,
samples.jsonl, settlement.jsonl and original scanouts under target/icons02.
legacy, comparison and optimized contain matched overview.png; tour contains
applications, processes, cpu, memory, network, services (Account Broker and
GPU Comp differentiated), dependencies, system, settings, light and paused.
low/overview.png covers 800×600. viewer-tour contains copy-{id,name,usage},
drag-{sidebar,inspector}, pack- and save-{16,18,20,24}, color, compare-*,
scrolled and terminal PNGs. F7 filters by exact Monitor pair; inspector
context tiles still show development sizes. Clipboard success requires
matching system readback. No independent paste target tested.

KVM SeaBIOS: 1/512 MiB at 800×600, 4/2048 at 1280×800, 1920×1080 and
2560×1440, 12/2048 at 1280×720. OVMF KVM 4/1024 at 1024×768 and SeaBIOS
TCG 1/1024 at 1024×768. Smoke means desktop, Monitor capture, close and S5;
full tour only at 1280×800. Not a cross product. Service icons depend on
raw unit stems; unknown units retain Services. No change to lifecycle policy.

## Measurements

| Profile | Packed pixels B | Monitor ELF B | ISO B | Private B |
|---|---:|---:|---:|---:|
| Geometry | 0 (legacy TGAs separate) | 1,135,224 | 214,435,840 | 1,695,744 |
| ICONS-01 Tabler comparison | 2,455,280 | 3,650,168 | 216,950,784 | 4,210,688 |
| ICONS-02 Tabler | 35,860 | 1,167,992 | 214,468,608 | 1,728,512 |
| ICONS-02 viewer build | 2,684,992 | 3,961,464 | 217,262,080 | see viewer-tour |

Production +32,768 bytes in each of ELF, ISO and private memory. Versus
ICONS-01 comparison: −2,419,420 pixel bytes and −2,482,176 private bytes.
The new developer pack grew by 229,712 bytes. SUNRES01 89,783,838 bytes,
delta zero; RAMFS task stubs unchanged. Artifact checks found each saved
ELF and resource module in its ISO and the expected atlas in the executable.
The comparison baseline uses retained ICONS-01 final.iso; geometry uses
ordinary.iso and the rebuilt rollback. Two simultaneous Monitors each
reported the full private charge and 2,990,080 shared bytes in every profile.
The memory increase follows executable backing, not an intrinsic Tabler cost.
Production packs 8,212 B of coverage (16×16² + 9×18² + 3×20²) and 27,648 B
of RGBA. Hosted and native pack SHA-256 match; isolated regeneration without
fonts also matched, including a duplicate alias test.

Both 30-cycle runs restored 38 tasks. Tracked guest memory rose 120 KiB
from desktop to cycle 30 and 116 KiB from cycle 1 to 30 in both, consistent
with the earlier 116 KiB observation. This does not establish why it persists.
No isolated heap high-water or peak resident measurement. Process telemetry
is not an independent physical page walk.

Matched 4-vCPU KVM SeaBIOS, 2 GiB, 1280×800, dark Overview at 1 s.
First 30 s Monitor CPU samples (% of one core) geometry/comparison/production:
0.698/0.791/0.392; host QEMU 21.87/25.90/12.53%. Host load varied and
initial launches overlapped other jobs. First five single-instance guest
visible medians 70/70/120 ms. Exclude only the explicit simultaneous launch.
The toolkit logs first_frame_or_first_draw **before** view, on_ready_start
after initial commit. Their difference includes the whole view and commit,
not icon-only timing. Hosted 20 px Pause, 5 × 20,000 draws: production median
2.069 µs, lookup 2 ns (microbenchmark only), development median 2.206 µs.
No native isolated icon, per-paint, scroll, navigation or theme latency claim.
Do not infer CPU superiority. Keep native frame instrumentation and final
optical review ahead of further migration.

Serial repeat (five launches each, same order): guest visible medians
70/70/60 ms. Second 30 s Monitor CPU samples 0.685/0.862/0.893%;
host QEMU 20.80/31.60/29.83%. The two windows do not establish a stable
CPU delta. Developer Viewer private 4.258 MiB. Raw timing arrays exclude
the second simultaneous instance; the launches list retains it.

Initial hosted compositing failure used width 1 instead of 3 in the fixture;
corrected the Canvas stride argument order. Initial negative generator fixture
inserted a blank line before the invalid ID; corrected the fixture. Original
logs remain under target/icons02. Cache eviction is inapplicable to immutable
slices. Hosted UI regression covers the separate SVG cache.
