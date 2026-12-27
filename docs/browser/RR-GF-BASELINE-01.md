# RR-GF-BASELINE-01 — Rapid Rabbit and Golden Fish baseline

Status: **PARTIAL**. This document records the repository and host evidence
available on 27 December 2026. It does not claim standards compliance or
unrestricted browsing.

## Executive result

Rapid Rabbit is a native Sunlight UI browser application with a browser-owned
toolbar/tab/navigation state and a Golden Fish HTML pipeline. On the declared
Manjaro (Arch-based) workstation it can be built for Linux and can use the
native Wayland path under Hyprland. The checked-out environment reports an
Ubuntu-compatible `/etc/os-release`; that value is retained as an observation,
not used to overwrite the user's declared distribution.

Golden Fish is currently an owned HTML parser and DOM arena. It does not own
CSS, layout, painting, JavaScript, networking, storage, or navigation. Rabbit
adapts the DOM into its CSS/layout/render pipeline. The default Rabbit build
does not execute scripts found in ordinary documents. SunJS and the DOM bridge
are opt-in trusted-fixture capabilities (`js-dom-fixture`), so the Todo,
Fetch, and persistence pages in the local fixture suite intentionally expose
that boundary.

The next milestone should be **RR-SECURITY-01**, followed by a narrowly scoped
**GF-DOM-01**. Remote script admission, origin isolation, mutation invalidation,
and a safe event/task model are prerequisites for calling Rabbit an everyday
browser. CSS breadth and Web APIs should follow those foundations rather than
being enabled through fixture-specific exceptions.

## Reproduction

```sh
./tools/rabbit_baseline.sh
```

The script runs locked host tests, builds the release Linux executable, prints
the revision and artifact hash, and reports the active Wayland environment. It
does not replace the native SunlightOS build. For the native application build
use `bash tools/build_rappid_rabbit.sh`; that command produces an embedded
SunlightOS artifact but does not establish guest execution.

Serve deterministic fixtures with:

```sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory rappid-rabbit/fixtures/rr-gf-baseline
```

Launch the built executable with `env -u DISPLAY WAYLAND_DEBUG=1` and open
`http://127.0.0.1:8765/static.html`. Capture a screenshot only from the actual
Rabbit Wayland surface. Scripted pages must be tested through the existing
explicit trusted fixture harness; do not enable ordinary page scripts.

## Architecture inventory

| Area | Owner and evidence | Baseline status |
|---|---|---|
| Browser application | `rappid-rabbit/src/main.rs`, `browser_ui.rs`, `chrome.rs`, `document_lifecycle.rs` | Implemented; host build/test qualified |
| HTML parser and DOM | `golden-fish/src/parser.rs`, `document.rs`, `node.rs` | Implemented; unit-test qualified |
| CSS and selectors | `rappid-rabbit/src/css.rs` | Implemented subset; broad web compatibility unqualified |
| Layout | `rappid-rabbit/src/layout.rs` plus `layout/` | Implemented block/inline/table/flex-related paths; Grid and edge cases unqualified |
| Paint | `rappid-rabbit/src/render.rs`, shared `sunlight-ui` `DocumentCanvas` | Implemented; genuine pixel qualification requires captured Wayland evidence |
| JavaScript | `sunlight-js`; Rabbit `dom_fixture.rs` | Language/runtime exists; ordinary navigation intentionally disabled |
| HTTP/TLS | `sunlight-fetch`, `sunlight-tls`, `sunlight-http` | Shared transport exists; controlled local HTTP/HTTPS qualification required |
| UI platform | `sunlight-ui`, `sunlight-ui-wayland`, Display IPC | Native Wayland path exists; no external WebView used |
| Images/SVG/PDF | Rabbit `images.rs`, `svg.rs`, `pdf.rs`; `sunlight-docserv` | PNG/JPEG/SVG/PDF paths exist; HTML media integration incomplete |
| Persistence | Rabbit content-shield settings and browser state paths | Browser-owned durable state is incomplete/unqualified |
| Services | `net_server`, `sunlight-networkd`, `sunlight-resolved`, `sunlight-tls`, State Storage | Reusable system owners exist; production consumption must be traced per path |

## Capability matrix

| Capability | Status | Evidence boundary |
|---|---|---|
| HTML document/fragment parsing | PASS | Golden Fish tests and owned arena APIs |
| UTF-8/entities/comments/malformed recovery | PASS (parser) / PARTIAL (paint) | Golden Fish unit tests; screenshot shows Persian text fallback to `?` |
| DOM parent/child/attributes/text | PASS | Document/Node APIs and Rabbit DOM fixture tests |
| DOM selectors and mutation | PARTIAL | Trusted fixture bridge; ordinary pages do not receive the bridge |
| Inline/embedded CSS parsing | PARTIAL | Rabbit CSS parser/tests; final paint coverage is narrower |
| External stylesheet discovery | PARTIAL | Resource discovery and loader paths exist; broad live matrix unqualified |
| Block/inline/table layout | PARTIAL | Layout implementation and fixtures; screenshot evidence required per case |
| Flexbox | PARTIAL | Implemented code paths and fixtures; standards breadth unqualified |
| Grid | BLOCKED | Fixture exists; no evidence that Grid is a complete layout mode |
| Images/SVG | PARTIAL | Local decode/render paths exist; format matrix unqualified |
| JavaScript language | PASS (hosted) | SunJS crate tests; not browser scripting qualification |
| JavaScript in ordinary navigation | BLOCKED | Default Rabbit deliberately does not schedule page scripts |
| Trusted DOM JavaScript fixture | PASS (bounded) | `js-dom-fixture` tests/examples |
| Fetch/Promise Web APIs | PARTIAL | Explicit trusted release fixture only |
| Web storage/cookies/history | NOT_RUN | No unrestricted browser contract established |
| HTTP loopback | PASS/host test | Shared `sunlight-fetch` path; live fixture run required |
| HTTPS/TLS verification | NOT_RUN in this baseline | Must use controlled local certificate fixture; no TLS bypass allowed |
| Origin/CORS/same-origin | BLOCKED | No complete browser script security boundary |
| Tabs/navigation lifecycle | PARTIAL | Rabbit state/tests; process isolation is not implied |
| Wayland window startup | PASS (host path) | Release Rabbit mapped as native Wayland (`xwayland=false`) |
| Native SunlightOS compile | PASS | `CARGO_BUILD_JOBS=1 bash tools/build_rappid_rabbit.sh` completed |
| Native guest execution | NOT_RUN | No protected VM or incident generation touched |

## HTML, DOM, CSS, and rendering findings

Golden Fish's public contract is intentionally narrow: UTF-8 source becomes an
owned flat arena with stable `NodeId`s, parent links, attributes, text,
comments, tree walking, and bounded parse limits. The crate documentation
explicitly excludes CSS, layout, painting, JavaScript, images, forms, and
navigation. This is a clean ownership boundary, but it means parser presence
must not be counted as browser support.

Rabbit's CSS model retains selectors, cascade/inheritance-related values,
dimensions, display modes, flex alignment, table roles, positioning, overflow,
white-space and text alignment. The implementation is a browser-specific
subset; parsing a property is not evidence that computed style, geometry, and
pixels are correct. The local static and responsive fixtures are designed to
separate those stages. Grid, pseudo-element breadth, media-query coverage,
font fallback, clipping and repaint invalidation remain qualification gaps.

## JavaScript and Web APIs

SunJS is a capability-free subset interpreter with explicit limits, GC handles,
host functions and evaluation/call APIs. Rabbit's DOM adapter provides
selectors, element creation, append/remove, text updates and event callbacks
only to the explicit trusted fixture feature. The ordinary navigation path
does not load or execute inline/external scripts. Consequently the local Todo,
dashboard and persistence pages are negative compatibility fixtures: their
static DOM may render, but their interactive behavior is expected to remain
inert until a security-qualified script admission design exists.

The current evidence supports JavaScript language tests and one bounded
same-origin fixture fetch path. It does not support claims for Fetch,
XHR, URL, storage, cookies, History, WebSocket, Canvas, media APIs, modules,
or asynchronous browser task semantics in ordinary pages.

## Security baseline

Content Shield has a bounded parser, canonical host handling, compiled network
and cosmetic rules, site exceptions, and cancellation/work limits. That is a
useful resource policy, not a complete browser security model. The baseline
does not establish per-origin script realms, same-origin enforcement across
all resources, CORS, cookie scope, storage isolation, navigation authority,
download permissions, or process isolation between tabs. Untrusted external
sites must therefore remain outside unrestricted qualification.

The shared service architecture already has owners for networking, DNS,
certificate/TLS handling, State Storage, Display, IPC and service management.
Rabbit should consume those owners through existing interfaces. FastLane or a
second browser transport must not be enabled merely for benchmark numbers.

## Resource and stability baseline

The browser declares a 128 MiB heap on the native path and uses bounded parser,
stylesheet, image, resource and DOM-fixture limits. Those constants are design
limits, not measured RSS/PSS. A valid resource profile requires release runs
with one, two, five, ten and (if safe) twenty local tabs, complete process-group
RSS/PSS, CPU, thread/fd counts, tab-close settlement and repeated navigation.
No such matched measurement was available before this document; values are
therefore `NOT_RUN` in the results JSON rather than invented.

## Prioritized roadmap

[GF-HARNESS-01](GF-HARNESS-01.md) adds the independent regression workflow
used to qualify the engine work below. Keep the harness's supported suite
passing and carry explicit unsupported fixtures forward as the engine gains
capabilities. Continue to verify browser integration separately.

1. **RR-SECURITY-01** — Define per-document origin identity, script admission,
   native-capability denial, same-origin/CORS policy, and bounded task/error
   handling. Reuse existing fetch/TLS and IPC owners. Qualification requires
   negative local fixtures and proof that ordinary pages cannot reach native
   filesystem/service authority. Risk: high; scope: medium.
2. **GF-DOM-01** — Complete mutation semantics and invalidation contracts:
   stable identity, parent/child updates, selector consistency, stale handles,
   style/layout/paint invalidation and event targeting. Qualification requires
   deterministic DOM and screenshot deltas. Risk: medium; scope: medium.
3. **[GF-CSS-01](GF-CSS-01.md)** — Qualified the selected single-line flex
   geometry, reversed layout, linked-sheet cascade, and bounded Linux
   stylesheet acquisition. Use the fixed Manjaro derivative to qualify
   a future Grid subset and WebP. Complete percentage block sizing, broader
   flex coverage and text metrics as independent fixture-backed work.
4. **[GF-JS-01](GF-JS-01.md)** — Qualify SunJS language and callback behavior
   through the existing harness and controlled Linux fixtures. TodoMVC now
   reaches the missing `NodeList` binding. Its later scripts also need
   additional grammar and built-ins. Preserve the fixed fixture as the
   compatibility target.
5. **[GF-WEBAPI-01](GF-WEBAPI-01.md)** — Qualify static and live DOM
   collections, selector-backed lookup and capture-phase delegation in
   controlled fixtures. The original TodoMVC helper, store and model now
   execute. Next, qualify SunJS regular expressions and replacement, then
   continue with the first observed blocker in the unchanged scripts.
   Qualify window events, same-document navigation, authorized profile
   storage and timers on their respective lifecycle paths.
6. **RR-NETWORK-01** — Qualify loopback HTTP/HTTPS, redirects, headers, POST,
   decoding, timeout/cancel, cookies and cache using controlled certificates and
   the existing transport/services. Risk: medium; scope: medium.
7. **RR-PROCESS-01 / RR-MEMORY-01** — Only after the above, measure tab/task
   isolation, cancellation, crash containment and incremental memory cost.
   Risk: high; scope: large.

## Qualification limits

The captured static fixture rendered headings, links, lists, a table, a form,
CSS colors/borders, and a local SVG on the real Rabbit Wayland surface. The
same capture rendered Persian characters as question marks while the rabbit
and fish emoji remained visible, so UTF-8 parsing is stronger than the current
font/paint result.

This milestone does not replace Golden Fish, Chromium, WebKit, Gecko or any
other external engine. It does not modify the protected incident VM, user
browser profiles, production storage or security policy. Native compile and
guest execution must be reported separately from Linux host evidence.
