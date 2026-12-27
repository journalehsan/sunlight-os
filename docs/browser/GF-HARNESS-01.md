# GF-HARNESS-01 — Golden Fish independent qualification

**PASS for the supported engine paths.** The standalone Linux worker exercises
Golden Fish HTML and DOM, Rabbit's actual cascade and layout, the shared
Sunlight UI painter, and the opt-in SunJS fixture host. Eight local fixtures,
two opt-in loopback fixtures, and two RR-GF-BASELINE-01 fixtures passed. The
limits suite recorded two `UNSUPPORTED` results, one `BLOCKED` result, and
one `TIMEOUT`. Native compile checks passed. Native guest execution is
`NOT_RUN`.

[Machine-readable results](GF-HARNESS-01-results.json) include check
observations, artifact hashes, release binary identity, environment and
measurements. The [CLI guide](../../tools/golden-fish-test/README.md) and
[fixture schema](../../tools/golden-fish-test/fixture.schema.json) cover
command syntax and assertion semantics.

## Run it

```sh
cargo build --offline --locked --release -p golden-fish-test --target x86_64-unknown-linux-gnu
gf=target/x86_64-unknown-linux-gnu/release/golden-fish-test
fixtures=tools/golden-fish-test/fixtures
out=$(mktemp -d)
env -u DISPLAY -u WAYLAND_DISPLAY -u XDG_RUNTIME_DIR "$gf" suite "$fixtures/supported" \
  --artifacts "$out/supported" > "$out/supported.json"
"$gf" suite "$fixtures/limits" > "$out/limits.json" || test "$?" -eq 4
"$gf" bench "$fixtures/supported/rendering/scene.json" --repeat 10 \
  --artifacts "$out/bench" > "$out/bench.json"
```

The [loopback instructions](../../tools/golden-fish-test/README.md#resources-and-limits)
show how to opt in to a local static server. The same builds and fixture
commands are suitable for a later Arch-based run with the pinned toolchain
and cached workspace dependencies.

## Shared engine paths

| Stage | Production owner used by the harness |
| --- | --- |
| HTML and DOM | Golden Fish's bounded parser and owned DOM arena, including its real parent and child links |
| CSS | Rabbit selector parsing and matching, stylesheet ordering, cascade, inheritance and viewport-aware `StyleContext` |
| Geometry | Rabbit `DocumentRenderState` and the canonical two-pass layout arena, with an opt-in owned diagnostic projection at scene construction |
| Raster output | Rabbit's browser canvas configuration, bundled `VecFont` metrics, production image decoders, retained scene and `DocumentCanvas::draw` into a Sunlight UI CPU canvas |
| Scripting | SunJS `Context` through Rabbit's existing `FixtureSession`, including DOM change publication, control patches, real event dispatch and bounded Promise checkpoints |
| Input resources | Linux fixture file adapter or opt-in same-origin loopback GETs through the existing `sunlight-fetch` library |

The harness keeps the parser and DOM in `golden-fish` and the document
pipeline in `rappid-rabbit`. It shares Rabbit's font measurement and canvas
setup with the browser and the existing offscreen example. It captures
geometry during the layout pass used to paint the scene. The standalone
build excludes Rabbit's window backend, Wayland keyboard handling and PDF
viewer. The default Rabbit build continues to enable the graphical browser.
The host CLI's local resource admission, worker supervision, PNG encoding and
comparison live under `tools/golden-fish-test`. Platform services retain
their existing ownership. [RR-GF-BASELINE-01](RR-GF-BASELINE-01.md),
[ownership boundaries](../architecture/ownership-boundaries.md),
[service inventory](../architecture/sunlight-runtime-services-inventory.md).

Resource reads for default runs stay under the fixture root. Linux resolves
the path beneath an open directory descriptor, rejects symlinks and
cross-mount traversal, then checks the opened object before reading it.
For opt-in HTTP, the operator specifies the one IPv4 loopback port and the
transport checks the origin for the initial request and each redirect.
The same tests cover missing resources, escaped paths, symlinks, unsupported
schemes, external origins, and a loopback fixture invoked without an
operator-selected port. The harness registers no fixture-script host file
or network API. A supervised worker enforces a wall deadline and CPU and
address-space limits. These results qualify the development tool's isolation
contract. Browser-origin and sandbox qualification belong to the separate
security roadmap.

## Evidence

- [Parsed DOM](GF-HARNESS-01/dom-example.json) shows element order, attributes
  and text with arena IDs. [Computed style](GF-HARNESS-01/style-example.json)
  shows the 120 px specificity winner, inherited color, and both authored
  and parsed stylesheet values.
- [Layout](GF-HARNESS-01/layout-example.json) includes fractional text
  fragments, used box geometry, and the overflow clip on a retained paint
  object. The responsive fixture asserts widths and absolute positions
  across a real viewport update.
- [SunJS result](GF-HARNESS-01/sunjs-example.json) records the click, focus,
  keyboard input, submit, DOM insertion and removal, style invalidation,
  and callback completion. Its [actual frame](GF-HARNESS-01/sunjs-after.png)
  shows the resulting document. An additional fixture verifies the runtime's
  existing Promise job checkpoint and DOM flush.
- [Actual CPU frame](GF-HARNESS-01/headless-actual.png) matched the
  [reviewed reference](../../tools/golden-fish-test/fixtures/supported/rendering/reference.png)
  across all 48,000 RGBA pixels. The reference candidate was inspected against
  the fixture's text, nested boxes, border, local SVG and clipping before
  it was selected. A deliberate single-color change produced
  [a failing frame](GF-HARNESS-01/deliberate-mismatch.png) and
  [a diff](GF-HARNESS-01/deliberate-diff.png) with 864 differing pixels
  (1.8%). A separate run with a 2% limit accepted that same change without
  updating the reference.

## Linux and Rapid Rabbit integration

Qualification ran on the operator's Manjaro workstation, with Manjaro
release package `27.2-1`, Manjaro's release marker owned by the pacman
filesystem package, the Arch keyring, and Hyprland `0.57.2-5`.
`/etc/os-release` reported Ubuntu 24.04 LTS and had no pacman package owner.
The machine ran the `7.2.4-1-cachyos` kernel, glibc 2.44, systemd as PID 1
and a Btrfs root. `systemd-detect-virt` reported `none`. The package
database, independent release marker, and host session identify this as
Manjaro qualification with conflicting metadata. Stock Arch and other
distributions remain `NOT_RUN`. The first builds on the workspace volume
hit a Btrfs metadata allocation failure. Qualification completed using
temporary Cargo target directories under `/tmp` and the installed caches.

The standalone release suite ran with `DISPLAY`, `WAYLAND_DISPLAY`, and
`XDG_RUNTIME_DIR` removed. The harness requires no compositor. The
[real Rabbit Wayland window](GF-HARNESS-01/wayland-rabbit.png) was separately
exercised on Hyprland with `xwayland=false`. Rabbit loaded the same fixture
via loopback HTTP, decoded its image, resized and repainted to an 890 × 572
document viewport, opened a tab, switched tabs, closed the added tab, followed
the link to the scripted fixture, and quit through its shortcut. Tests used
a temporary configuration directory. The ordinary navigation run showed
the [initial DOM](GF-HARNESS-01/wayland-navigated.png) of the scripted page and
made no request for its external script. The explicit SunJS fixture produced
the mutations under test.

The [cropped Wayland document](GF-HARNESS-01/wayland-document.png) matched
the [headless document](GF-HARNESS-01/headless-matched-viewport.png) at all
509,080 RGB pixels. An initial capture showed a difference confined to
the compositor's cursor. The final capture placed the pointer in the browser
toolbar, outside the document crop. The [browser trace](GF-HARNESS-01/wayland-trace.txt)
records the matched viewport and link navigation. The host regression run
passed 413 tests across Golden Fish, Rabbit and SunJS, including the opt-in
fixture tests and Rabbit's browser state and reflow tests. A separate
Rabbit library check with default features disabled passed.

To repeat the browser smoke, run a directory-scoped loopback server and
launch a normal Rabbit build. Open the reported URL, resize the window,
and wait for the viewport commit and image presentation in the trace before
capturing the actual Wayland surface. Use the reported document viewport
dimensions for the matching harness render. The test capture used a
900 × 640 browser window, an 890 × 572 crop beginning 68 pixels below the
top of that window, and one output pixel per coordinate unit.

```sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory tools/golden-fish-test/fixtures
```

```sh
cargo build --offline --locked --release -p rappid-rabbit --target x86_64-unknown-linux-gnu
env -u DISPLAY XDG_CONFIG_HOME="$(mktemp -d)" \
  target/x86_64-unknown-linux-gnu/release/rappid-rabbit --trace-document \
  http://127.0.0.1:8765/supported/rendering/scene.html
```

## Release performance

Ten successful runs rendered the 300 × 160 paint fixture with the local SVG
and exact reference comparison. Timings are wall-clock microseconds.
Median and nearest-rank p95 summarize this run on the identified host.

| Stage | Median | p95 |
| --- | ---: | ---: |
| Initial style resolution | 428.5 | 673 |
| Initial layout | 78 | 103 |
| CPU paint | 242 | 370 |
| Actual PNG encoding and write | 142 | 204 |
| Fixture inside worker | 2,788 | 3,886 |
| Worker wall time including startup and result transfer | 4,563 | 5,663 |

Linux worker peak RSS ranged from 7,356,416 to 7,749,632 bytes. The JSON
includes CPU time, node and layout counts, retained scene object counts,
resource bytes, and per-stage samples. HTML parsing and owned DOM construction
share one measured entry point. SunJS evaluation and its DOM/control flush
have separate measurements. The flush can include style and layout.
Retained scene construction and paint timing use different boundaries.
Scene object count is the actual retained record count. The painter can skip
structural records and clipped work.

## Native compatibility and current limits

The default Rabbit build and the explicit SunJS fixture build passed
`tools/build_native_std.sh check --offline --locked -p rappid-rabbit --release`
with the native std overlay. The shared parser, DOM, styles, layout, paint,
fonts and fixture turn contracts can be reused on native. The supervisor,
local Linux filesystem adapter, loopback CLI transport, PNG tooling and Linux
process measurements are host-specific. Native guest execution is
`NOT_RUN`. The protected generation 58 VM and SUNSTATE were outside this
qualification.

Progress remains partial for Grid track layout, web fonts, browser timers,
pointer-move dispatch, independent element scrolling, and browser-managed
navigation in fixtures. Script and resource presentation through the complete
browser remains its own integration contract. The original qualification
marked linked stylesheets after fixture mutations `UNSUPPORTED`.
[GF-DOM-01](GF-DOM-01.md) now preserves loaded external sheets during the
fixture rebuild. Dynamically added resource references are outside the
current fixture invalidation contract.
The harness reads no fresh conditional imports during a resize. It uses
Rabbit's viewport-rule refresh for already loaded sheets.

Use the [baseline roadmap](RR-GF-BASELINE-01.md#prioritized-roadmap) to
prioritize security, DOM invalidation and CSS coverage. Add a focused fixture
for each supported behavior and preserve explicit unsupported results until
the corresponding production capability lands.

## Fixed rendering targets

[GF-WEBAPI-01](GF-WEBAPI-01.md) adds focused collection, delegation and
authority fixtures to the supported suite. Session diagnostics report retained
collection bytes and cached child collections alongside the existing teardown
counts. The query and indexed lookup workload runs through the normal `bench`
command.

[GF-RENDERING-TARGETS-01](GF-RENDERING-TARGETS-01.md) runs reviewed fixed
documents through this CLI and the installed Firefox in a private loopback
namespace. Use it after the focused harness fixture for a rendering change.
Compare the relevant target, viewport and interaction checkpoint with the
preserved baseline. Review DOM, used geometry and resource diagnostics
alongside the actual RGB difference before proposing a reference update.
