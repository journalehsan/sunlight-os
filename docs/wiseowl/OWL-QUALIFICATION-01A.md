# OWL-QUALIFICATION-01A — Citation integrity and final resource measurements

**Overall PARTIAL.** This stabilization follow-up reproduces the OWL-QUALIFICATION-01 citation defect, applies the smallest production fix, records the available CPU and complete-stack memory measurements, and preserves the earlier independent capability evidence. It does not repeat the full qualification campaign or qualify native runtime execution.

## Result

The defect was real and crossed the Index → Brain → Console boundary. `QualificationManifest` admitted `WOK-QUAL-902`, but `ingest_source_atomic` reconstructed `document_id` from `relative_path`; a nonconforming filename therefore became `WOK-UNKNOWN-000` in both document and chunk attributes. Retrieval returned that value, Brain copied it into response metadata, and Console serialized and displayed it. The fix passes the manifest ID through qualified ingestion and forces qualified rescans to create a corrected generation. Source revisions remain digest-pinned and stale generations retain their own identity.

The regression fixture covers nonconforming filenames, similar titles, multiple chunks, revised and removed generations, multi-source response metadata, and Brain/Console citation equality. The fixture is in [citation-defect-fixtures.json](OWL-QUALIFICATION-01A/citation-defect-fixtures.json). With a temporary reversible workspace stub and explicit host target, the focused Index suite passed **101 tests, 1 ignored**; Brain/Console integration tests were not rerun. The configured freestanding target remains unsuitable for host tests.

## Consolidated resources

| Metric | Measurement |
| --- | --- |
| Headless idle PSS | **12,685 KiB / 12.39 MiB**, four daemons, 30.001687 s observation |
| Complete graphical idle PSS | **15,986 KiB / 15.61 MiB**, four daemons plus Console simultaneously |
| Cold startup peak | **12,654 KiB sampled fresh-settled PSS**; true historical peak unavailable |
| Mixed workload peak | **14,062 KiB sampled PSS**; cgroup peak including observer **51,888,128 bytes** |
| Multi-source Thinking peak | **14,062 KiB shared headless post-workload sample**; isolated peak unavailable |
| Post-workload settled memory | **14,062 KiB** in the preserved headless post-workload sample |
| Headless idle CPU | **0.0333% of one logical CPU**, one tick over 30.001687 s |
| Graphical idle CPU | **Unavailable** in the preserved simultaneous graphical census |
| Mixed workload CPU | **7.53 CPU-seconds / 1,800.2 s = 0.418% of one logical CPU** |
| CPU time per request | Greeting/direct arithmetic **333.3 µs**, one-source synthesis **1.083 ms**, three-source Thinking **2.833 ms**; 120-request, 100 Hz tick basis |
| External model invocations | **0**, preserved independent runs and endurance counters |

Per-service settled headless PSS was MemoryDB 4,931 KiB, Memory 1,237 KiB, Index 2,681 KiB, and Brain 3,836 KiB. The graphical sample was MemoryDB 4,356 KiB, Memory 710 KiB, Index 2,083 KiB, Brain 2,195 KiB, and Console 6,642 KiB. USS and process-private resident values remain in the machine-readable result and historical report. RSS is not summed as unique memory.

## Preserved qualification

The prior 71.7% Recall@5, independent computation and procedure reuse, two-source and three-source Thinking, personal-memory correction and forgetting, 2,984 correct Stage A replies, zero model invocations, and native compile checks remain valid for the recorded OWL-QUALIFICATION-01 artifact. Three relevant files changed afterward in the dirty tree; this report does not associate the old runtime evidence with those newer sources. Native runtime remains **NOT_RUN**.

## Endurance and limits

Stage A remains **PASS** at 1,800.2 seconds and 2,984 correct replies. The supervised Stage B tmpfs retry is still running and was not interrupted; its latest checkpoint is **2,700 completed requests at 1,620.018 seconds, zero failures, zero model calls**. Its final status is not yet available. The earlier persistent-storage attempt remains **FAIL** because a diagnostic stderr write hit `ENOSPC`. Tmpfs evidence is not persistent-storage evidence. Stage C remains **NOT_RUN**. Available workspace space was checked at approximately 120 GiB before writing this follow-up.

The resource series is **PARTIAL** where an isolated graphical CPU sample, a true cold historical peak, an isolated multi-source peak, or kernel service-group peak for every phase was absent. No incident VM or SUNSTATE volume was modified, no new endurance run was started, and no commit or push was made.

[Machine-readable results](OWL-QUALIFICATION-01A-results.json) · [Previous qualification](OWL-QUALIFICATION-01.md) · [Capability matrix](wiseowl-capability-matrix.md) · [Resource profile](wiseowl-resource-profile.md)
