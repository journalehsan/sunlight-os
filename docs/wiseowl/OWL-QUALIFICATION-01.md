# OWL-QUALIFICATION-01 — Independent cognitive system qualification

**Linux overall PARTIAL. Arch userspace PARTIAL. Stock Arch workstation BLOCKED. Native compatibility PASS. Native runtime NOT_RUN.**

Wise Owl independently executed reviewed technical retrieval and English synthesis, exact arithmetic and Boolean logic, reusable procedures, scoped personal memory, and bounded multi-stage reasoning. It verified a three-document startup conclusion, rejected it after the essential source was withdrawn, and computed a resource budget from two independently retrieved quantities. The tested host profiles recorded zero external model invocations. The complete four-daemon Arch stack settled at **12.39 MiB PSS**. The Console contributed **6.49 MiB PSS** in the separate mapped-surface sample.

The qualification supports use in a private, single-owner Linux environment for the tested requests. Workstation-level Arch readiness, the breadth of retrieval, complete live context observability, a general semantic graph, larger corpora, and durable native operation retain separate gates.

[Machine-readable results](OWL-QUALIFICATION-01-results.json) · [Capability matrix](wiseowl-capability-matrix.md) · [Resource profile](wiseowl-resource-profile.md) · [Architecture](wiseowl-architecture-overview.md) · [Limitations and stabilization backlog](wiseowl-known-limitations.md) · [Operator guide](wiseowl-qualification-operator-guide.md)

## Environment and independence

| Dimension | Recorded configuration |
| --- | --- |
| Primary runtime | Official Arch Linux rolling container, base `VERSION_ID=20261220.0.641360`, glibc `2.44+r95+ga19add984c22-1` |
| Build and supplemental runtime | Mixed Linux host reporting Ubuntu 24.04 in `os-release`, with pacman-installed components. Linux `7.2.4-1-cachyos` on both environments. |
| Hardware | Intel Core i7-1260P, 16 logical CPUs. Linux reported 32,548,356 KiB accessible physical memory. DIMM inventory was unavailable. |
| Storage | 476.9 GiB NVMe with Btrfs workspace storage and 15.5 GiB zram swap. The qualification environment snapshot recorded 130,702,217,216 bytes free on the workspace volume. |
| Build | Rust nightly `1.98.0-nightly (8954863c8)`, Cargo `1.98.0-nightly (0b1123a48)`, Linux GNU x86-64, release, locked and offline |
| Repository | `3911b78f23ef12cd5202007633089da8b4a54264` plus the existing dirty tree. Relevant work in progress included grounded Thinking, context, personal memory, Console, qualified corpus revisions, MemoryDB, and the launcher. |
| Executables | The recorded hashes cover four running daemon executables and the mapped Console and match the preserved build artifacts. Exact digests and source file identities are in the evidence. |
| Active profile | Private `context-bench` launcher profiles, local-only Guidance, independent synthesis, two Tokio workers per daemon as configured by the launcher, and no configured provider. |
| Knowledge and graph | 48 active qualified documents and 385 indexed chunks. The corpus manifest and content SHA-256 values are recorded. The typed claim and rule catalog is pinned with the build. There is no separate persistent graph revision. |
| Graphical environment | Nested Arch Hyprland 0.57.2 Wayland workspace connected to the existing host Hyprland session. Only the Console was present in the captured workspace. |

The primary container used `--network none`, private IPC endpoints and no network route beyond its loopback interface. The mixed-host live Thinking runs used an unshared network namespace. The delegated mixed-host resource run allowed only Unix socket creation. No Qwen, SunLLM backend, remote embeddings or external inference service was loaded or required. The core Arch run recorded **1,018 counter-bearing Guidance records with zero calls** across production and the two restarts. Memory commands and pre-admission rejections can bypass Guidance telemetry. The Console traces and endurance records keep their own counter totals. A provider URL was not configured. No model or corpus download was performed.

The release build used the working-tree source. The build-input hash audit matched after compilation. Later concurrent changes affected `Cargo.lock`, the MemoryDB manifest and the native MemoryDB entry source. The build-time versions were reconstructed from the initial private source patch and matched all three recorded hashes. The running evidence and native compile checks qualify the earlier preserved build. The newer changes remain unverified here. All live persistence, failures, clipboard input and document-change probes used owned profiles and synthetic records. [Build environment](OWL-QUALIFICATION-01/raw/build-environment.txt.gz) · [Source hashes](OWL-QUALIFICATION-01/raw/source-sha256.txt.gz) · [Source drift](OWL-QUALIFICATION-01/raw/source-drift.json.gz)

## Correctness by domain

The positive set is based on reviewed document facts, independently computed rational results and explicit fixture semantics. Categories are counted per expected outcome. An abstention on a supported positive request is recorded as a miss. A controlled service timeout is reported in the failure table. The `observed only` category contains exploratory requests without a promised answer. An independent source audit resolved all 19 returned citations and checked 15 proof source digests against the corpus, with zero mismatches in those scenarios. The separate malformed-source negative fixture returned an incorrect citation identity. [Reviewed cases](../../tools/wiseowl-qualification-01/fixtures-reviewed.json)

![Reasoning and capability outcomes grouped by category](OWL-QUALIFICATION-01/correctness.png)

- **Conversation and retrieval.** Standalone greetings, identity and capability questions used deterministic routes. An ambiguous reference elicited a clarification. The farewell got a no-source response. “Hello, what is Rust ownership?” reached retrieval and got no result. The ordinary ownership question returned its correct source. “What is an OS?” returned the correct qualified document by extractive fallback. “What is the role of VMM in SunlightOS?” returned no source.
- **Qualified search.** The 50-question Arch Index fixture had 46 positive queries with one expected document each. Recall@1 was **29/46 (63.0%)** and Recall@5 was **33/46 (71.7%)**. Hits are measured against returned chunk ranks with matching source IDs, up to each cutoff. MRR@5 was **0.665**, averaging first relevant reciprocal rank over all positives with zero for misses. All four fixed negatives returned zero hits. The separate alias fixture ranked the expected document first in all nine positive cases. Three of its four ambiguous or deliberately unsupported queries still had weak lexical hits. Raw search results alone are insufficient to establish an answer.
- **Semantic knowledge.** Scoped alias handling, reviewed typed relations, bounded ancestry, conjunction, comparisons and positive implication are implemented. The live proof records retain document ID, source revision, chunk and source digest, and the applied rules. Held-out typed cases ran in both supporting-document orders in the hosted Arch test process. A separate live Arch fixture checked all 24 explicit-premise permutations in seeded order. The premises established the goal in 24/24 cases, and withdrawing one essential premise produced 24/24 correct abstentions. A generalized persistent entity and relationship store, open entity resolution and arbitrary transitive closure are unsupported. Graph restart, graph revisions and relationship-scale measurements were not run.
- **Logic and procedure reuse.** The held-out responses included `101` for precedence, exact `29/12`, exact terminating decimals, Boolean expressions and a natural-language comparison. The comparison used a reviewed procedure. Division by zero, overflow, the exponent limit and invalid syntax returned explicit errors. The fresh matched pure-percentage experiment captured Candidate, Validated, Enabled, disabling and deprecation transitions. After activation and restart it bound unseen values through the validated procedure with zero Thinking calls. Source-backed candidates remain gated. [Matched run](OWL-QUALIFICATION-01/raw/mixed-matched-procedure.json.gz)
- **Thinking.** The resource budget with incompatible initial units rejected the first plan for `Units`, accepted a binary conversion plan and verified 1.55 GiB. Sequential percentages, exact equal shares and a shuffled implication chain completed. Missing premises, conflicting remembered values, a chain beyond the reasoning limit and an unsupported proof request produced distinct limitations. “Assuming 7 GiB of RAM, how much RAM remains after reserving memoryd quota?” missed evidence. The separately tested supported hypothetical construction returned a verified conditional 6.998046875 GiB.
- **Memory and context.** The private profile remembered, recalled, corrected, forgot and reopened synthetic records. Saved personal facts, explicit assumptions and read-only qualified evidence kept their distinct provenance. Ordinary chat did not create an ownership memory. Two concurrent synthetic writes and reads recovered the expected values. Hosted tests cover typed STM, visibility, byte accounting, leases, TTL, eviction, revisions, recent windows and dependency retention. Live proofs charged at most seven items and 1,416 bytes. Completed proofs reported zero remaining items or pins. An early durable premise was reacquired after 500 turns. Live selection under context pressure across a single 1,000-message goal was not demonstrated.
- **Independent language.** Sources supported readable factual answers, a rendered Markdown comparison table, and a multi-document synthesis about processes, threads and scheduling. Provenance accompanied both the arithmetic result derived from two documents and the conditional personal-memory result. This baseline describes the supported deterministic answer shapes.

The mixed-host release test suite completed **566 tests, zero failures, and 17 intentionally ignored live or special gates**. Separate mixed-host live Thinking, grounded reasoning and refinement suites were run. The first refinement launch selected the extractive-only profile and failed its synthesis mode assertion. The same artifact passed when run with the independent-synthesis setting required by that gate. The initial result is retained. The Arch transport and renderer contract tests and the three grounded hosted tests also passed. [Hosted and live evidence](OWL-QUALIFICATION-01/raw/)

## End-to-end records

The raw scenario records include exact requests and replies, real Guidance and Thinking traces, request latency, before and after per-process PSS, result classification and source provenance. The following cases illustrate what executed. Source revisions in the proof refer to the private qualification profile. Durations are the captured Unix socket RTT, independent of the GUI paint loop.

| Request or transition | Actual route and owners involved | Verified answer or behavior | Provenance |
| --- | --- | --- | --- |
| What is Rust ownership? | Independent Synthesis, Brain → Index → MemoryDB | Each Rust value has an owner. | WOK-RUST-001 |
| What is an OS? | Extractive fallback, Brain → Index → MemoryDB with scoped alias expansion | An operating system coordinates programs and shared machine resources. | WOK-OS-001 |
| Give a short summary of processes, threads and scheduling. | Independent Synthesis, Brain → Index → MemoryDB | A process holds resources and protection state, a thread is an execution stream, and a scheduler selects runnable work. | WOK-PROC-001 and WOK-PROC-002 |
| Does Limine indirectly start sunlightd? | Independent Thinking with two qualified inputs | The reviewed startup sequence supports the indirect relation. | WOK-SUN-002 and WOK-SUN-003 |
| Does Limine indirectly start Session Manager? | Independent Thinking, four reviewed premise nodes and bounded ancestry | The documented relation was established. Runtime readiness remains contingent on the running system. | WOK-SUN-002, WOK-SUN-003 and WOK-SUN-006 |
| How much RAM remains after reserving memoryd quota from DEVVM-01? | Independent Thinking, qualified retrieval → Logic → verification | The specified 2,048 MiB budget less 2 MiB leaves 2,046 MiB. | WOK-SUN-001 and WOK-OWL-001 |
| Remaining quota from remembered qualification tundra RAM | Brain with explicit personal LTM, Index and Logic | The saved 19 GiB assumption yields 18.998046875 GiB. Correction to 23 GiB yields 22.998046875 GiB. | Private synthetic record and WOK-OWL-001 |
| Add a conflicting 29 GiB remembered value | Thinking checks conflicting scoped premises | It reports conflict and gives no conclusion. | Synthetic personal memory |
| Forget the qualification tundra RAM record | Brain → MemoryDB → later Thinking | Recall stayed absent after restart. Thinking reported a missing premise. | Observed commit, tombstone and restart |
| Remove WOK-SUN-006 from the private manifest | Index source withdrawal, then Independent Thinking | The three-source conclusion was no longer established. The two-source control still succeeded. | Actual changed qualification manifest and live traces |
| Calculate 17 percent of 350 | Brain, reviewed Muscle procedure and Logic | Exact 59.5. | Current parameters and local procedure |
| Quasar or general unrestricted compatibility question | Executed retrieval or recognized unsupported Thinking | Explicit evidence or capability limitation. | Recorded route and no citations |

[Exact scenario records and accounting](OWL-QUALIFICATION-01-results.json) · [Source lifecycle and live ranking](OWL-QUALIFICATION-01/raw/arch-knowledge.json.gz)

## Service failure, isolation and recovery

| Scenario | Gate | Observed runtime result |
| --- | --- | --- |
| Client disconnect during a paused Index call | PASS | Real Guidance `Cancelled` trace. A subsequent proof succeeded after Index continued. |
| Index held stopped | PASS | Typed 504 timeout. The next proof after resume completed. |
| Index terminated | PASS | Qualified proof reported unreadable evidence. Direct arithmetic remained available. |
| Memory daemon terminated | PASS | Explicit personal recall still succeeded through MemoryDB. Other Memory service clients were outside this outage check. |
| MemoryDB terminated before a write | PASS | Typed 503 with no reported save. After restart the proposed record was absent and the earlier record remained accessible. |
| Synthetic Index interrupted while writing | PASS | The Index process was killed before publication with WAL bytes observed. Restart completed admission, sample queries resolved correctly, and the pending import count returned to zero. |
| Unreviewed file and root mutation | PASS | No marker hit for the unreviewed document. Qualified-mode administration declined the additional root. |
| Distinct Unix UID | PASS | UID 65534 was denied connection to all four sockets owned by UID 1000. This observed filesystem/socket admission. Internal scope authorization was exercised in hosted tests. |
| Untrusted source text | PASS | In one controlled scenario, the qualified source returned its inert instruction-like notice as a cited excerpt. A subsequent arithmetic request returned the exact computed answer in the normal route. |
| Citation identity for an admitted nonconforming filename | FAIL | The manifest declared WOK-QUAL-902. The retrieved source cited WOK-UNKNOWN-000. The ingestion path inferred the document ID from the filename. The standard WOK filename control kept its correct identity. |
| Persistent semantic storage outage | NOT_RUN | The standalone service and durable graph contract are absent. |
| Linux context budget exhaustion | PARTIAL | Hosted context and reasoning tests check exhaustion and dependency retention. The live hop limit refused a proof. A live external memory-pressure run is recorded in Context-02. |

Failure checks affected only the isolated stack. No credentials, real personal records or tokens were printed. [Arch fault records](OWL-QUALIFICATION-01/raw/arch-live.json.gz) · [Access and import recovery](OWL-QUALIFICATION-01/raw/arch-knowledge.json.gz)

## Graphical workspace

The Console opened in nested Arch Wayland, submitted and copied a multiline draft, started a new conversation with a changed ID, copied the rendered assistant table, switched between light and dark presentations, scrolled a longer transcript, displayed evidence and real activity, and showed the Index outage message. The client-side close button detached the surface and returned a zero exit status. A separate narrow-window history run completed 500 turns and an orderly keyboard quit. The current view retains up to 128 messages.

The production Linux transport and codec preserved complete responses through **65,536 UTF-8 bytes**, and **65,537 bytes** was rejected with **413**. Hosted renderer tests checked selection, fenced-code copy, wide/narrow table layout and maximum-size painting. The live capture did not use a 64 KiB application reply. Cross-window transcript navigation, drag selection and code copy have no fresh live graphical evidence.

![Verified startup proof in the actual Console](OWL-QUALIFICATION-01/proof-details.png)

[Dark rendered table](OWL-QUALIFICATION-01/table-dark.png) · [Light rendered table](OWL-QUALIFICATION-01/table-light.png) · [Multiline composer result](OWL-QUALIFICATION-01/multiline-response.png) · [Scrolled response](OWL-QUALIFICATION-01/long-response-scrolled.png) · [Index failure](OWL-QUALIFICATION-01/service-failure.png)

## Endurance and lifecycle

Stage A runs 30 uninterrupted minutes, with a paced mixed workload and idle windows. Stage B is a separate two-hour run that starts after a passing Stage A. Stage C is a separate 24-hour stretch run. The ledger records progress only from completed checkpoints and keeps interrupted attempts distinct.

Stage A **PASS**. The uninterrupted run completed **1,800.2 seconds**, **2,984 correct replies**, zero verification failures and zero recorded model calls. All 30 idle checkpoints had 12 threads and 44 descriptors. MemoryDB state held at 1,046,052 apparent bytes after initialization. The stack used 7.53 CPU-seconds, about 0.42% of one logical CPU over the interval. Settled resident PSS ranged from 6,967 to 11,596 KiB. File-backed residency and proportional swap changed during the run, so low PSS alone would overstate the improvement. All sampled completed proof contexts released their counted items and pins.

Stage B's first startup was **BLOCKED** by the Index readiness timeout. A fresh persistent-profile retry reached live traffic, then **FAIL** when Brain aborted on an `ENOSPC` stderr write. The workspace filesystem reported 120.02 GiB of data space free with 94.72% of its allocated Btrfs metadata used and 1 MiB unallocated at the subsequent check. The exact allocation decision was outside the observed service. The third attempt uses a new private tmpfs profile and is **PARTIAL** while running. Temp-backed persistence behavior is distinct from the workspace filesystem. The live checkpoint is linked at `target/owl-qualification-01/run.u1H2gcDY/arch-endurance-b/endurance.json` while the supervised retry runs. A separate observer copies checkpoints to workspace storage every five minutes and after orderly process exit. The attempts remain separate. Stage C is **NOT_RUN**. [Stage status and checked request counts](OWL-QUALIFICATION-01/endurance-status.md) · [Initial B startup log](OWL-QUALIFICATION-01/raw/arch-endurance-b-initial-services.log.gz) · [Brain log-write abort](OWL-QUALIFICATION-01/raw/arch-endurance-b-enospc-services.log.gz)

Long-duration evidence is limited to the recorded interval and instrumented counters. Scope-item and pin release can be checked directly. Per-process descriptors and threads can be compared at each idle checkpoint. PSS and disk bytes document retained usage. Internal cache size, all live goals, complete allocation ownership and all deferred tasks lack live gauges. No leak conclusion follows from retained RSS.

[Endurance measurements](OWL-QUALIFICATION-01/endurance-a.png) · [Checkpoint archive](OWL-QUALIFICATION-01/raw/arch-endurance-a.json.gz)

## Native SunlightOS

Freestanding kernel-facing targets compiled for the four daemons and Console. The existing native-std overlay compiled the four daemons. Native runtime was **NOT_RUN**. The protected generation 58 incident VM and its SUNSTATE volume were not accessed.

The previously observed disposable native build compiled the kernel and Wise Owl artifacts, booted the kernel, produced Brain `NATIVE_ELF` and `SERVICE_READY`, and registered `wiseowl.brain.v1`. MemoryDB identity access then failed at `/state/wiseowl-memorydb: Access` and startup stayed suspended. Public native memory operations, owner isolation, restart and corpus import remain unqualified. The inspected native command route supports remember and recall source paths and still rejects correct and forget. Resolve storage admission in a separately authorized environment before qualifying these paths. [Native UI and generation 58 record](OWL-UI-02A.md) · [Native memory parity](OWL-MEMORY-01.md#native-source-slice-parity-gaps)

## Maintenance handoff

The reproducible baseline consists of the repository revision and captured working-tree source hashes, release binary hashes, pinned corpus and fixtures, archived raw records, measured charts, and the operator commands. The private local evidence directory is `target/owl-qualification-01/run.u1H2gcDY/`. It holds the immutable release artifacts, the starting tracked source patch, untracked build inputs and the reconstructed originals for the three drifted files. Fix the demonstrated coverage and native admission gaps through targeted follow-up. Larger semantic and language changes, procedure generalization, FastLane and SunBus remain ordered in the stabilization backlog while Rapid Rabbit and Golden Fish receive their next development cycle. [Backlog](wiseowl-known-limitations.md) · [Roadmap](COGNITIVE-ROADMAP.md)
