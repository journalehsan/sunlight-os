# OWL-THINKING-02 — Multi-source knowledge-grounded reasoning

**PARTIAL overall.** The implemented Linux route derives bounded conclusions from reviewed evidence, runs exact calculations and checks the result against current source and memory records. The milestone is scoped to controlled English and reviewed rules. Qualification details and measurements are in the [results file](OWL-THINKING-02-results.json).

## Foundation audit

| Foundation | Reused implementation | Qualification boundary |
| --- | --- | --- |
| OWL-SYNTHESIS-01 | Reviewed assertions, exact quote attachments, locator rereads, English realization and citations | Reviewed subset has Linux evidence. Open-ended English coverage remains partial |
| OWL-LOGIC-01 and OWL-THINKING-01 | Typed plan lowering, exact Logic, WorkingValues, constraint checks, candidate generation and goal verification | Bounded deterministic plan families. General planning and native runtime remain outside this gate |
| OWL-MUSCLE-01 | Reviewed routes, typed input binding, validation, MemoryDB procedure lifecycle | Existing learned percentage qualification and reuse remain available. No standalone OWL-MUSCLE-02 report was found |
| OWL-GUIDANCE-01 | Intent selection, capability and retrieval budgets, cancellation, outcome traces | The current live stack applies the existing independent-only policy |
| OWL-MEMORY-01 | Explicit remember, recall, correct and forget via the authenticated Linux MemoryDB client | Grounded RAM selection requires an explicit record shape. Authorization follows the existing user scope |
| OWL-CONTEXT-01 | In-process ContextManager, typed STM items, leases, dependencies, TTL, eviction and cleanup | No native KV runtime qualification. MTM already owns recoverable preferences, which this workload does not require |
| Qualified Corpus and Index | Reviewed Markdown headings and SHA-256 revisions through the qualified Index endpoint | Eligibility is source policy. An assertion also needs matching reviewed metadata and an active supporting quote |

The [implementation contract](multi-source-reasoning-architecture.md) covers the evidence schema, acquisition, proof rules, limits and transport. The [roadmap](COGNITIVE-ROADMAP.md) records the remaining work.

## Verified cases

- **Two sources.** Limine loads the kernel, the kernel starts init, and init starts sunlightd. The startup ancestry rule derives the connection between Limine and sunlightd from WOK-SUN-003 and WOK-SUN-002.
- **Three sources.** A separate WOK-SUN-006 assertion establishes that sunlightd launches the Session Manager service during ordinary startup. The four edges establish the indirect startup relationship from Limine to Session Manager. The proof records source revisions and quote locations for each step.
- **Typed conjunction.** Separate reviewed passages establish ownership of IPC transport, runtime VFS authority, and Display window management. The checked conjunction preserves the documented assignment of each responsibility.
- **Knowledge-backed arithmetic.** The DEVVM-01 reference setup assigns 2048 MiB, and the documented default working/hot Memory service ceiling is 2 MiB. Reserving that amount leaves 2046 MiB in the specified budget. The values come from WOK-SUN-001 and WOK-OWL-001. This arithmetic is about the documented budget. Actual free memory depends on runtime usage.
- **Personal context.** The live fixture explicitly saved `/remember willow bench RAM = 11 GiB`. The Memory service reservation was then subtracted from the saved capacity. Correction to 12 GiB changed the result and deletion removed the premise. Two differing active records for the same label produced a conflict. The saved quantity was scoped to the authenticated user and the answer marked its dependence on the user's record.
- **Uncertainty.** The route abstains when a source revision invalidates an essential assertion, after personal evidence is forgotten, or when the directed premises fail to establish the goal. The pure and reviewed procedure routes remain available to their usual inputs.

The numerical annotations describe the reference VM budget and the default service quota. Qualification used Linux user-space processes. The installed SunlightOS VM and SUNSTATE were outside the run.

## Deterministic qualification

The [held-out cases](OWL-THINKING-02/held-out.tsv) run with both orders of returned evidence. For every successful multi-source fixture, the suite removes each essential document in turn and requires the unconditional goal to fail. The synthetic rows use isolated reviewed fixtures for scoped relationships, qualified conflict, comparisons, explicit implications and adversarial chains. The production corpus supplies the startup, ownership and RAM-budget cases. Assertions check proof reachability, provenance, source revisions, reply encoding, exact outputs, fallbacks and zero model calls. Adjacent tests cover pinning under pressure, explicit hypothetical inputs, source revision changes during verification, and context cleanup.

| Held-out category | Passed |
| --- | ---: |
| Scoped relationship traversal and path limits | 9/9 |
| Exact comparison and fit constraints | 8/8 |
| Forward implication and adversarial deductions | 4/4 |
| Conjunction | 1/1 |
| Knowledge-backed budget calculation | 1/1 |
| Ambiguous and unsupported goals | 2/2 |

The focused Brain, Index, Memory and Console regression suites passed 443 tests with 16 live or special gates ignored in the ordinary test invocation. The dedicated Linux test separately exercised the normal and network-isolated service stacks. An additional network-isolated OWL-THINKING-01 regression confirmed a newly seen scalar calculation routed through a previously enabled procedure. The two Linux evidence workloads and the earlier procedure regression recorded zero model calls.

## Linux and Console qualification

The existing `tools/wiseowl-host.sh` stack starts isolated Brain, Index, Memory and MemoryDB services. The live test exercises complete replies over the Console wire with providers disabled. It verifies source replacement against a private corpus copy and tests MemoryDB correction and deletion. An offline run uses a separate Linux network namespace. The host has Manjaro packages, a CachyOS kernel and Ubuntu 24.04 in `os-release`. Stock Arch qualification remains open.

The Console captures use a private nested Wayland compositor and the actual Wise Owl client. The expanded activity strip shows real execution events and the verified explanation. Ctrl+Shift+E also toggles the details. Qualified citations remain visible with the explanation collapsed. [Three-source startup proof in the dark theme](OWL-THINKING-02/startup-proof.png) · [Knowledge-backed RAM calculation in the light theme](OWL-THINKING-02/ram-budget.png)

| Qualification gate | Status | Evidence |
| --- | --- | --- |
| Linux connected and network-isolated service stacks | PASS | Both exercised the actual Brain, qualified Index and MemoryDB with ContextManager and Thinking. The second namespace had only loopback, which was down |
| Qualified-source conflicts | PASS | Synthetic reviewed claims exercise live-locator response handling in the hosted suite. The live stack detected competing active personal records |
| Index and Memory unavailability | PASS | The Index process was stopped, a separate Brain used an absent MemoryDB socket, and direct personal recall was checked after MemoryDB stopped |
| Source replacement and personal correction/deletion | PASS | Rooted Index revision replacement and authorized MemoryDB mutations changed subsequent results |
| Procedure lifecycle | PARTIAL | Existing validated procedure reuse and inactive RAM-budget candidate persistence passed. Knowledge-dependent activation was not run |
| Resource observation | PASS | Matched current workloads, private memory, idle CPU, observed RSS growth and request context cleanup were measured |
| Prior-binary performance comparison | NOT_RUN | Current route measurements share a release and service topology |
| Freestanding Brain, Index and Console and native-std Brain/Index | PASS | Compile checks passed in the working tree |
| Native runtime and native cross-service KV | NOT_RUN | No native deployment or installed runtime run |
| Stock Arch installation | NOT_RUN | The available Linux host is the mixed environment described above |

The first integrated build encountered an unrelated in-progress MemoryDB compile error. The initial isolated Linux run and Console capture used a temporary source snapshot with the committed native MemoryDB baseline. After the concurrent compile issue cleared, both final Linux runs, the hosted regression suite and the native compile checks passed in the shared working tree.

## Measurements

The release workload uses 60 sequential turns per category with interleaved request order and one local UDS round trip per turn. The resource samples record Linux `smaps_rollup`, CPU ticks, current RSS, and RSS high-water marks for Brain, Index, MemoryDB, and Memory. Context logical bytes and item counts are recorded separately. Whole-process RSS high-water marks include file-backed pages and earlier phases. They are reported per process.

| Workload | Median/p95 µs, normal | Median/p95 µs, offline | Index reads per turn | Logic operations per turn |
| --- | ---: | ---: | ---: | ---: |
| Single-source qualified knowledge | 1067/1619 | 1401/2642 | 2 | 0 |
| Direct Logic | 166/231 | 211/337 | 0 | 1 |
| Three-source Thinking | 2295/3253 | 2765/5017 | 3 | 3 |
| Reviewed procedure reuse | 201/296 | 262/446 | 0 | 2 |

The normal two-second idle window recorded zero CPU ticks across the four services. Private memory at idle was 13,320 KiB combined. Brain, Index, MemoryDB and Memory accounted for 3,492, 2,432, 6,440 and 956 KiB respectively. Group PSS was 13,401 KiB. Combined private memory grew by 112 KiB between the direct-answer sample and the first grounded proof and computation sample. Brain's observed RSS high-water mark went from 6,192 KiB after the direct-answer sample to 6,300 KiB after the first reasoning sample and 6,472 KiB after the workload. These are service-process measurements on this host. Exact temporary heap peak and simultaneous peak residency for the complete service group remain unmeasured.

The three-source live proof retained seven STM nodes and 1,416 logical bytes, visited 26 proof-search entries, ran three Boolean Logic operations and performed one semantic proof check. The knowledge-backed difference retained three nodes and 662 bytes. All completed live proof records showed zero remaining context items and pins after cleanup. The focused ContextManager pressure test measured one eviction of an irrelevant item while all pinned proof references remained available.

## Reproduction

```sh
cargo test --offline --target x86_64-unknown-linux-gnu -p wiseowl-brain -p wiseowl-index -p wiseowl-memory -p wiseowl-console

env WISEOWL_THINKING02_RESULTS=/tmp/owl-thinking-02-linux.json tools/wiseowl-host.sh thinking-evidence-check
unshare -Urn env WISEOWL_THINKING02_RESULTS=/tmp/owl-thinking-02-offline.json tools/wiseowl-host.sh thinking-evidence-check

cargo check --offline --target x86_64-unknown-none -p wiseowl-brain -p wiseowl-index --no-default-features --features sunlightos
cargo check --offline --target x86_64-unknown-none -p wiseowl-console
bash tools/build_native_std.sh check --offline -p wiseowl-brain -p wiseowl-index --no-default-features --features sunlightos --release
```

The test modes use disposable profiles and the local release build cache. The existing `synthesis-ui` mode boots a private host stack for screenshot capture in a Wayland session. The Grounded Thinking implementation adds no external dependencies or provider requirements.
