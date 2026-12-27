# OWL-GUIDANCE-01 · Cognitive guidance and execution coordination

**Status — PARTIAL.** The unified conversation path is implemented. Linux
routing, independent execution, lifecycle faults, Wayland presentation, and
an explicit turn through the installed local Qwen model passed the focused
qualification. Native evidence is compile-only. Real-model cancellation and
automatic resource settlement remain unqualified. [Machine-readable results](OWL-GUIDANCE-01-results.json)

## Request lifecycle and architectural audit

The Console submits a request ID, session ID, conversation ID, locale, and
original text through its existing transport. Linux Brain checks the Unix peer
and scopes context to peer process, session, and conversation. Native Brain
requires the existing Console session attestation and checks the session ID.
Both call `GroundedChat::coordinate`. Brain owns admission, context lifetime,
publication, and the response envelope. Guidance selects the operation and
budget. GroundedChat invokes the existing implementations and presents their
outputs. Logic, Muscle Memory, Index, synthesis, and the inference adapter
retain their execution and verification responsibilities. The legacy Brain
Greeting IPC and the separately authorized action coordinator keep their
existing entry points. [Canonical architecture](COGNITIVE-ARCHITECTURE.md)

The audit used the Mercury vision, the canonical cognitive architecture and
roadmap, the host and async milestones, and the source and qualification
records for Inference, Logic, Muscle Memory, Synthesis, and Refinement. No
separate runnable OWL-ROUTER selector was present. The inference registry
holds provider descriptors and the host adapter configures one endpoint.
The action planner, policy checks, and trusted executor provide separate
precedents for typed selection and authorization. This milestone implements
conversation selection in Brain's Guidance and reuses the inference registry's
descriptor contract. [Mercury](WISEOWL_MERCURY_ROADMAP.md) ·
[OWL-COGNITIVE-00](OWL-COGNITIVE-00.md) · [Inference](OWL-INFERENCE-01.md) ·
[Host](OWL-HOST-01.md) · [Logic](OWL-LOGIC-01.md) ·
[Muscle Memory](OWL-MUSCLE-01.md) · [Synthesis](OWL-SYNTHESIS-01.md) ·
[Refinement](OWL-REFINEMENT-01.md)

| Request | Before | Current route and owner |
| --- | --- | --- |
| Exact standalone greeting | Each entry point called the shared chat local predicate | Guidance matches the bounded phrase without allocating a lowercased copy. Existing Brain presentation replies locally. |
| Identity and live capability questions | Identity text was grounded, with runtime claims selected from the chosen chat entry point | Guidance selects identity. Host Brain reads the pinned qualified identity locators. Native uses the digest-checked packaged source. Dynamic capability text uses the current profile and Index endpoint presence. Presence means configured, with health tested on use. |
| Symbolic, written, and Boolean expressions | Chat did procedure matching before every Logic request | Complete ordinary expressions bypass Muscle Memory. Logic owns normalization of computation candidates, exact evaluation, and errors. The two overlapping conversational wrappers allow a reviewed full template to claim the request. |
| Parameterized procedures | Discovery and execution were bundled within a chat fast path. The written percentage example reached Logic instead of the reviewed procedure. | Guidance receives a bound candidate from the existing registry. Muscle Memory executes the exact procedure ID and version, verifies its output, and preserves the trace. The reviewed percentage procedure accepts the written form. |
| Knowledge and independent synthesis | Three chat entry points had different coverage and fallback rules. Passage ranking reshaped the lexical query a second time. | Synthesis gets the original question when enabled. An unrecognized synthesis request can issue one coverage-checked lexical search. Qualified evidence is fetched again only for the existing synthesis freshness verification. Extraction and inference share the lexical query shaping and ranking. |
| Follow-up | Optional inference re-entered the extractive entry point for follow-ups. A failed or intervening turn could leave an older numeric result eligible. | Guidance resolves local reference forms before inference. Numeric addition binds the preceding completed exact numeric value. Boolean and failed turns make numeric references ineligible. A grounded topic remains eligible through a greeting, with scoped synthesis focus for reviewed question forms. Ambiguity is explicit. |
| Unsupported or insufficient | Loose lexical eligibility could return an unrelated passage, or an extractive miss could be labeled independent output | An unrecognized synthesis turn gets one bounded lexical attempt. A miss returns the existing no-source response. Recognized synthesis insufficiency retains its own disposition. Unsupported operations and missing parameters retain typed outcomes. |
| Optional inference and errors | Provider presence chose the ordinary host chat entry point. Generation and its prompt evidence could share grounded attribution on legacy replies. | Hosted model invocation requires the explicit `/model <question>` request, a configured eligible endpoint, permission under the profile, qualified evidence, and available budget. Generated output carries provider and model metadata. On failure, the first eligible passage supplies a labeled fallback from the same search. |

## Registry and execution contract

`guidance::Request` borrows the original input and carries
`RequestIdentity`. Selection uses a trimmed view and passes candidate-local
forms to Logic, Muscle Memory, and synthesis. No model classifies a request.
The grammar owners retain typed expressions, bindings, concepts, section
locators, and response preferences such as an explicit comparison table. The
request envelope scopes authority independently of the text.

The logical capability identifiers and I/O below correspond to
`guidance::CAPABILITIES`. Index availability and provider configuration are
runtime inputs. Capability discovery describes eligible functionality within
Brain. Physical service lookup and authorized operations stay in the
existing adapters and policy layers.

| Capability ID | Input → output | Availability, resources, and verification |
| --- | --- | --- |
| `owl.greeting.v1` | Recognized phrase → local greeting | Local and ready. Standalone English forms. |
| `owl.identity.v1` | Identity intent and runtime profile → prose and identity provenance | Qualified locator read on Linux, packaged identity on native. Runtime status is scoped to the current profile. |
| `owl.logic.v1` | Bounded expression or operands → exact rational or Boolean | Local and ready. Logic validates syntax, operand types, limits, and arithmetic. Units and formal deduction remain outside the engine. |
| `owl.procedure.v1` | Matched version and bindings → exact result and operation trace | Local reviewed definitions. Current validation, preconditions, execution replay, and postconditions belong to Muscle Memory. |
| `owl.context.v1` | Scoped reference → bound value, grounded topic, or reviewed concept focus | Local bounded conversation state. Ambiguous references require clarification. |
| `owl.retrieval.v1` | Qualified query or locators → qualified hits or chunks | Index and MemoryDB. Search is a qualified read. Index can intern query vocabulary within its existing quotas. |
| `owl.extract.v1` | Qualified hits → attributed excerpt | Local ranking and presentation on eligible retrieval results. Short domain-scoped near matches identify themselves as related excerpts. Inference requires full coverage. |
| `owl.synthesis.v1` | Question and concept focus → response plan with claims and evidence | Linux reviewed synthesis profile. Uses qualified locators, revalidates the premise set, and retains the existing English realization. |
| `owl.inference.v1` | Eligible question and qualified context → attributed generation | Optional host adapter and explicitly configured endpoint. Requests are complete-response only. Generated claims are unverified and carry no verified evidence citation. |

Guidance's plan uses a closed operation enum with bound data. Its strategy
declares capability requirements and its execution report records actual
retrieval and model calls, verification, fallback, outcome, and presentation
mode. Simple plans need no operation list allocation. An exact computation
retains its typed expression, value, and operation count. Bound addition
retains both operands. Procedures retain ID, version, result, and trace.
Synthesis retains reviewed propositions, premises, and attachments. Generation
retains provider identity, model ID, finish reason, and usage where reported.

Outcome states cover success, partial success, insufficient evidence,
unsupported, ambiguous, missing parameters, invalid input, unavailable,
resource limit, timeout, cancellation, authorization denial, and verification
failure. Transport-level failures can reject a request before a capability
runs. Timeouts and disconnects cannot publish a stale completion. Brain
stages per-request context changes and commits them after writing the matching
reply. A generated answer cannot establish a grounded follow-up reference.
The current legacy extractive reply envelope carries one primary citation.
Rich independent synthesis replies carry the full citation set within the
existing wire limit.

## Decision and fallback matrix

| Evidence of intent | First operation | Bounded continuation and terminal behavior |
| --- | --- | --- |
| Standalone salutation or stable product identity | Greeting or identity | Local greeting or pinned identity prose. Report unavailable evidence for a failed host locator read. |
| Complete ordinary expression | Logic | Present exact result or input, arithmetic, or limit error. |
| Full reviewed template in an overlapping wrapper, or specialized calculation | Muscle Memory | Apply fresh bindings and validate. Partial unique matches request named inputs. Ambiguous or failed matches stay visible. A recognized complete expression can supersede an incomplete procedural match. |
| Explicit addition to an eligible previous numeric result | Context → Logic | Use exact prior value and current operand. Clarify missing number or reference. |
| Explicit topic follow-up | Context → supported synthesis or qualified extraction | Resolve only eligible focus or source. Request a topic if no scope is available, or report no additional grounded information. |
| Reviewed knowledge question, with independent synthesis enabled | Synthesis → qualified locators → revalidation → realization | Unrecognized requests get one lexical attempt. Insufficiency, conflict, failed verification, and ambiguous supported forms retain their dispositions. |
| Knowledge request in extractive mode | Qualified search → coverage → extractive presentation | Return relevant provenance, an explicitly related short excerpt, or no qualified source. |
| Explicit model request in an eligible profile | Qualified search → optional provider | One provider call at most. A failed or timed-out provider can reuse the first eligible passage. An absent provider or independent-only policy rejects the explicit request. |
| Unresolved standalone reference, invalid or excessive input | Clarify or reject | Terminate locally. |

The default includes a 4,096-byte internal input ceiling, two evidence
requests, 32 lexical hits, one optional model call, and a 6.5-second hosted
turn limit. The Console wire bounds input to 4,000 bytes. Logic, Muscle
Memory, and synthesis also enforce their own bounds on expressions,
intermediates, reviewed candidates, and response size. Provider prompts take at
most three passages. The existing provider context limit is checked
conservatively from byte length where configured, and the adapter bounds
output tokens, response size, and socket exchange time. Model loading is
owned by the configured inference service. A configured endpoint is an
operator opt-in, and the turn's `/model` prefix is a separate opt-in. The
independent-only profile disallows that use. `WISEOWL_REVIEWED_SYNTHESIS=1`
enables reviewed knowledge synthesis in a profile that also permits explicit
model requests. `WISEOWL_LOCAL_ONLY=1` permits
only a literal loopback model endpoint, with no hostname resolution used to
establish eligibility. Operations do not authorize tools or consult
arbitrary user memory.

Linux uses the existing Tokio runtime with at most 32 accepted client tasks,
four admitted conversation workers, one in-flight request per conversation,
and 128 volatile conversation slots. Admission is non-waiting. Transport
cancellation interrupts the host wait on Index and discards staged state.
Local synchronous work uses a publication checkpoint. The complete-response
provider adapter has a deadline and no in-flight model-abort API. A worker
already inside provider code can retain its slot until that call returns.
The OS resolver remains outside the adapter's timed socket exchange. The
host deadline still prevents late delivery. No new continuously polling
workers were added. Diagnostics record request ID, strategy, outcome,
invocation counts, timings, verification, and fallback. They omit user
message text, prompts, evidence quotations, and credentials.

## Reproduce the Linux qualification

The 28-turn [frozen fixture](OWL-GUIDANCE-01/held-out.tsv) includes a
continuous mixed thread and a separate held-out thread. It was written before
selection changes. The test checks the negotiated mode, the expected answer
or limitation, request correlation, and citation presence or absence. The
checked-out pre-change host binaries were copied before baseline execution.
The earlier binary can be selected through `WISEOWL_HOST_PREBUILT_BIN` with
`WISEOWL_GUIDANCE_BASELINE=1` to report baseline mismatches.

```sh
unshare -Urn env WISEOWL_INDEPENDENT_SYNTHESIS=1 \
    WISEOWL_GUIDANCE_TRACE=1 WISEOWL_SYNTHESIS_TRACE=1 \
    WISEOWL_GUIDANCE_LIFECYCLE=1 WISEOWL_SYNTHESIS_FAULT=1 \
    tools/wiseowl-host.sh guidance-check

unshare -Urn bash -c 'ip link set lo up && exec env \
    WISEOWL_GUIDANCE_PROVIDER_ONLY=1 WISEOWL_SYNTHESIS_STUB=1 \
    WISEOWL_INDEPENDENT_SYNTHESIS=0 WISEOWL_LOCAL_ONLY=1 \
    WISEOWL_GUIDANCE_TRACE=1 tools/wiseowl-host.sh guidance-check'
```

Repeat the loopback command with `WISEOWL_INDEPENDENT_SYNTHESIS=1` to
exercise a configured endpoint under independent-only policy. The fixture
answers one eligible request, returns an HTTP 503 on another, and stalls a
third. The real-provider gate uses an already installed Ollama model and
checks the 13-turn mixed fixture before the explicit model request and a
following deterministic turn.

```sh
env WISEOWL_GUIDANCE_REAL_PROVIDER=1 WISEOWL_GUIDANCE_TRACE=1 \
    WISEOWL_LOCAL_ONLY=1 WISEOWL_INDEPENDENT_SYNTHESIS=0 \
    WISEOWL_REVIEWED_SYNTHESIS=1 WISEOWL_INFERENCE_URL=http://127.0.0.1:11434/v1 \
    WISEOWL_INFERENCE_MODEL=qwen3-4b-q4km-local:latest WISEOWL_INFERENCE_MODE=/no_think \
    WISEOWL_INFERENCE_MAX_OUTPUT_TOKENS=24 WISEOWL_INFERENCE_TIMEOUT_MS=6400 \
    tools/wiseowl-host.sh guidance-check
```

### Routing, independence, and lifecycle

- **PASS** for 28/28 route and completion checks. The baseline matched 19/28
  expected response modes and completed 18/28 tasks under the same rubric.
  Known baseline gaps included written percentage routing, stale or
  nonnumeric references, and the acronym question form.
- **PASS** for the isolated independent workload. On 252 traced turns,
  Guidance recorded 45 lexical searches, 54 qualified evidence reads, and
  zero provider calls. All 117 Logic, bound-addition, and procedure turns
  had zero lexical, evidence, and model calls. Synthesis performs its planned
  second qualified read for verified answers. Counts refer to Brain-to-Index
  calls and exclude Index-internal alias queries. The isolated loopback
  independent-only gate received zero connections even with the fixture
  provider configured. The ordinary no-network profile used no network.
- **PASS** for the loopback provider adapter. Three model calls covered a
  generated reply, a provider-unavailable fallback, and a provider-timeout
  fallback. Following deterministic and knowledge turns did not call it.
  Loopback passed under local-only policy, and a provider without a loopback
  transport was rejected before retrieval or invocation in the contract test.
- **PASS** for the real local provider gate. All 13 independent turns in the
  mixed thread made zero model calls. The explicitly selected installed Qwen
  model first hit its deadline at 6,418 ms and fell back to a cited excerpt.
  A scoped retry returned a generated answer at 4,584 ms with model attribution
  and no verified citations. The next computation made zero model calls. An
  earlier cold-start trial with a 4-second provider limit and 96 output tokens
  returned three cited timeout fallbacks. Ollama reported the runner at
  3.9 GB on CPU while loaded. After testing, the runner was explicitly
  unloaded and the local service and installed weights remained available.
- **PASS** for the hosted fault workload. Two concurrent conversations kept
  separate exact results. One disconnected client cancelled its turn and
  preserved prior context. Four stalled Index requests occupied the worker
  limit, a fifth request received 429, and the stalled requests returned 504.
  Resuming Index recovered both calculation and knowledge. A separate
  stopped-Index test returned the qualified-source limitation. All isolated
  services shut down. Forced interruption inside a real model is **NOT_RUN**.
- **PASS** for the continuous 13-turn Linux Wayland conversation using the
  reviewed corpus. Captures are from the actual Console and daemons on a
  1120 × 1000 compositor output. The conversation reached greetings,
  identity, arithmetic, procedure reuse, bound addition, Boolean evaluation,
  clarification, a knowledge acronym, multi-source synthesis, abstention,
  and recovery. [Identity, procedure, and bound computation](OWL-GUIDANCE-01/deterministic-and-context.png) ·
  [Knowledge and clarification](OWL-GUIDANCE-01/knowledge-and-clarification.png) ·
  [Multi-source synthesis](OWL-GUIDANCE-01/multi-source.png) ·
  [Abstention and recovery](OWL-GUIDANCE-01/abstention-and-recovery.png)

### Timing and resources

Linux release UDS round trips measured on an Intel Core i7-1260P. Figures are
warm median / p95 in microseconds on the same inputs. Rows group intended
routes, so several baseline samples executed a different capability. Timing
comparisons use untraced runs, with eight warm passes after the first pass.

| Route | Cases measured | Baseline µs | Guidance µs |
| --- | ---: | ---: | ---: |
| Deterministic conversation | 32 | 228 / 345 | 181 / 266 |
| Direct or bound computation | 72 | 64 / 99 | 49 / 96 |
| Procedure | 32 | 65 / 85 | 56 / 66 |
| Independent synthesis | 16 | 828 / 1006 | 695 / 1201 |
| Fallback extraction | 16 | 1678 / 2127 | 1472 / 1733 |
| Clarification | 32 | 64 / 81 | 53 / 106 |
| No-source result | 24 | 708 / 1607 | 654 / 1551 |

In a separate traced run, input trimming measured 0 / 1 µs for plain
Logic, with sub-microsecond samples rounded down. Selection including
candidate-specific recognition took 2 / 5 µs for Logic, 10 / 19 µs for
procedures, and 12 / 15 µs for bound addition. Whole in-worker durations
were 5 / 9 µs, 15 / 30 µs, and 13 / 16 µs respectively. These stage
metrics exclude transport and worker admission. The pre-change binary had no
equivalent general selection or retrieval counters. Synthesis p95 increased
in the end-to-end sample. Several other routes improved, with machine load and
changed routing limiting causal comparison.

The four untraced daemons used 12,788 / 13,612 KiB combined private mappings
before / after settlement in the baseline and 10,432 / 10,960 KiB in the
Guidance run. Brain's settled RSS high-water mark was 6,336 KiB before and
6,124 KiB with Guidance. Summed process high-water marks were 24,032 and
24,016 KiB, respectively, and their peaks need not coincide. During each
10-second idle and settlement window both stacks accrued zero CPU ticks.
Absolute private mappings varied with clean-page residency. Transient heap
allocation peaks and a repeatable real-model resource benchmark were
**NOT_RUN**. The mixed provider test records an observed loaded footprint
and explicit settlement. Performance qualification remains **PARTIAL**.

### Native and storage boundaries

Brain and Index passed freestanding and native-std checks. Console passed
the freestanding target used by release packaging. Native runtime,
deployment, service readiness, and persistent procedure reload in the native
conversation path were **NOT_RUN**. Generation 58 and SUNSTATE were left
untouched. Host qualification used private profiles and existing MemoryDB
and Index persistence. The native protected-state implementation is on its
own track. [Native storage milestone](../STATE-STORAGE-01.md)

```sh
cargo check --offline --target x86_64-unknown-none \
    -p wiseowl-brain -p wiseowl-index --no-default-features --features sunlightos
cargo check --offline --target x86_64-unknown-none -p wiseowl-console
bash tools/build_native_std.sh check --offline -p wiseowl-brain -p wiseowl-index \
    --no-default-features --features sunlightos --release
```

A future persistence adapter needs installation and session ownership,
durable atomic record/version transitions, stale-version rejection,
read/write capability enforcement, recovery semantics, and data retention
rules. It should use the existing MemoryDB procedure and provenance schemas.
Working state in this milestone is volatile. Native qualified-evidence reads
and persistence need their own end-to-end qualification before enabling the
Linux synthesis profile on native.

## Proposed OWL-THINKING-01 contract and acceptance

Add a bounded independent planning capability inside the existing Brain
conversation lifecycle. Guidance supplies the request identity, eligible
capability descriptors, invocation access requirements, and a shared budget.
Thinking accepts a typed goal with typed inputs, explicit constraints,
evidence requirements, and an expected result contract. Each plan step may
bind only typed outputs from prior verified steps or permitted context.
Use the same Logic, qualified retrieval, and reviewed procedure adapters that
Guidance already coordinates. Return the structured conclusion, evidence,
verification result, and termination reason to Brain for presentation.
Candidate procedures can be proposed to Muscle Memory for separate
qualification and activation.

The proposed first gate covers two task families. One computes an exact
conclusion from multiple explicit premises with Logic. The other retrieves
one qualified fact and applies a reviewed procedure with that fact as a typed
input. Each published conclusion requires at least two actual capability
operations. Use request-local working memory. Start with at most six executed
steps, three dependency levels, one revision, 32 KiB of intermediate state,
and the existing two-read and 6.5-second hosted budgets. The acceptance suite
should contain at least 24 independently authored positive and negative
cases, with at least 90% exact completion on the supported cases and zero
unsupported conclusions on the negative cases. Require verified premises and
an operation record for every published conclusion. Require passing
cancellation, timeout, missing-evidence, ambiguity, contradiction, and failed
verification controls, with zero late publication and zero provider
invocations in the independent profile. Rerun the Guidance fixture and the
simple-route resource measurements before enabling Thinking. Defer general
planning, arbitrary tool actions, persistent working memory, and autonomous
activation of new procedures to separate qualification.
