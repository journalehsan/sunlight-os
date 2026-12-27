# Three-tier cognitive memory architecture

This document is the compact ownership reference for Wise Owl's three memory
tiers. The milestone-level evidence is in [OWL-CONTEXT-01](OWL-CONTEXT-01.md).

| Tier | Owner | Retained information | Authority |
| --- | --- | --- | --- |
| STM working | `wiseowl-memoryd` plus `ContextManager` policy | Current goal, constraints, premises, typed intermediates, active entities, evidence references, verification state, pending metadata | Request-scoped; indispensable values require a request pin lease |
| STM hot cache | `wiseowl-memoryd` plus optional KV promotion | Recent qualified references, compact procedure metadata, validated retrieval metadata, runtime configuration | Evictable optimization; source revision and scope checks apply |
| MTM | Existing Brain MTM and `sunlight-kv` | User-scoped preferences, onboarding state, authorized temporary summaries or references | Recoverable but not automatically durable personal memory |
| LTM | `wiseowl-memorydb` and `wiseowl-index` | Approved personal memory, qualified documents/claims, validated procedures, provenance, revisions, tombstones | Authoritative across restart |

Promotion is policy-controlled. Access frequency never grants persistence, a
conversation summary never becomes a trusted fact automatically, and a cache
hit never bypasses source validation or authorization. Long-term records are
retrieved selectively; they are not loaded wholesale into STM.

`ContextManager` enforces the active budget, request/session/user scope,
dependency-aware selection, pin leases, TTL, invalidation, and cleanup. It is a
shared policy component, not another durable database or service process. The
Linux implementation is in-process; native Sunlight KV remains the preferred
future backing for eligible hot references, with the current compact MTM
client limits documented in OWL-CONTEXT-01.

## Resource qualification roadmap

1. **OWL-CONTEXT-01** established scopes, leases, active budgets and
   invalidation in the existing owners.
2. **OWL-CONTEXT-02** qualifies Linux stack accounting, bounded request
   execution and ordinary conversation history with production and synthetic
   knowledge. See [measurements and remaining gates](OWL-CONTEXT-02.md) and
   [resource ownership by component](cognitive-memory-resource-architecture.md).
3. Qualify multi-batch corpus provisioning and a storage-backed catalog and
   postings working set beyond today's qualified scan and record ceilings.
   Keep the same authoritative source and personal-memory revision checks.
4. Qualify native KV integration and native runtime settlement independently
   before enabling a shared persistent working cache or resource profiles.
