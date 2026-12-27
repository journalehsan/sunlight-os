# STATE-STORAGE-01 — Local persistent state

## Scope

`sunlight-state-storage.v1` is a local IPC service for persistent application
state below the native `/state` mount. Its physical layout is private to the
service. It is not a filesystem proxy, public application API, KV replacement,
or a mechanism for changing `/` policy. The default consumer is
`wiseowl-memorydb`; an operator may select another explicitly configured
service, such as `sunlight-sm`, with `SUNLIGHT_STATE_SERVICE`. There is no
wildcard or client-controlled service selection.

## Repository inspection

- Service units and dependency ordering are parsed and supervised by
  `services/sunlightd/src/unit.rs` and `services/sunlightd/src/main.rs`.
  Existing KV registration is the `sunlight-kv.service` unit in
  `services/sunlightd/src/main.rs`.
- Existing KV host transport obtains `SO_PEERCRED` in
  `sunlight-kv/src/daemon.rs`; native KV derives the kernel-stamped caller
  badge in `sunlight-kv/src/main.rs`.
- The initramfs provisions the `/state` placeholder and service directories in
  `sunlight-fs/src/ramfs.rs`. Runtime FAT attachment and the protected
  `/state` policy are implemented in `sunlight-fs/src/vfs.rs`,
  `sunlight-fs/src/attachment.rs`, and `sunlight-fs/src/policy.rs`.
- Safe native path traversal is provided by anchored VFS operations in
  `sunlight-fs/src/vfs/anchored.rs` and the VFS server's policy wrapper in
  `services/vfs_server/src/directory.rs`.

The checkout already contained unrelated Wise Owl work. Those changes remain
unmodified.

## Protocol and errors

The versioned protocol is in `sunlight-state-storage/src/protocol.rs`. Requests
are `Read`, `Create`, `Append`, `Replace`, `Edit`, and `Delete`; responses carry
bytes plus a monotonically increasing revision or a typed `ErrorCode`.

The host implementation in `sunlight-state-storage/src/host.rs` returns these
typed classes: permission denied, invalid input, not found, already exists,
revision conflict, edit mismatch, limit exceeded, storage unavailable, and I/O
failure. Request bodies and object bodies are bounded to 1 MiB; each namespace
is bounded to 16 MiB. File bodies are never logged.

Names are validated as relative UTF-8 logical paths. Empty, `.`, `..`, hidden
components, absolute paths, backslashes, NULs, and ambiguous separators are
rejected. Physical names are hex encoded beneath a private `.objects/<namespace>`
directory, so the API never exposes metadata or relies on a string-prefix
containment check. Existing objects are regular files with a private header;
symlink roots are rejected.

## Permission contract

The host daemon accepts `SUNLIGHT_STATE_ALLOWED_UID` only as a server-side
mapping from an authenticated `SO_PEERCRED` UID to the configured service
(`wiseowl-memorydb` by default, or the explicit `SUNLIGHT_STATE_SERVICE`
value). There is no client-supplied service name, PID-only grant, wildcard,
root bypass, or fallback to `/`, RAM, or another namespace. Without that
explicit mapping the daemon returns `PermissionDenied`.

The native binary entrypoint still fails closed because a standalone
state-storage daemon transport is not embedded. Wise Owl's native adapter now
uses the existing authenticated `sunlight-sm` IPC endpoint for idempotent
namespace provisioning of `/state/wiseowl-memorydb` and `/state/wiseowl-indexd`.
SM remains narrowly whitelisted for those subtrees; file contents and
transaction semantics remain owned by MemoryDB and Index through their scoped
VFS paths. A standalone native State Storage file-handle service remains
future work.

## Persistence contract

Each mutation writes a complete private object record to a same-directory
temporary file, calls `sync_all`, atomically renames it, and synchronizes the
parent directory. A successful mutation therefore guarantees visibility to a
subsequent read and survives a service restart using the same backing root on
the host adapter. Crash/power-loss durability is only as strong as the host
filesystem's `fsync`/directory-sync behavior; it was not claimed as a native
SunlightOS guarantee.

Deletes leave a tombstone revision. Recreating a deleted name advances the
revision, so an old expected revision cannot modify the new object. Mutations
are serialized by one store mutex; concurrent appends cannot interleave or
lose bytes. Clients must treat an ambiguous append timeout as unknown and issue
`Read` to verify the resulting bytes/revision; the service never retries an
append implicitly.

## Verification

Host commands run:

```text
cargo test -p sunlight-state-storage --target x86_64-unknown-linux-gnu
cargo check -p sunlight-state-storage --target x86_64-unknown-none --no-default-features --features sunlightos
git diff --check
```

Host result: 5 in-process tests and 2 real Unix-domain transport tests passed.
The tests cover every File API operation, edit mismatch without mutation,
invalid names, typed unavailable storage, default denial and namespace
isolation, stale revisions after delete/recreate, concurrent appends, and
restart with the same backing root. The transport tests exercise framing,
authenticated UID mapping, denial without mapping, and persistence across a
daemon restart. No QEMU or native IPC authorization/read/write/restart test was
run; those gates remain pending because the native caller adapter and service
embedding are not present.

## Changed paths

- `Cargo.toml`
- `sunlight-state-storage/Cargo.toml`
- `sunlight-state-storage/src/lib.rs`
- `sunlight-state-storage/src/protocol.rs`
- `sunlight-state-storage/src/host.rs`
- `sunlight-state-storage/src/main.rs`
- `sunlight-state-storage/examples/client.rs`
- `sunlight-state-storage/tests/transport.rs`
- `docs/STATE-STORAGE-01.md`

## Deferred work

- Add a standalone native authenticated file-handle transport and service unit,
  if the system moves Wise Owl file I/O behind State Storage rather than using
  its current scoped VFS handles.
- Exercise native IPC authorization, write → service restart → read, and
  backing-volume reboot persistence separately.
- Design (read-only first) explicit virtual settings-file projections; the
  canonical value remains in KV or its owning service.
- Migrate `sm` opaque encrypted records later without changing `sm`'s
  authorization or key handling.
