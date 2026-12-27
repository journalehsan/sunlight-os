# OWL-MUSCLE-01 · Parametric Procedural Memory

**Date:** 2026-12-27  
**Status:** PARTIAL implementation and Linux qualification

OWL-MUSCLE-01 adds one procedural-memory subsystem, `wiseowl-muscle`. It is a
bounded `no_std`-compatible Rust capability used by Brain before the existing
Logic Engine and grounded fallback paths. A procedure stores a reviewed
relationship between typed inputs and bounded Logic Engine operations; it does
not store a computed answer.

The milestone is PARTIAL because the host path and the muscle crate's native
compile pass, but the installed guest, native Brain binary, UI screenshots,
service-level provider counters, and IPC-level performance qualification were
not run. The generation 58 incident VM was not touched.

## Existing architecture audit

The repository did not contain a separate executable Muscle Memory service.
The qualified existing behavior was:

- `wiseowl-brain::chat::GroundedChat` owns the request/session lifecycle and
  ordinary retrieval fallback.
- `wiseowl-brain::logic` recognizes a deliberately small arithmetic wrapper and
  calls `wiseowl-logic`.
- `wiseowl-logic` provides exact rational arithmetic, comparisons, Boolean
  operations, traces, and explicit resource errors.
- `wiseowl-memory` owns short-term memory contracts; `wiseowl-memorydb` owns
  durable long-term records and already has a `Procedure` record kind.
- `wiseowl-index`, synthesis, GroundedChat, optional inference providers, and
  existing response metadata remain in their existing ownership boundaries.

The implementation retains the Logic Engine, Brain lifecycle, ordinary
retrieval, independent synthesis, and optional SunLLM/inference integration.
It extends the missing procedural layer rather than creating a parallel Logic
Engine or a second Muscle Memory service. Built-in reviewed definitions are
available without database startup; `PersistentRegistry<S>` uses MemoryDB when
durable candidate/reviewed definitions are needed.

## Data flow

```text
input understanding
  -> exact normalized procedure templates
  -> typed parameter binding
  -> precondition checks
  -> bounded procedure steps
  -> wiseowl-logic operations
  -> output type/postcondition verification
  -> response presentation
```

No retrieval, Thinking, provider, network, shell, dynamic evaluator, loop,
recursion, or generated code is on this path. If discovery returns no exact
supported procedure, Brain continues to the existing deterministic expression
route or its normal knowledge route. A narrow incomplete recognized template
produces clarification; it is not executed with defaults.

## Typed schema and authoring rules

The Rust schema is in `wiseowl-muscle/src/lib.rs`; its stable payload format is
implemented in `src/wire.rs` with schema version `1` and an `OWPR` magic value.
The principal fields are:

| Field | Contract |
| --- | --- |
| identity | non-empty id, human name, positive version |
| intent and patterns | supported intent plus normalized exact templates with named slots |
| inputs | required typed Number/Boolean slots and optional integral bounds |
| domain and preconditions | inspectable domain assumptions and bounded checks |
| steps | `ReadInput`, `Arithmetic`, `Assert`, `Compare`, and `Produce` only |
| capabilities | declared Logic Engine capability labels |
| intermediates/output | indexed variables, output type, and one produced result |
| postconditions/verification | inspectable checks and qualification evidence |
| limits | maximum steps, intermediate values, and trace entries |
| provenance | source/reviewer string and qualification state |
| presentation | constrained `{input}` / `{result}` substitution only |

Procedure definitions are data, not scripts. Unknown wire operation tags,
unknown value types, malformed references, duplicate variables, cycles through
unassigned variables, oversized lists, invalid versions, and invalid output
definitions fail validation before execution. There is no arbitrary pointer,
shell command, dynamic expression, or unrestricted tool field.

Authoring policy:

1. Start with a general relationship, not an evaluation answer.
2. Use named typed slots for every value required to compute the result.
3. Use only the bounded step enum and existing Logic Engine operations.
4. State domain assumptions, denominator/range checks, output type, and
   independent verification rules.
5. Mark new definitions `Candidate` until independent examples and review are
   complete. Only `Enabled` definitions are discoverable automatically.
6. Increase the version for a replacement; never silently reinterpret an
   enabled version.
7. Do not promote conversation text, one successful answer, or model output to
   an executable procedure.

## Initial reviewed library

The built-in library contains seven explicitly reviewed definitions:

- percentage of a value;
- percentage increase;
- percentage decrease;
- ratio with a non-zero denominator;
- rectangle area;
- triangle area (`base × height / 2`);
- greater-than Boolean comparison.

Each accepts new numeric inputs and re-executes its steps. For example, the
held-out triangle case `base = 19`, `height = 7` produces `66.5`; no triangle
answer is stored. Storage units, arbitrary lists/averages, external resource
state, and side-effecting procedures are intentionally deferred because the
currently qualified Logic Engine has no unit or state capability contract.

## Matching, binding, and routing safety

Matching uses normalized lowercase whitespace and exact literal/template
segments. Numeric slots are parsed by the existing Logic Engine and are bound
as exact rationals. A procedure is not selected from a number word alone.
Explanation and formula requests remain ordinary knowledge requests. Missing
template fields return a clarification such as “I need the height to apply that
procedure.” Multiple exact matches return clarification rather than selecting
the first candidate. Zero denominators, invalid types, unsupported operations,
and failed assertions return typed failures.

Brain exposes `ResponseMode::DeterministicProcedure` and
`ChatOutcome::ProceduralComputed`, separate from direct arithmetic's
`DeterministicComputation`. The prior `Calculate 15% of 240 -> 36` behavior is
preserved through the existing direct wrapper; the explicit procedural form
`What is 15% of 240?` returns `15% of 240 is 36.`

## Registry and lifecycle

`PersistentRegistry<S>` reuses `wiseowl-memorydb::Database<S>` and stores
definitions as `LongTermMemoryKind::Procedure` records. It supports:

- registration after structural validation;
- idempotent exact-payload behavior through MemoryDB deduplication;
- versioned replacement with supersession;
- status changes and retirement through new revisions;
- durable reload after reopening the same backend;
- candidate definitions remaining ineligible until `Enabled`;
- bounded query and payload recovery.

The restart test uses the real MemoryDB WAL/segment formats with `MemoryStore`
and reloads the same backend. A production Brain/MemoryDB IPC wiring change is
not claimed by this milestone; Brain currently initializes the reviewed static
library, while the persistence adapter is ready for the service-owned registry
integration in OWL-GUIDANCE-01.

## Qualification evidence

The repeatable fixtures are in
[`OWL-MUSCLE-01-fixtures.json`](OWL-MUSCLE-01-fixtures.json), with executable
tests in `wiseowl-muscle/tests/qualification.rs` and
`wiseowl-brain/tests/owl_muscle.rs`.

| Area | Result |
| --- | --- |
| independent held-out procedure values | PASS, 8 distinct inputs |
| missing input, explanation, zero denominator, Boolean false | PASS |
| Brain route and no-retrieval path | PASS |
| MemoryDB registration/reload | PASS, in-process durable-format restart test |
| malformed/unknown operation validation | PASS at wire/structural validation boundary |
| Logic Engine reuse | PASS; all procedure arithmetic calls `compute_binary` |
| model/network independence of muscle crate | PASS by dependency/source path; no provider imports |
| warm match+bind+execute | PARTIAL qualification; observed p95 6,722 ns |
| encoded small-registry size | PARTIAL qualification; observed 3,275 bytes |
| native `wiseowl-muscle` compile | PASS (`x86_64-unknown-none`) |
| native Brain compile | NOT_RUN |
| installed guest / incident VM | NOT_RUN; incident VM untouched |
| genuine Linux UI screenshots | NOT_RUN; no screenshot harness was run |
| qualified Brain provider-call guard | PASS; counting provider remained at zero |
| service-level zero-provider counters | NOT_RUN; no daemon-wide counter is exposed |

The warm timing is a single host test with 1,000 repetitions and excludes IPC
and presentation. It is evidence for this implementation, not a release-wide
performance claim. No permanent worker or polling loop was added.

## Memory distinctions

Procedural records contain reusable instructions. They are distinct from:

- semantic memory: qualified facts and relations in Knowledge/Index;
- episodic memory: records of events or experiences;
- working memory: request-local bindings and intermediate values;
- answer cache: a separately governed prior answer, which is not used by this
  path.

## Future Thinking contract

Thinking may later submit a `Procedure` with status `Candidate` through the
registry boundary. The submitter must provide typed slots, generalized steps,
domain assumptions, provenance, independent test evidence, and a requested
version. The registry validates structure and persists the candidate, but
automatic execution eligibility still requires explicit review and a status
transition to `Enabled`. OWL-MUSCLE-02 may add candidate testing and controlled
promotion; it must not infer general correctness from one execution.

## Recommendations

- `OWL-MUSCLE-02`: add controlled candidate test bundles, approval records,
  stronger duplicate/ambiguity diagnostics, and service-owned persistent
  registry loading without enabling autonomous promotion.
- `OWL-GUIDANCE-01`: make this route a first-class capability with declared
  budgets, authorization context, route counters, persistence ownership, and
  provider/retrieval suppression evidence.
- `WOK-OWL-001`: add canonical Wise Owl identity knowledge as a separate,
  reviewed semantic-memory task.
- `WOK-OWL-002`: add scoped concept aliases/synonym indexing without changing
  procedural matching semantics.
- `WOK-OWL-003`: add real Markdown table rendering in the presentation layer.
- `WOK-OWL-004`: add controlled English realization variation after preserving
  deterministic result text and metadata.

These lightweight improvements are complementary and were not expanded into
this milestone.
