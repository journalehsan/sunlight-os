# Golden Fish test harness

Build the standalone Linux executable from the repository root. It uses
Golden Fish's parser and DOM, Rapid Rabbit's CSS and layout, Sunlight UI's
production document painter, and the explicit SunJS fixture bridge.

```sh
cargo build --offline --locked --release -p golden-fish-test --target x86_64-unknown-linux-gnu
gf=target/x86_64-unknown-linux-gnu/release/golden-fish-test
fixtures=tools/golden-fish-test/fixtures
out=$(mktemp -d)
env -u DISPLAY -u WAYLAND_DISPLAY -u XDG_RUNTIME_DIR "$gf" suite "$fixtures/supported" \
  --artifacts "$out/supported" > "$out/supported.json"
jq '.summary' "$out/supported.json"
```

The build needs the pinned Rust toolchain and the repository's existing Cargo
dependencies in the cache. Local runs need Linux `openat2` and procfs. They use
the bundled Rabbit fonts and a CPU buffer, and work without a compositor or
a running browser. See [GF-HARNESS-01](../../docs/browser/GF-HARNESS-01.md) for
environment, compatibility and integration evidence.

## Inspect and test a change

```sh
"$gf" inspect "$fixtures/supported/css/cascade.html"
"$gf" dom "$fixtures/supported/css/cascade.html" --selector '#row'
"$gf" style "$fixtures/supported/css/cascade.html" --selector '#marked' \
  | jq '.inspection.elements[].computed[] | select(.property == "width")'
"$gf" layout "$fixtures/supported/css/cascade.html" --selector '#marked' --width 320 --height 160
"$gf" render "$fixtures/supported/rendering/scene.html" --width 300 --height 160 \
  --output "$out/scene.png"
"$gf" run "$fixtures/supported/javascript/events.json" --inspect dom --selector '#result' \
  --artifacts "$out/events" > "$out/events.json"
"$gf" suite "$fixtures/supported/css"
"$gf" run "$fixtures/supported/rendering/scene.json" --artifacts "$out/visual" \
  > "$out/visual.json"
"$gf" bench "$fixtures/supported/rendering/scene.json" --repeat 10 --artifacts "$out/bench" \
  > "$out/bench.json"
jq '.timing_statistics_us' "$out/bench.json"
jq '.checks[] | select(.outcome != "PASS")' "$out/visual.json"
```

Direct commands default to 800 × 600. Use `--scroll-y` for vertical offset
and `--background transparent` for a clear initial buffer. Authored page
backgrounds can cover that buffer. Render at one raster pixel per CSS pixel.
Standalone viewport sizes are the content viewport, excluding browser chrome
and its scrollbar gutter.

DOM output uses document-local arena IDs. IDs survive in-place changes
within a fixture generation. Output shows connected nodes and the selected
subtree. Records can point to parents outside the selected subtree. Layout
box IDs are per layout pass. Coordinates use document CSS pixels, with a
top-left origin and axes pointing right and down. Layout reports fractional
boxes and text fragments. Retained scene records separately expose integer
paint bounds, clipping and paint order. Document scroll range is available.
Element-local scroll containers and independent text line boxes are outside
this diagnostic contract.

The style view reports authored embedded and cached external source text,
inline attributes, parsed rules, cascade participants and winning computed
values. Retained raw tokens appear separately. A computed percentage is
still relative. Use a geometry assertion for its used size. Unknown or
unresolved properties produce `UNSUPPORTED` when asserted. A parsed
`display: grid` keyword can be visible even when the layout falls back.

## Fixtures

Use [fixture.schema.json](fixture.schema.json) and the [examples](fixtures/).
The CLI rejects unknown fields. `document` is a relative file name, an
`{"inline":"…" }` object or an opt-in `{"loopback":"/path"}` object.
Viewport dimensions are 1–2048. `requires` names declared capabilities,
listed by `golden-fish-test capabilities`. An unsupported requirement stops
the fixture before document evaluation.

Steps run in order, followed by final assertions and any visual comparison.
Use `check` for an intermediate assertion. Direct step failure leaves
dependent steps and assertions `NOT_RUN`. For selectors requiring one node,
zero or multiple matches fail. `count` and `exists` deliberately allow any
number of matches. `children` compares the ordered immediate *element*
children. `parent` compares the immediate parent. `text` compares the
engine's concatenated descendant text exactly. A missing attribute compares
equal to JSON `null`. Geometry uses the selected box and absolute tolerance
in CSS pixels (default zero). Containment and relative position compare
border-box edges, with touching edges allowed. A resource assertion matches
the exact spelling in the report and requires all matching records to have
the stated status. Unexpected failed loads affect the fixture's outcome.

`run_scripts` explicitly executes ordinary classic inline and external
script sources in connected DOM order, once per fixture. Direct commands
never execute scripts. Use `eval` for a source snippet, with a tagged
primitive expectation such as `{"kind":"number","value":42}` or an expected
error kind such as `"exception"` or `"limit"`. `click` dispatches through
the fixture host by element identity. `click_at` first uses DocumentCanvas
hit testing. Use `key` and `text` for fixture-host keyboard and text input.
Buttons and keyboard activation can dispatch form events. Resize calls the
production viewport-update path. Scroll affects viewport paint and hit tests.
The fixture bridge handles focus and form events, and has no ordinary
navigation, pointer-move events, browser timers or general Web API
scheduling. SunJS drains its own Promise jobs at the turn checkpoint before
the fixture host publishes DOM changes. `complete` delivers one existing
`fixtureAuthorize` callback. `settle` checks that the pipeline has no
pending fixture callbacks. Pending callbacks at end of execution produce `BLOCKED`.
SunJS is a language subset, and the fixture DOM API has its own narrower
selector grammar.

An `eval` error includes its stage, kind and source location. A failed
`run_scripts` includes the scripts attempted before the stop and the
structured diagnostic for the failing script. Array and object workloads can
assert a primitive predicate over their values, including identity and holes.
Reports measure SunJS lexing, parsing, execution with the Promise checkpoint,
DOM publication, input turns and explicit completions. Script-session counts
cover live heap objects and environments, DOM wrapper roots, listeners,
completions and Promise jobs before and after close. Worker RSS is
process-wide and includes memory owned by the document and renderer.

## Resources and limits

A local fixture's resource root is the directory containing its JSON.
For direct commands it is the HTML file's directory. Relative CSS imports,
classic scripts, and images use Rabbit's URL resolver. A root-relative URL
is rooted in the fixture tree. The local adapter denies external schemes,
encoded path components, attempts to leave the root, symlinks, and
nonregular files. Local web fonts are outside Rabbit's supported paint path.
The CPU painter uses resident local images and the existing bounded
raster/SVG decoders.

To opt in to an HTTP fixture, start a dedicated static server bound to
IPv4 loopback in a second terminal and pass its port to the runner.

```sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory tools/golden-fish-test/fixtures
```

```sh
"$gf" suite "$fixtures/loopback" --loopback-port 8765 --artifacts "$out/loopback"
```

The HTTP adapter allows GETs and redirects on the selected numeric loopback
origin through Rabbit's shared fetch library. External destinations are
denied before transport. The opt-in applies only to fixtures with a loopback
document. SunJS receives no fetch, file, native service, or credential
capability in this harness.

Each fixture runs in a separate worker with a default deadline of 5000 ms,
512 KiB HTML, 4 MiB subresources, 32 load attempts, and a 384 MiB address-space
limit. Fixture budgets may reduce or adjust these within the schema bounds.
Engine parsing, CSS, image, DOM host and SunJS fuel limits still apply.
The supervisor kills and reaps a worker over its deadline. RSS, CPU time
and stage durations are measured per worker. The process arrangement contains
runaway fixtures. It does not qualify a production browser sandbox.

## Visual results and references

A fixture's `render.reference` names a reviewed local PNG. Reports distinguish
`actual.png`, the reference, and `diff.png` under the selected artifact
directory. Outputs use create-new semantics. Use a new directory for
repeated comparisons. The diff marks pixels exceeding the tolerance in
magenta and leaves the remaining pixels transparent. A size mismatch fails
before pixel comparison.

Comparison uses straight-alpha RGBA8 and includes all four channels. A pixel
differs if any absolute channel delta exceeds `channel_tolerance`. A run
passes if the fraction of differing pixels is at most
`max_differing_fraction`. Both values default to zero. Prefer geometry and
style assertions for correctness. Use tolerance only where a reviewed
rasterization difference warrants it.

To create or update a reference, render a candidate to a new file, inspect it
with the actual DOM/layout evidence, and compare the candidate against the
previous reference. Copy the reviewed candidate to the fixture's reference
path as a deliberate source edit. Review the PNG change with the fixture,
then rerun the comparison. The runner never updates references.

The JSON root contains outcomes, build and binary identity, viewport,
checks, measurements and outputs. `bench` reports median and nearest-rank
p95 from successful samples. Initial layout, retained scene construction,
CPU painting, pixel conversion and PNG encoding/writing are separate stages.
Use release builds for comparable results.

| Exit | Meaning |
| --- | --- |
| 0 | All requested checks passed |
| 1 | Assertion, visual or fixture validation failure |
| 2 | CLI usage error |
| 3 | Unsupported, blocked or no fixture ran |
| 4 | Worker timeout |

An aggregate preserves all individual outcomes. For exit status, timeout
takes precedence over failure, then blocked, unsupported and not run. The
[`limits` suite](fixtures/limits/) intentionally returns nonzero. Its reports
distinguish Grid, timers, unresolved callbacks and process timeout.

## Fixed rendering targets

Use the [rendering targets guide](../../docs/browser/GF-RENDERING-TARGETS-01.md)
for offline Golden Fish and Firefox comparisons, fixed target attribution
and baseline review. The suite calls `run --inspect all` for one coherent
DOM, style and layout snapshot of the painted state. Setting
`render.capture_on_step_failure` saves the actual stopped frame. The failed
step and dependent `NOT_RUN` checks remain in the report.
