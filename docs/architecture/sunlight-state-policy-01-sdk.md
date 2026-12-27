# State Storage SDK guide

This guide documents the currently supported host API. Native applications
must use the same authenticated service and VFS contracts; the host adapter is
not native security or durability qualification.

## Background service state

The service manager authenticates the service before the transport constructs a
`Caller`. The SDK then keeps the caller and store together:

```rust
use sunlight_state_storage::host::{Caller, HostConfig, StateStore};
use sunlight_state_storage::sdk::ServiceState;

let store = StateStore::open(HostConfig::for_service(root, "example-service"))?;
let state = ServiceState::acquire(&store, authenticated_caller)?;
state.atomic_write("settings.toml", contents.as_bytes())?;
```

`authenticated_caller` must come from the transport. A string supplied by an
application is not an identity proof. The native adapter currently returns
`Unavailable`, so this example is for the hosted service path.

## Database or WAL state

Use one logical object per file and retain the returned revision. Conflicts
must be handled by rereading and reconciling with the owning service protocol:

```rust
let mut wal = state.open_or_create("wal/frame.log")?;
wal.append(frame_bytes)?;
let revision = wal.revision();
```

`replace` and `delete` are revision checked. `atomic_write` creates a new
object or reads the current revision before replacement. An ambiguous append
must be verified with `state.read`, because the service does not retry an
append implicitly.

## Stateless service

A stateless service declares no `[Storage]` section and should not provision a
directory. It may use existing authorized temporary or user paths through the
normal VFS APIs when its manifest and session identity grant them.

## User applications and temporary files

User Home and per-user temporary storage are VFS concerns in the current
checkout. There is no fake `UserStorage` or `AppStorage` API in this milestone.
Applications must use the existing native filesystem APIs, which retain UID,
mount, and capability checks. Do not place sensitive data in shared `/tmp`.

## Administrative operations

There is no SDK shortcut that turns a storage handle into administrative
authority. Installation, repair, certificate, and protected-system changes
continue through the existing UAC and scoped VFS consent paths. Cancellation,
denial, expiry, and revocation must be returned to the caller as the existing
typed UAC/VFS errors.

## Error handling

State Storage returns `StoreError` variants for permission denial, invalid
names, missing objects, revision conflicts, limits, unavailable storage,
corruption, and I/O failures. Treat `RevisionConflict` as a reconciliation
event, `StorageUnavailable` as a readiness or backend event, and an I/O error
after publication as an uncertain result until the revision is read back.

## Service declaration

The existing service unit format accepts declarative requirements:

```ini
[Storage]
Persistent=yes
Namespace=example-service
Temporary=yes
Rights=read,write,create,rename,delete,sync
RequiresStateStorage=yes
```

The declaration is not a grant. The authenticated executable identity,
capability mask, State Storage admission, and VFS enforcement remain required.
