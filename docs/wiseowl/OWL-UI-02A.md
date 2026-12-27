# OWL-UI-02A

## Pre-change audit

OWL-KNOWLEDGE-02 loaded the repository Markdown and qualification manifest
into an in-memory host MemoryDB via the Index service API. Its native check
compiled the daemon. The installed release packages native executables and
boot resources, with no packaging step for that corpus. Native Index restores
its operational manifests from `/state/wiseowl-indexd/state.bin`, registers a
default root under `/state/wiseowl-indexd/documents`, and scans that root on
request. The qualified scan entry point has no native caller. MemoryDB with
its independent `/state/wiseowl-memorydb` store cannot restore records from a
host in-memory test. The missing provisioning step precedes parsing, chunking,
and persistence. Native verification is still required to establish their
behavior at corpus scale.

The native Console worker submits a bounded request to Brain. Brain attests
the active desktop session and dispatches to GroundedChat, whose
NativeIndexRetriever queries `wiseowl.index.v1` for lexical evidence. The
first 512-byte cutoff is in the Console response constructors in
`wiseowl-brain/src/protocol.rs`. They copy whole characters into a
`heapless::String<512>` and discard the remaining content. The response encoder
also uses a fixed 768-byte vector and ignores failed writes. A separate limit
is the 4 KiB caller-owned reply mapping. The UI decodes the wire message before
passing it to the transcript renderer. GroundedChat has its own evidence
selection and extractive construction limits.

Ordinary IPC registers carry small control messages. The existing Sunlight
SHM API supports size-checked multi-page mappings. It can reuse the short
reply page and allocate large regions only when needed. A second call for a
complete large response requires a bounded, expiring handoff bound to the
original caller. Pagination would add transfers and reassembly. FastLane
production admission remains disabled in the documented security status.

The installed development VM began stopped at generation 52.

The native MemoryDB GetRecord adapter has a second independent retrieval
failure. It reconstructs a metadata-free record and reads payload length from
word 4 even though register IPC carries words 0 through 3. Consequently it
discards source IDs, headings, token frequencies and document IDs that
GroundedChat requires, even if the native database contains the corpus.
The detailed Index reply also advertised the pre-fit hit count when the
single-page response filled. These defects need fixing alongside provisioning.

Generation 53 reached native provisioning and failed to create the Index
state temporary file. The ordinary VFS transport identifies MemoryDB for
writes to its trusted state subtree. Index had no equivalent attested
identity or VFS state authorization, and its startup ignored directory
creation errors. This is a separate persistence blocker from the absence
of a shipped corpus.

## Implementation

- Release builds compile Index from the current sources and compile the
  manifest-approved Markdown into its daemon. The development staging cache
  includes the knowledge Markdown and the qualification manifest. The
  embedded service uses the existing qualified scan and a dedicated logical
  root. It compares restored manifests to the shipped source digests and skips
  parsing and import when they match. The existing per-source import keys and
  replacement transaction remain authoritative. Ordinary root scans skip
  the packaged root.
- Index saves its operational state before releasing the prepared-import
  marker. VFS authorizes the embedded Index daemon for its own trusted
  subtree. MemoryDB uses its existing WAL and segments. The native WAL writer
  appends records directly and surfaces write failures.
- MemoryDB exposes a bounded caller-owned record read using its existing
  record encoder. Index sends complete ranked chunks and provenance to Brain
  through caller-owned shared memory. GroundedChat still selects one usable
  hit per answer and can choose another hit for a supported follow-up.
- Console response wire version 2 uses 32-bit UTF-8 byte lengths. The complete
  answer can contain 65,536 text bytes and the largest encoded grounded frame
  is 65,814 bytes before its outer header. Oversize replies carry a recoverable
  413 result. The response tag specifies the outcome and grounded source
  fields. The desktop continues to present completed content asynchronously.
- Replies that fit return through the original 4 KiB page. Larger replies use
  a single-use offer with a request ID, response ID, and length. Brain holds
  at most four offers, one per caller, with a two-second expiry. The Console
  allocates the sized mapping on receipt of an offer. Brain re-attests the
  caller and session for fetch and drops its mapping before replying. Console
  validates the complete frame and releases its mapping before rendering.
  A new request replaces an unclaimed offer from the same caller.

## OWL-STREAM-01

Preserve the complete-response contract for existing clients. A future
incremental contract can carry the same request and response identities,
an explicit format, cumulative byte bounds, and a terminal outcome. Qualify
real provider output and flow control with native lifecycle tests before
enabling incremental delivery.

Generation 54 created `state.bin` and the first prepared import on SUNSTATE,
confirming the VFS authorization. Index then panicked before the first
MemoryDB WAL file appeared. Its original panic handler logged no location
and left the endpoint alive. The follow-up build reports panic details and
exits so the service supervisor can restart it. The scan now sorts borrowed
listing entries to avoid copying the entire imported corpus a third time.

Generation 55 identified allocation failure in the 1 MiB Index heap. Release
and debug service builds now use the existing demand-mapped allocator, capped
at 8 MiB for Index and MemoryDB. The allocator starts with a 256 KiB extent.
Generation 56 finished processing the listing without the allocation panic,
but still committed no documents. The WAL path remained empty. This exposed
a separate native transaction failure that the old generic error responses
had concealed.

Generation 57 localized the transaction rejection to the first MemoryDB WAL
open during BeginTransaction. VFS rejects a file continuation while a service
holds an ordinary IPC reply target. Identity startup succeeds because it does
its file I/O before serving requests. MemoryDB now uses the existing deferred
reply API for durable operations. Index uses the same API because a request
can reconcile and persist manifests. Both services complete the exact
deferred reply after storage work settles.

## Installed qualification — PARTIAL

Generation 58 was built and installed with the supported development VM
workflow. The staged, installed and running kernel and resource hashes
matched. All four Wise Owl executables were present byte-for-byte in the
staged kernel. The [results ledger](OWL-UI-02A-results.json) records the
installation, build ID and executable hashes.

The native WAL contained **4 committed documents and 32 chunks** from the
qualified corpus. The 59,138-byte file contained 44 frames that passed CRC
validation, including four commit frames. The documents were WOK-GEN-001,
WOK-GEN-002, WOK-GEN-003 and WOK-OS-001. These counts come from read-only
inspection of the native WAL. Native answer retrieval from those records was
blocked. The host rerun accepted all 47 documents and generated 376 chunks,
with Recall@1 and Recall@5 both 0.717, MRR 0.665, and no-result accuracy 1.000.
The native shortfall of 43 documents and 344 chunks reflects the interrupted
import.

The WAL writes succeeded after the IPC reply deferral change. Index then
reported an error creating its state temporary file and KV reported a state
BadFd. VFS refused storage settlement for the protected SUNSTATE lease with
errno 5. ACPI shutdown and the guest Shutdown action both reached this
refusal. The underlying block failure remains undiagnosed. The VM remains
running at generation 58 with its original disks attached. Further deployment
and a persistence reboot are blocked on safe storage recovery.

| Check | Status | Evidence |
| --- | --- | --- |
| Native greeting | PASS | Completed and rendered “hi” on generation 54. |
| Rust memory safety question | BLOCKED | The native request reached Brain. Index was unavailable on generation 54. |
| Rust memory safety keywords | BLOCKED | Generation 58 returned the explicit retrieval-unavailable response. |
| SunlightOS overview, IPC and Wise Owl component | NOT_RUN | The qualified native corpus was incomplete. |
| Grounded follow-up and multiple-source question | NOT_RUN | Host tests cover follow-up with real corpus evidence. GroundedChat currently selects one source per answer. |
| Unrelated native query | NOT_RUN | The host evaluation passed all four no-result cases. |
| Short native response transport | PASS | The Console rendered the greeting and retrieval error returned by Brain. |
| Response size and Unicode fixtures | PARTIAL | The production Console frame decoder passed host byte-for-byte checks at 128, 511, 512, 513, 1,024, 4,096, 16,384 and 65,536 text bytes. The largest encoded frame passed and maximum text plus one byte returned 413. Fixtures included English, Persian, emoji and Markdown code fences. Invalid UTF-8, a short frame and mismatched request and response IDs were rejected. Native large-offer fetch, concurrent fetch and client closure during an active transfer were not exercised. |
| Brain unavailable | PARTIAL | The native supervisor stopped and reaped Brain on generation 55. Live reconnection was not established. |
| Index unavailable | PASS | The Console displayed an explicit retrieval failure. Successful native reconnection with a complete corpus was not established. |
| Repeated Console launches and closes | PASS | The Console was launched and closed repeatedly during native probes. Closure during an active large transfer was not run. |
| Reboot and ordinary update with a complete index | BLOCKED | Multiple installed updates were verified before ingest completion. SUNSTATE settlement prevented a reboot after records were committed. |
| VFS state authorization host test | PASS | The library test rejects the Wise Owl state namespaces on volatile storage and rejects a parent-traversal spelling. |

The only directly observed response timings were the Console’s activity labels.
One greeting on generation 54 showed 20 ms. One Index-unavailable request on
generation 54 showed 5,020 ms, and the explicit failure on generation 58 showed
20 ms. These timings use a different measurement point from the OWL-UI-02
210 ms greeting presentation sample. Native idle CPU, UI and service private
memory, Page Up, peak temporary memory, large-response latency, complete
ingestion time and resource settlement under load were not qualified.
Persistent growth observed on SUNSTATE included the 59,138-byte WAL, an
11,587-byte Index state file and a 441-byte prepared-import file.

[Native greeting](OWL-UI-02A/greeting-generation-54.png) and
[native retrieval failure](OWL-UI-02A/retrieval-unavailable-generation-58.png)
show the actual installed Console responses. The long grounded response and
real-source screenshot remain blocked.
