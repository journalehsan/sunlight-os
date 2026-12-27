# GF-RENDERING-TARGETS-01 — Fixed rendering targets

The local comparison workflow runs Golden Fish through GF-HARNESS-01 and
uses the installed Firefox as an independent reference. The initial baseline
includes failing captures, structural assertions, TodoMVC checkpoints, and
Golden Fish reftests. See the [baseline report](GF-RENDERING-TARGETS-01/report.md)
and [machine-readable results](GF-RENDERING-TARGETS-01-results.json). The
archive keeps identical PNG files under shared links and compresses the
full Golden Fish diagnostic JSON with gzip.

## Run the targets

From the repository root, use the pinned toolchain and installed Cargo
dependencies. The runner needs Python 3 with Pillow, Linux user and network
namespaces, iproute2 and an installed Firefox with Marionette. Use
`CARGO_TARGET_DIR` on a writable build volume if the workspace volume cannot
allocate build metadata.

```sh
cargo build --offline --locked --release -p golden-fish-test --target x86_64-unknown-linux-gnu
suite=tools/golden-fish-test/rendering-targets/targets.py
gf="${CARGO_TARGET_DIR:-target}/x86_64-unknown-linux-gnu/release/golden-fish-test"
work=$(mktemp -d)
baseline=docs/browser/GF-RENDERING-TARGETS-01-results.json

python3 "$suite" verify
python3 "$suite" run --gf "$gf" --target wikipedia-rust --output "$work/wiki"
python3 "$suite" run --gf "$gf" --viewport 500x844 --output "$work/narrow"
python3 "$suite" run --gf "$gf" --target zen-night --viewport 1440x900 --output "$work/night"
python3 "$suite" run --gf "$gf" --output "$work/full"
python3 "$suite" report "$work/full/results.json" --baseline "$baseline" --output "$work/full/history.md"
python3 "$suite" compare "$baseline" "$work/full/results.json" > "$work/comparison.json"
```

Each `run` requires a new output directory. It emits JSON, a Markdown
report, input fixtures, engine diagnostics, and PNGs. Exit zero means the
requested screenshot sets were captured under the declared conditions and
the local server isolation checks passed. Structural, functional, and reftest
failures retain their individual status in the results. A missing executable
blocks its captures. The runner never installs a browser.

Add or update authorized inputs by reviewing the selected upstream revision
and updating the local files, [attribution](../../tools/golden-fish-test/rendering-targets/ATTRIBUTION.md),
and [manifest](../../tools/golden-fish-test/rendering-targets/manifest.json)
together. Use `sha256sum` on the changed files, enter each digest in
`files`, increment `revision`, and run `verify`. For upstream reftests keep
the declared reference relationship and check upstream prerequisites.
Capture the proposed edition into a new output directory and review PNGs,
DOM, styles and geometry against the earlier results. Keep the prior result
and its reference browser captures addressable. A new fixture or browser
version requires a deliberate baseline decision outside the runner.

## Inputs and measurement

| Target | Fixed scope | Viewports |
| --- | --- | --- |
| Wikipedia | Rust article revision 1393141492, with heading hierarchy, paragraphs, internal contents links, infobox, logo SVG, lists, and a 500 CSS px scroll checkpoint | 1280 × 720, 500 × 844 |
| CSS Zen Garden | Original Paper and Night designs with shared markup, local CSS imports, cascade, backgrounds, flex direction, and a responsive breakpoint | 1440 × 900, 500 × 844 |
| TodoMVC | TasteJS VanillaJS 1.3.1, plus an original event control covering input, submit, DOM insertion, class changes, external CSS after mutation, and removal | 800 × 600 |
| WPT | Two upstream Flexbox match pairs and one upstream infrastructure mismatch pair, plus an original mismatch control | 800 × 600 |

The server uses the GF-HARNESS-01 loopback adapter and Python's existing
static HTTP infrastructure. It binds a fixed IPv4 address and port in a
private network namespace containing only loopback. The server verifies the
collection hashes before serving exact routes from in-memory fixture bytes.
It sends explicit content types and a restrictive Content Security Policy.
Only the two curated script pages admit same-origin scripts in Firefox.
Static checkpoints serve the same document bytes with scripts disabled.
Golden Fish runs scripts only in the explicit SunJS fixture context.
Repository files, directory listings and attribution source files are
unavailable through the server.

Firefox uses headless Marionette protocol 3, a disposable browser profile,
100% zoom, scale 1, en-US, reduced motion and a light preference. Golden Fish
uses the light CPU canvas with scale 1, fixed CSS viewport and bundled
VecFont roles. Firefox uses the host font configuration. Both start at
document scroll zero. Firefox waits for document load, font readiness,
image decoding, finite document animations and two settled animation frames. Golden Fish captures the
settled retained scene after the fixture turn. The Firefox capture measures
the CSS layout viewport using the document's standards or quirks mode.
Firefox's minimum headless window permitted 500 CSS px width on this host.
Mobile device emulation, touch, RTL and web font qualification remain
outside the initial cases.

Cross-engine PNGs contain only the document viewport. Raw RGB differences
encode the absolute change in each channel. Reports include differing pixel
count and percentage, mean absolute channel delta, maximum channel delta and
region measurements. The measurement uses zero tolerance and applies no
cross-engine pass threshold. Geometry checks apply declared CSS-pixel
tolerances, including one pixel for specified dimensions affected by rounding.
System font metrics, font shaping and antialiasing can affect cross-engine
pixels. Selected geometry, style and DOM checks remain independently visible.

The WPT evaluator reads the declared exact match or mismatch link for the
selected pair. Each engine renders both documents internally. A match
requires equal RGB pixels, and a mismatch requires at least one differing
pixel. The runner supports one exact reference per input. The selected
fixtures need no optional fonts, JavaScript testharness or timed animation.
WPT fuzzy comparisons, multiple references, scripted tests and print are
future coverage. Independent minimum box widths and section-height checks
help identify cases where an engine omits the same intended feature in both
the test and reference.

## Evidence and limits

The host identifies as the Manjaro workstation described in
[GF-HARNESS-01](GF-HARNESS-01.md). The Manjaro release marker and pacman
package `manjaro-release 27.2-1` agree. The unowned OS release file says
Ubuntu 24.04 LTS. The kernel was `7.2.4-1-cachyos`, x86_64, with glibc
2.44 and no detected virtualization. Firefox was **162.0.2**, Gecko build
`20261221130345`, source revision `b9752a64d66f3a56ba7c6ae2811da23650f41a50`.
The archived result carries the full profile preferences and Fontconfig
resolution for generic font families. Golden Fish executable SHA-256 and
the dirty repository build identity are recorded per case.

- The Rust article HTML and CSS load locally in both engines. Golden Fish
  reports an SVG decoder rejection after a successful HTTP response, while
  Firefox decodes the image. Both engines have scrollable content and
  reach the 500 px checkpoint. Typography and line wrapping also differ.
- Both Zen styles exercise the same HTML, local imports and specificity.
  The wide Night sidebar placement fails in Golden Fish. Firefox
  applies the reversed flex order. The narrow sidebar assertions pass
  with the single-column declaration.
- Upstream TodoMVC passes Firefox's task creation, completion, filters,
  reload persistence and removal. SunJS stops at a syntax error in the
  unchanged `helpers.js` before executing the application. Later Golden
  Fish operations are recorded as `NOT_RUN`, with genuine diagnostic
  frames of the stopped state. Web Storage and hash navigation remain
  separate unsupported capabilities. The authored task control passes
  in both engines and verifies that the linked stylesheet still applies
  after a dynamic class change.
- Both Golden Fish WPT match relationships hold at the pixel level.
  The absolute-position test's inline flex box is too narrow. The
  horizontal-gap case omits the intended section height and visible flex
  items in Golden Fish in both documents. For the upstream mismatch,
  Golden Fish parses the `:root` rule but reports no implicit `html` or
  `body` elements and paints both documents white. The original block-paint
  mismatch control passes in both engines.
- Firefox diagnostics include selected DOM, computed styles, geometry,
  content dimensions and Resource/Navigation Timing. Golden Fish
  diagnostics include the actual arena, computed style and layout snapshots,
  retained scene bounds, load results, worker timing and SunJS errors.
  Firefox browser JavaScript exception collection was outside this capture
  path. Firefox's successful observed action checkpoints qualify its
  application behavior.

[RR-GF-BASELINE-01](RR-GF-BASELINE-01.md) supplies the browser document
pipeline and priorities. [GF-DOM-01](GF-DOM-01.md) currently has bounded
tree mutation, scoped lookup and coalesced updates. Linked sheets survive
mutation in the current production path. The retired harness limitation
was removed and rechecked by the local task control and the hosted linked
stylesheet test. [RR-SECURITY-01](RR-SECURITY-01.md) continues to govern
ordinary script admission and browser capabilities. The harness changes
only add diagnostic inspection and an opt-in frame after a failed fixture
step. Host testing used no production profile, native deployment, protected
generation 58 VM or SUNSTATE volume.

## Performance and history

Each case has three additional fresh Golden Fish workers and repeated
Firefox navigations in the case's disposable profile. The server always
sends `Cache-Control: no-store`. Sample measurement excludes detailed
Golden Fish inspection, which is enabled on the evidence frame. Reports
keep individual measurements plus median, minimum and maximum. Golden Fish
reports combined HTML parse and DOM construction, CSS parsing, style
resolution, layout, retained scene construction, CPU paint, encoding,
worker wall time and peak worker RSS. Interaction checkpoints also record
SunJS time and mutation flush time. Settled scene object, resource-byte and
DOM counts describe the retained workload. Firefox navigation timing is a
document-level measurement with different boundaries. Gecko stage timings,
peak memory, and browser-wide settled memory were outside this capture
path. Performance stays separate from visual and functional results.

Results identify the schema, source revision, harness, executable, fixture
revision, browser build, profile, viewport, font environment and per-case
contract hashes. The comparison labels new cases as expanded coverage and
changed inputs or expectations as changed contracts. A reference identity
or host change is explicit and suppresses direct cross-engine pixel deltas.
Timing deltas compare only same-environment, same-configuration samples of
equal size. Prior failures remain in the baseline.

The second offline run reproduced all 28 capture checkpoints. All 112
compared PNG hashes, visual measurements and case summaries matched. The
[repeatability record](GF-RENDERING-TARGETS-01/offline-repeatability.json)
and [historical comparison](GF-RENDERING-TARGETS-01/repeat-comparison.json)
retain the evidence independently of the transient run directory.

## Qualification

| Gate | Result | Evidence |
| --- | --- | --- |
| Local deterministic loading and authorized sources | PASS | Hash-verified collection, exact loopback requests, load logs and attribution. Golden Fish's SVG decode failure is an engine result. |
| Genuine captures, matched viewport and visual reporting | PASS | Both engines captured the same cases at four configured sizes. Raw RGB and side-by-side PNGs are linked in the report. |
| Structural and layout assertions | PASS | Executed independently in both engines. Baseline geometry, resource and reftest content failures are preserved. |
| Interactive qualification | PARTIAL | Firefox qualifies upstream TodoMVC. The bounded task control passes in both engines. Upstream TodoMVC stops at a SunJS syntax error. |
| Selected WPT integration | PASS | Three upstream reftest relationships exercised through Golden Fish and Firefox. One Golden Fish mismatch fails. Independent box checks expose incomplete matching results. |
| Historical comparison and offline repeatability | PASS | A second complete loopback-only run was compared with the preserved baseline. |
| Fixture isolation and GF-HARNESS-01 reuse | PASS | Five allowlist denial probes, both existing harness loopback fixtures, nine supported fixtures, and 12 hosted Rabbit SunJS integration tests. |
| Developer guide and agent instructions | PASS | Commands and review steps are linked from the harness guide and repository instructions. |
| Native guest and Rapid Rabbit window smoke | NOT_RUN | This milestone changes the host qualification runner and uses the existing production document pipeline. |

Persian or another RTL Wikipedia article, Example.com, Hacker News,
framework-based TodoMVC and additional WPT families remain deferred.
