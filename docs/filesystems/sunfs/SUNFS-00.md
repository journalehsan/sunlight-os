# SUNFS-00 — architecture audit and design charter

**Status: research and documentation milestone; complete as design input only.** All binary layouts and policy proposals in this document set are **DRAFT**. No format has been approved or qualified. SUNFS-00 makes no code, mount, installer, boot, storage-image, DevVM, or deployment change and does not authorize SUNFS-01. Audit date: 2026-12-29.

## Executive decision

SunFS should be a Ring 3 filesystem engine behind the existing authoritative VFS and storage publication boundaries. Reuse the experimental `sunlight-sunfs` codec, checkpoint recovery, namespace, and cleaner work as research material; retain the immutable checkpoint/segment-log direction, but redesign fixed capacity and recovery details before freezing a format. A small single-writer copy-on-write transaction model with redundant checkpoints is the recommended starting point. Keep FAT32 and exFAT available for interoperability and boot needs. Do not select SunFS for root, Home, Applications, or State until each volume role has its own migration, rollback, and native qualification gates.

## Existing work audit

| Area | Classification | Finding and disposition |
|---|---|---|
| `sunlight-sunfs` codec, geometry, bootstrap and `no_std` engine | Reusable, experimental | Explicit byte codecs and bounded geometry, transaction, recovery, namespace, handle, and cleaner modules exist. Reuse concepts and tests after a fresh audit; hosted qualification is not native integration or durability proof. |
| `sunlight-sunfs-lab`, `sunlight-sunfs-check` | Reusable, experimental | Volatile/durable image simulation, deterministic transaction/fault scenarios, formatter and separate checker are useful foundations. Preserve independent checker logic; strengthen malformed-image and partial-write models before trusting conclusions. |
| SFS-1 through SFS-4 milestone documents and ADRs | Reusable as history | They record a checkpointed segment log, identity/lifetime reasoning, and bounds. Treat proposed fields and acceptance claims as historical inputs, not a current normative specification. |
| SFS-5A/5B block, DMA, fencing, callback, drain and allocator-reuse work | Experimental | Addresses kernel transport/lifetime prerequisites and records native QEMU fault evidence. It is not a SunFS mount or production VFS adapter. Preserve safety findings and quarantine rules; do not claim native filesystem integration. |
| `sunfs-on-disk-format-v0.2.md` | Requires redesign | Explicitly a review proposal. Fixed tables, small node ceiling, full table rewrites, 4 KiB assumptions, and CRC64/error semantics constrain scale and do not define qualified media durability. Keep byte-codec discipline, explicit version/features, checked bounds, redundant roots, and checksummed metadata as candidate principles. |
| `sunfs-architecture-v0.2.md` and checkpointed segment-log ADR | Reusable direction; details require redesign | Immutable reachable records and checkpoint publication fit recovery and snapshots. Segment cleaning and fallback retention add complexity; prove resource budgets and scalable indexing before retaining all details. |
| Older `docs/sunfs/README.md` and pre-SFS prototypes | Obsolete where they assert current readiness | Use only to understand history; newer SFS evidence and source take precedence. Old “complete” labels do not imply present native support. |
| Native SunFS VFS backend, formatter/recovery UX, production migration | Missing | No normal syscall-to-SunFS production path, qualified native mount, or migration/rollback toolchain exists. |
| exFAT implementation | Missing in this checkout | Current tracked source contains FAT32 and no exFAT crate/implementation. Concurrent SUNLIGHT-EXFAT-01 work is outside this audit's edits; this is a HEAD snapshot only. |
| SunFS workload benchmarks | Missing as production evidence | Existing lab examples and experiments can inform microbenchmarks, but no representative native workload baseline establishes performance or resource qualification. |

Git history contains the SunFS core/lab addition (`24aa8186b`), namespace and cleaner work (`22a5947f5`), and native block durability/fencing work (`6c45a5813`, `dfcd5b7c2`). SFS-5 follow-up documents continue through SFS-5B.6. These changes show a long-running prototype, not an adopted filesystem. Extensive audit artifacts remain evidence and should not be rewritten by this design milestone.

## Current architecture and ownership

```mermaid
flowchart LR
  A[Ring 3 apps and services] --> B[Kernel syscall and descriptor rights]
  B --> C[Authoritative VFS namespace and authorization]
  C --> D[Published backend and retained object]
  D --> E[SunFS Ring 3 engine]
  E --> F[Generic block requests and durability interface]
  F --> G[Kernel transport, partition bounds, lease and DMA lifecycle]
  G --> H[Device]
  I[SM and authorized installer] --> J[Protected publication and system generation]
  J --> C
```

The current VFS is `sunlight-fs`'s `Vfs`/`FsNode` backend dispatch. FAT32 is implemented by `sunlight-fat` and adapted through `FatFs`; RAMFS and tmpfs are other owners. The separately running VFS service has its own namespace and is not automatically the authoritative native syscall backend. Do not add a second resolver, descriptor authority, or privileged filesystem service to make SunFS work.

`sunlight-block::BlockDevice` uses 512-byte sectors and has geometry, write, flush, uncertainty, and availability hooks. Partition adapters bound address ranges; caches and transports own their state. A successful flush means only the provider's documented barrier scope. It does not prove atomic writes, power-loss persistence, or physical-device behavior. Lease admission, publication, quiescence, uncertain-write quarantine, late-completion fencing, and DMA retirement are lifecycle contracts to preserve.

Ring 3 owns filesystem parsing, allocation, namespace, metadata, transactions, recovery policy, and future offline tools. Ring 0 remains responsible for syscall/IPC routing, caller identity and capability enforcement, descriptor and mapping mechanisms, block transport, partition bounds, protected-path admission, device grants, and lifecycle/security enforcement. SM and the authorized installer retain privileged system publication. Filesystem uid/mode metadata never grants runtime capability or system-path authority.

Persistent Home, State, and Applications have independent data lifecycles. System generation replacement and boot selection follow the servicing/update roadmap. An application rollback does not restore user data. `/boot` and the ESP remain compatible with bootloader requirements; root migration is a later independent gate. Executable loading and mmap continue through VFS-authorized objects and kernel-validated mappings; SunFS must not create a raw executable or page-table bypass.

## Key design choices and open decisions

Recommended: immutable metadata/data records plus redundant checkpoint roots, serialized writers, and copy-on-write updates. This reduces in-place metadata hazards and gives snapshots a path. Before SUNFS-01, redesign scalable metadata indexes, allocation maps, cleaner reserve, recovery selection, and checkpoint retention. Keep a simple baseline first: no deduplication, compression, online resize, distributed writes, or custom cryptography. ACL wire representation, case-folding policy, maximum volume/file size, block/record granularity, checksum algorithm, and data-checksum default remain open.

See [architecture](ARCHITECTURE.md), [on-disk format](ON-DISK-FORMAT.md), [transactions](TRANSACTIONS.md), [security](SECURITY.md), [recovery](RECOVERY.md), and [roadmap](ROADMAP.md). The older v0.2 documents remain historical research; this set is the SUNFS-00 synthesis and needs review before implementation.

## Decision record

| ID | Decision | Status |
|---|---|---|
| D-00-1 | Filesystem logic stays in Ring 3; kernel provides mechanisms and enforcement only. | Settled architecture constraint; implementation interface is incomplete. |
| D-00-2 | Reuse one authoritative VFS and existing device lease/publication path. | Settled constraint. |
| D-00-3 | Preserve FAT32 and exFAT interoperability; migrate by volume role. | Settled adoption policy. |
| D-00-4 | Prefer a checkpointed copy-on-write design for the first native format. | Recommendation; requires review and qualification. |
| D-00-5 | Treat all proposed disk structures as DRAFT and versioned. | Settled for SUNFS-00. |
| D-00-6 | No SUNFS-01 implementation begins as part of SUNFS-00. | Settled scope boundary. |

## Cross-project coordination

The working tree contains concurrent changes in `sunlight-tls/src/main.rs` and `sunlight-utils/src/sunpkg/repository/tests.rs` at audit time. They are outside this documentation scope and are preserved. SUNLIGHT-EXFAT-01 was not modified. This document set does not claim to reconcile or close either concurrent milestone.
