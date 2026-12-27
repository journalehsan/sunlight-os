# OWL-HOST-01 · Linux conversation workspace

## Discovery before integration

| Component | Linux at entry | SunlightOS at entry |
| --- | --- | --- |
| Brain | Tokio UDS listener, SO_PEERCRED, synchronous Index call on listener task | Native Brain IPC and Index adapter |
| Conversation | Shared GroundedChat, greeting and lexical excerpt, latest reference | Same core, session binding |
| Index | Tokio service and remote MemoryDB, no qualified bootstrap | Packaged manifest bootstrap |
| Persistence | MemoryDB FsStore and separate Brain SQLite MTM, volatile chat | Native store and service IPC |
| Memory | Separate short-term daemon, outside ConsoleUi path | Native service |
| UI | Same workspace and Wayland runner compile, blocking UDS client, runtime unverified | Display, futex worker and shared-memory transport |
| Delivery | Shared complete-response codec, bounded UDS reply | OWL-UI-02A shared-memory reply |
| Models | Local deterministic provider and future provider interface, no model selector found in chat | Shared provider abstractions |

## Verdict

**PARTIAL overall, PASS for the isolated Linux development path.** The four processes, real Wayland client, qualified corpus, restart and complete-response transport worked. A stock Arch installation remains unverified. The environment had Manjaro packages, a CachyOS kernel and Ubuntu 24.04 in os-release. Testing used a private headless Sway compositor, independent of the interactive Hyprland session. No VM commands, native executions, SUNSTATE operations, account credentials or personal Wise Owl profiles were used.

## Reproduce from the repository root

Use the repository Rust nightly and GNU x86-64 host target. On Arch provide a C toolchain, pkgconf, SQLite, libxkbcommon, Wayland, a Wayland session with XDG_RUNTIME_DIR, util-linux for flock and GNU coreutils. Install wl-clipboard for text copy and paste. The dev build needs no root or model credentials.

```sh
./tools/wiseowl-host.sh build
./tools/wiseowl-host.sh check
./tools/wiseowl-host.sh run
```

Build serially with the host service features and the console's separate dependency selection. Rebuild after edits. Check starts real services and runs both ignored live tests. Run launches a window and shuts down the stack on exit. Use Ctrl+Q or the close control. The launcher owns one locked profile under `target/wiseowl-host-01`, overrides inherited storage and socket paths and uses a fresh private runtime per invocation. It leaves the compositor socket environment intact for the UI. Reopening retains knowledge. A removed or downgraded manifest entry stops startup. Use a fresh checkout with its own profile for a different source set. Keep the database and operational snapshot together.

For optional desktop integration run `./tools/wiseowl-host.sh desktop`. The resulting `target/wiseowl-host-01/org.sunlightos.WiseOwl.desktop` passed desktop-file-validate. Copy it to the user's applications directory to register it. The launcher and official SVG use absolute checkout paths. Regenerate after moving the checkout. No desktop entry was installed during qualification.

## Ownership and changes

- The Linux app uses the OWL-UI-02 console and Sunlight UI's Wayland runner. The app ID matches the desktop entry. Client decorations, icon pack, activity, scrollback, selection, Markdown and composer remain shared. Host adapters use the monotonic clock, a Tokio task and a one-shot reply per submission. Closing drops the runtime. An eight-second deadline bounds the exchange. A 16 ms tick collects pending responses, with a one-second idle tick and Wayland descriptor waits.
- Brain authenticates the peer UID, keys recent context by peer PID, client session and conversation, and caps the table at 128 entries. Session numbers distinguish instances and confer no authority. The four listeners each cap client tasks at 32 and reap completed tasks. SIGTERM and SIGINT stop listeners and remove sockets. The launcher gates startup on successful control-client replies. The service runtime has two Tokio workers per process plus blocking workers on demand.
- Console → Brain → Index → MemoryDB uses authenticated local UDS. Index uses a persistent connection for transactions. Blocking shared chat and indexing APIs run on blocking workers. Brain drives its Index request with Tokio and a five-second timeout. Index uses the existing 16 MiB frame ceiling for database RPC. Brain checks its own much smaller header and body limits. CLI controls stay synchronous and run only for diagnostics. Memory runs independently. No short-term memory write or durable conversation-history integration is implied by its readiness.
- Socket parents use 0700 and sockets 0600. The launcher sets the existing service admin UID to the invoking UID only for Memory and MemoryDB, for diagnostic stats and payload reads. This is a per-UID trust boundary. Any same-UID program with the socket path has those service privileges. No OS elevation, per-application attestation or separate login-session authorization was tested.
- Index accepts an explicit qualified root, validates paths and quotas, scans before listening, saves checksummed OWIS v2 metadata via synced file and rename, and validates document IDs, owners, revisions and content digests against the store. Qualified mode disallows ordinary root and scan mutations and filters results by registered source path and owner. The new evidence operation returns complete indexed chunks. Ordinary SearchText keeps its 80-character previews.
- GroundedChat recognizes standalone time-of-day greetings, removes common English question words before retrieval, ranks full passages by lexical coverage, title and section, and keeps follow-ups on the previous document. Explicit comparisons can show excerpts from two distinct documents with Markdown headings. The primary citation also travels in structured fields. This is extractive juxtaposition without generated synthesis.

## Persistence and corpus

MemoryDB FsStore owns the knowledge WAL, immutable segments, records and token indexes. A document and its chunks commit in one transaction. Host appends sync the file and atomic file replacement syncs temporary contents before rename. The corpus as a whole spans transactions. The Index snapshot is a separate commit. Clean restart was exercised. Power loss, crash consistency across files, compaction and disk-full behavior are outside this result. The host SQLite MTM adapter creates a table keyed by UID and key code, reads schema version 1 and performs single-statement upserts in autocommit. No general schema migration runner was found. A temporary SQLite test passed update, size rejection, reopen and UID separation. The isolated Brain file passed integrity_check with delete journaling and zero MTM rows after chat.

Two failures in disposable profiles motivated regression fixes. Superseded documents left searchable chunks, so ordinary queries check their parent state. Allocator generation advancement after replay reset the recovered counter and could overwrite unrelated records on the next import. MemoryDB now advances before replay, observes recovered IDs and applies supersession during ordered segment loading. WAL-only and checkpoint reopen tests cover unrelated IDs. The damaged disposable profile was excluded from final qualification. These findings do not establish the cause of the independent native incident.

The fresh Linux rerun used a copy of `informations` and restarted both daemons between each row. Only the copy received a temporary marker in WOK-RUST-001. The original source was restored before conversation testing. The same unrelated WOK-GEN-001 hit retained ID 562949953421316 throughout.

| Scan | New generations | Unchanged | Marker hits |
| --- | ---: | ---: | ---: |
| Initial | 47 | 0 | 0 |
| Repeat | 0 | 47 | 0 |
| Changed | 1 | 46 | 1 |
| Restored | 1 | 46 | 0 |
| Reopened | 0 | 47 | 0 |

All five reported 47 documents and 376 chunks. The manifest excludes README and TEMPLATE. Eligible documents retain qualification warnings. Heading-aware chunking kept the 256-token limit and the evaluation fixture observed a maximum of 126. The original 50-question TSV yielded **29/46 Recall@1 (0.630), 33/46 Recall@5 (0.717), MRR 0.665 and 4/4 correct no-results** both in memory and through the live Index. The old evaluator counted any top-five match twice. Only the corrected first-rank statistic differs from the published baseline. These are raw lexical metrics before chat ranking.

## Conversation qualification

All turns were sent through the Wayland application and independently through the production Linux transport test. The live test checked each returned excerpt line against its eligible Markdown source. PASS here means the stated behavior was observed. The IPC and architecture results illustrate the limits of single-excerpt answers.

| Turn | Result | Observation |
| --- | --- | --- |
| hi, Good morning | PASS | Both receive the local greeting |
| What is Rust memory safety? and Rust memory safety | PASS | WOK-RUST-001, ownership and borrowing, 650 bytes each |
| What is SunlightOS? | PASS | WOK-SUN-001, platform overview, 837 bytes |
| How does SunlightOS IPC use capabilities? | PARTIAL | WOK-SUN-001 mentions IPC transport and enforcement, with no detailed IPC sequence |
| What is Wise Owl architecture? | PARTIAL | WOK-OWL-006 covers the client boundary and limits, with incomplete service coverage |
| Compare Wise Owl memory layers and document ingestion | PASS | WOK-OWL-001 and WOK-OWL-002, 1,640 bytes |
| Can you say more about that? | PASS | Different WOK-OWL-001 practical example, 215 bytes |
| quasar chromodynamics | PASS | No relevant qualified source, optional copy-only draft |
| Compare SunlightOS IPC and networking services using multiple sources | PASS | WOK-SUN-005 and WOK-SUN-001, 1,637 bytes, two Markdown headings |

The separate CognitivePipeline greeting provider is local-bounded. FutureOnlineProvider is unavailable. ConsoleUi uses GroundedChat directly. No operational generative model, embedding provider, adaptive model selector or OWL-ROUTER implementation on this path was found. The latest grounded reference supports a small explicit follow-up vocabulary. Context is volatile and may be evicted. New Chat resets the visible thread. Sidebar history is confined to the current session. No streaming, reasoning loop, tool use or remote submission occurred.

## Transport, lifecycle and graphics

The Linux UDS fixture used the actual client, header and response codec with synthetic grounded text, a Persian and emoji Rust fence, and source metadata. Thirty trials per size compared exact bytes, identity and references. All sizes through 65,536 bytes passed. At 65,537 the constructor returned typed rejection 413. Early EOF, mismatched header ID, mismatched body ID and a u32::MAX advertised length were rejected. The largest encoded body is 65,814 bytes. Linux needs no native shared-memory fetch. The longest actual chat body was 1,640 bytes. Full-window rendering at 64 KiB remains unqualified.

Brain loss preserved the draft and explicit retry succeeded on the same UI after restart. Index loss produced a retrieval failure and the next request worked after Index returned. Two concurrent conversations reused a request ID and retained distinct subjects. Closing while the isolated Index was paused terminated the UI within the 127 ms observation interval. Brain observed a broken pipe after Index resumed. Cancellation does not interrupt already running blocking work. Twelve Ctrl+Q cycles exited with surface and buffer destruction. The launcher exited 0 after Ctrl+Q, with all four services stopped and the private socket directory removed.

Genuine Sway captures show [greetings and Rust](OWL-HOST-01/rust.png), [light appearance and activity](OWL-HOST-01/sunlight.png), [knowledge comparison](OWL-HOST-01/knowledge.png), [follow-up](OWL-HOST-01/follow-up.png), [collapsed navigation and sources](OWL-HOST-01/sources.png), [unsupported query](OWL-HOST-01/no-source.png), [offline retry](OWL-HOST-01/offline.png), [recovery](OWL-HOST-01/recovered.png), [800×540 resize](OWL-HOST-01/compact.png) and [mixed-script draft](OWL-HOST-01/mixed.png).

The shared Wayland runner now dispatches desktop shortcuts and preserves Shift+Enter. Linux reuses Clipman's Inter and Noto Naskh Arabic faces through Sunlight's shaping cache. Mixed text and line breaks survived Ctrl+A/C and clipboard readback. Ctrl+V and assistant Copy worked. Text clipboard actions use wl-copy and wl-paste with a 64 KiB limit and a synchronous two-second helper timeout. Fenced copy has widget test coverage. Mixed-direction caret placement, selection across directional runs, IME, fractional scaling and actual desktop icon lookup need further qualification. Sway accepted compositor resizing. The protocol trace showed serial-based move, maximize and minimize requests without geometry changes. Restore could not be exercised. No synthetic minimize or maximize emulation was added.

## Measurements

Intel Core i7-1260P, x86-64 kernel 7.2.4-1-cachyos, glibc 2.44, Sway 1.12 with headless wlroots 0.20.3 and Pixman at 1120×760, optimized Cargo dev profile with debug info. The compositor ran under a temporary XDG_RUNTIME_DIR, with virtual input and grim for captures. Results are single-machine observations. The VM was left running and no cores were reserved.

First import readiness was 58.82 ms for MemoryDB, 57.90 for Memory, 463.25 for Index and 55.68 for Brain. A final warm check measured 53.81, 55.98, 58.69 and 57.14 ms respectively. Times include control-client startup and a 50 ms readiness sampling interval. These are sequential upper observations.

| Operation | n | Median ms | p95 ms |
| --- | ---: | ---: | ---: |
| Wayland first registry request to first populated surface commit | 12 | 5.923 | 8.753 |
| Raw Index top five, 50 distinct questions | 50 | 4.439 | 6.835 |
| Brain greeting, fresh socket | 100 | 0.122 | 0.249 |
| Brain Rust question, fresh socket | 100 | 3.105 | 3.803 |
| Synthetic 64 KiB encode-prepared UDS round trip | 30 | 0.070 | 0.097 |
| Greeting Enter to second surface commit | 20 | 18.798 | 21.455 |
| Wheel event to next surface commit | 56 | 6.249 | 8.316 |

The live tests time serialization, I/O and decoding with Instant. Raw Index uses a persistent connection. The Rust benchmark repeats one query and is independent of the diverse retrieval suite. The fixture pre-encodes replies and uses two futures in one process. Rust tests use the upper middle sample and nearest-rank p95. Wayland timings use client protocol debug timestamps, midpoint medians and nearest-rank p95. They exclude process setup before registry access and physical scanout. Wheel timings pair the last axis event before each commit, with 61 events and 56 measured commits. Boundary events may coalesce or require no repaint.

| Process | RSS KiB | Private KiB | Open descriptors |
| --- | ---: | ---: | ---: |
| MemoryDB | 12044 | 9416 | 12 |
| Memory | 3836 | 1208 | 10 |
| Index | 4644 | 2004 | 11 |
| Brain | 5152 | 2568 | 11 |
| Console | 8976 | 5908 | 12 |

A separate warm run kept the window open through 214 real transport turns. Linux smaps_rollup Private_Clean plus Private_Dirty was 20,592 KiB before, 21,104 KiB two seconds after and 21,104 KiB after another 30 seconds. Daemons alone settled at 15,196 KiB. Descriptor counts stayed fixed. All five returned to three threads each. Over the idle 30 seconds no process accumulated a user or system tick at 100 Hz. This is a measurement resolution limit. RSS includes shared mappings and these figures are specific to Linux accounting.

## Tests and next work

Host tests passed for Brain library (202), MemoryDB library (87), owl_chat (8), knowledge_evaluation (2), and console (20). The launcher separately ran the two live tests. Use `cargo test --target x86_64-unknown-linux-gnu -p wiseowl-console -- --nocapture` for the synthetic timings. Native compile-only checks passed with the repository toolchain and existing warnings.

```sh
for crate in wiseowl-memory wiseowl-memorydb wiseowl-index wiseowl-brain; do
    cargo check --target x86_64-unknown-none -p "$crate" --no-default-features --features sunlightos
done
cargo check --target x86_64-unknown-none -p wiseowl-console
```

Prioritize stock Arch desktop verification, bidirectional editing, maximum-size presentation, per-service capabilities and stronger ranking evaluation. Keep complete-response delivery as the regression boundary for OWL-STREAM-01. Qualify actual provider selection separately before reasoning or tool integration. D-Bus and SunBus remain future adapters. Native runtime qualification remains deferred to the independent incident process. See [machine-readable results](OWL-HOST-01-results.json).
