# OWL-REFINEMENT-01 · Lightweight Knowledge, Language and Conversation Refinement

## Implementation audit

- **Conversation and Guidance.** GroundedChat is the text entry point on Linux and SunlightOS. Linux independently selects extractive retrieval, optional provider-backed inference, or opt-in OWL-SYNTHESIS-01. The native daemon uses GroundedChat's extractive entry point. The separate Brain action pipeline owns validated actions and confirmation. No unified Guidance owner currently arbitrates these paths. [Cognitive architecture](COGNITIVE-ARCHITECTURE.md)
- **Computation and procedure memory.** Reviewed Muscle Memory binds named captures and calls typed Logic operations. The Logic lexer accepts expressions over digits and a bounded Boolean vocabulary. Before this change, the remaining computation recognizer accepted a few symbolic wrappers, so `2 divided by one` exhausted both local routes and reached Index. OWL-LOGIC-01's evaluator and OWL-MUSCLE-01's reviewed registry remain the execution owners. [Logic](OWL-LOGIC-01.md) · [Muscle Memory](OWL-MUSCLE-01.md)
- **Knowledge and MemoryDB.** The qualified corpus uses versioned Index token IDs, lexical postings, original chunk text, source IDs, headings and content digests. The native MemoryDB request path supports lexical queries. Linux also exposes revision-pinned evidence reads for synthesis. Brain's host SQLite backs medium-term state. Index retrieval does not use SQLite/FTS5 and continues to use the portable MemoryDB path. [Qualified corpus](OWL-KNOWLEDGE-02.md)
- **Realization.** OWL-SYNTHESIS-01 resolves bounded question shapes against reviewed propositions, plans supported clauses, realizes English, and checks active evidence again before publication. The existing clauses already carry polarity, modality, conditions, versions and exact quantities. [Independent synthesis](OWL-SYNTHESIS-01.md)
- **Console.** The transcript renders measured selectable rows using Sunlight UI fonts and themes. Headings, lists and fences already had rendering paths. Lines beginning with a pipe had code styling and lacked column layout. The shared fixed-row data table has sortable columns but lacks transcript wrapping and selection, so the transcript now uses the toolkit's measured wrapping, Canvas clipping, theme tokens and clipboard path directly. [Sunlight HIG](../design/sunlight-human-interface-guidelines.md)

## Identity and current capabilities

`WOK-OWL-007` adds six qualified chunks. The corpus grows from 47 to 48 accepted documents and from 376 to 382 chunks, with two rejected files in both in-process scans. Existing `WOK-OWL-001` remains the memory-layer document and retains its identifier.

Identity recognizers map short question forms to the same reviewed role or model-independence passage. Linux verifies the current active source by its digest and heading through Index and attaches the actual reference. SunlightOS uses the digest-checked packaged copy with explicit build-time attribution because its native evidence transport currently supports lexical queries. Runtime statements come from the conversation entry point that is actually enabled. A configured inference endpoint is reported as configured with connectivity and loaded model unverified. No version, inventory or service health is inferred from the corpus. Standalone greetings still complete without lookup.

The qualified-index test exercises all seven identity questions. It covers the role, the SunlightOS relationship, optional Qwen, model independence, selected capability paths and external inference status. [Identity document](informations/13-wise-owl/wok-owl-007-wise-owl-identity.md)

## Alias semantics

The static equivalent groups cover **OS / operating system**, **IPC / interprocess communication / inter-process communication**, **RAM / random access memory**, **CPU / central processing unit**, and **VM / virtual machine**. Alias matching uses the existing lexical normalization, exact phrase boundaries and reviewed variants. The short form `vm` requires an explicit virtualization cue. `sys` remains literal, including identifiers such as `/sys`. The catalog records broader, narrower and related links separately. `kernel` is related to `operating system` and does not expand to it.

Index tries the literal query first. It permits one alternate search for one concept in a query of at most 256 bytes. A literal long-form hit or an already identified title keeps its order. Alternate promotion requires a matching title, with explanatory passages preferred. The chat coverage check also accepts reviewed alternate spellings. Neither original source text nor its provenance is changed. Alias postings and a lexical tokenizer migration are unnecessary. The existing query dictionary can still intern query vocabulary within its quota.

The established 50-case corpus gate remains separate from the frozen development and held-out alias cases. The negative and ambiguous rows inspect raw Index results, which can include weak literal hits. The chat layer remains responsible for evidence and coverage checks. [Frozen alias evaluation](OWL-REFINEMENT-01-aliases.tsv)

## English computation grammar

A written expression consists of an operand followed by one or more reviewed operator and operand pairs. Operands are single English number words from **zero** through **twenty** or decimal digit literals within Logic's existing limits. Decimal literals may have a leading sign. Multiplication and division bind more tightly than addition and subtraction. A single comparison binds after arithmetic. Precedence and arithmetic are evaluated by Logic.

| Role | Accepted words |
| --- | --- |
| Addition and subtraction | `plus`, `minus` |
| Multiplication and division | `times`, `multiplied by`, `divided by` |
| Comparison | `greater than`, `less than`, `equal to` |
| Wrappers | `calculate`, `what is`, and `is` for comparisons |

English operators in this grammar are separated by whitespace. Symbolic expressions continue through Logic's existing syntax. English words in Muscle Memory are interpreted only in numeric captures of a reviewed procedure pattern, such as a triangle's base and height. English number phrases above twenty, unit-bearing calculations, chained comparisons and general word problems remain outside this grammar. An explicit unsupported `calculate` request reports a computation error. Explanatory and incidental-number strings follow the knowledge route. The division-by-zero explanation in the mixed run abstains when it cannot find qualified evidence.

The screenshot regression `2 divided by one` returns the exact value `2`, in direct-computation mode, without citations. A test retriever and optional provider both panic if reached by that input. The test passes through the extractive, independent and optional inference entry points.

## Realization and Markdown

Stable realization remains the default. `Contrast …` uses separate clauses with an explicit contrast transition. A supported `Compare … in a table` request uses the same aligned contrast units, subject names, qualifiers and citation order in two columns. Evidence selection and verification are shared. Unsupported pairs retain their existing clarification or abstention. Deterministic output supports repeatable tests. Frozen synthesis fixtures cover definitions, summaries, limitations, multi-source plans and literal quantities. The variant test compares the claim and evidence sequences for stable prose, separate clauses and a table.

Tables require a header and a matching alignment row of at least three dashes per column. The transcript wraps measured Unicode text, honors horizontal alignment, supports single-backtick code and escaped pipes, and bounds tables to 12 columns. Invalid openings render as ordinary Markdown text. A row with a different column count ends the table. The scrollbar and **Alt+Left / Alt+Right** pan overflowing tables. Drag selection copies displayed cell text with tab separators and visual line breaks. The message's Copy button keeps the original Markdown. Wrapped cells, simple RTL selection, and a 64 KiB response are covered in hosted tests. Mixed-direction intra-cell selection and multi-backtick code spans remain limited by the current text handling.

The response envelope negotiates additional mode tags while keeping the legacy reply forms for existing clients. The strip marks a source attached only for a reply with citations. Generated output is labeled as such. The rich reply does not present model prompt context as a verified citation. Computation and procedure replies carry their own mode and carry no knowledge evidence.

## OWL-GUIDANCE-01 readiness

The lightweight paths are ready to become inputs to Guidance. They should keep their current execution owners.

| Candidate route | Current selection and context | Current fallback |
| --- | --- | --- |
| Greeting and identity | Shared GroundedChat local path. Identity uses the packaged or active reviewed source and the selected runtime path. | Greeting completes locally. Missing verified identity evidence produces a bounded error. |
| Direct Logic | Candidate-local English or symbolic recognition. `Add … to that` depends on the conversation's latest typed result. | Syntax and evaluation errors stay in computation. |
| Reviewed procedure | Registry runs before direct Logic. A full reviewed match binds exact inputs and a narrow partial match can request missing input. | Ambiguity or invalid execution stays in the procedure route. |
| Extractive retrieval | Index lexical ranking feeds distinct Brain coverage and passage filters. A supported follow-up can use the most recent grounded reference. | Missing evidence and service failure are separate. |
| Independent synthesis | Linux opt-in path uses typed claims, evidence and synthesis focus. Unrecognized queries can fall back to coverage-checked extraction. | Insufficiency, conflict, unavailable evidence and ambiguity retain distinct dispositions. |
| Optional inference | Linux provider configuration and extractive evidence determine eligibility. | Empty or failed inference returns extractive output. |
| Clarification | Route-local recognizers and synthesis emit different clarification modes. | Console may offer a user-reviewed copy-only external draft after a no-result response. |

Guidance should first define one typed candidate contract carrying intent, certainty, context dependency, availability, evidence requirements and estimated work. Centralize which candidate claims a request, how conflicting claims are resolved, and the difference between unrecognized, insufficient, malformed and unavailable. Procedure and direct computation currently compete on some percentage requests. Extractive follow-up and synthesis focus use independent state. Index lexical scores, Brain term coverage and synthesis evidence verification mean different things and need explicit provenance through the same response pipeline. Optional inference and ordinary extraction currently have different evidence eligibility. Capability checks should carry real service and provider metadata, including freshness.

Carry the request ID, deadline, cancellation, retrieval budget and result mode through candidate selection and publication. The host synthesis semaphore limits one worker and two admitted jobs, while optional inference and lexical retrieval have separate timeout and admission rules. Qualification should demonstrate cancellation, saturation, stale context, unavailable capability handling and resource settlement with mixed routes. Keep the action pipeline and its confirmation authority as existing owners. Native live qualified-evidence transport needs its own qualification before coordinating native independent synthesis.

## Qualification

The [results JSON](OWL-REFINEMENT-01-results.json) records the measurements and per-area status. Linux UI evidence was captured from the running Wayland client against local daemons using the reviewed corpus. Native checks are compile-only. Generation 58 and SUNSTATE were left untouched.

Run the host qualification from the repository root with the cached toolchains and dependencies.

```sh
unshare -Urn env WISEOWL_INDEPENDENT_SYNTHESIS=1 WISEOWL_SYNTHESIS_TRACE=1 \
    WISEOWL_SYNTHESIS_REPEATS=3 tools/wiseowl-host.sh refinement-check

unshare -Urn bash -c 'ip link set lo up && exec env WISEOWL_INDEPENDENT_SYNTHESIS=1 WISEOWL_SYNTHESIS_STUB=1 WISEOWL_SYNTHESIS_REPEATS=1 tools/wiseowl-host.sh synthesis-check'

unshare -Urn tools/wiseowl-host.sh synthesis-ui
```

### Results

| Retrieval suite | Recall@1 before → after | Recall@5 before → after | MRR before → after | Negative queries with no hits |
| --- | ---: | ---: | ---: | ---: |
| Established 50 queries | 29/46 → 29/46 | 33/46 → 33/46 | 0.665 → 0.665 | 4/4 → 4/4 |
| Frozen alias suite | 4/9 → 9/9 | 5/9 → 9/9 | 0.500 → 1.000 | 1/4 → 1/4 |
| Held-out alias suite | 3/6 → 6/6 | 4/6 → 6/6 | 0.583 → 1.000 | 1/3 → 1/3 |
| Exact-term alias controls | 3/3 → 3/3 | 3/3 → 3/3 | 1.000 → 1.000 | — |

The acronym subset improved from 0/4 to 4/4 at rank one. Raw Index returned literal hits for both ambiguous strings and weak hits for one synthetic negative in each build. False-positive queries stayed at 3/4 across those controls. The 13-turn Linux conversation passed, including evidence-free arithmetic and procedure replies, sourced identity, matching definitions for both spellings of OS, and a sourced table. The loopback provider stub received zero connections during the independent workload.

Each daemon accumulated zero CPU ticks during the 10-second idle window and the 10-second post-workload settlement window. The traced release samples below report private clean plus private dirty memory. The baseline trace ran the frozen synthesis workload. The refined trace also ran the mixed conversation and retrieval suites. The untraced baseline is separately recorded in the results JSON because logging and private clean residency affect the absolute values.

| Service | Baseline before / settled KiB | Refined before / settled KiB |
| --- | ---: | ---: |
| Brain | 3,112 / 4,716 | 3,124 / 4,792 |
| Index | 2,412 / 2,464 | 2,412 / 2,656 |
| MemoryDB | 6,240 / 6,300 | 5,540 / 5,664 |
| Memory | 960 / 960 | 284 / 284 |

The Console sampled 7,048 KiB private at baseline idle and 7,072 KiB after interaction. The refined client sampled 6,620 KiB idle and 6,628 KiB after interaction and settlement. Different response bodies and clean mappings limit the comparison. The alias lookup table accounts for 750 bytes of entries and spelling text and has no additional postings. The separate identity source is 1,564 bytes before parsing.

The release microbenchmarks sampled 150,000 calls each. Mean alias normalization took 2.699 µs and English recognition took 0.306 µs across the recorded inputs. Both synthesis traces had a realization median of 2 µs and a p95 of 4 µs. The refined traced 81-turn warm workload had a median of 1,166 µs and a p95 of 1,986 µs, versus 1,031 and 1,733 µs in the traced baseline. No matched pre-change grid timing exists. A 64 KiB single-cell stress case took 126–315 ms to lay out at the measured widths, with cached painting at 130–464 µs per redraw. That initial reflow remains a visible latency limit at maximum payload.

**Status — PARTIAL.** Identity, the math regression, the mixed conversation, deterministic realization and native compile compatibility passed. Raw lexical no-result behavior on the added negative controls and worst-case table reflow remain partial. Native execution and deployment were not run.

- [Identity and direct computation, dark, 1120 × 800](OWL-REFINEMENT-01/identity-and-computation.png)
- [Sourced Markdown comparison grid, dark, 1120 × 800](OWL-REFINEMENT-01/comparison-table.png)
- [Sourced Markdown comparison grid, light, 680 × 720](OWL-REFINEMENT-01/comparison-table-light.png)

The baseline was captured before editing from the working tree with its existing Logic and Muscle Memory changes. The baseline extractive turn reproduced the unrelated `WOK-GEN-002` data-representation excerpt for `2 divided by one`. Under baseline independent routing, the same turn reached retrieval and then abstained. Use `WISEOWL_HOST_PREBUILT_BIN` with saved binaries, the original corpus path in `WISEOWL_QUALIFICATION_CORPUS`, and `WISEOWL_REFINEMENT_BASELINE=1` to collect baseline mixed results.

The focused Wise Owl suites passed. Sunlight UI's suite passed with its existing `svg` feature enabled. A broad run without that feature failed the unrelated bundled Horizon SVG parsing test with `SvgUnavailable`. The rendering and wrapping tests passed in that run.
