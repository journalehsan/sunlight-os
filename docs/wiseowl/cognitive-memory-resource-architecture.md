# Wise Owl cognitive memory resource architecture

The cognitive working set is governed by admitted goals and the evidence they
need. Persistent knowledge capacity is governed by MemoryDB and Index. A
bounded Thinking request can use a small active evidence set even when
MemoryDB's resident catalog grows. Measuring Brain alone cannot establish
that the stack scales.

| Resource | Current owner on Linux | Lifetime and accounting |
| --- | --- | --- |
| Request text, IPC encoding and response | Brain, Console client, Unix socket transport | The Console request accepts 4,000 UTF-8 bytes and the response supports 64 KiB of text. Framing, citations, explanation, queued decode and presentation add memory beyond those byte counts. Brain admits four conversation computations simultaneously and caps connection tasks at 32. |
| STM working values and evidence | Brain's request-local Thinking and existing ContextManager policy, plus the independent Memory service | Typed values, proof nodes and selected evidence are bounded and temporary. Request leases protect required dependencies and finish releases request items and pins. Context byte counters count charged items and provide evidence about policy. Linux PSS includes the process heap, thread stacks, mapped libraries and other costs. |
| Conversation MTM | Brain ChatSession and existing MTM adapter | Brain keeps the latest qualified reference, synthesis focus and latest computation per tracked conversation. The host map caps sessions at 128 and ordinary chat has no transcript store. SQLite supports small explicit MTM entries. Its connection and pages are process memory and its file is persistent storage. |
| Durable personal memory and knowledge | MemoryDB using FsStore, WAL and immutable segments | Authorized remember, correct and forget commit independently of chat history. MemoryDB owns record payloads, recovery staging, primary/source/token/relationship indexes and durable provenance. Kernel file cache can outlive a service and is accounted separately. |
| Source eligibility and search | Index | Index keeps the qualified source manifest and operational state, validates the requested revisions with MemoryDB and returns a bounded set of hits or evidence chunks. Qualified startup currently reads source files before the listener opens. Index materializes eligible source bytes during provisioning. |
| Procedure data | Brain's reviewed registry and the optional local persistent procedure directory | Built-in procedures are bounded. Learned candidates use their existing review and activation rules. A registry load and candidate write can temporarily open a separate FsStore inside Brain. |
| Console transcript and presentation | Linux Wayland client | The Console uses a session-local 128-message history. The transcript adds wrapped Markdown rows and drawing resources, evicts old rows with their messages and paints the visible range. The measured Console process includes both transcript bytes and graphics allocations. |
| KV and shared infrastructure | Host adapter, existing Sunlight KV contracts and the Wayland compositor | Linux qualification uses in-process context and SQLite MTM. No separate Linux KV daemon is required. Native Sunlight KV compile compatibility and cross-service runtime integration are separate gates. The compositor and any helpers are outside the headless and graphical Wise Owl cgroups. |

The default ContextManager contract admits 128 items and charges up to 256 KiB
per manager, including up to 96 KiB of working state and 128 KiB of hot state.
The recent window admits 16 items and 32 KiB. These are policy ceilings.
Working and cached items carry scope, sensitivity, size and provenance.
Dependency references and request pin leases protect essential premises.
Hot references expire and are invalidated with their associated source
revision or personal-memory scope. Index returns at most eight chunks from
the qualified evidence operation. A validated cache reference can avoid a
lookup, and returning a verified conclusion still requires current evidence.

## Storage ownership and the resident catalog

MemoryDB serves live queries from its in-memory record map and token indexes.
These structures still grow with the number of admitted records. Query-time
evidence limits do not bound the lifetime of those structures. The sealed
segment experiment kept the last validated segment header and path in RAM and
loaded immutable segment records for maintenance. That design removes one
duplicate decoded copy and preserves the disk format. Verification checks the
stored segment when requested. Rebuild and compaction pay a bounded read and
decode cost for visited segments. WAL replay, posting lists and the current
record map remain the largest structural opportunities for a larger corpus.

The host qualified loader checks the 64-file scan quota before scanning. The
ordinary Index also has per-scan byte and record quotas, an operational-state
limit and a 4,096-manifest ceiling. MemoryDB defaults cap records at 4,096
and recovery bytes at 8 MiB. A multi-batch importer alone would still leave
these catalog and recovery ceilings. Future scaling requires a measured
incremental ingestion design and a way to page catalog payloads and postings
from durable storage. Preserve revision checks, atomic document/chunk
publication, forgotten-memory guards and the existing user-space owners
through that work.

## Measurement boundaries

Use combined PSS to evaluate the provisional headless targets. Report USS and
per-process RSS separately. Private clean plus private dirty and private
hugetlb where exposed estimate the resident private pages. Linux PSS shares
mapped pages in proportion to sharers, and file-backed PSS can be reclaimable.
The service-only cgroup separately charges file cache and kernel memory and
reports its kernel high-water mark. Warm shared files may already be charged
to another cgroup. Neither PSS nor the cgroup's charge is a live allocator
census, and allocator retention can keep anonymous pages resident after
request objects are dropped. Virtual address space, current allocation,
database bytes on disk and explicit STM bytes are distinct accounting units.

Current execution observability comes from the existing Guidance and Thinking
trace events, the Console's Activity details, and Memory/MemoryDB diagnostics.
Use them to correlate routes, evidence limits and request cleanup with process
samples. The qualification harness writes only isolated workload evidence and
does not extend production retention of user content.

[Three-tier cognitive memory](three-tier-cognitive-memory.md) · [Qualification](OWL-CONTEXT-02.md)
