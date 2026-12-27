# GF-CSS-01 — CSS layout and stylesheet acquisition

**PARTIAL overall.** The wide Zen Garden Night sidebar, both Flexbox reftests'
independent geometry checks, and the WPT root-background mismatch now pass.
On the Manjaro workstation, concurrent linked stylesheet acquisition reduced
the median cold fixture's stylesheet window from 572.9 to 422.0 ms and its
first document presentation from 1,006.0 to 805.8 ms. The Manjaro homepage
derivative still lacks Grid tracks and WebP decoding.

[Results JSON](GF-CSS-01-results.json) · [Capture report](GF-CSS-01/targets.md) ·
[Historical comparison](GF-CSS-01/comparison.json) ·
[Compatibility baseline](GF-RENDERING-TARGETS-01.md)

## Fixed target comparison

The host reported Manjaro release package 27.2-1, Hyprland 0.57.2-5, glibc
2.44 and kernel 7.2.4-1-cachyos. The unowned OS release file reported Ubuntu
24.04 LTS. The installed Firefox was 162.0.2 with Gecko build
`20261221130345`. Reference preferences, Fontconfig resolution, viewport
sizes and executable SHA-256 values are in the results. The archived and
updated executables were used in a private loopback-only network namespace.

The original 32 fixture files and nine target contracts match their recorded
hashes. The baseline replay reproduced all 112 PNG hashes from 28 checkpoints.
The updated original-target runs reproduced all 112 hashes across two runs.
The final run verified each new Firefox capture against the 28 archived
Firefox PNGs before comparison. The light theme, scale 1, and narrow
500 × 844 viewport were preserved. Cross-engine counts include differences
in bundled VecFont and Firefox's system typography. [Repeatability](GF-CSS-01/repeatability.json)

| Target or metric | Baseline | Updated | Change |
| --- | ---: | ---: | ---: |
| Wikipedia Rust, 1280 × 720, differing RGB pixels | 21.82% | 21.82% | 0.00 pp |
| Wikipedia Rust, 500 × 844 | 18.62% | 18.62% | 0.00 pp |
| Zen Paper, 1440 × 900 | 19.72% | 4.91% | −14.81 pp |
| Zen Paper, 500 × 844 | 21.51% | 21.51% | 0.00 pp |
| Zen Night, 1440 × 900 | 27.00% | 4.90% | −22.10 pp |
| Zen Night, 500 × 844 | 21.48% | 21.48% | 0.00 pp |
| Upstream TodoMVC, 800 × 600, initial | 29.04% | 29.04% | 0.00 pp |
| Upstream TodoMVC application checkpoints | 0/7 | 0/7 | 0 |
| Authored task control, 800 × 600, initial | 2.87% | 2.87% | 0.00 pp |
| Authored task control interaction checkpoints | 3/3 | 3/3 | 0 |
| WPT inline flex and positioned items | 0.59% | 0.09% | −0.49 pp |
| WPT horizontal flex gap | 17.23% | 2.70% | −14.53 pp |
| WPT root-background mismatch, initial | 100.00% | 0.00% | −100.00 pp |
| Authored mismatch control, initial | 0.64% | 0.00% | −0.64 pp |
| Upstream WPT raster match relationships | 2/2 | 2/2 | 0 |
| Upstream WPT raster mismatch relationships | 0/1 | 1/1 | +1 |
| Existing independent WPT geometry checks | 0/3 | 3/3 | +3 |
| Wide Night sidebar geometry check | 0/1 | 1/1 | +1 |

The percentages use the first capture for each viewport. The full report
keeps scroll and interaction captures, resource outcomes, geometry, paint
output and timings per checkpoint. The newly added WPT checks independently
confirm 248 × 100 item boxes and 20 px gutters in both horizontal-gap
documents, and exactly 100 px between the outer in-flow flex items in both
positioning documents. All eight supplemental checks passed in each engine.

## Layout investigation

- **Zen Garden.** The DOM, imported base styles and more specific Night styles
  were available throughout the baseline. At the wide viewport,
  `#composition` is an in-flow flex box. Night's computed `row-reverse`
  fell through to row layout, and the `flex` shorthand was discarded in both
  designs. The shared formatter now reverses the main coordinate axis,
  preserves DOM traversal, uses item bases and resolves flexible row widths.
  Night's used sidebar x and width are 24 and 232 px, and the content starts
  at x=276 px. Firefox has the same horizontal measurements. The media rule
  switches to ordinary block layout at the narrow viewport. [Baseline Night](GF-RENDERING-TARGETS-01/zen-night/1440x900/initial/side-by-side.png) · [Updated Night](GF-CSS-01/zen-night/1440x900/initial/side-by-side.png) · [Updated Paper](GF-CSS-01/zen-paper/1440x900/initial/side-by-side.png)
- **WPT inline flex.** The baseline treated `inline-flex` as inline-block,
  which bypassed flex intrinsic measurement. The test and reference now
  use a 119 px wide atomic inline flex box in Golden Fish. Firefox measures
  about 120.28 px with its font metrics. Absolute and fixed children stay out
  of the intrinsic size and contribute no additional gap. Their static
  positions still differ from Firefox in this case, and the empty boxes draw
  no pixels. [Inline flex comparison](GF-CSS-01/wpt-flex-gap-position/800x600/initial/side-by-side.png)
- **WPT horizontal gap.** The baseline discarded `block-size`,
  `margin-inline-start` and `flex`. Both sides of the match were effectively
  empty. The updated test's `gap` and the reference's logical margin give the
  same measured x coordinates of 8, 276 and 544 px. Each item measures
  248 × 100 px. The section y coordinate differs by about 5.2 px because of the
  text and block geometry above it. [Horizontal gap comparison](GF-CSS-01/wpt-flex-gap-horizontal/800x600/initial/side-by-side.png)
- **WPT mismatch.** Golden Fish parsed the `:root` rule but the metadata-only
  page and reference lacked an element root. The browser document entry point
  now supplies omitted `html`, `head` and `body` elements within the DOM
  budget. The root background reaches the existing viewport painter, yielding
  green for the test and red for its reference. [Mismatch comparison](GF-CSS-01/wpt-mismatch-control/800x600/reftest-golden-fish/side-by-side.png)
- **Wikipedia and TodoMVC.** Wikipedia's CSS and document geometry remain
  usable, including the 500 px scroll checkpoint. The Rust logo responds
  successfully to HTTP and the production SVG decoder rejects it. Upstream
  TodoMVC still stops in `helpers.js` with a SunJS syntax error. Its later
  actions remain unexecuted. The authored control still exercises DOM
  insertion, class changes and linked stylesheet preservation in the explicit
  SunJS fixture context. [Wikipedia comparison](GF-CSS-01/wikipedia-rust/1280x720/scroll/side-by-side.png) · [Task control](GF-CSS-01/todo-event-control/800x600/toggle/side-by-side.png)

## CSS compatibility matrix

| Feature | Parsing and computed style | Used layout | Render evidence and limits |
| --- | --- | --- | --- |
| Cascade, selectors, inheritance | Existing selectors and ordered sheets. Case-insensitive property names, optional space in `! important`, and inline styles compared using the same cascade key. | Existing class mutation and viewport reflow. | Inline normal versus author important and ordered linked sheets pass. Cascade layers, full selector grammar and general pseudo-state handling remain open. |
| Box sizes and values | Typed width and height values, min/max constraints, existing relative units and percentages. Invalid supported-size declarations preserve earlier valid winners. | Border/content box constraints and percentage width covered. | Narrow fixture validates padding, border and percentage width. Indefinite percentage heights and complete function/value grammar remain open. |
| Logical dimensions and margins | Inline/block sizes and inline start/end margins map to physical cascade slots in horizontal LTR. | Same used-value and margin paths as physical properties. | WPT logical height and start margins pass. RTL and vertical writing-mode mapping remain open. |
| Normal flow, positioning and overflow | Existing block, inline, float, clear, positioning and overflow declarations. | Atomic inline flex shares inline formatting. The existing containing-block and clipping paths are exercised. | Explicit absolute offsets and clip checks pass. Empty flex children with auto insets show a static-position gap. Float, stacking and independent element scrolling are partial. |
| Flexbox | `flex` expansion, item factors and bases, `inline-flex`, four directions, gap and existing alignment. | Single-line row grow/shrink and min/max resolution, cross-axis stretch and reversed placement. | Zen layouts and both WPT pairs pass. Column main-size distribution, wrapping, percentage gaps, anonymous text items and full alignment semantics remain partial. |
| Media queries and responsive images | Existing width queries and loaded sheet reevaluation. | Wide reversal and narrow stacking, local viewport resize, percentage widths. | Conditional imports discovered only after resize and full responsive image selection remain open. |
| Grid | The display keyword is retained. Grid track properties are unsupported. | Existing block fallback places children in flow. | Manjaro's wide two-column geometry fails. |
| Text and image formats | Existing font roles and image decoders. | Existing text measurement and intrinsic image sizing. | VecFont stays shared with Sunlight UI. Web fonts, broad bidi/shaping coverage and WebP remain open. The Wikipedia SVG needs separate decoder work. |

Applicable semantics came from the published specifications for
[Cascade](https://www.w3.org/TR/css-cascade-5/), [Selectors](https://www.w3.org/TR/selectors-4/),
[Values and Units](https://www.w3.org/TR/css-values-4/), [Box Model](https://www.w3.org/TR/css-box-4/),
[Sizing](https://www.w3.org/TR/css-sizing-3/), [Visual Formatting](https://www.w3.org/TR/CSS22/visuren.html),
[Positioned Layout](https://www.w3.org/TR/css-position-3/), [Flexbox](https://www.w3.org/TR/css-flexbox-1/),
[Grid](https://www.w3.org/TR/css-grid-1/), [Media Queries](https://www.w3.org/TR/mediaqueries-4/),
[Overflow](https://www.w3.org/TR/css-overflow-3/) and [Logical Properties](https://www.w3.org/TR/css-logical-1/).
The page entry point follows the document-element defaults from the
[HTML parser](https://html.spec.whatwg.org/multipage/parsing.html#the-initial-insertion-mode) for the covered cases.

## Manjaro homepage

The [Apache-licensed static derivative](../../tools/golden-fish-test/rendering-targets/ATTRIBUTION.md#manjaro-homepage-derivative)
uses the pinned upstream navigation and introductory sections with two original
WebP assets. Its CSS and bytes are served identically to both engines.
The wide layout passes 9 of 12 checks, and narrow passes 10 of 12. The two
WebP decode checks fail at both sizes. The wide hero column assertion also
fails because the desktop image box flows below the copy. Narrow stacking,
navigation bounds and local stylesheet application pass. Firefox passes all
12 checks at each size. Raw differing pixel ratios are 73.36% wide and
62.78% narrow. The static adaptation excludes the upstream search, navigation
application, company photo, full footer and web fonts.
[Wide comparison](GF-CSS-01/manjaro-homepage/1440x900/initial/side-by-side.png) · [Narrow comparison](GF-CSS-01/manjaro-homepage/500x844/initial/side-by-side.png)

## Resource scheduling and invalidation

Rapid Rabbit discovers links after HTML retrieval and builds one document
snapshot. On Linux, a navigation runs its existing blocking pipeline on Tokio
and can start one next linked sheet on the same blocking pool. The ordinary
Linux navigation pool admits one navigation and reserves its second blocking
thread for lookahead. Existing image workers and shared-pool mode retain their
bounded execution. Imports depend on the fetched parent's base URL and media
condition. Imports, parsing, and the ordered linked-sheet projection resolve
on the document worker. A prefetched response carries only transport results
and enters the same document-local cache and import budget on consumption.
The transport uses the existing Fetch request path, byte and redirect limits,
TLS checks, Content Shield URL policy and navigation lifetime.

Embedded and linked sheets still merge in document order. The worker test
forces the second stylesheet to respond first and asserts that its later
source position sets the width to 140 px. The current request is joined on
the blocking worker. This keeps networking, CSS parsing and the first layout
off the Wayland event loop. CSS reaches the user in one styled snapshot.
Image metadata and decoded pixels continue to use the existing presentation
path and revision checks. Image requests retain the existing visibility
priority and serial lane. Fonts and a cross-navigation HTTP cache remain
outside the current implementation.

Superseding, stopping or closing a document cancels its request policy and
invalidates publication. Existing blocking sockets may settle at response
or timeout. In the live delayed case, two requests were already on the wire,
the third stayed unstarted, and the closed worker's result was discarded.
The remaining tab presented its own start page. This preserves the
[RR-SECURITY-01](RR-SECURITY-01.md) admission boundary and
[GF-DOM-01](GF-DOM-01.md) linked-sheet invalidation contract.
[Worker tests](GF-CSS-01/stylesheet-worker-tests.txt) · [Cancellation HTTP trace](GF-CSS-01/wayland/cancellation-http.txt) · [Browser trace](GF-CSS-01/wayland/cancellation-trace.txt)

## Cold Wayland performance

Ten fresh browser processes per build ran against the same deterministic,
local, `no-store` workload. The document served after 30 ms, four sheets
used delays of 220, 80, 200 and 70 ms, and one image used 100 ms. A duplicate
linked-sheet URL produced one request in each sample. Median and nearest-rank
p95 are in milliseconds unless marked. Resource windows are observed at
the server. Presentation milestones come from the production browser.
[Baseline samples](GF-CSS-01/performance-before.json) · [Updated samples](GF-CSS-01/performance-after.json)

| Metric | Baseline median / p95 | Updated median / p95 | Median change |
| --- | ---: | ---: | ---: |
| Document response | 30.26 / 30.37 | 30.30 / 30.46 | +0.04 ms |
| Linked stylesheet window | 572.91 / 573.46 | 422.00 / 422.98 | −150.91 ms (26.3%) |
| Image response | 100.44 / 100.90 | 100.47 / 100.66 | +0.04 ms |
| First styled document | 1,005.98 / 1,009.81 | 805.85 / 806.42 | −200.13 ms (19.9%) |
| Resource scheduler ready | 1,404.92 / 1,408.22 | 1,204.38 / 1,205.35 | −200.54 ms (14.3%) |
| Visible image presentation complete | 1,607.02 / 1,610.56 | 1,406.55 / 1,408.30 | −200.47 ms (12.5%) |
| Maximum in-flight requests | 1 / 1 | 2 / 2 | +1 |
| Style and cosmetic work | 6.5 / 11 | 8.5 / 11 | +2.0 ms |
| Layout (whole-ms trace) | 0 / 0 | 0 / 0 | 0 ms |
| Process CPU to complete presentation | 70 / 80 | 70 / 80 | 0 ms |
| Peak process RSS (MiB) | 25.50 / 26.76 | 25.78 / 26.90 | +0.28 MiB |
| Settled process RSS (MiB) | 25.50 / 26.76 | 25.78 / 26.90 | +0.28 MiB |

Browser `page-ready` is a resource-scheduler milestone. Visible completion
occurs later, after the image reaches the displayed frame. Server requests
settled in every measured sample. Median CPU delta during the next 250 ms was
zero at the Linux process-accounting resolution, and raw results include
thread and descriptor counts. The fixed-target harness also records parse,
style, layout, paint, encoding, worker wall time and peak RSS for three
fresh workers per viewport. The cold browser test measures the combined
user-visible path. Warm HTTP cache, network font retrieval, quantitative
input latency and isolated Wayland paint timings remain **NOT_RUN**.

## Linux and native qualification

The actual launcher ran Rapid Rabbit with `DISPLAY` unset under Hyprland.
Native Wayland screenshots cover [Wikipedia](GF-CSS-01/wayland/wikipedia.png),
[scrolled Wikipedia](GF-CSS-01/wayland/wikipedia-scrolled.png),
[Night wide](GF-CSS-01/wayland/zen-night-wide.png),
[Night narrow](GF-CSS-01/wayland/zen-night-narrow.png),
[Manjaro wide](GF-CSS-01/wayland/manjaro-wide.png),
[Manjaro narrow](GF-CSS-01/wayland/manjaro-narrow.png), and the
[ordinary task document](GF-CSS-01/wayland/tasks.png).
The Wikipedia and narrow document crops exactly match headless output. Both
wide crops show a residual 20 × 24 cursor region. Browser tabs [switched](GF-CSS-01/wayland/loading-tab-switched.png),
[refocused](GF-CSS-01/wayland/loading-tab-focused.png) and
[closed during loading](GF-CSS-01/wayland/loading-tab-closed.png).
Dynamic task changes were qualified in the explicit fixture engine.
[Matched Wayland output](GF-CSS-01/wayland/matched-output.json)

| Gate | Result | Evidence |
| --- | --- | --- |
| Layout, positioning, box size, cascade and responsive subset | PASS | Existing fixtures plus `css-flex-axes-and-sizing`, WPT checks and matched wide/narrow captures. |
| Fixed-target comparison and determinism | PASS | Nine historical targets, 12 original viewport combinations, 28 original checkpoint pairs, separate Manjaro captures. |
| Manjaro fixture integration and page compatibility | PARTIAL | Licensed fixture and reference integration passed. Wide Grid and both WebP assets fail in Golden Fish. |
| Dynamic styles, linked sheets and security regressions | PASS | Task control, hosted SunJS and origin tests, two loopback harness fixtures, cancellation and stale publication regressions. |
| Bounded Linux concurrency and source order | PASS | Maximum two in-flight requests on the fixture, reversed stylesheet completion test, correct used width and settlement. |
| Performance qualification | PARTIAL | Cold resource and presentation metrics measured. Warm cache and quantitative interaction timing remain open. |
| Linux Wayland operation | PASS | Real launcher, production canvas, scroll, resize, tab switch and close while loading. |
| Native compile | PASS | Native std overlay with the SunJS fixture enabled in the isolated milestone source. |
| Native runtime | NOT_RUN | Protected generation 58 and SUNSTATE were outside qualification. |

Qualification used an isolated copy of the milestone's browser sources for the
final build and scheduler tests while independent Find and menu edits were in
progress in the shared checkout. The engine sources and fixtures were shared.
The Wayland target screenshots used the earlier engine-equivalent release
build, and the cancellation smoke and final benchmark used the final isolated
release build. Both hashes are in the results. A subsequent combined checkout run passed
389 Golden Fish and Rapid Rabbit tests, including the concurrent UI tests.
[Native build](GF-CSS-01/native-check.txt) · [Isolated host tests](GF-CSS-01/host-tests.txt) · [Combined host tests](GF-CSS-01/combined-host-tests.txt) ·
[Supported fixtures](GF-CSS-01/harness-supported.json) · [Loopback fixtures](GF-CSS-01/harness-loopback.json)

## Reproduction

Run the headless qualification from the repository root with the installed
Firefox, pinned toolchain and existing Cargo cache.

```sh
cargo build --offline --locked --release -p golden-fish-test --target x86_64-unknown-linux-gnu
gf=target/x86_64-unknown-linux-gnu/release/golden-fish-test
fixtures=tools/golden-fish-test/fixtures
suite=tools/golden-fish-test/rendering-targets
out=$(mktemp -d)
"$gf" run "$fixtures/supported/layout/flex-axes.json" --artifacts "$out/flex"
"$gf" suite "$fixtures/supported" --artifacts "$out/supported"
python3 "$suite/targets.py" verify
python3 "$suite/targets.py" run --gf "$gf" --output "$out/fixed" \
  --reference-baseline docs/browser/GF-RENDERING-TARGETS-01-results.json
```

With a live Wayland session, pass the saved before and after release
executables to the same loopback workload. Each command creates a new
result directory with the raw request timeline and browser trace.

```sh
python3 "$suite/resource-bench.py" /path/to/rabbit-before "$out/before" --repeat 10
python3 "$suite/resource-bench.py" /path/to/rabbit-after "$out/after" --repeat 10
```
