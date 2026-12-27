# OWL-THINKING-01 · Independent multi-step reasoning and validated procedural learning

**PARTIAL.** The Linux gate passed for bounded English reasoning and reuse of a newly derived procedure on an input first seen after activation. The independent workload recorded zero model invocations. Qualified factual composition still runs through the existing Synthesis route. Native runtime and storage were outside this qualification.

[Architecture and supported English forms](independent-thinking-architecture.md) · [Machine-readable results and execution records](OWL-THINKING-01-results.json)

## Prerequisites and implementation

Guidance and Brain own selection, request identity, failure handling, and publication. Brain’s short-term layer has bounded typed slots for verified intermediate values. The shared Tokio runtime and admission limits are reused. Logic evaluates every arithmetic and Boolean operation. Independent Synthesis renders verified data as English and continues to own qualified Index questions. Muscle Memory executes the learned procedure through its existing interpreter. MemoryDB owns candidate records, revisions, WAL recovery, and durable status changes.

The prerequisite reports remain **PARTIAL**. Logic qualifies a bounded exact evaluator. Muscle Memory previously qualified reviewed procedures and an in-process MemoryDB reopen. Guidance qualified independent routing and host Index cancellation. Synthesis qualified its frozen reviewed subset and evidence rereads, with broader general coverage still open. Refinement qualified selected English computation wrappers and Linux Console behavior. The historical action planner and synthesis planner are separate mechanisms. The Thinking route uses neither to execute this numeric or deductive scope. [Logic](OWL-LOGIC-01.md) · [Muscle Memory](OWL-MUSCLE-01.md) · [Guidance](OWL-GUIDANCE-01.md) · [Synthesis](OWL-SYNTHESIS-01.md) · [Refinement](OWL-REFINEMENT-01.md)

Thinking lowers dependencies from the requested goal, resolves supplied facts and explicit implications, runs typed steps through Logic, and checks the output reference, units, and goal-specific conditions. Supported problems include sequential percentages, resource budgets with binary unit conversion, exact equal shares, and positive inference over up to three explicit implication links. Mixed-unit verification demonstrated one rejected plan and a conversion-aware replacement. There was no retry of an abandoned arithmetic step. A correctly calculated 400 MiB of projected usage was an intermediate on the 512 MiB example. The verified answer was 112 MiB remaining.

The Console uses its existing expandable activity strip. The response carries completed stages from Brain with measured elapsed times. Console keeps the same theme, CSD, icons, transcript, and scrolling. Operation results appear in the response. The medium-width Linux capture shows the complete expanded activity. The activity transport currently delivers the history with the completed response.

- [Memory budget with 112 MiB remaining](OWL-THINKING-01/memory-budget.png)
- [Plan revision and exact conversion yielding 0.625 GiB](OWL-THINKING-01/unit-conversion.png)

## Independent qualification

The distinct [development](OWL-THINKING-01/development.tsv) and [held-out](OWL-THINKING-01/held-out.tsv) fixtures comprise five development and nineteen held-out cases. They check exact intermediate results, units, the verified result, plan revision, and failure classifications. The expectations were separately calculated and reviewed by the implementer. This was a non-blind evaluation without independent authorship. Arithmetic and deduction tests use the shared Brain entry point and verify that no retrieval occurs for those goals.

The live workload uses release binaries over local Unix sockets with only loopback present and down. Its mixed routing controls exercised a standalone greeting, direct arithmetic, an existing percentage procedure, and a multi-source qualified synthesis response. The two budget examples executed Thinking with distinct activity, and unsupported, missing input, and division-by-zero cases produced limitations. Parallel conversations stayed isolated. Connecting, then disconnecting during an Index wait cancelled the turn. Stopping Index made a knowledge request abstain while a local Thinking request still completed. Cancellation within a Thinking plan, missing Logic, exhausted step and candidate budgets, and attempted qualification of a mutated candidate were tested directly through the typed execution and qualification contracts.

```sh
cargo test --release --offline --target x86_64-unknown-linux-gnu \
    -p wiseowl-brain -p wiseowl-logic -p wiseowl-muscle -p wiseowl-console

unshare -Urn env WISEOWL_THINKING_RESULTS=/tmp/owl-thinking.json \
    tools/wiseowl-host.sh thinking-check
```

## Current checkout recheck

On 2026-12-27, the host Thinking suite passed (3 passed, 1 live test intentionally ignored in the unit-only invocation). The isolated `thinking-check` live gate then passed in a Linux network namespace with loopback down and recorded zero provider calls. Its fresh matched 90-turn sample measured 163/329 µs Thinking and 103/146 µs procedure reuse (median/p95); these rerun values are recorded separately and are not merged into the earlier benchmark. The freestanding Brain/Index, freestanding Console, and native-std Brain/Index compile checks all passed. Native runtime and deployment remain NOT_RUN. See `current_recheck` in the [results file](OWL-THINKING-01-results.json).

## Learning and reuse

1. An isolated registry started with the shipped reviewed procedures and no equivalent sequential increase-then-decrease template. Brain solved a 100-unit case and verified the result of 96.
2. The verified plan became a candidate with three parameter roles and a fixed mathematical divisor of 100. The database retained candidate revision 1. A direct enable attempt failed. More solves left revision 1 intact, and reopening recovered identical candidate provenance.
3. The operator ran validation and enabled revisions 2 and 3. Qualification used eight independent examples and boundaries, including exact fractional parameters, a zero starting value, a 100-percent decrease, and rejected negative or out-of-range parameters. Candidate formation and retention were automatic in the opt-in profile. Validation and activation were explicit operator actions.
4. After Brain restarted, it first encountered a new 76-unit case with a 50-percent increase and 25-percent decrease. Muscle Memory bound the parameters and verified 85.5. Guidance recorded a procedure invocation and zero Thinking invocations. The three matched benchmark inputs also reused the procedure on all 90 turns.
5. The operator disabled the procedure, reopened Brain, and observed a return to Thinking. Retirement published revision 5, and a further enable attempt failed. Another restart continued to route that family to Thinking.

Reused execution retains the six arithmetic operations, four input constraints, and the inverse verification. The Muscle interpreter runs an additional exact equality assertion on the recovered value. Numeric result agreement was tested on the same inputs before and after activation. Rendering on the reuse path presents the verified result without repeating the Thinking execution summary.

## Performance and resources

Linux release measurements on an Intel Core i7-1260P. Each side ran 90 matched turns across the same three input combinations. Values are median / p95 in microseconds. The worker measurement includes recognition and realization. Transport measurements also include socket and scheduling time.

| Measurement | Thinking | Reused procedure |
| --- | ---: | ---: |
| End-to-end Unix socket | 219 / 656 | 74 / 245 |
| Brain worker | 41 / 96 | 14 / 38 |
| Selection | 27 / 56 | 10 / 25 |
| Procedure lookup and binding | 18 / 34 | 8 / 19 |
| Planning | 1 / 2 | No planner |
| Step execution and input checks | 2 / 4 | Included in worker latency |
| Final verification | 0 / 1 | Included in worker latency |
| Candidate abstraction | 4 / 10 | No candidate |

Thinking visited seven relations, considered one candidate, and executed six calculation steps per matched turn. The reused procedure visited zero relations and performed the same six calculations. The timed operator validation command took 1,066 µs including process startup and the database commit. Direct arithmetic measured 55 / 352 µs over 30 Unix socket turns. The qualified multi-source control recorded 992 µs during its retrieval stage in one sample. The live log recorded 229 request records, 101 Thinking invocations, 92 Muscle Memory invocations, 3 qualified evidence calls, and 0 provider invocations. Counts classify preconditions and final checks separately by execution path. Procedure verification count includes its four assertions on the inputs and the exact recovery check.

The fixed intermediate-value buffer was 688 bytes on Linux x86_64. The matched workload reached six occupied slots. Brain private mappings were 3,584 KiB before the idle window and 3,684 KiB after the Thinking batch, an observed increase of 100 KiB. On the restarted Brain, private mappings were 3,496 KiB after reuse, 3,496 KiB after two seconds, and 3,548 KiB after the Index wait cancellation and recovery check. Both two-second idle windows accrued zero CPU ticks. These process-level samples include service code and allocator residency. The detailed Thinking response and shorter reuse response also differ in transport cost.

## Qualification boundaries

| Area | Status | Evidence |
| --- | --- | --- |
| Exact arithmetic, Boolean deduction, and plan revision | PASS | Typed result and intermediate checks in both fixtures, bounded mixed-unit revision on live Brain |
| Model-independent Linux routing | PASS | Isolated network namespace, zero provider calls, separate greeting, Logic, Muscle Memory, and Knowledge routes |
| Candidate qualification, restart, and held-out reuse | PASS | Candidate v1 to enabled v3, eight validation cases, new bindings with no Thinking, disable and retire through v5 |
| Lifecycle and failure containment | PASS | Typed cancellation, budgets, missing operation capability, invalid derivation, exact failure, live concurrent requests and Index wait cancellation |
| Qualified factual premises inside Thinking | BLOCKED | Reviewed claims and locator checks are implemented in Synthesis. A qualified typed fact-to-plan adapter with scope and revision revalidation is still needed. |
| General English and procedural abstraction | PARTIAL | Controlled English forms, one reviewed pure candidate family, one specific plan revision policy |
| Linux UI | PASS | Genuine 1120 × 1000 Wayland captures with run-derived expanded activity, exact answers, and conversion evidence |
| Performance and memory | PARTIAL | Observed timed samples and Brain process memory. No heap-profiler delta against a prior binary or isolated per-operation measurement. |
| Native compile | PASS | Freestanding Brain, Index, and Console, plus native-std Brain and Index |
| Native runtime and durability | NOT_RUN | No deployment or guest operations. The generation 58 incident VM and SUNSTATE were left untouched. |

Native checks used the supported offline compile commands.

```sh
cargo check --offline --target x86_64-unknown-none \
    -p wiseowl-brain -p wiseowl-index --no-default-features --features sunlightos
cargo check --offline --target x86_64-unknown-none -p wiseowl-console
bash tools/build_native_std.sh check --offline \
    -p wiseowl-brain -p wiseowl-index --no-default-features --features sunlightos --release
```

## Follow-through

**OWL-MUSCLE-02** can build on explicit operator validation with authorization-scoped registry management, durable validator receipts, and defined live invalidation semantics. The Linux startup snapshot requires restart to take up status changes. Native persistence should follow its own storage qualification.

**OWL-THINKING-02** should qualify a narrowly typed adapter from reviewed Index claims to scoped facts. It should retain source and revision identity through inference and revalidate the evidence before publication. Independently authored English and structured goal fixtures can then measure factual reasoning, clarification, and additional plan revisions.
