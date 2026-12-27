# GF-DOM-01 — Dynamic DOM, document mutation and safe JavaScript integration

## Scope and result

This milestone extends the existing Golden Fish arena and trusted SunJS
fixture bridge. It does not replace the parser, selector/CSS pipeline, layout
engine, retained scene painter, or RR-SECURITY-01 admission boundary.

The implementation adds stable general tree mutation (`appendChild`,
`insertBefore`, `removeChild`, `replaceChild`, `cloneNode`), detached-node
lifetime preservation, connected/document element lookup, text-node creation
and mutation, scoped multi-result selectors, node identity accessors, and
SunJS exposure of those operations. A fixture turn publishes one coalesced
style, layout and paint rebuild. The rebuild now retains loaded external
stylesheets while embedded styles are recalculated, fixing the GF-HARNESS-01
linked stylesheet mutation limitation.

## Qualification

| Area | Result | Evidence |
| --- | --- | --- |
| Arena identity and detached references | PASS | Golden Fish mutation tests; existing GC/detached wrapper test. |
| Parent, child, sibling and cycle semantics | PASS | `golden-fish` 41 host tests. |
| Lookup and attribute mutation | PASS | Scoped selector tests and trusted fixture suite. |
| SunJS DOM integration | PASS (bounded) | `js_dom_fixture` 12 tests, including new document/node accessors. |
| Event dispatch | PARTIAL | Existing click, submit, focus and bubbling path retained; capture/options remain limited. |
| Style/layout/paint invalidation | PASS (bounded) | Existing scene-patch tests plus linked stylesheet regression. |
| Linked stylesheet preservation | PASS | `linked_stylesheets_survive_dom_mutation`. |
| RR-SECURITY-01 preservation | PASS (bounded) | Trusted fixture remains opt-in; stale generation checks and host limits remain active. |
| Dynamic application fixtures | PARTIAL | Added deterministic dynamic list fixture; Counter/Todo progression remains future fixture work. |
| Linux Wayland screenshot qualification | NOT_RUN | No new genuine graphical capture was made in this change. |
| Native guest execution / protected VM | NOT_RUN | Deliberately outside this host-only patch. |
| Performance/resource measurements | PARTIAL | Existing harness timing and limits remain; dedicated GF-DOM-01 workload matrix is future work. |

## Deferred boundaries

`classList`, dedicated CSSOM style objects, fragment/`innerHTML` parsing,
capture-phase options, MutationObserver, timers, Grid, workers, and complete
browser event-loop behavior remain explicitly deferred. Unsupported interfaces
must not be inferred from the presence of a similarly named host property.

## Reproduction

```sh
CARGO_INCREMENTAL=0 cargo test -p golden-fish --target x86_64-unknown-linux-gnu --lib
CARGO_INCREMENTAL=0 cargo test -p rappid-rabbit --features js-dom-fixture --target x86_64-unknown-linux-gnu --test js_dom_fixture
```

The browser harness fixture is
`tools/golden-fish-test/fixtures/supported/javascript/dynamic_dom.json`.
Existing GF-HARNESS-01 and RR-SECURITY-01 results remain the baseline for
headless rendering equivalence and script admission.
