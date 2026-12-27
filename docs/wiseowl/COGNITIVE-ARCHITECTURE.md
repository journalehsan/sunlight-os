# Wise Owl Cognitive Architecture

**Status:** canonical logical architecture, OWL-COGNITIVE-00  
**Date:** 2026-12-27  
**Scope:** documentation and planning; no runtime implementation is implied

This is the single reference for Wise Owl's cognitive boundaries. Milestone
records and implementation notes may add evidence, but must not define a
competing architecture.

## Position

**A language model is a component of intelligence, not intelligence itself.**
Wise Owl combines language understanding, structured knowledge, persistent and
working memory, deterministic computation, formal inference, reusable
procedures, bounded planning, perception, verification, authorized system
interaction, and natural-language realization. SunLLM and other models may
extend a capability; they are not required for every intellectual operation.

Language is an interface and a specialized capability. Internally, Wise Owl
uses typed concepts, entities, relationships, propositions, goals, constraints,
expressions, evidence, intermediate results, plans, and state transitions.
Free-form text is an input or presentation form, not the required
representation of a calculation or proof. Responses are assembled from
verified results and presentation choices.

## Current audit

| Capability | Existing footing | Classification |
| --- | --- | --- |
| Brain coordination | `wiseowl-brain` `CognitivePipeline`, context builders, runtime context, diagnostics, native and host IPC | Implemented foundation; request coverage remains bounded |
| Natural language | `GroundedChat` greeting/follow-up predicates, lexical query shaping, bounded response assembly | Implemented narrow English path; broader parsing planned |
| Guidance | Provider registry, bounded action planner, policy and runtime gates provide selection precedents | Partial; unified routing is `OWL-GUIDANCE-01` |
| Muscle Memory | Recognized greetings, deterministic local provider, explicit action grammar and reusable planner rules | Partial and distributed; qualification is `OWL-MUSCLE-01` |
| Knowledge | `wiseowl-index` qualified ingestion, lexical indexing, MemoryDB provenance and revision handling | Implemented retrieval foundation; typed claims and contradiction handling planned |
| Memory | `wiseowl-memory` working/hot/cold memory; `wiseowl-memorydb` durable records, relationships, WAL and identity | Implemented layers; semantic/episodic/procedural projections remain scoped work |
| Grounded chat | `GroundedChat` retrieves qualified evidence and preserves source identity | Implemented bounded path; compositional synthesis is OWL-SYNTHESIS-01 |
| Inference | Typed `InferenceProvider` and explicit OpenAI-compatible adapter | Optional host adapter; no mandatory model path |
| SunLLM | External inference runtime roadmap and provider seam | Optional infrastructure; it owns inference only |
| Action interaction | Planner, policy, confirmation, trusted executor, outcome observer and session lifecycle | Implemented safety boundary; not general cognition |
| Shared runtime | `wiseowl-runtime` shared Tokio policy | Implemented infrastructure |
| Perception | No general vision/audio capability verified in this checkout | Future `OWL-PERCEPTION-*` milestones |
| Math and logic | No dedicated safe expression engine verified | Next implementation milestone: `OWL-LOGIC-01` |
| Independent thinking | Synthesis plan types and bounded action planning are precedents, not a general engine | Future `OWL-THINKING-01` |

`OWL-SYNTHESIS-00`, `independent-synthesis-architecture.md`, and the
`OWL-SYNTHESIS-01` working tree remain the source of truth for the active
structured English experiment. This milestone does not modify that work.

## Logical reference architecture

```mermaid
flowchart LR
  I[Input modalities and events] --> P[Perception]
  P --> L[Natural Language]
  L --> B[Brain]
  B --> G[Guidance]
  G --> M[Muscle Memory]
  G --> T[Thinking]
  G --> K[Knowledge]
  G --> R[Memory]
  M --> ML[Math and Logic]
  T --> ML
  T --> K
  T --> R
  T --> X[Authorized tools and SunBus]
  K --> V[Evaluation and verification]
  R --> V
  ML --> V
  X --> V
  V --> S[Synthesis]
  S --> O[Natural language or structured output]
  E[Optional SunLLM or specialized model] -. candidate assistance .-> L
  E -. candidate plan/classification .-> T
  E -. optional realization .-> S
```

These are responsibility groups, not mandatory processes. Brain coordinates a
request and owns lifecycle, context assembly, strategy selection, result
decisions, and bounded fallback. Guidance selects a route and budget without
changing authorization. Muscle Memory handles recognized, stable procedures
without invoking Thinking. Thinking decomposes a goal and executes bounded
typed operations. Evaluation rejects unsupported, stale, contradictory, or
invalid results. Synthesis presents approved results and cannot create new
unsupported facts.

### Responsibility matrix

| Group | Owns | Does not own |
| --- | --- | --- |
| Perception | Input normalization and typed observations with confidence/provenance | Authorization or action dispatch |
| Natural Language | English normalization, intent/entity/relation parsing, reference resolution, response realization | Canonical knowledge or permissions |
| Brain | Request lifecycle, context, coordination, final route/result decisions | Every algorithm or an unrestricted transcript |
| Guidance | Route, capability selection, budgets, escalation and termination policy | Authorization overrides or fabricated capabilities |
| Muscle Memory | Cached answers, recognized intents, reusable procedures and validated workflows | Reusing stale results or bypassing policy |
| Math and Logic | Bounded arithmetic, comparisons, Boolean/formal operations and exact results | Natural-language guesswork or shell execution |
| Knowledge | Qualified sources, claims, relations, evidence, provenance, revisions and retrieval | Session scratch state and preferences |
| Memory | Working, semantic, episodic, procedural, conversation and preference state where supported | Duplicating source ownership or changing retention silently |
| Thinking | Goal decomposition, plans, operations, observations, revision and termination | Unbounded autonomy or raw private model traces |
| Evaluation | Mathematical/logical, evidence, provenance, constraint and semantic checks | Inventing evidence |
| Synthesis | Composition and presentation of verified results | Becoming an unverified knowledge source |
| SunLLM/models | Optional inference, classification, proposal or realization | Identity, memory, guidance, authorization or independent synthesis |

## Data flow and routing

```mermaid
sequenceDiagram
  participant C as Client or event source
  participant B as Brain
  participant G as Guidance
  participant Q as Capability
  participant V as Verification
  participant S as Synthesis
  C->>B: bounded request + identity/session
  B->>G: typed observation and context
  G->>Q: selected route + budget + authorization context
  Q-->>B: typed intermediate result + provenance
  B->>V: result, constraints, current context
  V-->>B: verified / unsupported / conflict / failure
  B->>S: approved results and presentation request
  S-->>C: response, result, action outcome, or clarification
```

The canonical internal vocabulary is `Goal`, `Problem`, `Premise`,
`Constraint`, `Hypothesis`, `CandidatePlan`, `PlanStep`, `RequiredCapability`,
`ExpectedResult`, `ObservedResult`, `Evidence`, `VerificationOutcome`,
`PlanRevision`, and `FinalConclusion`. Every result carries provenance and a
bounded lifetime. Confidence describes an observation or candidate; it does
not grant authority.

Route A, immediate deterministic execution, sends `2 * 2` through recognition,
Guidance or Muscle Memory, Math and Logic, verification, and presentation. It
does not retrieve knowledge, invoke a model, or run Thinking.

Route B, grounded knowledge synthesis, sends a supported question through
language understanding, Index/MemoryDB evidence retrieval, claim selection,
synthesis, provenance verification, and response. GroundedChat is the bounded
baseline; OWL-SYNTHESIS-01 adds compositional claims and realization.

Route C, independent multi-step reasoning, extracts goals and constraints,
builds a Thinking plan, executes Math and Logic operations, verifies them, and
then realizes the result. Numeric operations remain numeric operations.

Route D, optional escalation, identifies the missing capability, checks
authorization and resources, selects an eligible model/tool, validates its
candidate, and labels the source. If unavailable, Wise Owl states the
limitation or asks for clarification; it never disguises external inference as
independent capability.

## Guidance and Muscle Memory

Existing Guidance precedents are the provider registry, bounded action planner,
policy engine, runtime context gates, and fallback behavior. `OWL-GUIDANCE-01`
should unify them into a capability registry with declared input/output types,
budgets, authorization requirements, resource profile, failure states, and
evidence obligations. Selection must be deterministic and auditable for simple
routes.

Muscle Memory includes cached answers, reusable procedures, recognized intent
patterns, and validated solution strategies. A procedure is re-evaluated
against current inputs, source revisions, system state, permissions, and
identity. It may call Math and Logic directly, but never bypasses policy or
invokes Thinking for a recognized deterministic request.

## Thinking contract

Thinking is a bounded executor over structured state. Planning, execution,
observation, evaluation, revision, and termination are separate stages. A plan
step declares its required capability, expected result shape, evidence, budget
cost, and authorization requirements. An observed result records the actual
output and provenance. Revisions replace invalid or incomplete plans; they do
not create an implicit self-dialogue loop.

Safeguards are maximum plan depth, operation count, wall time, working memory,
tool calls, cycle detection, cancellation, explicit failure states,
authorization checks, and resource settlement. UI activity is derived from
processing events, verified steps, and tool outcomes; private model reasoning
traces are neither required nor exposed.

## Physical deployment and system integration

| Profile | Preferred arrangement | Rationale |
| --- | --- | --- |
| Lightweight SunlightOS | Brain plus reusable Rust modules; Memory and MemoryDB only where installed; optional SunBus adapters | Low memory and IPC overhead; deterministic paths remain offline |
| Workstation | Brain, Memory, MemoryDB, Index and optional SunLLM services under shared Tokio policy | Independent lifecycle and resource accounting justify boundaries |
| Server/intelligence host | Above services plus managed model/perception workers and optional federation | Hardware specialization and failure containment outweigh IPC cost |

A logical capability becomes a daemon only when security, isolation, lifecycle,
shared use, failure containment, concurrency, hardware specialization, or
portability provides a measured benefit. Small deterministic capabilities begin
as Rust modules. SunBus is the control plane; FastLane is optional bulk-data
transport and never an authorization shortcut. Potential consumers include
Vortex Shell, System Monitor, Files, Control Panel, Rapid Rabbit, Melody Mina,
Notifications, Calendar, Network, and Power services; each uses capability
checks, UAC, and session isolation.

## Security, resources, and research limits

Perception emits observations but cannot authorize actions. Brain and Thinking
consume capability-checked tool results. System actions remain subject to user
authorization, policy, confirmation, trusted execution, and session isolation.
Muscle Memory follows the same gates.

Do not deeply reason about trivial requests, retrieve when retrieval is not
needed, invoke a model when deterministic computation suffices, load inactive
heavyweight capabilities automatically, or retain unbounded intermediate state.
Measure combined resource consumption across participating services and keep
idle behavior event-driven.

Forward/backward chaining, typed relation composition, propositional and
restricted predicate logic, constraint satisfaction, graph search, case-based
reasoning, planning, evidence aggregation, and uncertainty models are future
task-specific options. Each must state domain assumptions, complexity, failure
modes, and measurable applicability. No general reasoning engine is implemented
by this milestone.

See [COGNITIVE-ROADMAP.md](COGNITIVE-ROADMAP.md) for dependencies and gates.
