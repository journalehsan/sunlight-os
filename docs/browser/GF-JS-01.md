# GF-JS-01 — SunJS compatibility and interactive execution

**PARTIAL.** SunJS now hoists `var` declarations into their script or function scope and executes the original TodoMVC helper up to its first missing DOM binding. The controlled computation, counter, task filters and Promise fixtures passed. Upstream TodoMVC still stops during initialization. [Results and build identities](GF-JS-01-results.json).

## TodoMVC investigation

The preserved [TasteJS VanillaJS 1.3.1 helper](../../tools/golden-fish-test/rendering-targets/site/todo/js/helpers.js) reproduced the archived failure in the current pre-change build. GF-HARNESS-01 served the original scripts from the hash-verified loopback collection. The standalone SunJS CLI reported the same location and diagnostic.

| Observation | Before | After |
| --- | --- | --- |
| First script | `helpers.js:22:4`, at `var targetElement = event.target` | `helpers.js:51:2`, at `NodeList.prototype.forEach = Array.prototype.forEach` |
| Stage | Parser | Execution |
| Diagnostic | `Syntax: expected supported binding identifier (reserved/unsupported keyword)` | `Reference: NodeList is not defined` |
| Application | Initialization stopped before the helper executed | The helper registers its functions on the fixture global, then stops at the missing DOM interface. Later scripts remain unexecuted. |

The declaration at line 22 is the first statement of a nested event-dispatch function. The lexer already recognized the word `var`. The statement parser had no variable-declaration production for it and fell through to expression parsing, which correctly rejected the reserved word as an identifier. A minimal syntax reproduction is `var targetElement;`. To test the underlying behavior, read a binding before its initializer in a function, and assert that the first read is undefined and the second read sees the assigned value.

The parser now records variable names per script or function and detects collisions with lexical declarations in enclosing statement lists and loop headers. The runtime initializes new variable bindings before body execution. Function variables share the parameter environment, including across nested blocks and classic `for` iterations. Existing values survive declarations without initializers. Script variables use the document-local global object, with ordinary property descriptors and protected host bindings. Global declarations across scripts reject lexical conflicts before executing statements. [ECMAScript Variable Statement](https://tc39.es/ecma262/multipage/ecmascript-language-statements-and-declarations.html#sec-variable-statement) · [GlobalDeclarationInstantiation](https://tc39.es/ecma262/multipage/ecmascript-language-scripts-and-modules.html#sec-globaldeclarationinstantiation) · [FunctionDeclarationInstantiation](https://tc39.es/ecma262/multipage/ordinary-and-exotic-objects-behaviours.html#sec-functiondeclarationinstantiation).

A separate syntax-only sweep checked all seven original script files. It passed `helpers.js`, `controller.js` and `view.js`. The first rejection in each remaining file was `for (var q in query)` in `store.js:48:15`, `typeof` in `model.js:48:19`, the regex literal in `template.js:18:26`, and `new` in `app.js:11:18`. These are language blockers independent of script load order. Source inspection also identifies needed array methods (including `indexOf`, `forEach`, `filter` and `splice`), string and regex methods, JSON and Date. The DOM host currently returns arrays for fixture query collections. It lacks TodoMVC's `NodeList` prototype and several other interactions such as parsing `innerHTML` and capture-phase focus delegation. Window load and hash-change scheduling, hash navigation and origin-scoped Web Storage remain Web API work. The syntax sweep measures the first syntax rejection per file.

| Upstream checkpoint | Before | After | Firefox |
| --- | --- | --- | --- |
| Initial HTML and CSS | PASS | PASS | PASS |
| First script grammar | FAIL | PASS | PASS |
| Initialization | FAIL | FAIL | PASS |
| Add, complete, filter active, filter completed | NOT_RUN | NOT_RUN | PASS |
| Reload persistence and removal | NOT_RUN | NOT_RUN | PASS |
| Recovery of the upstream application | NOT_RUN | NOT_RUN | NOT_RUN |

Each failed interaction capture in Golden Fish starts its own fixture worker and stops again at the failed initialization step. The action checks are `NOT_RUN`. The stopped `ready` images have the same decoded pixels, DOM, computed styles and layout. The direct before/after comparison found identical Golden Fish PNG hashes across all 30 checkpoints at 14 target/viewports. The local task control passed its add, completion and removal checkpoints in both engines, including the linked stylesheet after mutation. The comparison with archived GF-RENDERING-TARGETS-01 also picked up GF-CSS-01 changes on Zen and WPT, plus added Manjaro coverage. Those differences are already present in the fresh pre-SunJS build and are excluded from the JavaScript result. [Preserved target assets and captures](GF-RENDERING-TARGETS-01.md) · [Concurrent CSS qualification](GF-CSS-01.md).

## Supported-language matrix and implementation audit

| Area | Status | Supported behavior and limits |
| --- | --- | --- |
| Lexing | PARTIAL | ASCII identifiers, comments, decimal/exponent numbers and single/double-quoted UTF-16 strings. Standard single escapes, fixed-width hex escapes and NonEscapeCharacter escapes work. Numeric prefixes in source, Unicode identifiers, templates, regex literals and line continuations remain outside the lexer subset. Unicode NonEscapeCharacter handling now preserves complete code points. Invalid hex escapes produce a located Syntax error. |
| Parser and AST | PARTIAL | An owned, source-positioned AST with bounded nesting and Pratt operator precedence. Classic conditionals, arithmetic, strict equality, short-circuiting, assignment and ternaries. Limited ASI and normal object/array literals. Destructuring, array elisions, spread/rest, optional chaining, update and compound assignments, coercive equality and `typeof` remain unsupported. |
| Values and operators | PARTIAL | Tagged undefined, null, booleans, binary64 numbers, UTF-16 code units and generation-checked object references. Truthiness, strict equality, primitive coercions, reference evaluation order and short-circuit selection have focused tests. BigInt, Symbol, wrappers and complete coercion rules remain outside the subset. |
| Scope and functions | PARTIAL | Script/global bindings, parameter environments, block lexical bindings, TDZ, const writes, recursive and named functions, closures, ordinary/method `this` and arrow lexical `this`. `var` now hoists and can share a parameter or a function declaration in its scope. `let` loops retain per-iteration environments. Duplicate function declarations within one statement list, sloppy behavior and constructor calls remain unsupported. |
| Objects and arrays | PARTIAL | Arena objects with data/accessor descriptors, inherited lookup and receiver semantics. Context-owned Array, Object and Function prototypes. Array index/length updates, holes created by length/index updates, `push`, `pop`, `slice` and `map` for supported receivers. `call/apply`, `trim` and selected Object methods. Prototype reassignment, Proxy, broad enumeration, JSON, Math, Date and RegExp remain unsupported. |
| Control and errors | PARTIAL | Tree-walk interpreter with normal, return, break, continue and exceptional completions. Syntax, Reference, Type, Range, Limit, Unsupported and thrown values have distinct contracts. `try/catch/finally`, Error constructors, for-in and for-of remain outside the subset. |
| Native bindings and memory | PASS for tested contract | Explicit embedding callbacks receive a receiver and arguments. Host roots and VM frames participate in tracing. A context-local arena owns object and environment cycles. The engine is Rust with native std support and has no engine dependencies or JIT. |
| Promise jobs | PARTIAL | Bounded `resolve/reject/then/catch`, FIFO checkpoint, adoption of SunJS promises and rejection from throws. No complete Promise constructor, foreign thenable assimilation, async/await or HTML microtask loop. |

Sources and implementation paths are indexed in the [SunJS embedding guide](../libc/javascript.md). The optional CLI `sunjs --check FILE` validates the supported Script grammar without running declarations. The harness now includes source, byte offset, line, column, kind and lex/parse/execution stage when available for script errors. Unsupported host bindings can surface as Reference errors when the name is absent. Host generation failures still use the existing Type contract. The live UI retains a generic fixture error indication. [ECMAScript lexical grammar](https://tc39.es/ecma262/multipage/ecmascript-language-lexical-grammar.html) · [Test262](https://github.com/tc39/test262).

Local Test262 fixtures were unavailable. The selected conformance work used original specification-derived Rust and harness cases for var hoisting, redeclaration, initializer order, function and parameter scope, global descriptors, lexical conflicts, closure capture, UTF-16 escapes and invalid hex escapes. The Node/V8 comparison passed 89 selected Script cases and six examples. It used a fresh process for each Script case so the global descriptor case could run without Node's contextified global proxy. Official Test262 execution is **NOT_RUN**. Firefox supplied browser-reference DOM and interaction results for the unchanged upstream and task-control targets.

## DOM, callbacks and async ownership

The host leases the Golden Fish document, caches scoped wrappers with host roots and publishes one scene update through the existing style/layout/paint path when a turn dirties the DOM. GF-DOM-01 regressions exercise lookup, node/text creation, insertion/removal/replacement, cloning, relationship traversal, detached references and linked stylesheets. Event listeners can mutate the DOM. `MutationObserver` remains unsupported. The new counter qualifies listener identity, deduplication, removal during delivery, receiver and event arguments, bubbling, closure state and DOM mutation through click dispatch. Ordinary listener errors now leave remaining listeners, bubbling and the fixture's input defaults eligible to run. The first listener error is reported to the host at the end of the turn, unless the turn itself fails. Budget exhaustion terminates the turn. Synthetic dispatch cannot invoke the fixture's native input activation path. A stale-generation test checks that an old queued completion is discarded before it can touch the next document. [GF-DOM-01](GF-DOM-01.md) · [RR-SECURITY-01](RR-SECURITY-01.md).

SunJS drains Promise jobs in FIFO order inside the outer document-owned turn, before publishing DOM changes. The counter logged listener, bubble, Promise and chained Promise order as `LBPQ` for each input. A separate bounded explicit completion fixture verifies the host's queue. Rapid Rabbit's current-thread Tokio runtime owns normal browser transport and blocking resource work. The opt-in fixture session and its non-Send context stay on the owner thread. The trusted release viewer's scoped fetch only hands back a transport result to be consumed in a later UI turn. There is no browser timer task source. `setTimeout`, `clearTimeout`, `setInterval`, `clearInterval` and Web Workers remain outside the implementation. A future timer task source must submit callbacks to the document owner and validate generation on delivery and cancellation. [HTML event loops](https://html.spec.whatwg.org/multipage/webappapis.html#event-loops) · [HTML timers](https://html.spec.whatwg.org/multipage/timers-and-user-prompts.html#timers).

The harness checked synchronous script fuel exhaustion and then evaluated further probes in that same fixture. A separate one-millisecond worker fixture timed out under supervision. Its Linux child was killed and waited on by the existing supervisor. Subsequent suites succeeded in fresh workers. An incomplete explicit callback produced the expected blocked status. The fixture host retains its source, fuel, depth, arena, text, listener, traversal and mutation caps. Neither the engine nor the bridge adds filesystem, service IPC, storage, timer or general network authority. The ordinary browser loaded the loopback TodoMVC document and styles with no script request. General untrusted browsing remains restricted.

## Measurements and Linux qualification

All values below are microseconds from 20 fresh release-worker samples per workload. p95 uses nearest rank. Each input-turn value covers its fixture's aggregate dispatch and publication, independent of graphical compositor latency.

| Workload or stage | Median | p95 |
| --- | ---: | ---: |
| Computation, lexing | 19.5 | 23 |
| Computation, parsing | 30 | 38 |
| Computation, execution and Promise checkpoint | 2,508 | 3,543 |
| 500 calls, arithmetic and loop overhead, execution | 2,194.5 | 3,252 |
| 100 object/array entries and map calls, execution | 1,123.5 | 1,501 |
| Computation, DOM/control publication | 355 | 491 |
| Counter, two input turns with Promise callbacks | 1,066 | 1,400 |
| Task filters, text/input turns and DOM publication | 12,866.5 | 18,805 |
| Explicit fixture completion turn | 371.5 | 520 |

The measurements are whole workloads and include interpreter bookkeeping. They do not isolate a per-call cost or quantify visual input-to-present latency. The counter held 141 objects, 33 environments, five DOM wrappers and five listeners in its worker sample. It had zero outstanding jobs and completions at settlement. All six instrumented counts reached zero on close across the benchmark runs. Worker RSS for the task filters ranged from 7,393,280 to 7,950,336 bytes both before session close and after drop. The sampler retains the worker and document renderer during this interval. RSS therefore includes allocator retention and cannot isolate JavaScript memory. The context teardown test also verifies that a weak host reference expires after rooted listener and completion cycles are released. Timer overhead and long-running browser memory scaling are **NOT_RUN**.

The live Manjaro host reported the Manjaro release package and marker, kernel `7.2.4-1-cachyos`, and Hyprland 0.57.2. Its unowned `/etc/os-release` still reports Ubuntu 24.04 LTS. The real Wayland Rabbit window ran the compiled-in Task List. Wayland input added a task, completed it and deleted it. The matching [harness fixture](../../rappid-rabbit/fixtures/tasks-qualification.json) checked DOM text, count and the rendered final state through the same fixture host. A separate ordinary browser run presented upstream TodoMVC without script admission and exercised opening and closing a tab. Both windows closed and their processes exited. The standalone harness supported suite ran without Wayland or DISPLAY. Stock Arch and SunlightOS native runtime execution are **NOT_RUN**.

- Wayland Task List [initial](GF-JS-01/wayland-task-initial.png), [added](GF-JS-01/wayland-task-added.png), [completed](GF-JS-01/wayland-task-completed.png) and [removed](GF-JS-01/wayland-task-removed.png).
- Wayland browser [ordinary TodoMVC presentation](GF-JS-01/wayland-todo-static.png).
- Harness [settled counter](GF-JS-01/harness-counter.png) and [filtered task list after removal](GF-JS-01/harness-task-filters.png).
- Fixed target [Golden Fish ready frame](GF-JS-01/todo-ready-golden-fish.png) and [preserved Firefox interaction frames](GF-RENDERING-TARGETS-01/todomvc-vanillajs/800x600/).

## Reproduce the qualification

```sh
host=x86_64-unknown-linux-gnu
cargo test --offline --locked --target "$host" -p sunlight-js -p golden-fish \
    -p rappid-rabbit -p golden-fish-test --features rappid-rabbit/js-dom-fixture
cargo build --offline --locked --target "$host" -p sunlight-js-cli
python3 tools/test_sunjs_compare.py
cargo build --offline --locked --release --target "$host" -p golden-fish-test \
    -p sunlight-js-cli -p rappid-rabbit --features rappid-rabbit/js-dom-fixture
gf="target/$host/release/golden-fish-test"
fixtures=tools/golden-fish-test/fixtures
out=$(mktemp -d)
env -u DISPLAY -u WAYLAND_DISPLAY -u XDG_RUNTIME_DIR "$gf" suite "$fixtures/supported" \
    --artifacts "$out/supported"
"$gf" suite "$fixtures/limits" || test "$?" -eq 4
"$gf" run rappid-rabbit/fixtures/tasks-qualification.json --artifacts "$out/task"
"$gf" bench "$fixtures/supported/javascript/computation.json" --repeat 20 --artifacts "$out/bench"
python3 tools/golden-fish-test/rendering-targets/targets.py run --gf "$gf" \
    --samples 1 --output "$out/targets"
bash tools/build_native_std.sh check --offline --locked --release \
    -p sunlight-js -p sunlight-js-cli -p rappid-rabbit --features rappid-rabbit/js-dom-fixture
bash tools/build_native_std.sh check --offline --locked --release -p rappid-rabbit
```

Run the loopback fixtures with the port selected in the harness guide. The pure call-loop and array-map timings use the first or second `eval` step, respectively, from `computation.json` in a fixture with no render or final assertions. Run the entire `callback-turns.json`, `task-filters.json` and `events.json` fixtures to measure entry turns, DOM publication and explicit completions. [Harness guide](../../tools/golden-fish-test/README.md#resources-and-limits) · [Wayland Task List launch](../../rappid-rabbit/README.md#trusted-task-list).

## Acceptance

| Gate | Result | Evidence |
| --- | --- | --- |
| Original failure and root cause | PASS | Current pre-change harness and CLI, unchanged upstream bytes, minimal repro |
| Language and diagnostics | PASS | Var semantics and early errors, global isolation, lexer regressions, selected differential cases and syntax-only sweep |
| Existing SunJS, DOM and browser regression coverage | PASS | 432 hosted Rust tests. Fourteen supported and two loopback harness fixtures |
| Interactive fixtures and callback order | PASS | Harness computation, counter, task filters, Promise checkpoint and explicit completion. Actual Wayland Task List and browser smoke |
| Timer, general browser scheduling and workers | NOT_RUN | Timer fixture reports unsupported. Promise checkpoints and Linux fixture supervision were tested independently |
| Security-context restrictions | PASS | Negative native-binding, synthetic activation, stale generation and resource-origin tests for controlled fixtures |
| Upstream TodoMVC | PARTIAL | The first syntax blocker is resolved. Initialization and interaction are still blocked by remaining language and Web API gaps |
| Static and dynamic rendering regression | PASS | 30 pixel-identical before/after checkpoints with unchanged fixture assets and a matching Firefox reference build |
| Resource behavior | PARTIAL | Worker timeout, script fuel recovery, heap and root counts, worker RSS and timing samples. Browser heap scaling and compositor latency unmeasured |
| Native compile | PASS | Native std SunJS, CLI and Rabbit with `js-dom-fixture`, plus Rabbit default features separately |
| Native runtime | NOT_RUN | No deployment or access to the protected generation 58 VM or SUNSTATE |

The next language work can use the existing upstream corpus to add independent grammar and built-in regressions. DOM collections, storage and browser scheduling belong under GF-WEBAPI-01 with their own lifecycle and authority tests.
