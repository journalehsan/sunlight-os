# SUNLIGHT-ICONS-01 — PARTIAL

Development comparison is operational. No system-wide provider decision.
See the [usage and embedding contract](../design/sunlight-icon-system.md),
[measurements and local scanouts](sunlight-icons-01-results.json),
[theme index](sunlight-icons-01-inventory.json) and [migration ledger](sunlight-icons-01-migration.json).
Evidence is local to target/icons01; rebuilding does not restore screenshots.

## Reproduction and rollback

~~~sh
CARGO_NET_OFFLINE=true ./tools/build.sh --release target/icons01/base2
python3 tools/sunlight_monitor_gate.py target/icons01/base2.iso target/icons01/reference2 --bios --measure --seconds 5
SUNLIGHT_ICON_VIEWER=1 CARGO_NET_OFFLINE=true ./tools/build.sh --release target/icons01/dev2
python3 tools/sunlight_icons_gate.py target/icons01/dev2.iso target/icons01/tour2 --tour
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-tasks -p sunlight-icons --features sunlight-tasks/icon-viewer
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-ui --features svg,app
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-terminal --features font-pilot
python3 tools/icon_inventory.py
~~~

Use fresh output names, prepared Cargo sources and the normal Alpha prerequisites.
Run (Meta+R) accepts sunlight-tasks icons, sunlight-tasks regular, sunlight-tasks
outlined or sunlight-tasks tabler. Plain sunlight-tasks keeps original geometry.
The viewer is an independently launched window using the existing executable
identity, not an installed second command. The only kernel-tree change is the
embedded binary build feature and rebuild tracking. No syscall, runtime authority,
RAMFS registration or service change. Omit SUNLIGHT_ICON_VIEWER and rebuild to
remove the experiment. Alpha module packaging was verified in both directions;
embedded compatibility image NOT_RUN.

## Existing ownership and migration

Vortex Shell resolves desktop entries, application IDs, launcher and dock images
through its icon_for_entry, icon_by_name, icon_for_app and running-icon paths.
Bundled SVG bytes, overrides, manifests and generic geometry coexist. RAMFS
provides selected theme paths and application resources, not the entire tree.
Files uses UiSymbol for places and IconImage plus MIME/family fallback for
entries. Dialogd also embeds selected folder and file SVGs. Control Panel
combines original SVGs, preferences PNG and generated TGA. Display, Vortex and
Control Panel build selected Material Symbols rasters; Calendar, Edit, Writer,
Devices, Light Lens and the TUI login generator use Regular. LoginUserIcon
selects user/luggage. Calculator operators, Melody Mina media controls and
Rappid Rabbit DOM nodes use UiSymbol; album covers and branding are separate.
Monitor originally drew geometry and converted eight SVGs into 24 px TGAs.

The toolkit centers fixed bitmap rows, supports 1-bit tinted MonoIcon and
TGA parsing, PNG/image decoding and optional native std resvg. Its SVG cache
limits 128 trees, 256 rasters and 4 MiB accounted raster data. Display scale
is fixed-point; not all clients automatically rescale. Terminal keeps
Fira, its dedicated 55-entry 6,884-byte subset, MiniType and separate cell
geometry; see sunlight-terminal-icon-01.md. No fallback list or cursor changed.

The migration ledger separates tracked raster paths from build.rs output
templates. Filename and literal source hits are candidates, not proof of
runtime use. No mass removal. Keep the ten cursors, bundled game, lab and
Wise Owl TGAs, Rabbit art, test fixtures and documentation. Compare Control
Panel preferences against the theme manually before retirement. Prefer
reusing the same source for Monitor (e.g. apps/48/ksysguard.svg); the pilot
renders 24 px directly instead of resampling a 24 px TGA to 22 px. No claim
of binary savings. Dynamic names, ignored build products, visual equivalence
and per-file rights still need review.

## Theme and rights

The untouched index names SunlightOS and inherits breeze, Adwaita, Numix-Circle,
hicolor and Mint-Y-Aqua. No inherited theme is fetched. Metadata records
fixed/scalable directories, 16/22/24/32/48/64/96 and 2x/3x variants. Physical
walk without descending directory symlinks: 8,852 entries below contexts,
8,836 SVG names (5,392 symlinks), 3,277 unique readable SVG hashes, no PNG
or SVGZ. 3,219 paths contain symbolic. Actions 4,613; apps 2,127; MIME 1,019;
devices 292; status 276; preferences 242; places 131; emblems 112; categories
22; animations 2. Network, system, multimedia, accessibility and filesystem
are not distinct top-level directories. No cycles found. Broken:
apps/48/plasma-browser-integration.svg points to absent ../22 artwork.
The other 16 entries include directory links, .directory and test.html.
README, AUTHORS, index.theme and icon-theme.cache are root metadata.
No generator found inside the theme.

Static XML screening flagged 177 paths including 155 filters, 14 unresolved
local references, ten masks, nine text, two image and one pattern (overlap).
No external href flagged. This is a heuristic, not a complete SVG validator.
Only curated assets passed build-time parse and nonzero raster validation.
The 45 color entries use explicitly chosen directory variants and scoped
aliases. The generator follows links only inside the theme during preparation.
No dynamic inheritance or general best-variant resolver yet.

README declares Modern Office Night 1.4.18 by DrMcC0y, GPL-3.0, with Breeze,
Numix-Circle, Papirus and Hicolor contributions. Preserve AUTHORS and original
notices; declaration is not individual license clearance. Material Icons
Regular 1.017 (356,840 bytes, 2,226 cmap) matched Google's material-design-icons
master/font/MaterialIcons-Regular.ttf byte-for-byte. Apache-2.0 copy in
SunlightEmpires.sunapp/Licenses/fonts/MaterialIcons-Apache-2.0.txt; retain
the Terminal modification notice. Round 400,092 / 2,200; Sharp 286,012 /
2,200; TwoTone 675,852 / 2,238 remain unused by this work. Symbols Outlined
2.874 (10,178,540 / 4,174), Copyright 2025 Google LLC, has no embedded license
record 13 or 14. Official upstream LICENSE is Apache-2.0 but the retrieved
variablefont file hash f7837ba8573d9a7a74931618ced8307bc81f96d49af296bf6c8052c772ed5282
differs from the checked-in face. Exact distribution provenance BLOCKED;
no new Symbols assets in ordinary packaging.

No prior Tabler catalog found. Official npm @tabler/icons 3.34.1, gitHead
e8fcec66034d15fa893d4d3c740e584f8518ed44, https://github.com/tabler/tabler-icons,
4,964 outline SVG names. 100 distinct selected SVGs (49,487 bytes), unmodified
with MIT license, Copyright 2020–2024 Paweł Kuna. Matching icons-webfont
package contains outline CSS mappings and TTF/WOFF/WOFF2; no font or codepoints
used. Refresh only with the pinned archive:
uv run --with fonttools python tools/prepare_icons.py /path/to/icons-3.34.1.tgz
The preparer verifies npm SHA-512 and reads actual Regular GSUB ligatures
and Outlined cmap names. Generated mapping.lock and sources.sha256 are offline
inputs; rebuild after refreshing. Source of intent is symbols.txt, not the lock.

## Rendering and evidence

106 IDs, 105 mappings per candidate; both Material faces lack a selected
Unpin and Tabler lacks a distinct SaveAs. Native covers 21 fixed marks.
Names are semantic keys, not localized labels. Shared play/stop for service
controls, arrows for sort, power and shutdown, and related chip metaphors
for CPU and memory require surrounding labels. No service-name guessing.
Regular/Outlined pairs here: System E30A vs Settings E8B8, Save E161 vs
SaveAs EB60, Share E80D vs Export EBBE, Close E5CD vs Refresh E5D5. E8D6
is swap_vertical_circle, not EB8E terminal. Vortex's historical terminal
build label is suspect; Display uses EB8E. Neither is in TerminalSubset.
Calendar and Devices use E5D5. A shared scalar never chooses the face.

fontdue renders default outlines (Symbols FILL 0, GRAD 0, opsz 24, wght 400;
no axis tuning). resvg renders Tabler and color artwork with uniform scale.
Packed immutable exact-size alpha or straight RGBA slices deduplicate by
face/code, Tabler path and SVG digest. No decoding during paint, foreground
copies, heap cache, eviction, background thread or daemon. Retired with
the process. Size, revision and provider are fixed by the build and offset.
No assumption that embedded data is demand-shared. Build rejects hash
drift, invalid scalars, absent glyphs, duplicate variants, missing files,
empty pixels and invalid sizes. Hosted UI tests cover the separate runtime
SVG cache eviction and aspect handling. Runtime subset or SVG would trade
static bytes for per-process raster work; neither was benchmarked head-to-head.

PASS hosted: 5 registry/viewer, 21 Monitor, 308 UI including doc tests, 34 Terminal.
PASS disposable optical KVM SeaBIOS 1/512 MiB 800×600, 4/2048 1280×800,
12/2048 1280×720, 4/2048 1920×1080 and 2560×1440; OVMF 4/1024 1024×768;
TCG 1/1024 1024×768. Smoke = viewer visible, comparison capture, normal
close and S5. Only qualified ran the full final tour: search/selection,
categories, provider changes, grid/list, multi-size and palette, page keys,
two viewer closes, Monitor pages and Terminal ls. Earlier small and tour
retain the oversized client and clipped menu; corrected using display metrics
and reserved toolbar width. See qualified/home.png, search.png, color.png,
compare-{16,18,20,24}.png, light-20.png, regular.png, outlined.png, tabler.png,
terminal.png and low/home.png alongside baseline/overview.png. Local images
are original guest scanouts. No physical hardware or full cross product claim.

| Five-second guest samples | Private MiB | CPU % of one core |
|---|---:|---:|
| Baseline geometry | 1.617 | 0.944 |
| Viewer | 3.961 | 0.188 |
| Regular | 4.016 | 0.382 |
| Outlined | 4.016 | 0.450 |
| Tabler | 4.016 | 0.852 |

Same 4-vCPU 2 GiB SeaBIOS configuration; host load varied including parallel
smokes. Short samples do not rank CPU costs. Desktop tracked 322.887 MiB
baseline, 325.285 development, 325.305 after closure; 38 tasks restored.
Enter-to-visible host timing 152–352 ms for viewer (includes input polling).
Atlas 2,455,280 bytes; task executable 1,135,224 to 3,650,168; ISO 214,435,840
to 216,950,784 (+2,514,944). Ordinary rebuild returned to original sizes and
excluded viewer title. Hosted 24 px first / repeated microseconds, 20k repeats:
Regular 3.075/1.699, Outlined 2.140/1.382, Tabler 2.669/1.713, intrinsic
UiSymbol 1.019/0.091, color terminal 2.900/2.361. No native per-paint,
scroll latency or physical peak attribution. Clipboard and divider drag,
axis variation, >48 px artwork, exhaustive parity and invalid-input test
matrix NOT_RUN. Sidebar control modernization beyond navigation is incomplete.

Prefer Tabler for further review: the activity trace, stacked servers and
distinct grid stay legible at 18–20 px; Regular's solid forms are stronger
at small sizes. Developer selection pending. Next narrow to a selected
per-consumer pack, resolve missing concepts and rights, remeasure on isolated
guests, then trial Files and dialogs before desktop or launcher changes.
