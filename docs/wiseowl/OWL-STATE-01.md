# OWL-STATE-01 — Wise Owl native state integration audit

## Result

Status: **PARTIAL**. The existing protected-state admission path was repaired
by adding the missing `vfs` capability to `wiseowl-memorydb.service`, and the
native `sunlight-state-storage` adapter now requests Wise Owl namespace
provisioning through the authenticated `sunlight-sm` IPC service. SM is the
system storage authority and is explicitly whitelisted for the two Wise Owl
state subtrees.

The host contract remains `sunlight-state-storage.v1`, protocol version 1.
On SunlightOS, `sunlight-state-storage::native::ensure_namespace` uses the
existing authenticated SM endpoint with a bounded 250 ms call. It fails closed
when SM is unavailable or denies the path. MemoryDB still owns file contents,
WAL, and transaction semantics through its scoped VFS identity; no fallback
directory or broad `/state` authority is added.

## Contract audit

The actual State Storage contract is the versioned File API in
`sunlight-state-storage/src/protocol.rs`: `Read`, `Create`, `Append`,
revision-aware `Replace`, `Edit`, and `Delete`. Host authentication maps an
authenticated peer UID to one configured service and rejects client-selected
namespaces. Mutations use temporary files, `sync_all`, atomic rename, and
directory synchronization. There are no scoped native handles, namespace
acquisition operation, native IPC endpoint, or native readiness signal today.

## Wise Owl ownership

MemoryDB owns identity, WAL, manifests, segments, and transaction semantics.
Index owns its operational state and qualified knowledge policy while writing
through MemoryDB. Brain and Console are consumers/coordinators and receive no
protected-state write authority. The kernel and VFS enforce the existing
service identity mapping for `wiseowl-memorydb` and `wiseowl-indexd`.

## Startup dependency

`wiseowl-memorydb.service` remains ordered after `vfs_server.service` and
`rand_service.service`. It now explicitly requests `Capability=vfs`; without
that capability the observed `mkdir /state/wiseowl-memorydb: Access` failure
occurs before identity recovery. MemoryDB still withholds readiness when
identity or durable storage is unavailable. Index remains ordered after
MemoryDB and degrades when MemoryDB is absent.

## Remaining contract gap

The native adapter currently covers namespace acquisition only. A future
revision may add file-handle operations to the State Storage protocol if the
system chooses to move Wise Owl file I/O behind that service. That work must
define handle lifetime, restart invalidation, and durability evidence before
direct VFS file access is removed.

## Evidence boundary

The prior disposable boot log recorded the blocker at
`target/owl-memory-native-verify-01.boot.log:1166-1167`. This change has not
run a fresh disposable QEMU qualification, so native startup, persistence,
restart recovery, owner isolation, Index startup, resource measurements, and
Console screenshots remain **NOT_RUN** here.

## Verification

The service table test `memorydb_service_has_vfs_capability_for_protected_state`
asserts the capability contract. Host State Storage tests remain the existing
coverage in `sunlight-state-storage/tests/transport.rs`; native State Storage
transport tests remain blocked by the missing native adapter.
