# SunFS transaction and consistency architecture

**DRAFT recommendation:** serialized copy-on-write metadata with redundant checkpoint publication and bounded append/allocation regions. See [SUNFS-00](SUNFS-00.md) and [format](ON-DISK-FORMAT.md). No durability claim is valid until a backend's write ordering and flush behavior are qualified.

## Alternatives

| Model | Crash consistency | Write amplification / space | Memory / complexity | Snapshots and recovery |
|---|---|---|---|---|
| Write-ahead journal | Good if journal ordering, replay, checkpoint and barriers are correct; data ordering is separate. | Often low metadata amplification; journal and checkpoint space required. | Moderate; replay is bounded but journal wrap and revoke handling are subtle. | Snapshots need extra machinery; recovery replays committed records. |
| Full copy-on-write tree | Old roots remain valid; root publication is atomic only if ordering/barrier contract holds. | Metadata path copying; retained roots consume space. | Higher tree/index and free-space complexity; cache can be bounded. | Natural immutable snapshots and rollback; recovery validates roots and reclaims unreachable records. |
| Hybrid COW data plus journaled metadata | Can combine efficient updates with explicit journal commit, but has two ordering models. | Medium to high; journal plus COW retention and checkpoint costs. | Highest protocol complexity and more cross-product fault cases. | Flexible, but snapshot/journal interaction needs proof. |

Existing checkpointed segment-log work is closer to immutable COW than a traditional redo journal. Retain it as the baseline direction because a valid checkpoint names a complete immutable dependency closure and snapshots can pin roots. Redesign fixed table ceilings and demonstrate bounded cleaning/recovery before accepting segment details. WAL is a credible alternative if measured write amplification or implementation complexity makes COW unsuitable; do not combine both without a workload need.

## Transaction boundary and durability

One namespace mutation is one logical transaction: create, unlink, rename, truncate, metadata update, or a bounded data write. Large writes may split into documented transactions; each successful sync boundary names which bytes are durable. A multi-parent rename is all-or-nothing. A write without `fsync` may be lost after a crash according to the API contract, but must never expose corrupt or cross-linked metadata. A successful `fsync`/directory sync means all prior accepted writes in scope and required metadata are durable under the provider's qualified barrier contract.

Candidate ordering:

1. Reserve all required blocks, memory, COW metadata and recovery reserve before modifying persistent state.
2. Write new data and immutable metadata, then issue a provider barrier.
3. Write the new checkpoint publication record, then issue a provider barrier.
4. Report durable success only after the second barrier succeeds.
5. Retire old checkpoint/allocation ownership only after new publication is durable and no reader, mapping, fallback root or request pins it.

The exact number of barriers may be optimized only after an ordering proof and tests. Device writes may be torn, reordered, lost before flush, or partially completed. A flush may fail after some writes reached media. Failure can leave the previous checkpoint or the complete new checkpoint; uncertain publication is latched and the mounted volume becomes read-only/fail-stop until recovery determines state. Never retry into reused buffers or blocks while an old request might still complete.

## Concurrency and failure behavior

Start with one writer per volume and immutable reader roots. Use short in-memory locks for reservation/publication; do not hold VFS global spinlocks while waiting for disk I/O. Pin mount, object, request, buffers and mapping across asynchronous work; revocation closes admission and waits for completion or fenced retirement. Readers see one committed generation. Concurrent operations are serialized by a documented transaction order, with visibility defined for open-unlink, rename replacement and directory enumeration.

Full volume is an admission failure before any unreserved mutation. Reserve space for at least one bounded maintenance/cleaner transaction; compute it from worst-case live metadata, retained roots and allocation geometry rather than a percentage. If retained snapshots/fallbacks prevent reclamation, return bounded `ENOSPC`, keep data readable, and never delete a required fallback. Memory allocation failure follows the same preflight rule. On metadata corruption, reject the affected root; expose a validated older root read-only if its full closure and generation rules pass. Do not silently repair during mount.

## Recovery invariants

- Every acknowledged durable transaction survives power loss.
- An interrupted transaction yields the previous complete state or a complete committed new state, never a mixed namespace or partial metadata graph.
- No physical block has two live owners in one selected generation.
- All retained checkpoint/snapshot references remain allocated and readable.
- A failed/uncertain flush never becomes success through a timeout or retry.
- Replay or root selection is deterministic and idempotent; corruption does not trigger automatic writes.

See [RECOVERY.md](RECOVERY.md) for the independent checker and fault matrix.
