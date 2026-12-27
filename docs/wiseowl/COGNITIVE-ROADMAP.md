# Wise Owl Cognitive Roadmap

**Status:** canonical milestone roadmap for OWL-COGNITIVE-00  
**Target:** SunlightOS 1.0 Mercury, December 2028

## Dependency order

```mermaid
flowchart LR
  S[OWL-SYNTHESIS-01] --> L[OWL-LOGIC-01]
  L --> M[OWL-MUSCLE-01]
  M --> G[OWL-GUIDANCE-01]
  G --> T[OWL-THINKING-01]
  S --> N[OWL-LANGUAGE-01]
  G --> N
  K[Existing Knowledge + Memory] --> S
  K --> T
  G --> A[OWL-TOOLS / SUNBUS]
  T --> A
  N --> V[OWL-PERCEPTION-VISION-01]
  N --> AU[OWL-PERCEPTION-AUDIO-01]
  T --> LE[OWL-LEARNING-01]
  G --> MM[OWL-MICROMODEL-01]
  A --> F[OWL-FEDERATION]
```

Milestones can proceed in parallel where ownership and dependencies permit.
The implemented Logic, Muscle Memory, and Guidance contracts now provide the
execution foundation for **OWL-THINKING-01**. Each milestone retains its
qualification limits.

| Milestone | Purpose | Depends on | Status |
| --- | --- | --- | --- |
| OWL-SYNTHESIS-01 | Independent structured knowledge and compositional English response synthesis | OWL-SYNTHESIS-00, Index, MemoryDB, Brain | In progress; preserve current work |
| OWL-LOGIC-01 | Safe deterministic arithmetic and Boolean foundation | Synthesis result/provenance conventions | Partial implementation; Linux-focused qualification |
| OWL-MUSCLE-01 | Qualify and extend recognized patterns, procedures, and validation | Logic and current Brain routes | Partial implementation; Linux qualification |
| OWL-GUIDANCE-01 | Unified routing, capability selection, budgets, escalation, termination | Logic, Muscle, Synthesis, and Refinement | [Partial qualification](OWL-GUIDANCE-01.md) with Linux runtime and native compile evidence |
| OWL-THINKING-01 | Bounded structured planning, execution, observation, and revision | Guidance, Logic, Knowledge, Memory | PARTIAL. Linux reasoning and reviewed learned-procedure reuse are qualified. [Implementation and evidence](OWL-THINKING-01.md) |
| OWL-CONTEXT-01 | Three-tier bounded memory, typed context selection, pinning, cache policy, and invalidation | Memory, MemoryDB, Index, Guidance, Thinking | PARTIAL. Host policy and native compile are qualified; native KV runtime and matched service-group measurements remain open. [Implementation and evidence](OWL-CONTEXT-01.md) |
| OWL-THINKING-02 | Bounded multi-source proof and knowledge-backed computation | Guidance, Thinking, Logic, Context, qualified Index, authorized Memory | PARTIAL. Controlled grounded plans and verified source binding are implemented. See the [qualification report](OWL-THINKING-02.md). |
| OWL-CONTEXT-02 | Linux process-group accounting, conversation and corpus scaling, and memory ownership | Context, qualified Index, MemoryDB, Thinking, Console | PARTIAL. The Linux benchmark separates physical memory, storage and STM. Larger corpora, stock Arch and native runtime have distinct qualification gates. [Results](OWL-CONTEXT-02.md) |
| OWL-QUALIFICATION-01 | Independent cognitive system qualification and stabilization handoff | Host, qualified retrieval, Synthesis, Guidance, Logic, Muscle Memory, Thinking, personal memory, ContextManager and Console | [PARTIAL](OWL-QUALIFICATION-01.md). Live official Arch userspace evidence and native compile checks. Stock Arch workstation and native runtime have separate gates. |
| OWL-LANGUAGE-01 | Better English intent/entity/relation parsing and realization | Synthesis and Guidance contracts | Planned; may overlap Guidance |
| OWL-LEARNING-01 | Controlled acquisition of validated claims, procedures, and experience | Knowledge, Memory, verification, identity | Research/planned |
| OWL-MICROMODEL-01 | Qualify optional task-specific neural components | Measured capability gaps | Research/planned |
| OWL-PERCEPTION-VISION-01 | Image/document observations with confidence and provenance | Observation contracts | Future |
| OWL-PERCEPTION-AUDIO-01 | Audio/speech observations and synthesis contracts | Observation contracts | Future |
| OWL-TOOLS / SUNBUS | Authorized system/application capability integration | Guidance and existing action policy | Parallel integration track |
| OWL-FEDERATION | Optional coordination among independent Wise Owl instances | Identity, provenance, authorization, transport | Long-term optional |

## OWL-LOGIC-01 contract

OWL-LOGIC-01 is a small, safe, independently testable Rust capability. It
supports arithmetic, parentheses, order of operations, comparisons, Boolean
expressions, bounded parsing/evaluation, explicit errors, and structured
operation results. Muscle Memory calls it directly; Thinking calls it later.
It does not use shell execution, unrestricted code evaluation, or a general
language model.

The result contract includes a versioned expression/operation tree, typed
operands and results, a normalized operation trace, bounded resource counters,
input and evaluator provenance, and explicit errors for invalid syntax,
division by zero, overflow or precision policy violations, unsupported
operations, limit exhaustion, and type mismatch.

Before implementation, evaluate existing Rust parser/math libraries and a
small bounded parser against licensing, `no_std` and native portability,
allocation, error quality, and testability. Symbolic mathematics, logic
programming, advanced constraints, and statistical packages remain later work.

### Proposed acceptance criteria

1. Arithmetic and Boolean fixtures pass with exact typed expected results.
2. Parentheses and precedence are deterministic and covered by boundary tests.
3. Invalid, oversized, deeply nested, and resource-exhausting inputs fail
   explicitly without panics or shell/process execution.
4. No inference provider, network, model file, or unrestricted evaluator is
   invoked in the test process.
5. Results include an operation tree/trace and evaluator version sufficient for
   Brain verification and later Thinking plans.
6. Muscle Memory routes supported expressions directly to the capability.
7. Host correctness and native portability are reported separately; no
   installed-guest claim is made without deployment evidence.
8. The capability remains a module unless measured evidence justifies a
   separate service.

## Mercury alignment

**Minimum release requirements:** reliable local Brain lifecycle; qualified
knowledge retrieval and independent synthesis; OWL-LOGIC-01; safe Muscle
Memory routes; Guidance budgets and authorization; useful bounded Thinking for
selected domains; explicit uncertainty and provenance; resource-aware idle
behavior; and authorized SunBus tools.

**Desirable capabilities:** stronger English understanding, validated learning,
initial vision/audio observations, and qualified small specialized models.

**Experimental research:** broader formal reasoning, federation, model-assisted
planning, dedicated inference hosts, and hardware modules.

Mercury does not require frontier-scale model parity, unrestricted autonomy,
general intelligence, or new hardware. Optional models and dedicated inference
resources remain compatible with the earlier vision but are not release
blockers.

## Evaluation philosophy

Evaluate categories separately: task completion, deterministic accuracy,
logical validity, plan correctness, evidence grounding, route selection,
unnecessary model/step avoidance, Muscle Memory reuse, escalation behavior,
language quality, response usefulness, memory consistency, recovery,
termination, latency, memory, CPU, and energy/resource use. A fluent incorrect
answer fails. A concise correct deterministic answer passes its category.
Generic chatbot scores are supplementary only.

Every milestone reports designed, implemented, workflow-integrated,
host-verified, native-verified, and installed-verified status separately using
the existing Mercury vocabulary.

## Open decisions

- Which claim/procedure projection avoids duplication between Index, Memory,
  and MemoryDB?
- Which capability registry serves host and native builds without making Brain
  monolithic?
- Which exact numeric semantics fit OWL-LOGIC-01?
- When does Thinking need persistent episodic state instead of working memory?
- Which uncertainty model spans text, vision, and audio?
- What evidence qualifies a specialized model or separate service?
- Which SunBus/FastLane contracts can support future federation?
