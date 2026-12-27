# OWL-COGNITIVE-00 · Hybrid Cognitive Architecture and Roadmap

**Date:** 2026-12-27  
**Status:** architecture and planning milestone; no implementation changes

## Deliverable

This milestone establishes Wise Owl as a hybrid cognitive intelligence system.
It reconciles Brain, Guidance precedents, GroundedChat, Memory/MemoryDB, Index,
the inference adapter, action policy, shared runtime, and OWL-SYNTHESIS-00/01
with a future architecture for deterministic computation, structured
reasoning, perception, verification, and optional models.

Canonical references:

- [Cognitive architecture](COGNITIVE-ARCHITECTURE.md)
- [Cognitive roadmap](COGNITIVE-ROADMAP.md)
- [OWL-SYNTHESIS-00](OWL-SYNTHESIS-00.md)
- [Independent synthesis architecture](independent-synthesis-architecture.md)
- [Mercury roadmap](WISEOWL_MERCURY_ROADMAP.md)

## Audit conclusions

The repository has reusable foundations rather than a blank architecture.
Brain coordinates bounded requests and context; GroundedChat provides lexical
grounded retrieval and bounded follow-up; Index owns qualified ingestion and
lexical search; Memory owns bounded short-term lifecycle; MemoryDB owns durable
records, provenance, revisions, and relationships; action planner/policy/
executor enforce authorization boundaries; and the inference adapter is an
explicit optional host path.

No verified general math/logic engine, unified Guidance contract, independent
Thinking engine, vision capability, or audio capability was found. Existing
names retain their meaning. Muscle Memory is a logical responsibility currently
distributed across deterministic greetings, recognized chat patterns, local
providers, and bounded planner rules. Guidance has selection and budget
precedents but is not a new daemon. Thinking is future bounded orchestration,
not a rename of the action coordinator. Index/MemoryDB own source claims and
provenance; Memory owns cognitive state and lifecycle.

## Adopted boundaries

1. Natural language is an interface and specialized capability, not the
   mandatory internal representation.
2. Brain coordinates but does not absorb every algorithm.
3. Guidance chooses routes and budgets but cannot override authorization.
4. Muscle Memory reuses procedures only after current-state, source, permission,
   and identity validation.
5. Math and Logic are deterministic first-class capabilities.
6. Thinking is bounded, typed, cancellable, and verifiable.
7. Perception emits observations and cannot authorize actions.
8. SunLLM is optional infrastructure and never owns memory, identity, guidance,
   thinking, tools, or independent synthesis.
9. Logical capabilities do not automatically become process boundaries.
10. UI activity reports verified events and results, not private model traces.

## Routes and next implementation

The architecture defines immediate deterministic execution, grounded knowledge
synthesis, multi-step independent reasoning, and explicit optional escalation.
Each route has typed results, provenance, verification, and honest failure or
limitation outcomes. Diagrams and the component matrix are maintained in
[COGNITIVE-ARCHITECTURE.md](COGNITIVE-ARCHITECTURE.md).

After OWL-SYNTHESIS-01 qualification, the next implementation milestone is
**OWL-LOGIC-01**. This milestone deliberately does not implement it, modify
SunLLM execution, download models or datasets, create speculative services, or
interrupt active synthesis work. Its contract and acceptance criteria are in
[COGNITIVE-ROADMAP.md](COGNITIVE-ROADMAP.md).

## Limitations and synchronization

The architecture does not choose a universal reasoning algorithm, claim schema
projection, uncertainty calculus, numeric precision policy, model-selection
strategy, or federation protocol. Those choices require bounded experiments.
A rule engine is not assumed to solve arbitrary reasoning, and a language model
is not a substitute for verification.

Existing documents retain narrower authority:

| Document | Scope |
| --- | --- |
| `WISE_OWL_BRAIN_FOUNDATION.md`, `WISE_OWL_BRAIN_V1_CONTRACT.md` | Brain lifecycle, IPC, provider foundation |
| `WISE_OWL_MEMORY_FOUNDATION.md`, `WISE_OWL_LONG_TERM_MEMORY.md` | Memory ownership and persistence |
| `OWL-CHAT-01.md` | GroundedChat behavior and limits |
| `OWL-SYNTHESIS-00.md`, `independent-synthesis-architecture.md`, `independent-synthesis-roadmap.md` | Active synthesis research and implementation |
| `inference-runtime-roadmap.md`, `OWL-INFERENCE-01.md` | Optional SunLLM/inference qualification |
| `WISEOWL_BOUNDED_ACTION_PLANNER_V1.md` and action/policy documents | Authorized action boundaries |
| `WISEOWL_MERCURY_ROADMAP.md` | Product roadmap and evidence vocabulary |

The requested `VISION.md`, `ARCHITECTURE-PRINCIPLES.md`,
`INTELLIGENCE-ARCHITECTURE.md`, `MERCURY-ROADMAP.md`, and `RESEARCH-AGENDA.md`
names are not present in this checkout. Their applicable Wise Owl content is
represented by the existing `WISE_OWL_*`, `WISEOWL_*`, synthesis, inference,
and research documents listed above; this milestone avoids creating duplicate
legacy-named architecture files.

Where older documents describe a local provider or extractive fallback, read it
as a current capability with the status stated there, not as a requirement that
all future cognition be language-model based.
