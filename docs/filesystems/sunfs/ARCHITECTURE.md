# SunFS architecture (SUNFS-00 proposal)

**Status: DRAFT architecture.** See [SUNFS-00](SUNFS-00.md) for audit evidence and status vocabulary. This document defines a proposed Ring 3 filesystem engine and its system boundaries, not an implementation contract.

## Data path and owners

```mermaid
sequenceDiagram
  participant App as Ring 3 client
  participant K as Kernel syscall, fd and capability enforcement
  participant V as Authoritative VFS backend owner
  participant S as SunFS engine (Ring 3)
  participant B as Block lease and transport mechanism
  participant D as Device
  App->>K: authorized file request
  K->>V: caller identity, rights and retained descriptor
  V->>S: object-relative operation
  S->>B: bounded read, write or flush request
  B->>D: partition-relative sectors
  D-->>S: completion or explicit uncertainty
  S-->>V: result and metadata
  V-->>K: authorized result
  K-->>App: syscall completion
```

SunFS receives a bounded volume view, not a raw physical device. It validates its own superblocks and disk references. The block provider owns sector geometry, partition translation, cache behavior, request fencing, device lifetime and flush semantics. The VFS owns pathname traversal, mount selection, descriptor rights, credentials, namespace policy, retained handles, and backend calls. Ring 0 continues to enforce caller identity, protected-path rules, capability grants, mapping rights, syscall dispatch and device admission.

Filesystem policy and storage policy stay separate. SM and the authorized installer publish protected system changes through existing grants and transaction paths. SunFS cannot decide that stored metadata allows replacement of `/boot`, a system binary, another user's Home, or an Applications bundle. `sunfs-recover` is an offline operator tool and must not acquire a privileged live-mount bypass.

## Object identity and backend contract

Use a volume UUID plus persistent object number and incarnation as internal identity. The VFS mount incarnation and local handle generation remain runtime authority. IDs are not capabilities. Open, duplicated, mapped, and in-flight references pin the object and mount through completion. Rename changes a directory binding without changing identity. Unlink removes the binding while an open object remains usable until last close and mapping release. Do not truncate wider on-disk identity into the current VFS metadata representation; add a versioned generic metadata interface if needed.

Required generic interface gaps to resolve before native integration:

| Gap | Needed contract | Why it is generic |
|---|---|---|
| Backend ownership | Published Ring 3 backend endpoint with mount incarnation and exclusive volume lease. | Any disk filesystem needs single-owner mount and revocation. |
| Object metadata | Full-width stable identity, stored-versus-synthesized provenance, explicit unsupported/unavailable fields. | Consumers must not confuse absent metadata with zero. |
| Object-relative operations | Retained directory handles, lookup-at/create-at, and mutation under a backend transaction. | Avoid path races and support directory capabilities. |
| Async I/O lifetime | Pin object, request, buffer, mapping and mount until completion, cancellation, or fenced retirement. | Needed by block-backed services generally. |
| Durability | Ordered write completion, durable flush scope, uncertain outcome, and sync error propagation. | Needed by persistent backends and the updater. |
| Directory iteration | Stable snapshot/cookie generation and invalidation rules. | Prevent stale iteration positions across mutation. |
| Memory mapping | Readable object identity, page acquisition, writeback, and truncate invalidation. | Required for mmap and executable lifecycle without kernel filesystem parsing. |

These are identified gaps, not authorization to implement them in SUNFS-00. Extend existing generic VFS/storage contracts instead of introducing a SunFS-only kernel interface.

## Metadata and namespace model

Use inode-like stable objects, variable-length extents, and indexed directories. Directory entries bind normalized names to object IDs and incarnations. Parent relationships and directory link semantics must be checked by the engine and independent checker. No hardlinks or symlinks are required for the initial read-only foundation; both require explicit VFS and libc support before enablement. Sparse holes read as zero, and truncate must prevent stale tail bytes from reappearing. Large files and volumes use checked 64-bit logical sizes and block addresses with a documented format ceiling.

Names are valid UTF-8 and preserve original spelling. Recommended default lookup is exact Unicode scalar sequence, case-sensitive, with no implicit normalization or locale-sensitive folding. A formatter may record an explicit normalization profile only after interoperability and collision behavior are specified. Reject NUL and `/`; define maximum encoded name bytes, path bytes, and component count in a compatible version. Never silently alias two names.

Persist mode, uid, gid, file type, size, link count, and timestamps with validity/provenance. Timestamp values should use signed seconds plus nanoseconds and explicit invalid-field state. VFS applies identity, ancestor search, sticky-directory, mount and capability policy. Extended attributes are bounded namespaced records. POSIX ACL encoding and default ACL inheritance remain open; a mode field is not ACL support.

## Resource and measurable design goals

These are target budgets for a first qualified 4 KiB-page implementation, not measured results. A SUNFS-01 image-size sweep must validate feasibility and revise targets before format freeze.

| Measure | Initial target |
|---|---|
| Metadata read amplification | One indexed lookup at most 4 metadata page reads after a warm root/index cache; report cold and warm cases separately. |
| Sequential throughput | At least 70% of same-device raw sequential throughput for 1 MiB transfers, single queue, with checksum and flush costs reported separately. |
| Small sync write latency | Report p50/p95/p99 for 4 KiB create/write/fsync; no fixed latency claim before device measurement. |
| Memory | Base mount state <= 1 MiB; metadata cache default <= 8 MiB and configurable; no mount-time full-volume bitmap. |
| CPU | Include metadata checksum/index validation; report cycles per operation and bound work per request. |
| Recovery | Clean mount <= 2 seconds for a 1 TiB target image; incomplete transaction recovery <= 10 seconds. Targets only. |
| Scale | Design target 1 TiB minimum volume, 1 billion objects, 16 TiB maximum file; all ceilings explicit, checked and versioned. |
| Reliability | Zero loss of acknowledged durable operations across deterministic crash schedules; only old or complete new state after interruption. |
| Maintainability | Independent checker validates every reachable object without trusting mount/allocator caches; every structure has golden and malformed fixtures. |

No target excuses incorrect behavior. Revise a target with measured evidence if it conflicts with bounded memory or a tractable recovery proof. Server and kiosk profiles may vary cache and queue budgets without changing disk semantics.

## Deliberate non-goals

The first format does not need distributed multi-writer access, deduplication, compression, content-addressed storage, transparent encryption, online resize, custom ACL semantics, mandatory snapshots, or sophisticated tiering. Add a feature only with a SunlightOS owner, compatibility rule, failure model, resource budget and independent qualification plan.
