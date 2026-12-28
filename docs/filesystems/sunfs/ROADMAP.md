# SunFS development and adoption roadmap

**SUNFS-00 complete as documentation only.** SUNFS-01 is not started or authorized by this document. Every gate below is future work. Hosted, QEMU, native-device and production claims remain separate.

## Milestones

| Milestone | Scope, prerequisites and deliverables | Acceptance and failure/recovery gates | Budgets and non-goals |
|---|---|---|---|
| **SUNFS-01 — On-disk format and read-only foundations** | Review this DRAFT; decide geometry/version/checksum/index fundamentals. Implement codec, golden vectors, disposable-image formatter, read-only inspector and independent checker. No mutation engine. | Reject malformed versions, flags, lengths, overflow, bad references, cycles and corrupt roots. Interrupt format at every durable boundary; incomplete image is never writable. Hosted byte fixtures and fault images; no native mount claim. | Bounded parser/allocation; validate proposed <=1 MiB mount base budget. No VFS integration, writes, snapshots or real-device formatting. |
| **SUNFS-02 — Allocation and basic persistent file operations** | Depends on SUNFS-01 frozen codec. Add allocator, objects, extents, directory create/lookup, read/write/truncate and basic persistent operation API. | Hosted format→mount→create→write→sync→crash→remount→verify; no duplicate allocation, stale-tail exposure or mixed namespace. Inject ENOSPC/allocation failures before mutation. Native only on disposable image after transport gate. | Bound dirty memory and transaction size. No ACLs, symlinks, snapshots, root adoption or background service. |
| **SUNFS-03 — Transaction engine and crash recovery** | Depends on SUNFS-02. Add commit protocol, redundant checkpoint selection, recovery and explicit durability/error semantics. | Enumerate write/flush/torn-write/power-loss cuts; acknowledged durable operations survive; interrupted changes yield old or complete new state. Hosted deterministic fault engine, then QEMU disposable volume. Failed flush latches uncertainty. | Recovery target <=10 s for tested 1 TiB image. No unqualified physical durability or repair writes. |
| **SUNFS-04 — Ownership, permissions and extended metadata** | Depends on transactions and generic VFS metadata/object-relative contracts. Add stored identity/mode/times, bounded xattrs and agreed ACL model if needed. | Multi-user denial, retained handles, rename/unlink, mmap/exec metadata provenance; capability and protected-path checks remain VFS/kernel-owned. Hosted security cases plus native syscall and permission tests. | Fixed xattr/ACL memory and record limits. No new authorization subsystem or persistent capability tokens. |
| **SUNFS-05 — Integrity checks and recovery tools** | Depends on stable format and recovery. Complete `fsck.sunfs`, `sunfs-inspect`, `sunfs-debug`, `sunfs-recover`, and non-destructive workflows. | Fuzz/malformed corpus, independent graph checks, read-only hash unchanged, copy-first repair plan, fault and corrupted-fallback tests. Hosted and QEMU image recovery; report exact state. | Tool memory bounded by traversal/cache limits. No silent repair or automatic format. |
| **SUNFS-06 — Snapshots, cloning and rollback** | Depends on COW root and allocation proof. Add read-only snapshots, efficient clones, retention and GC. Integrate system-generation roots with the update owner. | Crash-safe snapshot create/delete, pinned-block accounting, ENOSPC under retention, rollback to exact prior generation, Home/State/Applications preservation separately verified. Hosted plus QEMU power-cut tests. | Snapshot metadata/retained space accounted; no user-data rollback implication and no distributed writable clones. |
| **SUNFS-07 — Performance and long-duration qualification** | Depends on correctness and tools. Add representative desktop/server/kiosk workloads, telemetry, soak and device matrix. | Compare raw device and FAT baselines; p50/p95/p99, throughput, write amplification, RAM, CPU and recovery time; sustained churn, near-full, restart and fault runs without leaks or ownership errors. Hosted and native QEMU, then explicit hardware. | Architecture targets in ARCHITECTURE.md; no feature work justified by unmeasured microbenchmarks. |
| **SUNFS-08 — Experimental deployment and gradual migration** | Depends on qualified backend, generic VFS contracts, updater/installer and reverse migration. Start hosted images, then disposable VM volumes, then non-critical persistent volumes. | Repeatable install, data comparison, old-format preservation, rollback after interrupted migration/update, support diagnostics, explicit per-role gate. Native report records source/build/payload hashes. | No immediate FAT/exFAT removal. Root only after independent boot/recovery, installation and production qualification. |

Each milestone specifies hosted and native tests where applicable, failure and recovery cases, RAM/CPU/latency/storage budgets, explicit non-goals, and PASS/PARTIAL/BLOCKED/NOT_RUN evidence. Test source and installed payload hashes must match for claims about a running installation.

## Adoption sequence

1. Hosted disposable disk images and independent checker.
2. Disposable VM data-only volumes, with process power cuts and captured image hashes.
3. Non-critical persistent storage with copy/restore tooling.
4. Experimental Home and Applications volumes as separate opt-in trials; preserve independent user data and bundle lifecycle.
5. Qualified system storage and generation activation only after updater, boot-health, recovery, signing and preservation contracts pass.
6. Root filesystem only after an installer can migrate and roll back a real installation without destroying the prior bootable generation.

Migration and rollback tooling is mandatory before production adoption. FAT32 and exFAT remain supported interoperability filesystems throughout and after migration. ESP/bootloader compatibility is separately qualified.

## Update integration

SunFS snapshots may eventually supply immutable system-generation roots, but the system updater owns signed candidate validation, staging, health confirmation and activation policy. Boot selection uses the existing authorized boot/system owner. The filesystem supplies atomic roots and durability only after qualified barriers. A failed health check selects the previous validated generation and preserves Home, State and Applications according to their own lifecycle. Snapshot retention must never silently consume recovery reserve. Deleting a snapshot requires the updater to release its reference and SunFS to prove no other root, open handle, mapping, or in-flight request pins its blocks.

## Mercury roadmap dependency

Mercury's installation identity, preferences and learned procedures belong to persistent State and must survive base knowledge refreshes and system generation rollback. WiseOwl consumes the normal VFS and should not access SunFS internals. SUNFS-08 is a possible storage provider only after State-specific migration and rollback are proven; Mercury does not depend on SunFS being the root filesystem.
