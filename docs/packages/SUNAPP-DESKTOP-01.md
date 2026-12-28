# SUNAPP-DESKTOP-01 — Native SunApp bundle presentation

**Status: PARTIAL (hosted implementation complete; native/UI qualification not run).**

Files and Vortex now share `sunlight_libc::sunapp_presentation` for bundle
validation and display metadata. A directory ending in `.sunapp` is treated as
an application item only after the existing format-1 manifest inspector accepts
it. Invalid manifests, unsafe icon references, missing icons, and unsupported
icon formats remain ordinary folders with Horizon fallback artwork.

## Implemented

- Added bounded shared presentation inspection in
  `sunlight-libc/src/sunapp_presentation.rs`.
- Files parses each visible directory's `Manifest.toml` once during navigation,
  caches valid metadata and a bounded owned icon raster, hides the suffix in the
  displayed name, and labels details as `Sunlight Application`.
- Files uses bundle-local SVG/TGA/SIMG/PNG icon data through the existing image
  decoders; malformed or absent artwork falls back to the existing application
  icon.
- Files exposes `Show Package Contents` for row selections and opens the actual
  bundle directory without invoking its entrypoint.
- Valid bundles use the existing open resolver on double-click. `Show Package
  Contents` remains available as the explicit inspection action, and
  trust/manifest validation still gates execution.
- Vortex classifies valid `.sunapp` entries in the Desktop directory, uses the
  manifest display name, and renders the same bounded bundle-local artwork.
  Uninstalled bundles open in Files for inspection; installed bundles use the
  existing launch resolver.
- No new catalog, installer, execution policy, kernel policy, or package format
  was introduced.

## Security and limits

Manifest validation remains owned by `sun_exec::bundle_inspection`. Bundle and
icon paths must be absolute/relative as appropriate, contain no traversal, and
stay below the existing 2 MiB icon input bound. SVG rendering uses the existing
resolver with external references disabled. Discovery never executes code.

## Qualification ledger

| Layer | Result | Evidence / limitation |
|---|---|---|
| Shared inspector tests | **PASS** | `cargo test -p sunlight-libc --lib --target x86_64-unknown-linux-gnu --locked sunapp_presentation` |
| Files hosted compile | **PASS** | `cargo check -p sunlight-files --target x86_64-unknown-linux-gnu --locked` |
| Vortex hosted compile | **PASS** | `cargo check -p sunlight-vortex-shell --target x86_64-unknown-linux-gnu --locked` |
| Files/Desktop native runtime | **NOT_RUN** | Protected generation 60 was not modified or rebooted. |
| Genuine screenshots | **NOT_RUN** | No authorized graphical DevVM session was available. |
| Installer/UAC context actions | **BLOCKED** | SUNAPP-INSTALL-01 system publication and UAC/SM contract remain incomplete. |
| Full copy/move/rename/delete matrix | **NOT_RUN** | Existing file operations were reused; bundle-specific native transfer qualification remains outstanding. |
| Performance measurements | **NOT_RUN** | First paint, warm lookup, scrolling, and settlement measurements require native UI instrumentation. |

The milestone depends on the existing manifest contract from SUNAPP-CATALOG-01
and on the safe decoder/cache work tracked by SUNAPP-ICONS-01. The unfinished
virtual catalog service is not required for standalone bundle presentation.
