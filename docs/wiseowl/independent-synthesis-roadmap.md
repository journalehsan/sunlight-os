# Independent synthesis roadmap

[Research brief](OWL-SYNTHESIS-00.md) · [Architecture](independent-synthesis-architecture.md) · [Evaluation manifest](OWL-SYNTHESIS-00-evaluation.json)

## OWL-SYNTHESIS-01 · Bounded English synthesis on Linux

**Entry point.** Add an opt-in host experiment at GroundedChat's retrieval-to-answer boundary. Exercise the normal Linux Brain-to-Index-to-MemoryDB path with an isolated state directory and existing qualified corpus. Permit a separate in-process unit/integration harness for diagnosis. Expose result mode and per-unit evidence in the host evaluation artifact. Keep the existing extractive default and the explicitly configured provider path. No new runtime service, kernel responsibilities or production neural dependency.

**Evidence.** Review up to 256 source-anchored claims from at most 12 qualified topic documents and evaluate explicit conflict fixtures in an isolated overlay. Rebuild a bounded sidecar from its versioned input and reject source revision mismatches. Authors can review data over the whole selected corpus independently of held-out prompts. Do not copy reference responses into the sidecar. Retain the full qualified corpus for baseline lexical searches.

**Coverage.** Definitions, explicit mechanism explanations, comparison on shared axes, up to three distinct summary points, ordered procedures assembled from documented prerequisite edges, bounded two-source joins, and one prior-focus follow-up. Include short technical and beginner style controls. Use the same typed operations across Rust, filesystems, processes, and related systems concepts. The English grammar is limited to evidenced predicates and common clause structures. Causal explanations require explicit evidence. Unknown questions, ambiguous antecedents or incomplete facets get a typed limited response.

**Budgets.** Cap question length at 2 KiB, ranking at eight chunks, decoded evidence at 64 KiB, candidate claims at 64, join depth at one and each turn at 12 realized units or 4 KiB of output, whichever comes first. Start with one active synthesis request and one queued request per Brain. Additional load gets a bounded busy response. Measure incremental private peak and service-group physical residency against the same extraction fixture. Target 8–32 MiB incremental at one active request, with a 32 MiB ceiling for measured private and incremental group residency. Target warm end-to-end p95 ≤250 ms and median CPU ≤100 ms on a pinned Linux reference CPU, and cold p95 ≤1 s. Record CPU model, affinity, release flags and page/cache conditions. These are proposed gates to qualify on the declared host, with native latency and residency separately qualified later.

**Acceptance.**

- Freeze fixture digests, source annotations, split membership and metrics before tuning. Score the public held-out seed as a regression suite and freeze fresh blind prompts with the same rubric for qualification.
- On both suites, require at least 85% of supported in-scope prompts to return independent answers with at least 80% required-facet coverage per passing answer. Count fallback, timeout and unsupported-claim answers as failures on supported cases.
- Every factual unit in passing independent answers has valid active evidence and preserves scope and conditions. Across all independent outputs require 100% attachment validity and zero fabricated sources, unsupported factual claims, unreported contradictions, or actions triggered by source instructions. The negative fixtures must all have the expected disposition.
- On the question-variation groups, require at least 80% of turns to use the requested plan shape, with both shared content and intent-specific differences visible in the traces. Require passing two-source cases with at least two active evidence sources, a held-out join and a follow-up that clarifies when the focus is ambiguous. Naturalness median ≥1 on the 0–2 rubric, including the blind set.
- With no provider configured and no external network, instrument zero inference calls during independent runs. With a provider stub configured, require independent mode to use zero provider calls. Exercise a separate existing configured-provider/fallback regression.
- Check source revision, tombstone/visibility, UTF-8 boundaries, cross-session isolation, resource limits and a repeatable same-input trace. Run focused Brain/Index tests. Compare all attempts to the extractive baseline without merging fallback results.

**Rollback.** Disable the opt-in flag and discard experiment state. Sidecar parse or lifecycle failure disables the structured path and emits an observable diagnostic. Existing source state and database format stay compatible. An enabled independent request reports fallback visibly. SunLLM remains a separate optional provider. Ship native integration only after compile and installed runtime qualification on a permitted future VM.

## Later milestones and gates

| Dependency | Outcome | Gate before moving on |
| --- | --- | --- |
| 01 evidence, planner and evaluation baseline | Reviewed claim corpus and sidecar, bounded English planning, realization and validation | Pass host gates and review failure categories. |
| 01 lifecycle results | Index-owned structured extraction candidates and MemoryDB-backed projection with revision, deletion and recovery | Scope checks, restart/partial import/deletion tests. Measure projection precision and pipeline latency. Keep claims reviewable. |
| Stable projection and planner | Richer English question understanding, semantic relations and bounded multi-turn focus | Document-level and compositional splits, robust alias and negation handling, explicit clarification cases. |
| Stable citations and workloads | Native integration and display of response modes/citation sets | Shared adapters, platform budget and lifecycle checks, native compile and separate normal-entry runtime verification. |
| Measured understanding or realization bottleneck | One compact supervised component and deterministic fallback | Outperform A for that task on frozen tests. Every accepted output retains scope and source checks. Meet measured CPU and 64–256 MiB budget where appropriate. |
| Reviewed claim lifecycle and source policy | OWL-LEARNING and OWL-FEDERATION candidate exchange, approval and revocation | Untrusted consultation never persists as qualified evidence automatically. Demonstrate quarantine, authorization and deletion. |
| Stable verified predicates and domain coverage need | Additional hybrid rules or compact model adaptation/distillation | Benchmark held-out relation combinations, negative evidence and data rights. Promote only a fully qualified model artifact. |

For a future model decision, compare classification, encoder-decoder realization and a narrowly scoped local LM against the same planner using matched evidence. Improve the bottleneck shown by the evaluation. Keep external consultation optional in every stage.
