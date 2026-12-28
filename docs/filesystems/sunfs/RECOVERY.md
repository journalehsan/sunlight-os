# SunFS engineering and recovery

**DRAFT recovery plan.** Prefer read-only validation and preserving the source image. No automatic destructive repair is proposed.

## Future tools

| Tool | Purpose and safety default |
|---|---|
| `mkfs.sunfs` | Create a new explicitly selected image/volume. Require explicit destructive-target identity and confirmation in eventual UX; never auto-discover or format a host device. Verify geometry and flush capability before writing. |
| `fsck.sunfs` | Independent read-only graph and allocation validation by default. A later repair mode must produce a plan, write to a copy first, and preserve the original image and report. |
| `sunfs-inspect` | Read-only superblock, checkpoint, feature, geometry and object summaries; show rejected candidates and reasons. |
| `sunfs-debug` | Decode records, request traces, transaction generations and fault traces without changing the source. |
| `sunfs-snapshot` | List/create/retain/delete snapshots through authorized mounted VFS after SUNFS-06; never raw-edit tables. |
| `sunfs-recover` | Select validated recovery roots or copy recoverable files to a new destination. Default is export/copy, not in-place repair. |

Each tool distinguishes malformed, unsupported, incomplete, degraded, unrecoverable and clean states. Every report includes image hash, UUID, candidate roots, tool/version, exact read/write mode and rejected features. Offline tools use a stable copy or acquire an explicit exclusive lease; never inspect a live writable image concurrently.

## Validation and repair workflow

1. Stop or cleanly detach the volume through its owner; preserve the original.
2. Record device/image identity, byte size, geometry, read-only status and hash of the input image.
3. Run read-only inspect and independent check; keep complete output.
4. If roots are valid, mount read-only or export selected data to a new volume.
5. If repair is proposed, generate a machine-readable plan and apply only to a byte-for-byte copy; verify it with an independent checker and compare extracted user data.
6. Preserve original and repaired images, hashes, tool identity, operator actions and recovery decision. Do not overwrite the only recoverable copy.

## Test strategy

- Golden byte vectors for every structure and checksum implementation.
- Fuzz parsers, graph traversal, directory records, extents, allocation maps, checkpoint selection and repair-plan input with bounded resource oracles.
- Malformed images with recomputed checksums to prove structural validation is independent from checksum rejection.
- Property-based operation sequences for allocation uniqueness, namespace consistency, rename atomicity, sparse/truncate behavior and snapshot roots.
- Deterministic fault injection at every write, completion, persistence, flush, checkpoint, retirement and reuse boundary, including partial/torn writes and late completions.
- Enumerated power-loss schedules for small queues and deterministic seeded longer runs. Preserve seeds, operation traces, image hashes and minimized failures; never overwrite failing evidence with a later pass.
- Hosted volatile-cache images first; then QEMU disposable volumes with actual process power cuts; then supported hardware/storage matrices. These are separate evidence classes.
- Controlled physical power-loss qualification only on dedicated disposable hardware with instrumentation and recovery media. Do not infer it from host fsync or QEMU behavior.

The oracle includes acknowledged durable epochs only. After each crash, every acknowledged operation must exist; unacknowledged work may be old or new only where the API contract permits, and namespace state must remain consistent. Check that read-only checking did not modify any byte. A failed flush may have partially persisted writes and must not be modeled as an atomic no-op.
