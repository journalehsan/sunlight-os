# GF-WEBAPI-01 — Browser API foundations and original TodoMVC

**PARTIAL.** Golden Fish now exposes document-owned NodeList and HTMLCollection
objects in controlled SunJS sessions. The fixed TodoMVC helper, store and
model execute. The fourth script stops at the regular-expression literal in
`template.js:18:26` during lexing. Application initialization is **BLOCKED**.
Original application interaction and persistence are **NOT_RUN**. [Machine-readable results](GF-WEBAPI-01-results.json)

## Original TodoMVC

The GF-RENDERING-TARGETS-01 collection remains at `2026-12-27.2` and passed
all 37 file hash checks. Its TodoMVC is the locally preserved TasteJS
VanillaJS 1.3.1 fixture at revision
`d69828232d2ab3881d33d41d3a4df4ed7947c7d7`. The seven upstream application scripts,
the baseline's HTML and vendor CSS, licenses, and historical capture sequence
were used as checked in. The baseline attribution records the stylesheet
relocation and omission of the auxiliary network-facing common script
when the fixture was originally prepared. [Fixture attribution](../../tools/golden-fish-test/rendering-targets/ATTRIBUTION.md) · [Fixed target inputs](GF-RENDERING-TARGETS-01.md)

| Observed first failure | Classification | Progress in the next run |
| --- | --- | --- |
| `helpers.js:51:2` → `Reference: NodeList is not defined` | DOM interface | The helper assigns `Array.prototype.forEach` to `NodeList.prototype`. The real interface and generic array-like operations let it execute. |
| `store.js:48:15` → expected `;` in `for (var q in query)` | SunJS grammar | `for…in` uses object key order, inherited enumerable keys and existing scope rules. Ordinary updates and `typeof` also gained focused coverage. |
| `store.js:95:20` → unsupported keyword at `new Date()` | SunJS grammar | SunJS parses construction expressions and executes ordinary script constructors. The store script defines the function containing `new Date()`. That code path has yet to execute. The same script requires loose equality in task removal. |
| `template.js:18:26` → `Syntax: unsupported token` | SunJS lexer | The literal character-class expression with a global flag is the next blocker. The focused regexp fixture verifies the rejection before any script side effects. View, controller and entry script execution were not reached. |

The probe executes original scripts in load order and stops at the first
failure. The final run reports three successful script executions and one
error per attempt. Storage, template replacement, construction of the
application, rendering of task rows and window routing occur later. Source
inspection identifies future gaps including `RegExp` and replacement,
`Date`, JSON, more Array methods, `innerHTML`, `dataset`, inline-style property
updates, keyup and double-click events, the window load lifecycle, fragment
navigation and Web Storage. The fixture uses no Fetch or browser timer calls.
These later gaps come from the source audit. Their runtime order is unknown.

| Checkpoint at 800 × 600 | Golden Fish | Firefox 162.0.2 reference |
| --- | --- | --- |
| Document, styles and initial DOM | PASS | PASS |
| Script parsing and execution | PARTIAL, through `model.js` | PASS for measured app behavior |
| Application initialization | BLOCKED at `template.js:18:26` | PASS |
| Create a task | NOT_RUN | PASS |
| Create multiple tasks, edit a task | NOT_RUN | NOT_RUN in the fixed comparison |
| Complete a task | NOT_RUN | PASS |
| Filter active and completed tasks | NOT_RUN | PASS |
| Return to all tasks | NOT_RUN | NOT_RUN in the fixed comparison |
| Remove a task | NOT_RUN | PASS |
| Clear completed tasks | NOT_RUN | NOT_RUN in the fixed comparison |
| Reload and recover the expected completed task | NOT_RUN | PASS by reload type and recovered DOM |
| Direct persisted-record inspection, restart or crash recovery | NOT_RUN | NOT_RUN |

Each Golden Fish action checkpoint stopped at the script failure and
reported its remaining checks as `NOT_RUN`. The Firefox runner verified
the expected rendered task and DOM across a real reload. It did not sample
Firefox's console error count or raw storage records. The Golden Fish DOM,
computed styles, layout and pixels at the stop point match the reproduced
NodeList-failure baseline. At `ready`, 27.39% of Golden Fish and Firefox
viewport pixels differ at zero tolerance. [Golden Fish stopped at initialization](GF-WEBAPI-01/todo-ready-golden-fish.png) · [Current ready comparison](GF-WEBAPI-01/todo-ready-comparison.png) · [Preserved Firefox checkpoints](GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/)

## Web API compatibility matrix

| Surface | Status | Supported behavior and limits |
| --- | --- | --- |
| `NodeList` | PASS for the subset | Nonconstructible interface with an editable prototype. Indexed own reads, read-only length, `item()`, `forEach()` and explicit `keys()`, `values()` and `entries()` iterators. Symbol-based iteration and `for…of` remain unavailable. |
| Static and live lists | PASS | `querySelectorAll()` snapshots node IDs in tree order. `childNodes` is live and returns the same list for a given node. Snapshots and detached subtrees retain node identity and document ownership. |
| `HTMLCollection` | PARTIAL | Live `children`, `getElementsByTagName()` and `getElementsByClassName()`. Text and comment nodes do not create holes in element indices. `item()` and `namedItem()` read the current tree. Name-as-property lookup, namespaces and quirks-mode class matching are outside this subset. |
| DOM selector methods | PASS for the subset | Document and element selectors, `matches()` and `closest()` share Rapid Rabbit's CSS parser and matcher against the Golden Fish tree. HTML `tagName` and `ownerDocument` support delegation and identity. The existing selector grammar and traversal limits still apply. |
| Events and forms | PARTIAL | Boolean capture, at-target delivery, bubbling, non-bubbling focus and blur delegation, phase and target, listener removal, cancellation, input and checkbox state, keyboard `key` and legacy codes for supported control keys. Listener options objects, full keyboard release, double-click and complete HTML activation semantics remain outside this gate. |
| Window and document | PARTIAL | The fixture owns `window`, `document` and the existing Event interface. General Node and Element interface objects, window load and routing events are unavailable. |
| Location, History and fragment routing | NOT_RUN | The fixture has no script-driven navigation surface. Authority probes confirm that setting a privileged URL through `location` cannot open it. |
| Web Storage | NOT_RUN | No website storage backend is bound. Reload, restart, cross-profile isolation, quotas and crash durability require their own positive gates. |
| Timers and broader Web APIs | NOT_RUN | The limits suite records browser timers as unsupported. The release-viewer fixture's opt-in Fetch path and existing Tokio runtime do not grant page script authority. Ordinary Fetch, workers, WebSocket and IndexedDB were outside this milestone. |

Golden Fish owns the DOM arena. SunJS indexed host objects ask that arena's
document bridge for members. The live views hold a node ID and a filter.
Snapshot data and retained filter strings share a 512 KiB per-session
budget. The JS heap, host traversal budget and DOM node limit bound other
state. Cached wrappers are rooted per document, and iterators keep their
source collection data alive through GC. A stale render generation closes
its context and releases listeners, roots and pending completions. A Rust
regression checks foreign handles, detached identity, iterator retention and
release of snapshot bytes after collection. The authority fixture rejects
construction, forged receivers, writes to collection indices and privileged
capability lookups.

Event capture and bubbling run within the same dispatch path and existing
depth and listener caps. Capture follows the ancestor path even for a
non-bubbling focus event. Fixture events expose `isTrusted` as false and
synthetic dispatch does not trigger native activation. The event fixture
uses genuine host clicks and key input, checks current state apart from
original attributes and verifies listener removal.

SunJS's independent changes cover ordinary constructors, the supported
`for…in` forms, update expressions, `typeof`, loose equality and generic
Array `forEach` and `indexOf` on object receivers. Unsupported ECMAScript
types and grammar remain explicit. [DOM collections and event dispatch](https://dom.spec.whatwg.org/) · [Web IDL object bindings](https://webidl.spec.whatwg.org/) · [ECMAScript](https://tc39.es/ecma262/)

## Storage authorization

`DocumentSecurityContext` and `StorageKey` in Rapid Rabbit identify the
browser-selected profile and canonical origin. Storage authorization must
derive from that context and the browser's partition policy. A storage
binding would keep website keys and values inside the selected namespace
and revalidate document identity after navigation. A website key must
never become a native path or a service credential. Clearing an owned
namespace must be limited to that namespace.

The existing Sunlight KV path in Rabbit serves authenticated browser chrome
settings. State Storage separately authenticates native service callers
and scopes file operations to their authorized state. Neither path currently
provides a browser profile backend for website records. The controlled
fixture grants no persistent storage to HTTP loopback or opaque local
contexts. Its negative probe checks unavailable `localStorage`, navigation,
filesystem-like globals and ordinary `fetch`. The loopback suite confirms
resource admission still rejects origins outside the admitted address and
port. Positive write and reload recovery, restart recovery, storage failures,
per-origin quotas and cross-profile isolation remain unqualified. [RR-SECURITY-01](RR-SECURITY-01.md) · [Ownership boundaries](../architecture/ownership-boundaries.md) · [State Storage authorization](../../sunlight-state-storage/src/sdk.rs) · [HTML Web Storage](https://html.spec.whatwg.org/multipage/webstorage.html) · [HTML](https://html.spec.whatwg.org/) · [URL](https://url.spec.whatwg.org/) · [Fetch](https://fetch.spec.whatwg.org/)

## Regression and Wayland qualification

- 434 hosted tests passed across SunJS, Golden Fish and Rapid Rabbit with
  fixture scripting. The Node/V8 differential passed 96 cases and six
  runnable examples. The harness passed 17 supported and two loopback
  fixtures. Limits retained one blocked case, one timeout and two unsupported
  cases. The focused regexp rejection passed. [Console capture](GF-WEBAPI-01/linux-console.png)
- The complete fixed-target run captured 30 checkpoints at 14 target and
  viewport combinations. Every Golden Fish PNG and every Firefox PNG
  matched the corresponding GF-JS-01 run by SHA-256. The Firefox reference
  was Gecko build `20261221130345`. All five server isolation probes passed.
  Earlier CSS, viewport, geometry and reftest verdicts remain in their
  original reports. [GF-CSS-01](GF-CSS-01.md) · [GF-JS-01](GF-JS-01.md) · [Capture hashes and build identity](GF-WEBAPI-01-results.json)
- The repository launcher opened the original page in the actual Manjaro
  Wayland browser at 1000 × 720, with a temporary configuration and a
  loopback-only network namespace. The server observed requests for the
  document and both stylesheets. Ordinary navigation admitted zero scripts.
  Ctrl+T opened a tab and Ctrl+W restored the original frame byte-for-byte.
  The window closed and the browser exited. The Manjaro release marker and
  Hyprland 0.57.2 identify the session. The host's `/etc/os-release` still
  reports Ubuntu 24.04 LTS. [Original page](GF-WEBAPI-01/wayland-todo.png) · [New tab](GF-WEBAPI-01/wayland-new-tab.png) · [Compositor controls](https://wiki.hypr.land/0.57.0/configuring/core/dispatchers/)
- The repository's separate compiled Task List used real Wayland key and
  pointer delivery to add `webapi`, check it and delete it. Its independent
  harness fixture also passed add, checkbox and removal assertions. The
  screenshot series preserves those control states separately from upstream
  TodoMVC. [Added](GF-WEBAPI-01/wayland-task-added.png) · [Completed](GF-WEBAPI-01/wayland-task-completed.png) · [Removed](GF-WEBAPI-01/wayland-task-removed.png)
- Native release compile checks passed for the default browser and
  `js-dom-fixture`. The hosted engine-only library check passed. Native
  runtime is **NOT_RUN**. Generation 58 and SUNSTATE were outside the
  qualification.

## Performance and teardown

Each row uses 12 fresh release workers. Timings are wall-clock microseconds.
The collection workload performs 128 four-member DOM queries with wrapper
lookup, indexed reads, `item()` and array-like search. The delegation
workload includes event dispatch, callbacks, control changes and paint
publication. The TodoMVC measurement ends at the repeatable lexer failure.

| Workload and boundary | Median µs | p95 µs |
| --- | ---: | ---: |
| Collections, SunJS execution and checkpoint | 1,517.5 | 5,008 |
| Delegation and form input, all input turns combined | 3,953 | 5,317 |
| TodoMVC script startup through first failure | 540 | 937 |
| TodoMVC worker including resources and PNG | 11,983 | 16,471 |

Median resident memory before and after the collection session closed was
6,436,864 bytes. For the TodoMVC workers it was 8,093,696 bytes. The two
measurements were equal within each workload at the median. Heap and host
counts reached zero after session close in all three workloads, including
the collection workload's maximum 2,624 retained collection bytes, one
cached child collection and six wrappers. Linux RSS includes the allocator,
render state and the rest of the worker. Repeated navigation inside one
long-lived browser, full TodoMVC interaction latency, storage access and
timer scheduling have no measurements in this run.

Across the 14 fixed cases, the median of per-case median worker times moved
from 8,908 µs to 8,956 µs. Initial layout moved from 458.5 µs to 453.5 µs.
CPU paint moved from 575.5 µs to 630 µs. These are descriptive samples
from the shared host with three workers per case. They are separate from
the exact pixel checks and do not establish an isolated throughput delta.
[Performance records](GF-WEBAPI-01-results.json)

## Reproduction

```sh
host=x86_64-unknown-linux-gnu
cargo test --offline --locked --target "$host" -p sunlight-js -p golden-fish \
  -p rappid-rabbit --features rappid-rabbit/js-dom-fixture
cargo build --offline --locked --target "$host" -p sunlight-js-cli
python3 tools/test_sunjs_compare.py
cargo build --offline --locked --release --target "$host" -p golden-fish-test \
  -p rappid-rabbit --features rappid-rabbit/js-dom-fixture
gf=target/$host/release/golden-fish-test
fixture_dir=tools/golden-fish-test/fixtures
"$gf" suite "$fixture_dir/supported"
"$gf" bench "$fixture_dir/bench/webapi-collections.json" --repeat 12
"$gf" bench "$fixture_dir/supported/webapi/delegation.json" --repeat 12
runner=tools/golden-fish-test/rendering-targets/targets.py
python3 "$runner" verify
scratch=$(mktemp -d)
python3 "$runner" run --gf "$gf" --output "$scratch/fixed"
bash tools/build_native_std.sh check --offline --locked --release -p rappid-rabbit
bash tools/build_native_std.sh check --offline --locked --release -p rappid-rabbit \
  --features js-dom-fixture
```

The [harness guide](../../tools/golden-fish-test/README.md#resources-and-limits)
describes the loopback fixtures. For the original startup workload, repeat
the generated `todomvc-vanillajs/800x600/ready/fixture.json` with `bench`
against the preserved site on an authorized loopback port. Its expected
result is the recorded lexing failure until SunJS can parse the literal.
