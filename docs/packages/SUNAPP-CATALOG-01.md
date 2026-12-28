# SUNAPP-CATALOG-01 — Unified Application Catalog and Virtual Filesystem View

**Status: PARTIAL.** This milestone adds the shared catalog metadata contract,
manifest-backed discovery core, deterministic bounded JSON serialization, and a
versioned IPC envelope. It does not migrate desktop consumers or claim native
VFS/service qualification.

## Existing architecture audit

Current discovery is distributed:

- `sunlight-libc/src/sun_exec.rs` owns launch resolution and the existing
  built-in application table.
- `sunlight-libc/src/sun_exec/bundle_inspection.rs` validates format-1 SunApp
  manifests and runtime entrypoints.
- `sunlight-fs/src/ramfs.rs` supplies boot-seeded bundles and their resources.
- `services/sunlight-vortex-shell/` and shell code maintain consumer-specific
  application lists and launch metadata.
- `sunlight-icons/` owns Horizon icon packs and theme lookup; bundle-local icon
  resources are currently read by individual consumers.
- `sunpkg` owns repository listing and installation; it is not a discovery
  registry and must remain the installer owner.
- `services/vfs_server/` owns VFS directory and file transport. No existing
  caller-scoped virtual catalog path was found.

The current data flow is therefore:

```mermaid
flowchart LR
  RAMFS[boot RAMFS /Applications] --> Exec[sun_exec launch table]
  User[~/Applications] --> Installer[sunpkg installer]
  System[/Applications] --> Installer
  Manifest[Manifest.toml] --> Inspect[bundle_inspection]
  Horizon[Horizon icon packs] --> Icons[sunlight-icons]
  Exec --> Shell[Vortex / native shell / launchers]
  Icons --> Consumers[Dock / Files / Desktop / Display consumers]
  Installer --> VFS[VFS publication]
  VFS -. no shared catalog yet .-> Consumers
```

Consumers currently combine directory scans, hardcoded built-in lists, launch
tables, and direct Horizon lookups. This milestone deliberately leaves those
consumers unchanged and establishes a reusable owner for the next migrations.

## Ownership and contract

The new `sunlight_libc::sunapp_catalog` module is a small Ring 3 catalog core.
It consumes authoritative VFS directory snapshots supplied by the filesystem
owner; it does not scan unrestricted paths, execute discovered applications, or
persist a second application database. `sunpkg` remains responsible for
installation and publication.

`sunlight_ipc::sunapp_catalog` defines the versioned endpoint name,
`/run/sunlight/apps/catalog.json` provisional path, and typed operations for
list, query, icon, generation, and subscription. The request requires a
non-zero authenticated session token; caller identity is not accepted as a
string field.

Catalog entries include stable ID, name, optional version, scope, bundle path,
entrypoint, runtime, application type, optional bundle-local icon, and an
explicit launchable bit. Missing payloads remain visible as non-launchable
metadata only when the authoritative discovery owner chooses to expose them;
the discovery core rejects malformed manifests and invalid icon references.

Discovery ignores hidden or staging entries, rejects traversal and duplicate
IDs, validates format-1 manifests through the existing inspector, and sorts by
application ID. JSON output is deterministic, bounded to 256 KiB, and includes
schema version and generation. The writer produces one complete snapshot into
the caller-provided buffer, so readers never observe partially generated JSON.

## Icon foundation

Bundle-local icon references are validated as relative paths and remain inside
their bundle. Horizon/system icon names are intentionally not copied into
installed bundles by this change; resolving and decoding those references is
reserved for `SUNAPP-ICONS-01`.

## Qualification

| Area | Result | Evidence |
|---|---|---|
| Manifest-backed discovery | **PASS** | `cargo test -p sunlight-libc --lib --target x86_64-unknown-linux-gnu --locked sunapp_catalog` (2 tests) |
| Hidden staging exclusion | **PASS** | Focused catalog test |
| Invalid icon rejection | **PASS** | Focused catalog test |
| Deterministic JSON snapshot | **PASS** | Focused catalog test |
| Typed IPC request validation | **PASS** | `cargo test -p sunlight-ipc --lib --target x86_64-unknown-linux-gnu --locked sunapp_catalog` (1 test) |
| VFS virtual file transport | **NOT_RUN** | No caller-scoped catalog endpoint is wired into `services/vfs_server` |
| Installer publication notification | **NOT_RUN** | Existing installer has no catalog event hook |
| Native DevVM catalog read/install/restart | **BLOCKED** | SUNLIGHT-DEVVM-03 recovery and native installer qualification remain prerequisites |
| 10/100/1,000 entry performance | **NOT_RUN** | Synthetic benchmark harness not added in this slice |

## Security and lifecycle limits

The catalog core is read-only and has no kernel policy. It does not trust
caller-supplied homes, UIDs, or paths; the future VFS owner must resolve
`/Applications` and the authenticated user home using existing identity
contracts. System/user precedence and duplicate-ID policy are deterministic at
the discovery boundary, but cross-user native isolation still requires the VFS
service integration.

The next implementation slice should add a Ring 3 catalog service or extend
the existing VFS service with a caller-scoped snapshot provider, then have the
installer advance generation only after no-replace publication succeeds.

## Consumer migration inventory

Future consumers to migrate to this provider are Vortex Shell enumeration,
Application Launcher, Dock, Files, Desktop, Display Server window icons,
System Monitor identity, Sunlight App Store, native shell discovery, and
`sunpkg` post-install listing. They should all consume the same catalog
snapshot/IPC contract rather than maintain independent scans or hardcoded
metadata.

Recommended next milestone: **SUNAPP-ICONS-01**, followed by the catalog VFS
service integration and then consumer migration.
