# Wise Owl resource profile

OWL-QUALIFICATION-01A adds the final available CPU and complete-workspace memory measurements. The independent profile remains **PARTIAL** because graphical idle CPU and isolated phase peaks were not recorded in the preserved runs. See [OWL-QUALIFICATION-01A](OWL-QUALIFICATION-01A.md) and [machine-readable results](OWL-QUALIFICATION-01A-results.json).

The follow-up records 0.0333% of one logical CPU for a 30.001687-second headless idle window, 7.53 CPU-seconds over the 1,800.2-second mixed endurance workload (0.418%), and representative CPU time per request of 333.3 µs for greeting/direct arithmetic, 1.083 ms for one-source synthesis, and 2.833 ms for three-source Thinking. The complete simultaneous graphical sample is 15,986 KiB PSS (12,352 KiB USS), including 6,642 KiB PSS for Console. Graphical idle CPU was not captured and remains unavailable.

The four-daemon headless Arch userspace stack settled at **12,685 KiB PSS (12.39 MiB)** after a 30-second idle window. The separate graphical control run observed **15,986 KiB PSS (15.61 MiB)** across the daemons and Console at presentation. The Console contributed **6,642 KiB PSS (6.49 MiB)** in that sample. The comparison uses separate profiles. Proportional file shares differ across independently sampled process groups.

## Accounting

PSS apportions shared resident mappings across processes. USS includes private clean and dirty resident pages and private huge pages if reported. Linux `smaps_rollup` and `/proc` also provide RSS, proportional anonymous, file and shared-memory residency, swap, high-water RSS, thread and descriptor counts, per-process minor and major faults, and CPU ticks. RSS is shown per process. CPU percentages use one logical CPU as 100%. Tick counters run at 100 Hz. [Machine-readable checkpoints](OWL-QUALIFICATION-01-results.json)

| Arch headless, settled | PSS KiB | RSS KiB | USS KiB | Anonymous PSS KiB | File PSS KiB | Threads | FDs |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| MemoryDB | 4,931 | 7,212 | 4,676 | 3,796 | 1,135 | 3 | 12 |
| Memory | 1,237 | 3,456 | 1,004 | 244 | 993 | 3 | 10 |
| Index | 2,681 | 4,828 | 2,456 | 1,476 | 1,205 | 3 | 11 |
| Brain | 3,836 | 5,928 | 3,620 | 456 | 3,380 | 3 | 11 |
| Combined | 12,685 | — | 11,756 | 5,972 | 6,713 | 12 | 44 |

These four process samples recorded zero proportional shared-memory pages and zero swap. Context, typed claims, procedures, Logic and synthesis are in the counted services. The in-process MTM adapter required no infrastructure process. The graphical control run included five processes with 18 threads and 55 descriptors at mapping. The dedicated nested Hyprland trial separately measured **183,878 KiB PSS** for the compositor process census at the recorded initial history checkpoint. A normal desktop already has a compositor. That census and Docker's controller overhead are retained separately in the evidence.

| Setup or phase | Headless or stack PSS KiB | Accounting detail |
| --- | ---: | --- |
| Arch release, new profile | 12,654 | First settled sample after readiness |
| Arch release, 30-second idle | 12,685 | Profile at idle without query traffic |
| Arch release, reopened profile | 14,166 | Retained database with fresh service processes |
| Arch release, post-workload | 14,062 | Sample taken after parallel work before failure injection |
| Arch release, sampled headless peak | 14,062 | Observer sampled at approximately 25 ms plus collection overhead |
| Arch Console, surface mapped | 15,986 | Four daemons and Console at graphical presentation |
| Arch Console, history experiment sampled peak | 18,811 | Separate 500-request run. The nested compositor is accounted for separately. |
| Prior Context-02 original, fresh headless idle | 13,642 | Mixed Linux, service group before the measured MemoryDB change |
| Prior Context-02 optimized, fresh headless idle | 11,866 | Mixed Linux, service group, 48 documents and 385 chunks |
| Prior Context-02 optimized, graphical idle | 18,507 | Mixed Linux, daemons and Console |
| Prior Context-02 optimized, reopened headless idle | 13,257 | Mixed Linux, same earlier persisted fixture |

The Arch headless PSS measurements are below the 16 MiB stretch target and therefore below the 32 MiB practical initial target and 64 MiB investigation threshold on this workload. The thresholds apply to the observed headless process census. The Arch container group includes the observer, launcher, caches and kernel charges. It reported **39,268,352 bytes current** and **40,075,264 bytes peak** at the 30-second checkpoint and **51,888,128 bytes cumulative peak** at the post-workload checkpoint. The separate mixed-host delegation measured the service-only group at **8,253,440 bytes current**, **10,588,160 bytes peak** at settled idle and **13,107,200 bytes peak** at the post-workload snapshot. Group charge depends on page-cache ownership and includes kernel memory. These are separate accounting series.

Measured application memory includes file mappings accessed by the process. Live database-cache versus decoded-record heap, Console layout versus transcript heap, active-goal census and reusable allocator capacity were unavailable as individual gauges. A completed proof retained up to **7 items and 1,416 logical bytes** and left zero measured items and pins. The local demonstration used up to **688 explicit value-storage bytes** in observed plan traces. These are logical work counters. [Context-02 baseline](OWL-CONTEXT-02.md)

## Readiness, CPU and latency

Fresh private profile readiness was **674 ms** and clean reopen was **267 ms** in the paired Arch headless run. The fresh graphical controls run observed a mapped surface after **773 ms** from launcher start. Its observer polled the compositor and includes detection overhead. The independent graphical history run reported **2,340 ms** to stack readiness. No OS page cache was dropped. These are fresh database, reopened database and observed graphical startup measurements.

The Arch stack accrued one CPU tick during a 30.0-second idle window, equivalent to approximately **0.033% of one logical CPU**. Earlier independent-profile and delegated mixed-host 30-second windows saw zero increments at this resolution. Use the endurance CPU series for paced mixed use. These observations establish low measured idle CPU at the sampled times.

Each row below used **120 sequential successful replies**. Socket RTT starts at request write after local connect and ends after the complete reply. Brain duration is the instrumented capability path. CPU is summed per-process user and kernel CPU ticks over the whole repeated workload and has about 10 ms per tick resolution. Throughput includes connect and benchmark dispatch.

| Route | Median µs | p95 µs | p99 µs | Median Brain µs | CPU ticks / 120 | Verified replies/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Greeting | 272 | 317 | 371 | 2 | 4 | 3,182 |
| Direct arithmetic | 283 | 390 | 433 | 9 | 4 | 3,040 |
| Reviewed percent procedure | 212 | 388 | 457 | 22 | 2 | 3,924 |
| One-source synthesis | 835 | 1,098 | 1,834 | 554 | 13 | 1,040 |
| OS acronym, extractive fallback | 2,439 | 2,929 | 3,335 | 2,108 | 35 | 398 |
| Sequential percentage Thinking | 538 | 621 | 643 | 46 | 6 | 1,777 |
| Three-source Thinking | 2,451 | 3,084 | 3,585 | 1,272 | 34 | 390 |
| Personal recall | 139 | 232 | 292 | — | 2 | 5,518 |

The mixed Linux matched procedure run used 90 turns per phase on the same pure computation family. Thinking produced **248 µs median / 543 µs p95**. Validated procedure reuse produced **200 µs median / 322 µs p95**, with zero Thinking calls. This paired comparison controls for the arithmetic task. The two Arch routes in the table use different tasks. [Matched route records](OWL-QUALIFICATION-01/raw/mixed-matched-procedure.json.gz)

![Matched Thinking and reusable procedure performance](OWL-QUALIFICATION-01/thinking-and-procedure.png)

![Arch measured footprint and route latency](OWL-QUALIFICATION-01/footprint-and-latency.png)

## Scaling and concurrent execution

| Corpus | Imported documents | Chunks | State bytes | Fresh PSS KiB | Result |
| --- | ---: | ---: | ---: | ---: | --- |
| Reviewed production | 48 | 385 | 1,047,138 | 8,345 | PASS |
| Synthetic with reviewed anchors | 64 | 147 | 371,159 | 5,678 | PASS |
| Synthetic 100 document target | 0 | 0 | 510 | — | BLOCKED at qualified scan |
| 1,000 / 10,000 / 100,000 documents | — | — | — | — | NOT_RUN in this milestone |
| 1,000 through 1,000,000 relationships | — | — | — | — | NOT_RUN. General graph storage is absent. |

The corpus-size run shared release executable mappings with other private trials. Its 64-document corpus is shorter than production and uses fewer chunks. These points cannot establish a memory-versus-document slope. At 64 documents, three sampled synthetic keys retrieved the intended source at top rank and the reviewed three-source proof completed 12/12 times fresh and after reopen. The earlier baseline also hit the 64-file quota at larger requested sizes. The present run reproduced the binding condition at 100 and skipped larger disposable corpora.

| Messages submitted and returned | Headless PSS KiB | Graphical PSS KiB | Headless request / reply UTF-8 bytes | Graphical submitted UTF-8 bytes |
| --- | ---: | ---: | ---: | ---: |
| 10 | 8,931 | 12,818 | 122 / 328 | 112 |
| 100 | 8,937 | 13,125 | 1,317 / 5,879 | 1,161 |
| 500 | 8,981 | 17,091 | 6,413 / 31,090 | 5,761 |
| 1,000 | 8,984 | 12,577 | 12,814 / 62,217 | 11,497 |

The number of headless descriptors stayed at 44. The Console retained at most 128 visible messages as designed. Memory reacquired the early explicit durable premise at the end of the headless conversation. This measured bounded retained state during 500 turns. Archive-size and lifetime claims for 1,000 retained messages remain open.

| Simultaneous proof requests | Correct / submitted | Typed busy | Other errors | Median / p95 / p99 µs, accepted | Correct replies/s |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 12 / 12 | 0 | 0 | 2,467 / 2,928 / 2,928 | 372 |
| 2 | 24 / 24 | 0 | 0 | 2,708 / 4,160 / 4,861 | 579 |
| 4 | 48 / 48 | 0 | 0 | 4,537 / 6,470 / 7,263 | 644 |
| 8 | 48 / 96 | 48 | 0 | 4,818 / 7,292 / 7,874 | 579 |

The p99 statistic for the small concurrency samples often equals their observed maximum. Correct replies per second excludes the typed 429 responses. In a separate four-way personal-memory batch, two writes and two overlapping reads returned valid results for their observed ordering, and both committed values were present on the following reads.

![Measured corpus and conversation scaling checkpoints](OWL-QUALIFICATION-01/scalability.png)

The endurance charts show PSS, per-window CPU and scoped proof-context settlement. Their checkpoint duration and attempt boundaries are recorded in the [qualification report](OWL-QUALIFICATION-01.md#endurance-and-lifecycle).
