# OWL-CONTEXT-01 · Three-tier cognitive memory and goal-aware context

**Date:** 2026-12-27  
**Status:** PARTIAL implementation milestone  
**Scope:** bounded context policy over the existing `wiseowl-memory`,
`wiseowl-memorydb`, `wiseowl-index`, Brain, Guidance, Thinking, and Muscle
Memory boundaries.

This milestone does not create a second durable memory database, a transcript
store, a Redis dependency, or a permanent context daemon. The existing
`wiseowl-memoryd` short-term service remains the owner of bounded working/hot/
cold records, `sunlight-kv` remains the selective medium-term KV backend, and
MemoryDB and Index remain authoritative for durable memory and qualified
knowledge.

## Existing architecture audit

| Area | Existing owner | OWL-CONTEXT-01 decision |
| --- | --- | --- |
| Request lifecycle and publication | `wiseowl-brain::GroundedChat` | Each coordinated request creates a bounded goal item and releases its pin and request-scoped state on completion, cancellation, or failure. |
| Guidance selection | `wiseowl-brain::guidance` | Guidance selects capabilities and budgets; it does not own memory. |
| Grounded chat | `wiseowl-brain::grounded` and synthesis | Retrieves qualified evidence through Index/MemoryDB; no corpus copy enters STM. |
| Thinking | `wiseowl-brain::thinking` | Keeps bounded typed plan values; context items can represent goals, premises, dependencies, and evidence references. |
| Muscle Memory | `wiseowl-muscle` plus Brain adapters | Cached procedure references carry version and qualification metadata; execution revalidates the authoritative procedure. |
| STM working/hot/cold | `wiseowl-memory` / `wiseowl-memoryd` | Existing service remains authoritative. `ContextManager` adds selection, scope, pin leases, and cache policy. |
| MTM | `sunlight-kv` and existing Brain MTM keys | User-scoped preferences and approved temporary state only. KV promotion remains explicit. |
| LTM | `wiseowl-memorydb` | Durable records, provenance, revisions, correction, deletion, and authorization remain here. |
| Knowledge | `wiseowl-index` + MemoryDB | Qualified source and claim retrieval remains selective; no index duplication in hot cache. |
| Optional inference | `InferenceProvider` | No dependency from context management; zero model calls are required. |

The prior three-tier terminology in `memory_layers.rs` described STM, MTM, and
LTM conceptually but did not provide a shared goal-aware policy. The existing
short-term service already had hard RAM/cold quotas, TTLs, disconnect cleanup,
pin counts, deterministic eviction, and explicit KV promotion. The missing
piece was a compact typed context policy that can sit above those contracts.

## Three-tier ownership

### Short-Term Memory

STM is the active cognitive state for one request or a small set of live
sessions. It has two correctness domains:

* **Working Memory** contains goals, constraints, user premises, entities,
  evidence references, and intermediate typed values. It is request-scoped,
  can be pinned by a request lease, and is never evicted while pinned.
* **Hot Cache** contains recent references, qualified claim references,
  compact procedure references, and runtime configuration. It is evictable,
  TTL-bound, revision-aware, and never the only copy of indispensable state.

`wiseowl-memoryd` remains the physical STM service. The new
`wiseowl_memory::context::ContextManager` is a reusable policy layer for
typed selection and lifecycle decisions. Its default policy is 256 KiB total
context bytes, 96 KiB working bytes, 128 KiB hot bytes, 128 items, 16 recent
items, 32 KiB recent bytes, and 32 total pin leases.

### Mid-Term Memory

MTM is recoverable context retained beyond the active request. Existing Brain
preferences and onboarding state use user-scoped `sunlight-kv` keys. Context
references may be promoted to MTM only through an existing explicit policy;
cache frequency alone cannot authorize promotion. Ordinary chat remains
volatile unless OWL-MEMORY-01's explicit recall path is used.

### Long-Term Memory

LTM remains the authoritative `wiseowl-memorydb` store for approved personal
memory, qualified knowledge, validated procedures, provenance, and source
revisions. Context selection loads references or bounded records on demand. It
does not copy the whole database or index into STM at startup.

## Context contract

`ContextItem` is a compact typed object with:

* category (`Goal`, `Constraint`, `Premise`, `Intermediate`, `Entity`,
  `EvidenceReference`, `VerificationState`, `PendingOperation`,
  `RecentReference`, `ProcedureReference`, `CachedClaim`, runtime
  configuration, MTM reference, or LTM reference);
* owner and request/conversation/session/user scope;
* source identity and source revision;
* creation, last-access, and optional expiry timestamps;
* relevance, trust (`UserProvided`, `Verified`, `Derived`, `Temporary`,
  `Inferred`, `Cached`, or `Authoritative`), and sensitivity;
* bounded dependency IDs and explicit pin owners; and
* payload bytes accounted together with metadata and dependency overhead.

Cached values retain their trust classification. A `Cached` item is not a
verified fact, and a derived conclusion is not an authoritative LTM record.
Secret sensitivity is rejected for cache categories. Cache keys use the
versioned `owl.ctx.v1:<category>:<owner>:<scope>:<object>:<revision>` shape and
are bounded to 96 bytes.

## Admission, selection, and eviction

Admission rejects oversized values, excessive dependency metadata, secret
cache entries, and allocations that cannot fit after safe eviction. Cache
entries receive a default five-minute TTL when the caller does not provide
one. Eviction is deterministic and size-aware: cache entries, recent
references, temporary/inferred values, and then other unpinned non-authoritative
items are considered by relevance, last access, and ID. Pinned items and
authoritative items are protected. If no safe candidate remains, admission
fails with `BudgetExceeded`; required evidence is never silently dropped.

Goal selection accepts a goal ID, required dependency IDs, scope, time, and a
result limit. It follows dependency edges from the goal and explicit required
items, then returns related items plus visible pinned items, ordered by pin
status, relevance, recency, and stable ID. The recent window is separately
bounded by item count and bytes. Finishing, cancelling, or failing a request
releases its pin leases and removes request-scoped items and dependent scratch
state.

`GroundedChat` owns one manager for its active session. The request lifecycle
inserts the original request as a `Goal` item, pins it for the request lease,
and calls `finish_request` after the response is assembled. This establishes
the working-memory lifecycle without moving plan execution, retrieval, or
authoritative storage into the context policy. Thinking and Guidance can use
the re-exported typed contract for premise and evidence items; complete
knowledge-backed dependency wiring remains OWL-THINKING-02 work.

## Invalidation and privacy

`invalidate_source` removes cached references whose source revision no longer
matches. `forget_user` removes warm context for the user; authoritative
MemoryDB deletion remains the owner of durable deletion. Expiry removes
unpinned items and leaves a pinned expired item addressable only long enough
for the request to observe `Expired` and release the lease. Session and owner
checks reject cross-scope reads. No payload or conversation text is logged by
the context policy.

## Sunlight KV applicability

The existing `sunlight-kv` service is suitable for small, explicitly promoted
MTM values and selective hot-cache references. It provides caller-derived
ACLs, protected namespace rules, append-log persistence, `GET`/`PUT`/`DELETE`/
`SCAN`, and SunlightOS SHM operations. It does not currently provide native
TTL, LRU/LFU eviction, source-revision invalidation events, or a generic cache
namespace API. Therefore:

* `wiseowl-memoryd` remains the bounded in-process STM cache and uses its
  existing `KvBackend` promotion contract for suitable values;
* `ContextCacheKey` supplies a versioned, owner-scoped namespace for the
  compatible adapter that will back suitable hot references;
* the in-process context manager already enforces TTL, admission, pinning, and
  invalidation, and a KV adapter must apply the same policy before and after
  remote access; and
* protected account, vault, credential, and TLS namespaces remain outside the
  Wise Owl cache namespace.

Linux qualification covers the in-process context policy alongside the
existing `InMemoryKv`/`MemoryService` contracts. It is an honest host policy
result, not native Sunlight KV IPC qualification. The native KV client
currently supports the legacy compact MTM key/value contract; extending it for
larger context values, without changing platform-wide KV behavior, is deferred
to a future adapter change.

## LFM3 inspiration and boundary

The LFM3 technical report describes a hybrid backbone in which gated short
convolutions and sliding-window attention keep most state local, while global
attention is used selectively; only a quarter of the layers retain a cache
that grows with context. Liquid AI's architecture note describes 13 short
convolution layers, 5 sliding-window layers with a 256-token window, and 6
global-attention layers. These ideas motivate keeping local active state
bounded and retrieving long-range information selectively.

Wise Owl applies the principle at the application layer: structured context
items, dependency edges, source revisions, ownership, TTLs, and explicit
authorization are managed independently of neural attention tensors. No LFM3
model, weights, dataset, or attention-cache implementation is integrated by
this milestone.

## Qualification status

| Criterion | Status | Evidence |
| --- | --- | --- |
| Existing memory ownership audit | PASS | Source audit above; existing Memory/MemoryDB/Index contracts retained. |
| Typed context manager | PASS | `wiseowl-memory/src/context.rs`; Brain re-exports the contract. |
| Goal-aware selection | PASS | Dependency traversal, explicit required IDs, and pinned-item unit tests. |
| Pin ownership and cleanup | PASS | Request finish releases leases and request scratch state. |
| Brain request lifecycle integration | PASS | `GroundedChat` inserts and releases a pinned goal; host regression covers cleanup. |
| Bounded eviction and recent window | PASS | Size/count admission tests and hard default budgets. |
| TTL and stale cache handling | PASS | Expired cache test and source revision invalidation test. |
| Forget behavior | PASS | User-scoped warm entries are removed by `forget_user`. |
| Secret and scope isolation | PASS | Secret cache admission and scope visibility checks. |
| Linux host adapter | PASS | In-process policy tests and existing `InMemoryKv`/MemoryService contracts. |
| Native compile compatibility | PASS | `cargo check` passes for `wiseowl-memory` and `wiseowl-brain` with the SunlightOS target/features. |
| Native Sunlight KV runtime | NOT_RUN | No installed guest deployment was performed. |
| Full Brain/Console independent workload | NOT_RUN | Existing OWL-GUIDANCE and OWL-THINKING evidence remains authoritative. |
| Combined service-group memory measurements | NOT_RUN | Requires matched Brain, MemoryDB, Index, and KV runtime workload. |
| Generative-provider independence of context policy | PASS | The new module and lifecycle test have no provider dependency; focused tests make zero provider calls. |

## OWL-THINKING-02 readiness

OWL-THINKING-02 can use `ContextItemId` dependencies to request structured
claims, pin premises, preserve source revisions, attach evidence references to
derived results, and release intermediates after the final verification step.
The next milestone should add a qualified adapter from Index/MemoryDB claims
to `EvidenceReference` items, revalidate revisions before publication, and
measure selective retrieval against a matched unbounded-history baseline.
Contradiction handling, multi-source derivation, and automatic evidence
reacquisition remain outside OWL-CONTEXT-01.

## Reproduction

```sh
cargo test -p wiseowl-memory --lib --target x86_64-unknown-linux-gnu context::tests
cargo test -p wiseowl-memory --lib --target x86_64-unknown-linux-gnu
cargo test -p wiseowl-brain --test owl_chat context_goal_is_released_after_each_chat_request
cargo check -p wiseowl-memory --no-default-features --features sunlightos --target x86_64-unknown-none
cargo check -p wiseowl-brain --no-default-features --features sunlightos --target x86_64-unknown-none
cargo check -p wiseowl-brain --target x86_64-unknown-linux-gnu
```

The dedicated fixtures are in `OWL-CONTEXT-01-fixtures.json`. No VM, SUNSTATE
volume, native storage incident environment, model, or dataset was modified.
