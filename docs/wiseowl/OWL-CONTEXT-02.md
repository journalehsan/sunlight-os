# OWL-CONTEXT-02 — Cognitive memory and resource qualification

**Overall PARTIAL.** The independent four-service Linux stack settled at **11,866 KiB combined PSS**, down from **13,642 KiB** with the same production corpus and workload. MemoryDB supplied 1,722 KiB of the 1,776 KiB reduction. The qualified Index accepted 64 documents and rejected the requested 100-, 1,000-, and 10,000-document starts before ingestion. The current storage catalog still scales with stored records. Stock Arch and native runtime have separate qualification gaps.

## Scope and build identity

The release launcher ran MemoryDB, Memory, Index and Brain in that order. The graphical experiment added the genuine Wayland Console. Guidance, Logic, Muscle Memory, and Thinking executed in Brain. The Linux ContextManager and SQLite MTM adapter are in-process. No shared Linux KV process was required. The optional external inference service was excluded, the launcher removed provider configuration, and the systemd user unit blocked IPv4 and IPv6 socket creation. The observer verified the IPv4 block. Every trace that included a model counter reported zero.

The environment was x86-64 on an Intel Core i7-1260P, kernel 7.2.4-1-cachyos and glibc 2.44. The system reports Ubuntu 24.04 in os-release and uses pacman-installed Arch packages. Stock Arch runtime is **BLOCKED** pending an available stock Arch host. Rust nightly 8954863c8 built both release variants against the lockfile. The dirty starting tree was based on 3911b78f23ef12cd5202007633089da8b4a54264. A pre-existing Cargo cache reused binaries built from an earlier source snapshot. Those pilot runs were excluded. The matched runs used newly built binaries from a milestone-owned target directory, with the original MemoryDB source reconstructed and checked against its pre-change digest. The MemoryDB binary hashes in the [results](OWL-CONTEXT-02-results.json) differ across the two builds.

OWL-THINKING-02 previously reported PARTIAL and implements reviewed two- and three-source proofs, revision validation, bounded incomplete results, and scoped personal-memory premises. This work re-exercised the live proof path and relied on its reported route, citations and Activity events. OWL-MEMORY-01, OWL-CONTEXT-01, Guidance, Logic, the qualified corpus, Index, and Synthesis all ran through their existing owners. Procedure reuse used the reviewed registry. Knowledge-dependent activation of newly learned procedures and an independently named OWL-MUSCLE-02 qualification were outside the measured route.

## Accounting and method

All PSS and USS values are KiB. USS uses private clean and dirty resident pages plus private hugetlb if reported. The /proc records also include RSS, anonymous and file-backed resident memory, private/shared pages, swap, peak RSS, virtual size, threads, descriptors, faults and CPU ticks. Neither RSS totals nor virtual address space estimates unique physical memory. The sample interval was 5 ms plus collection time. Each process sample is sequential. Short turns and transient peaks can fall between samples.

The delegated cgroup contained only the service processes and, for the graphical run, the Console. The observer, CLI probes, clipboard input tools and compositor were outside it. The cgroup records memory.current, kernel memory.peak, memory.stat, swap, memory.events, CPU and membership. Cgroup charge includes cache and kernel memory and can differ from summed PSS, especially when another cgroup already owns a shared file page. No global cache was dropped. Fresh means a new profile and process set. Reopen means the persisted test profile with newly started daemons. Idle checkpoints settle for 350 ms. The record includes a 24-second paced mixed workload in three windows.

The provisional 16, 32 and 64 MiB bands use **combined PSS**. Both builds met the 16 MiB stretch band at measured headless idle and throughout the sampled, normally configured primary workload. The cgroup figures are reported separately. Both measurements include every required headless daemon.

## Release comparison

| Metric | Baseline | Optimized | Change |
| --- | ---: | ---: | ---: |
| Headless fresh idle PSS, KiB | 13,642 | 11,866 | −1,776 |
| Graphical workspace fresh idle PSS, KiB | 20,503 | 18,507 | −1,996 |
| Graphical workspace kernel cgroup peak, bytes | 27,783,168 | 21,757,952 | −6,025,216 |
| 1,000-message graphical settled PSS, KiB | 21,306 | 19,209 | −2,097 |
| Headless reopened idle PSS, KiB | 15,187 | 13,257 | −1,930 |
| Headless sampled peak PSS, KiB | 15,018 | 13,286 | −1,732 |
| Headless kernel cgroup peak, bytes | 15,998,976 | 14,540,800 | −1,458,176 |
| 1,000-message headless settled PSS, KiB | 14,446 | 12,610 | −1,836 |
| 64-document query sampled peak PSS, KiB | 9,777 | 9,240 | −537 |
| Direct Logic median, µs | 431 | 499 | +68 |
| Production retrieval median, µs | 1,412 | 1,237 | −175 |
| Three-source Thinking median, µs | 3,735 | 2,357 | −1,378 |
| Synthetic top-one retrieval | 3/3 | 3/3 | 0 |
| Repeated three-source reasoning | 16/16 | 16/16 | 0 |

One fresh and one reopened profile per release variant produced the idle observations. Each named request used 16 repetitions. The repeated cases agreed on response mode, text, citations and explanation. The latency distributions overlap and include operating-system and sampling noise. The cold 64-document Index readiness probe took 576 ms before and 1,001 ms after. Cold synthetic indexctl probes also took longer in the optimized run, while reopened probes were faster. The sample is too small to attribute startup and latency changes to the MemoryDB code. The MemoryDB PSS reduction appeared in both fresh and reopened profiles.

### Per-service distribution at production fresh idle

| Service | Baseline PSS | Optimized PSS | Baseline USS | Optimized USS | Open FDs |
| --- | ---: | ---: | ---: | ---: | ---: |
| MemoryDB | 6,459 | 4,737 | 6,440 | 4,720 | 12 |
| Memory | 996 | 988 | 980 | 972 | 10 |
| Index | 2,432 | 2,435 | 2,416 | 2,420 | 11 |
| Brain | 3,755 | 3,706 | 3,740 | 3,688 | 11 |
| Combined | 13,642 | 11,866 | 13,576 | 11,800 | 44 |

At this checkpoint the cgroup charged 11,988,992 bytes before and 9,793,536 bytes after. MemoryDB kept decoded copies in both its latest-record map and sealed-segment archive. The change retains sealed-segment metadata and loads immutable records on demand for compaction, rebuild and verification. The existing query path still uses the current record map and token indexes. This moves no allocation into another process and leaves the disk format intact. Maintenance now pays for reading and validating the segments it uses. Compaction retains segments skipped by a maintenance budget. The focused tests exercise truncated maintenance and a segment that changes after recovery. No new allocator, resource profile, KV service or database cache policy was introduced.

### Startup, requests and settlement

Fresh stack readiness took 716 ms before and 768 ms after. Reopened readiness took 308 ms before and 330 ms after. Each includes the launcher's sequential health checks and its 50 ms readiness polling. The production corpus had 48 documents and 385 indexed chunks. Warm idle PSS after the usual turns was 14,346 → 12,518 KiB. Post-workload idle was 15,017 → 13,286 KiB.

| Executed route | Baseline median / p95 µs | Optimized median / p95 µs | Optimized before / sampled peak / settled PSS KiB |
| --- | ---: | ---: | ---: |
| Greeting | 449 / 1,052 | 172 / 499 | 11,950 / 12,014 / 12,014 |
| Identity | 967 / 2,141 | 1,050 / 1,943 | 12,014 / 12,046 / 12,050 |
| Direct arithmetic | 431 / 727 | 499 / 752 | 12,050 / 12,050 / 12,050 |
| Reviewed procedure reuse | 564 / 1,302 | 460 / 967 | 12,050 / 12,054 / 12,058 |
| Single-source English synthesis | 1,412 / 2,805 | 1,237 / 3,054 | 12,058 / 12,086 / 12,086 |
| Two-source Thinking | 2,133 / 4,655 | 1,961 / 6,734 | 12,086 / 12,146 / 12,146 |
| Three-source Thinking | 3,735 / 4,722 | 2,357 / 5,458 | 12,146 / 12,178 / 12,178 |
| Personal-memory-backed Thinking | 1,200 / 2,261 | 1,336 / 3,401 | 12,178 / 12,310 / 12,318 |
| Extractive reply, 685 UTF-8 bytes | 3,299 / 7,893 | 1,786 / 2,293 | 12,330 / 12,510 / 12,518 |
| Conflicting memory premises | 1,077 / 1,977 | 1,272 / 2,122 | 12,518 / 12,518 / 12,518 |
| Corrected memory premise | 1,949 / 2,986 | 1,624 / 3,563 | 12,518 / 12,522 / 12,522 |
| Missing premise after forget | 940 / 2,402 | 769 / 32,164 | 12,522 / 12,522 / 12,522 |

The trace logged a maximum of seven proof items and 1,416 explicit context bytes per completed qualified proof. It reported zero remaining items and pins in 414 baseline and 407 optimized proof records. These are explicit proof charges. Heap allocation totals, whole-stack evictions, recent-window occupancy and allocator-retained capacity were unavailable as live gauges. Independent tests cover TTL, eviction, pin scope, dependency pressure and the bounded-incomplete path. The headless benchmark measures per-request route selection through the existing trace. A continuous per-session ContextManager selection-latency series was unavailable.

Closing a request socket with the isolated Index paused produced a Cancelled trace and a successful next proof. Terminating Index produced an explicit missing-service result without a fabricated conclusion. Separate restart testing reopened the isolated profile and recalled the exact 4 GiB durable witness. Corrected or forgotten premises failed closed in the audited memory-backed query. Source revision invalidation has its own live regression using a disposable source copy.

## Knowledge corpus scaling

| Corpus | Documents / chunks | Database/profile bytes before / after | Index readiness ms before / after | Fresh idle PSS before / after | Reopened idle PSS before / after | Result |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Qualified production | 48 / 385 | 1,046,714 / 1,046,740 | 516 / 571 | 13,642 / 11,866 | 15,187 / 13,257 | PASS |
| Synthetic at current ceiling | 64 / 147 | 371,518 / 371,579 | 576 / 1,001 | 9,493 / 8,848 | 10,135 / 9,346 | PASS |
| Synthetic target | 100 / 0 | — | — | — | — | BLOCKED |
| Synthetic target | 1,000 / 0 | — | — | — | — | BLOCKED |
| Synthetic target | 10,000 / 0 | — | — | — | — | BLOCKED |
| Synthetic target | 100,000 / — | — | — | — | — | NOT_RUN |

The successful synthetic corpus has 61 distinct reservoir documents and three reviewed startup sources. The generator records unique keys, typed measurements, aliases, directed downstream relationships, distractors, conflicting claims and an omitted premise. The MemoryDB directory alone occupied 1,023,910 → 1,023,936 apparent bytes for the reopened production profile and 347,557 → 347,618 bytes at 64 documents. The table also includes the Index snapshot, host MTM, and Memory state. Raw Index top-one retrieval found the three sampled synthetic keys in both fresh and reopened profiles. Thinking proved a three-document conclusion from the reviewed anchors 12/12 times per synthetic run. These executable rules cover reviewed propositions. Synthetic conflicts and missing facts are corpus fixtures. Arbitrary synthetic proposition reasoning and automatic alias enrollment were not qualified.

At 64 documents the optimized query phase peaked at 9,240 KiB PSS. Its reopened trial peaked at 9,594 KiB. Separate startup samples show provisioning peaks, including incomplete service groups before Brain was ready. The successful production and synthetic corpora differ in text and chunk density. They establish two operating points and cannot determine the slope. The startup failures used the normal qualified loader and reached its 64-file quota. The snapshot and database also impose separate bounds. The 100,000-document generation was skipped once those blockers were confirmed. The runner reserved 4 GiB of free disk, estimated 8 KiB per generated document including filesystem overhead, capped corpus generation at 60 seconds and observed launcher startup for at most 35 seconds. It never writes into the user's ordinary profile.

## Conversation length and concurrency

Messages count both sides of the exchange. The table shows cumulative submitted and returned UTF-8 bytes, excluding metadata and the separate seed and cleanup commands. The SQLite MTM table stayed at zero rows. The benchmark's state size stayed constant across the four headless checkpoints. Transcript layout is accounted for in the Console experiment.

| Messages | Input UTF-8 bytes | Reply UTF-8 bytes | Baseline settled PSS KiB | Optimized settled PSS KiB |
| ---: | ---: | ---: | ---: | ---: |
| 10 | 122 | 328 | 14,350 | 12,522 |
| 100 | 1,317 | 5,879 | 14,394 | 12,562 |
| 500 | 6,413 | 31,090 | 14,442 | 12,606 |
| 1,000 | 12,814 | 62,217 | 14,446 | 12,610 |

Headless PSS grew by 88 KiB between the optimized 10- and 1,000-message checkpoints. The 17 threads and 44 FDs stayed fixed. The early explicit RAM premise was reacquired from authorized LTM after 500 mixed turns. The unit and live Thinking regressions cover active leases under eviction and revision pressure. A single goal held open for 1,000 messages was not exercised. Brain carries forward compact session state instead of replaying the transcript. The Console's existing session-local cap is 128 visible messages.

| Burst size | Submitted | Correct / typed busy in both builds | Sampled peak PSS before / after | Optimized settled PSS | Optimized median / p95 µs |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 16 | 16 / 0 | 14,446 / 12,610 | 12,610 | 2,123 / 3,029 |
| 2 | 32 | 32 / 0 | 14,506 / 12,654 | 12,654 | 3,459 / 6,920 |
| 4 | 64 | 64 / 0 | 14,874 / 13,046 | 13,046 | 4,288 / 7,273 |
| 8 | 128 | 64 / 64 | 14,990 / 13,178 | 13,178 | 1,887 / 6,537 |

At eight submissions the aggregate latency includes the quick 429 replies. There were no other outcomes in these bursts. The three optimized sustained-load checkpoints were 13,250, 13,270 and 13,286 KiB. Post-workload memory settled at the final checkpoint level. This small increase was observed over a 24-second mixed workload and does not establish a long-running allocation slope. Trace cleanup, descriptor and thread counts distinguish request release from remaining resident allocator capacity.

## Graphical workspace and infrastructure

| Graphical messages | Submitted UTF-8 bytes | Baseline workspace PSS KiB | Optimized workspace PSS KiB | Optimized Console PSS KiB |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 0 | 20,503 | 18,507 | 6,789 |
| 10 | 112 | 20,824 | 18,891 | 6,973 |
| 100 | 1,161 | 21,056 | 19,051 | 6,989 |
| 500 | 5,761 | 21,287 | 19,191 | 7,042 |
| 1,000 | 11,497 | 21,306 | 19,209 | 7,053 |

Each run observed all 500 real requests through the Console and the same route counts, including 125 Thinking responses. The GUI fixture omits personal-memory commands because they use a distinct route without Guidance traces. Its response-text byte total and exclusive layout heap were unavailable. The 1,000-message count is exchanges over time and the Console retains its existing last 128 visible messages. The Console's own PSS rose 264 KiB in the optimized run. The two builds passed a clipboard UTF-8 copy/paste round-trip, captured Markdown and proof details, and detached the Wayland surface on Ctrl+Q with a clean launcher exit.

The optimized workspace's idle cgroup charged 19,308,544 bytes and peaked at 21,757,952 bytes. The separately sampled nested compositor and Xwayland totaled 169,174 KiB PSS before the optimized Console workload and 168,812 KiB after. These are totals for a dedicated test compositor, with no incremental charge inferred for an existing shared desktop. [Console proof](OWL-CONTEXT-02/console.png) · [Thinking diagnostics](OWL-CONTEXT-02/diagnostics.png)

## Controlled pressure

A separate optimized run used a delegated cgroup with memory.high set to 10 MiB. The kernel reported 13 high events during the primary workload and two on the reopened run. The primary kernel peak was 10,711,040 bytes and an observed post-workload checkpoint recorded 1,454,080 bytes of swap. Both groups reported zero OOM events and zero killed processes due to OOM. All normal fixtures completed 16/16 and the concurrency limits matched the unconstrained result. The durable witness survived restart, and forgotten and corrected memories, cancellation and evidence outage followed their ordinary routes. A separate application-level check exercised ContextManager budget exhaustion and bounded incomplete results. A hard cgroup memory.max or OOM recovery test was not run.

## Qualification gates

| Gate | Status | Evidence |
| --- | --- | --- |
| Complete-stack Linux memory accounting | PASS | Process membership matched the delegated groups. PSS and kernel cgroup charges are separate. |
| Zero model invocations | PASS | No configured provider, no Internet sockets and zero instrumented model calls. |
| Reproducible release baseline | PASS | Distinct verified binaries, isolated profiles, source hashes and deterministic fixtures. |
| Corpus scalability | PARTIAL | Production and 64-document profiles passed. The supported loader rejected all attempted scales above 64. |
| Conversation-length scalability | PASS | 10, 100, 500 and 1,000 messages in both headless and graphical workloads. The GUI retains its existing 128-message history. |
| Bounded STM | PASS | Budget and eviction tests plus zero items and pins after verified proofs. |
| Goal-aware retention | PARTIAL | Active request dependencies protected in tests. Live long conversation reacquired early durable memory. A single goal held through 1,000 messages was untested. |
| Context/source invalidation | PASS | Revision, TTL and source-change regressions. |
| Forgotten-memory absence | PASS | Live recall and verified Thinking stopped using the forgotten premise. |
| Post-request resource settlement | PASS | Cleanup, cancellation, bounded worker pools and fixed conversation checkpoint threads/FDs. |
| Concurrent workload | PASS | Independent proofs and typed busy handling at 1, 2, 4 and 8 submissions. |
| Isolated memory pressure | PASS | Application budget regressions and cgroup soft-limit events. Zero OOM kills. |
| Retrieval, independent reasoning and provenance | PASS | Matched answer and citation checks for the supported routes. |
| Full response and presentation | PARTIAL | 64 KiB Linux transport fixture, hosted Markdown tests and genuine Console clipboard and proof rendering. A full-size 64 KiB body was not rendered in this graphical run. |
| Stock Arch runtime | BLOCKED | Available Linux host has a mixed userspace and reports Ubuntu in os-release. |
| Native compile on shipping paths | PASS | Freestanding daemons and Console, and native-std daemons. An extra native-std Console probe fails with duplicate panic_impl. The shipping Console is freestanding. |
| Optional inference and shared native KV runtime | NOT_RUN | The independent Linux stack ran without either dependency. |
| Native runtime | NOT_RUN | No guest deployment or boot. |

The hosted release suite passed 554 tests with 17 ignored live/special gates. The live refinement runs used both preserved binary sets and passed the qualified ranking, alias, synthesis and Console transport cases. For the 50-case retrieval fixture both produced Recall@1 of 29/46, Recall@5 of 33/46, MRR 0.665, and 4/4 correct no-results. Baseline median/p95 was 1,264/3,009 µs and optimized was 1,232/2,829 µs. The separate Linux response fixture used production codecs and transport with payload identity through 65,536 bytes. The live OWL-THINKING-02 regression logged 66 proofs, checked source revision and forgotten-memory invalidation, and recorded zero model calls. That test used local netlink for its interface census and kept Internet socket creation disabled.

Native commands used compile checks only. The freestanding path used the x86_64-unknown-none target with the sunlightos features for the four services and the existing Console defaults. The std overlay used tools/build_native_std.sh check with the service crates and sunlightos features. The exploratory std Console check emitted Rust E0152 because both std and the Console supplied a panic implementation. Native runtime and shared KV integration remain unqualified.

## Repeat on Arch Linux

Use the repository's Rust toolchain, locally available dependencies, Python 3 and the existing Linux host launcher. Use a fresh release target for each source variant if the normal cache was shared with another checkout. Preserve the source revision, dirty-source digest and binaries before modifying the source. Store each run in a new private directory under an ignored target path.

~~~sh
export CARGO_TARGET_DIR="$PWD/target/owl-context-02-local-release"
cargo build --release --offline --locked --target x86_64-unknown-linux-gnu \
  -p wiseowl-memory -p wiseowl-memorydb -p wiseowl-index -p wiseowl-brain -p wiseowl-console

systemd-run --user --wait --collect --pipe --working-directory="$PWD" \
  -p Delegate=yes -p DelegateSubgroup=observer -p MemoryAccounting=yes \
  -p RestrictAddressFamilies=AF_UNIX \
  python3 tools/wiseowl-context-02/bench.py \
  --bin "$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release" \
  --out "$PWD/target/owl-context-02-local-run"
~~~

The Python command can run directly for /proc evidence when cgroup delegation is unavailable. Use --memory-high-mib 10 in the delegated service for the separate pressure run. The controller excludes the benchmark driver and unrelated processes. The layout-qualified graphical run uses a private nested Hyprland session and the existing hyprctl, grim, wl-copy and wl-paste commands. Create its runtime with mktemp -d /tmp/owlc02.XXXXXXXX, launch Hyprland inside that runtime using the caller's Wayland socket as an absolute parent socket, and pass the private XDG runtime and nested WAYLAND_DISPLAY into the transient unit with --setenv. Use --only-gui --hyprland-gui with a fresh output directory. The GUI driver targets the Console PID recorded by the launcher. Screenshots are written into the run's workspace profile.

Run tools/wiseowl-context-02/summarize.py --help to combine the JSON runs. The tracked results retain group and process checkpoints, model counts, comparison values and compact Thinking samples. The raw results.json files, launcher logs, copied release builds and source hashes remain in the ignored target/owl-context-02/ evidence directory. Keep disposable corpora out of tracked source. The generation 58 incident VM and its SUNSTATE volume were not used.
