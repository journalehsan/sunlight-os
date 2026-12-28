# SUNAPP-INTEGRATION-01 — Dynamic Application Identity and Desktop Integration

**Status: PARTIAL.** This checkout now has a shared, fail-closed identity and
catalog invalidation contract that can be reused by desktop consumers. Existing
Vortex, Display, and System Monitor code still contains legacy static registries
and the repository does not contain a qualified catalog service endpoint or a
native installation workflow. Native end-to-end qualification is therefore
**BLOCKED/NOT_RUN**.

## Prerequisite audit

| Milestone | Current status | Finding |
|---|---|---|
| SUNAPP-CATALOG-01 | PARTIAL | Manifest discovery, bounded deterministic JSON, and versioned IPC exist. VFS publication, service ownership, consumer migration, and native qualification remain incomplete. |
| SUNAPP-ICONS-01 | NOT FOUND | No report or implementation with this milestone name exists in this checkout. Existing Horizon/icon providers are present but consumer-specific. |
| SUNAPP-DESKTOP-01 | NOT FOUND | No report with this milestone name exists in this checkout. Vortex and Display have prior independent UI work, not a unified catalog qualification. |
| SUNAPP-PKG-01 | PARTIAL | `sunpkg` inspection/listing is qualified; installation is fail-closed or user-scope only and does not provide runtime registration. |
| SUNAPP-INSTALL-01 | PARTIAL | User-scope staging/publication exists. System-scope authorization, durable installer service, catalog notification, and native qualification remain blocked. |

## Implemented contracts

- `ipc/src/sunapp_catalog.rs` adds a versioned generation notification with
  whole-catalog and targeted invalidation semantics.
- `sunlight-libc/src/sunapp_presentation.rs` adds scope-aware catalog lookup,
  bounded cache invalidation, stable runtime identity keys containing PID,
  process generation, session, and launch instance, and centralized registry
  resolution.
- System Monitor now uses the centralized process-to-registry resolver instead
  of duplicating executable-name matching in its Applications view.
- Existing Vortex desktop `.sunapp` handling already uses shared
  `Presentation::inspect` and validated bundle-local icon paths; this milestone
  keeps that path and documents it as the currently qualified consumer slice.

## Consumer migration status

| Consumer | Verdict | Evidence and remaining limitation |
|---|---|---|
| Vortex Launcher | PARTIAL | Existing Start Menu remains a static `AppId` catalog with embedded icons. Shared presentation is used for desktop `.sunapp` entries, but catalog IPC discovery, refresh, and dynamic launch entries are not wired. |
| Vortex Dock | PARTIAL | Running/pinned state is still keyed by the legacy enum and fixed launch table. New notification/cache contract is available, but persisted catalog identities and dynamic pin migration are not implemented. |
| Display Server/window identity | PARTIAL | Window ownership is kernel-attested by PID and `WindowCreator`; no catalog-backed application id/icon is stored on `Window`, and title-bar icon resolution is not dynamic. |
| System Monitor | PARTIAL | Process matching is centralized and remains fail-closed for unknown processes. Catalog-backed names/icons and authenticated child-process association are not available without a live catalog service. |

## Security and lifecycle boundaries

The new runtime key prevents PID reuse from reusing a cached identity and keeps
duplicate IDs across user/system scopes ambiguous until a scope is supplied.
Icons remain presentation metadata; path validation is still delegated to the
existing bundle inspection and VFS ownership rules. No installer authorization,
SM whitelist, kernel identity, or process termination policy was changed.

Failed, cancelled, or incomplete installs cannot notify consumers because the
qualified installer service/notification publication path is absent. The
catalog endpoint is defined but not owned by a running service in this build.

## Qualification

Hosted tests passed for the new IPC notification, duplicate-scope resolution,
PID-generation/session separation, targeted invalidation, and centralized
System Monitor resolver. Vortex and System Monitor host checks also pass.

Native installation, dynamic launcher refresh, Dock persistence, Display title
bar icons, System Monitor catalog presentation, screenshots, and before/after
resource measurements are **NOT_RUN**; the existing DevVM evidence is blocked
by the previously recorded installed-build mismatch and SSH identity failure.

## Legacy mapping retirement report

Legacy mappings remain active in `services/sunlight-vortex-shell/src/main.rs`,
`services/sunlight-vortex-shell/src/start_menu.rs`, search registry data, and
the Display lifecycle name policy. They cannot be retired safely until a live
catalog owner supplies authenticated entries, launch receipts, and generation
notifications. Removing them now would hide built-in applications and break
existing launch behavior.
