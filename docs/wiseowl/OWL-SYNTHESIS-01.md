# OWL-SYNTHESIS-01 · Independent structured English synthesis

**Status — PARTIAL.** The opt-in Linux path constructs and verifies question-specific responses from reviewed propositions. It passed the narrow frozen suite, live citation transport, revision and deletion tests, and zero-provider qualification. The broader OWL-SYNTHESIS-00 seed failed its coverage gate. An independently authored blind suite and installed native runtime qualification remain open.

[Machine-readable results](OWL-SYNTHESIS-01-results.json) · [Schema and annotation procedure](OWL-SYNTHESIS-01/schema.md) · [Frozen cases](OWL-SYNTHESIS-01/cases.tsv) · [Dataset manifest](OWL-SYNTHESIS-01/manifest.json) · [Live plans and provenance](OWL-SYNTHESIS-01/evidence.json)

## Scope and implementation

The qualified corpus still contains 47 documents and 376 chunks. The first isolated import created 47 document generations. All 47 source SHA-256 values match the research manifest and two ineligible documents remain outside the import. The sidecar covers Rust ownership, borrowing, lifetimes, cleanup and selected memory-safety boundaries, plus the processes, threads and scheduling model described in the corpus. It contains 11 concepts, 20 propositions, 10 predicates and 21 evidence assertions from four qualified documents.

GroundedChat reuses exact greetings, source-linked extraction and its existing conversation slots. The synthesis path uses Index lexical normalization for conservative alias matching, then selects propositions by intent, focus and predicate. Scoped evidence reads use the same Index, qualified import, Markdown chunking and MemoryDB records as ordinary retrieval. The host adapters reuse the shared Tokio runtime and console IPC. Concept focus is held in the existing ChatSession. A short singular follow-up requires one established concept. A plural comparison requires an established pair. An explicit chosen concept can start a new focus after clarification. No conversation text is promoted to a claim.

Annotations were reviewed against the original documents, headings and exact chunk passages. Glossary entries provide useful high-precision definition candidates. Main-content and example paragraphs supply relations, conditions and scope. Moving from source text to a reviewed typed assertion is a human decision in this slice. No model extraction, new corpus download or automatic persistent learning is involved. The schema and realization code use shared Rust. Linux enables the new path with the experiment flag.

The planner uses definition, purpose, property, direct relationship, comparison, advantage, limitation and summary shapes. A comparison aligns two supported propositions on one common facet. Summaries select up to three distinct units, including units from different documents. The realizer combines subject, predicate, object, modality and condition into clauses. It preserves opposing polarity and reports conflicting values with their separate evidence. It does not derive additional factual assertions by transitivity or graph traversal. Each response plan retains its resolved focus, selected propositions, source assertions and unavailable candidates. Rechecking the relevant evidence before publication rejects a plan whose support or conflict status changed.

The host accepts one active synthesis request and one waiting request before returning a busy response. An evidence read permits at most eight chunks and 64 KiB of decoded chunk text. Each turn allows 2 KiB of English input, 48 tokens, three focus concepts, 64 claim or assertion candidates, one aligned comparison pair, and 4 KiB of synthesis output. The host caps each structured Index RPC at 500 ms. There is no background polling. The 64 KiB legacy reply codec and optional provider route remain available. On unsupported shapes, the independent path offers a labeled excerpt when Index finds a passage covering the search terms. Failure to resolve an alias, find evidence or reach Index has its own disposition.

The Console uses an optional header capability to receive mode metadata and a numbered citation set. Older clients receive the existing primary-reference projection and can read the numbered sources in the reply. The activity panel reports completion with verified evidence and the qualification trace records the measured retrieval, selection, planning, realization and verification stages. Live intermediate activity events are deferred. [Borrowing comparison screenshot](OWL-SYNTHESIS-01/rust-comparison.png) · [Two-source summary screenshot](OWL-SYNTHESIS-01/multi-source-summary.png)

## Representative live output

| Request | Plan and factual output |
| --- | --- |
| What is ownership? | Definition of Rust ownership. “Rust ownership is Rust's rule that each value has an owner.” WOK-RUST-001, Main content. |
| What is the purpose of borrowing? | Purpose plus a qualified example. “Rust borrowing provides temporary access to a value under its existing ownership.” A second unit describes reading a caller-owned buffer when the function accepts a shared byte slice. WOK-RUST-001, Main content and Practical examples. |
| Compare mutable and immutable borrowing. | Aligned access contrast. “A mutable borrow is exclusive for its duration … while a shared borrow is read-only.” WOK-RUST-001, Main content. |
| Give a short summary of processes, threads and scheduling. | Three clauses assembled from a resource container definition, an execution stream definition and a scheduler role. WOK-PROC-001 and WOK-PROC-002. |
| What are the limitations of Rust memory safety? | Three negative clauses that distinguish freedom from deadlock, protocol correctness and external input validity. WOK-RUST-001, Main content. |

The borrowing purpose and relationship plans share the same access proposition. The purpose plan additionally selects a conditional example. The held-out process/thread follow-up uses an earlier pair to produce an aligned comparison. The held-out scheduler summary selects definitions from two sources and organizes them under the same plan shape as the Rust summary. Single-clause outputs use controlled clause realization. Aligned contrasts and multi-clause plans compose several selected facts. The fallback uses direct extraction. Existing legacy comparisons can use multi-source extraction and remain distinguishable from composed answers.

## Evaluation and independence

Development scored **7/7**, and held-out scored **8/8** against the frozen narrow proposition rubric. The 15 cases covered all 23 required facets. All eight scored negative or control cases had the expected disposition, including the clarification, greeting and labeled fallback controls. Across 27 first-pass turns, there were 19 independent answers, six abstentions, one extractive fallback and one greeting. Manual review found no unsupported factual unit or lost required qualifier in the 32 realized proposition instances. All 37 cited attachments resolved to their pinned sources. The naturalness median was 2 on the 0–2 rubric in the manifest. Four responses scored 1 for repetition or awkward controlled phrasing. This was an implementer review with held-out labels frozen before tuning. Independent blind review was not run.

On the same narrow questions the original extractive baseline covered 14/23 required facets and met the ≥80% per-case coverage threshold in 8/15 cases, including 4/8 held-out cases. For the process/thread comparison it retrieved a Unix process creation excerpt without the distinguishing roles. For the process/thread/scheduler summary it retrieved the process and thread roles without the scheduler. The Rust ownership excerpt contained the requisite definition and several additional facts. The baseline uses different answer shapes, so this comparison scores factual coverage rather than requiring it to construct a plan.

The public research seed was also exercised over the unchanged corpus. Its broader target includes condition-variable procedures, crash durability, virtual memory, socket semantics, explicit style controls and more flexible relationship questions. Only H10 met the full expected supported facets in that suite. This fails the broader supported and held-out coverage acceptance thresholds. The conflict and untrusted-instruction overlays were qualified in the on-disk integration fixture, with bounded property wording for those fixtures. The live retrieval-loss check stopped only the experiment's Index and used an in-scope ownership prompt. See the recorded seed modes for the unchanged-corpus pass.

The primary release run used private sockets, an isolated state directory and a network namespace with no external interfaces or configured provider. SunLLM and other inference services were unavailable to that experiment. The unrelated host Ollama process stayed outside its namespace. A second isolated run enabled only loopback and configured an HTTP stub. It observed **0** provider connections in independent mode. The same stub saw **48** connections when the existing configured-provider path was selected, returned HTTP 503 and exercised extractive fallback. No model weights were loaded for these runs.

## Persistence and native compatibility

The normal daemon restart reopened the same private state. Index reported 47 unchanged documents, 376 chunks and zero new generations. An isolated on-disk MemoryDB fixture exercised exact-repeat idempotence, a new import revision, replacement review, deletion, two source assertions supporting a single proposition, loss of one support, an explicitly conflicted value and a caller with no source access. Bench Finch's exact reviewed label was used while embedded instructions remained inert. A lost evidence attachment between selection and publication withheld the response. The live Index outage returned an explicit retrieval failure with no citation. Prior conversation focus did not cross chat slots.

Brain and Index pass both freestanding and SunlightOS native-std compile checks. The Console passes the freestanding target used by release packaging. An exploratory Console check on the native-std target fails with duplicate panic handler definitions. Native synthesis selection, deployment and runtime were not exercised. The generation 58 incident VM and its SUNSTATE volume were untouched.

## Measurements

The test host exposes Manjaro/Arch-derived packages, glibc 2.44 and the CachyOS 7.2.4 kernel, with Ubuntu 24.04 in the execution environment's os-release. Stock Arch qualification was not run. The release binaries used LTO and two Tokio workers. Both main measurements used logical CPUs 4 and 6 on an Intel Core i7-1260P. Each pass changed case order while keeping each conversation's turns together. Timing includes the Linux Console request and complete Brain reply over UDS. The first 27 turns warm the newly launched stack after corpus import. Percentiles use the upper median and nearest-rank p95.

| Workload | n | p50 ms | p95 ms |
| --- | ---: | ---: | ---: |
| Extractive baseline, first pass | 27 | 1.178 | 1.409 |
| Independent profile, first pass | 27 | 0.616 | 1.231 |
| Extractive baseline, warm mixed workload | 270 | 1.126 | 1.370 |
| Independent profile, warm mixed workload | 270 | 0.643 | 1.322 |

On 190 warm synthesized turns, the stage p50/p95 in microseconds was 177/325 for retrieval, 3/9 for selection, 0/1 for planning, 2/3 for realization and 176/302 for final verification. Verification includes the second Index round trip. A measured zero is below the timer's microsecond resolution. The warm p95 meets the proposed 250 ms budget on this host. The first pass is an observed post-import workload. A repeated cold-start distribution and per-request CPU percentiles were not measured.

| Process | Extractive settled private / PSS KiB | Independent settled private / PSS KiB | Extractive / independent RSS high-water KiB |
| --- | ---: | ---: | ---: |
| Brain | 3,320 / 3,341 | 3,440 / 3,461 | 5,800 / 6,124 |
| Index | 2,452 / 2,474 | 2,464 / 2,484 | 5,092 / 5,096 |
| MemoryDB | 6,640 / 6,660 | 6,504 / 6,524 | 9,240 / 9,128 |
| Memory | 956 / 977 | 992 / 1,012 | 3,592 / 3,608 |
| Service group | 13,368 / 13,452 | 13,400 / 13,481 | Per-process peaks above |

Service-group PSS apportions shared pages. Private counts include clean and dirty private pages. Linux RSS high-water marks include file-backed and shared pages as well as startup, so the per-process peaks cannot be summed as a simultaneous group peak. The settled independent group used 29 KiB more PSS and 32 KiB more private memory than the baseline in these samples. This is below the proposed 32 MiB incremental ceiling. The 10-second settlement window recorded zero additional CPU ticks on each service. Exact peak transient allocation was not instrumented. The typed annotation source and digest constants occupy 13,531 bytes on disk as source files, with no additional MemoryDB structured records.

## Reproduction and follow-through

Run from the repository root with the existing offline Rust caches. The launcher creates a fresh private Linux profile for each run.

```sh
taskset -c 4,6 unshare -Urn env -u WISEOWL_INDEPENDENT_SYNTHESIS \
    tools/wiseowl-host.sh synthesis-check

taskset -c 4,6 unshare -Urn env WISEOWL_INDEPENDENT_SYNTHESIS=1 \
    WISEOWL_SYNTHESIS_TRACE=1 WISEOWL_SYNTHESIS_REOPEN=1 WISEOWL_SYNTHESIS_FAULT=1 \
    tools/wiseowl-host.sh synthesis-check

unshare -Urn bash -c 'ip link set lo up && exec env WISEOWL_INDEPENDENT_SYNTHESIS=1 WISEOWL_SYNTHESIS_STUB=1 WISEOWL_SYNTHESIS_REPEATS=1 tools/wiseowl-host.sh synthesis-check'

unshare -Urn tools/wiseowl-host.sh synthesis-ui
```

For the research seed, convert its case IDs, splits, expected outcomes and grouped turns into the five-column workload format. Set the optional workload path and run the same isolated release harness.

```sh
jq -r '.cases[] | [.id,.split,.expected_outcome,"-",(.turns|join("|"))] | @tsv' \
    docs/wiseowl/OWL-SYNTHESIS-00-evaluation.json > target/synthesis-seed.tsv

unshare -Urn env WISEOWL_INDEPENDENT_SYNTHESIS=1 WISEOWL_SYNTHESIS_TRACE=1 \
    WISEOWL_SYNTHESIS_CASES="$PWD/target/synthesis-seed.tsv" \
    tools/wiseowl-host.sh synthesis-check

cargo test --offline --target x86_64-unknown-linux-gnu -p wiseowl-brain -p wiseowl-index -p wiseowl-console
cargo check --offline --target x86_64-unknown-none -p wiseowl-brain -p wiseowl-index --no-default-features --features sunlightos
cargo check --offline --target x86_64-unknown-none -p wiseowl-console
bash tools/build_native_std.sh check --offline -p wiseowl-brain -p wiseowl-index --no-default-features --features sunlightos --release
```

The two screenshots were captured from the genuine Linux Console with the Wayland compositor and grim, cropped to the experiment's window. Console reported verified evidence for both answers. The compositor's window-targeted shortcut interface supplied the test turns. [Hyprland dispatcher reference](https://wiki.hypr.land/0.57.0/configuring/core/dispatchers/)

The language profile handles a constrained English vocabulary and supported question shapes. It leaves unsupported conditions and ambiguous references unresolved. It has no procedure planner, general-purpose causal reasoning, open-ended language generation or automatic conflict resolution. An Index-owned persistent claim projection can follow after the review and visibility lifecycle is qualified over a wider corpus. For subsequent synthesis work, prioritize independently authored evaluation, wider paraphrase and facet coverage, live activity metadata and bounded source-backed procedures. Keep the optional provider separate from independent verification.
