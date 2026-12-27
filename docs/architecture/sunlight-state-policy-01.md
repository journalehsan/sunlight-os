# SUNLIGHT-STATE-POLICY-01 — storage authorization policy

**Status: PARTIAL.** This document records the implemented policy boundary and
the remaining qualification work. It does not claim system-wide completion.

## Current architecture

The repository has three relevant owners:

| Owner | Implementation | Authority |
| --- | --- | --- |
| Service Manager | `services/sunlightd/src/{main.rs,unit.rs,supervisor.rs}` | Starts trusted embedded service paths, applies declared capability masks, and enforces dependency order. |
| State Storage | `sunlight-state-storage/src/{host.rs,protocol.rs,main.rs}` | Owns versioned private objects, namespace limits, atomic publication, revisions, and host peer-credential admission. |
| VFS and kernel | `sunlight-fs/src/{policy.rs,vfs/anchored.rs}` and `kernel/src/{capability,vfs_registration}` | Enforces path, mount, ownership, stable-handle, and capability boundaries below any SDK. |

The protected system state mount is `/state`; the installed development
documentation identifies `SUNSTATE` as service-owned storage. User data is
`/home/user` in the Home profile when that mount is installed, with `/tmp` as
shared temporary storage subject to ordinary VFS checks. The root namespace and
`/etc` remain protected system content. The incident generation 58 State volume
is explicitly outside this work and was not inspected or modified.

State Storage's host protocol is `sunlight-state-storage.v1`. It accepts only
relative logical names, rejects traversal, hidden components, ambiguous
separators, symlink roots, and oversized objects, and stores encoded object
records below a private namespace. Mutations use a temporary file, `sync_all`,
atomic rename, and parent-directory synchronization. A service name is never
accepted from a request frame. The host daemon maps an authenticated Unix
`SO_PEERCRED` UID to one configured service; without that mapping it denies the
request. Native file-handle transport is not implemented, so native State
Storage read/write qualification remains pending.

## Declarative service requirements

Service units now accept an optional `[Storage]` section in the existing unit
format. It describes requirements and does not grant authority:

```ini
[Storage]
Persistent=yes
Namespace=wiseowl-memorydb
Temporary=yes
Rights=read,write,create,rename,delete,sync
QuotaBytes=16777216
RequiresStateStorage=yes
Recovery=yes
```

`Namespace` is a single canonical identifier. `ReadOnly` lists named
read-only dependencies. Invalid booleans, namespaces, rights, quotas, and
combinations are rejected by `services/sunlightd/src/unit.rs`. A declaration
without a matching authenticated service identity and capability remains
denied by the existing VFS/IPC paths. Child processes do not inherit storage
authority through this metadata.

## SDK

The host SDK in `sunlight-state-storage/src/sdk.rs` provides a scoped
`ServiceState` and `StateFile` over the existing protocol. It supports:

- `ServiceState::acquire` from an already authenticated `Caller`;
- `open_or_create`, `read`, and revision-aware `replace`;
- append and delete with typed `StoreError` results; and
- `atomic_write`, which creates or revision-replaces one logical object.

The SDK does not accept a caller-supplied identity string as proof. Production
transport must construct `Caller` from `SO_PEERCRED` or a kernel-stamped native
service identity before calling it. There is intentionally no host fake for
`UserStorage`, UAC, or native durability: those APIs are not qualified by this
milestone and remain future adapters to the existing user/VFS/UAC contracts.

The developer examples and retry guidance are in
[`sunlight-state-policy-01-sdk.md`](sunlight-state-policy-01-sdk.md).

Closing a `StateFile` is not presented as a durability barrier. Host mutations
already perform the State Storage publication barrier; native durability still
requires the VFS sync contract and a native test.

## Service inventory and migration

| Component | Classification | Current path/owner | State policy | Status |
| --- | --- | --- | --- | --- |
| `sunlightd` | foundational bootstrap | `services/sunlightd` | no private namespace; starts State Storage dependencies | PARTIAL: dependency audit only |
| `vfs_server` | storage backend | `services/vfs_server` | owns VFS mounts and handles | PARTIAL: existing policy tests |
| `sunlight-state-storage` | storage authority | `sunlight-state-storage` | configured service namespace; host peer credentials | PASS host, native NOT_RUN |
| `sunlight-sm` | protected secret/admin broker | `services/sunlight-sm` | restricted whitelist and host wallet adapter | PARTIAL; native wallet adapter absent |
| `wiseowl-memorydb` | private service state | `wiseowl-memorydb` | `/state/wiseowl-memorydb`, service capability | PARTIAL; direct scoped VFS path remains |
| `wiseowl-indexd` | private service state | `wiseowl-index` | `/state/wiseowl-indexd`, service capability | PARTIAL; restart/persistence native gap |
| `sunlight-kv` | shared authorized state | `sunlight-kv` | protected KV paths through SM/VFS | PARTIAL; existing service-specific contract |
| session, UAC, network, time, power, display, audio, device, package services | session/system or stateless | `services/*` | existing capability and VFS policy | NOT_MIGRATED; inventory review required |
| desktop applications | user-owned data | `sunlight-files`, editor, recorder, calendar, terminal | `/home/<uid>` and `/tmp` through VFS | PARTIAL; native cross-user matrix pending |

The two Wise Owl namespaces are existing authorized paths, not evidence that
all first-party services have migrated. Global enforcement therefore remains
`PARTIAL`.

## Authorization rules

1. Service Manager authenticates the embedded executable path and capability
   mask. A display name, process name, or manifest text cannot create identity.
2. State Storage authorizes only the configured service principal and its
   private namespace. Namespace provisioning is idempotent and bounded.
3. User applications use the authenticated session UID and VFS ownership for
   Home and temporary paths. Same-application status does not cross user IDs.
4. Administrative writes use the existing UAC/VFS consent flow and a scoped
   capability. Approval is single-operation authority, not permanent access.
5. Delegated service calls preserve the user session context; service identity
   does not erase the user's ownership checks.
6. Direct syscalls remain subject to VFS, mount, and kernel capability checks.

Path policy must use anchored VFS handles and mount generations. String-prefix
checks are not an authorization mechanism. Rename, traversal, aliases, and
mount changes must revalidate the stable object or registration used by the
existing VFS transport.

## Bootstrap and recovery

State Storage readiness is a dependency for services that declare persistent
state. Foundational services may keep only their existing narrow bootstrap
capabilities; this milestone adds no blanket root-write exception. A failed or
ambiguous publication is surfaced as a typed error and must be recovered by
reading the revision or using the owning service's recovery protocol. Existing
state is preserved until a migration verifies the destination. No installed
volume or user data was migrated here.

## Qualification ledger

Host State Storage tests pass framing, UID admission, denial without mapping,
namespace isolation, traversal rejection, revision conflicts, concurrent
append serialization, restart persistence, and atomic publication. Service
unit parser tests cover valid requirements and invalid namespace declarations.

Native kernel/VFS direct-call tests, two-user native isolation, UAC cancellation
through a storage operation, child-process inheritance, mount aliases, native
restart persistence, cold reboot, and resource measurements remain `NOT_RUN` or
`BLOCKED` as recorded in
[`sunlight-state-policy-01-results.json`](sunlight-state-policy-01-results.json).

The policy is complete only after every applicable first-party service is
classified and either migrated and qualified or listed with an owner and
removal condition. This milestone intentionally reports `PARTIAL`.
