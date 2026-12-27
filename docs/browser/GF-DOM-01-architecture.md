# GF-DOM-01 DOM architecture and ownership

Golden Fish remains the sole owner of parsed and mutated document state. The
document is an arena of owned `Node` values addressed by document-local
`NodeId`s, with a parallel parent table. Node IDs are never reused during a
document lifetime. Removing a subtree clears its parent link but retains the
nodes, so a SunJS wrapper can safely observe a detached node. A replacement
document has a different `Arc<Document>` and `document_id`; old fixture
sessions reject it before evaluating or flushing a callback.

Parser construction, Rust-side mutation, selector lookup, and the trusted
SunJS bridge all call the same `Document` operations. SunJS stores rooted
handles mapped to `NodeId`s and never receives native pointers. Wrapper maps
are dropped when the fixture session is cleared, while detached nodes remain
owned by the document arena until the document itself is released.

Each successful fixture mutation marks the render state dirty. The flush path
coalesces the turn, rebuilds the CSS context and canonical layout/scene, then
publishes the new scene and patch. Already-loaded external stylesheets are
carried through this rebuild and re-ordered against the current link/style tree;
ordinary mutations therefore do not refetch or discard them.

## Supported interface slice

| Interface | Status | Notes |
| --- | --- | --- |
| `Document.createElement`, `createTextNode` | PASS | Detached nodes use stable arena IDs. |
| `documentElement`, `head`, `body` | PASS | Connected lookup only. |
| `getElementById`, `querySelector`, `querySelectorAll` | PASS | ID, class, tag, simple combinations and scoped results. |
| `appendChild`, `insertBefore`, `removeChild`/`remove`, `replaceChild` | PASS | Cycle and invalid-reference checks are enforced. |
| `cloneNode` | PASS | Deep clones receive new IDs in the same document. |
| `nodeType`, `nodeName`, parent/sibling/child accessors | PASS | Collections are static arrays for the call. |
| attributes, `id`, `className`, `textContent` | PASS | Changes invalidate style/layout/paint. |
| click/bubble event listeners | PARTIAL | Listener mutation during dispatch is safe; capture/options and full trusted-event model remain limited. |
| `classList`, CSSOM `style.setProperty` | NOT RUN | Attribute-based class/style mutation is supported; dedicated collection/CSSOM objects remain deferred. |
| `innerHTML`, MutationObserver, timers, Grid | DEFERRED | Explicit future milestones. |

Ordinary page scripts remain disabled by default. The SunJS bridge is an
explicit trusted local-fixture capability and does not grant filesystem, IPC,
credential, cross-origin, or general network authority.
