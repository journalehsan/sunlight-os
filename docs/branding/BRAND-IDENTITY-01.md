# BRAND-IDENTITY-01 — SunlightOS Horizon identity

## Official assets

The authoritative Horizon artwork is bundled from
`docs/icons/SunlightOS/sunlightos-horizon/`:

| Asset | Intended use |
| --- | --- |
| `sunlightos.svg` | Full-color transparent Horizon mark for dark surfaces and larger artwork. |
| `sunlightos-symbolic.svg` | Monochrome `currentColor` Horizon mark for light surfaces and symbolic contexts. |
| `sunlightos-panel.svg` | Fixed `#FFAF20` 16-unit mark for renderers that cannot supply a foreground color. |
| `png/<size>/sunlightos.png` | Pre-rendered transparent references; the supplied README reserves sizes below 32 px for the panel treatment and 184 px for boot reference artwork. |

`sunlight-ui::brand` is the single bundled resolver. `brand::horizon(theme)` selects
the regular asset for dark themes and the symbolic asset for light themes. The
resolver never reads from the runtime filesystem and falls back at the call site
to the existing Sun glyph if SVG parsing is unavailable.

## Application icon hierarchy

The existing Breeze-derived hierarchy remains the shared source under
`docs/icons/SunlightOS/`. Melody Mina has a regular application SVG at
`apps/48/melody-mina.svg`. Wise Owl has its application bundle icon at
`WiseOwl.sunapp/Resources/icon.tga`.

The requested `scalable` and `symbolic` SVG pairs for Rapid Rabbit, Melody Mina,
and Wise Owl are not present in this checkout. The audit found no matching files
under `docs/icons/SunlightOS/apps/{scalable,symbolic}` or the application bundle
directories. Vortex therefore centralizes the currently bundled regular assets
in `services/sunlight-vortex-shell/src/app_icons.rs`, preserves the existing
fallback for Rabbit, and records symbolic variants as unavailable instead of
inventing or duplicating artwork.

## Audit inventory

The repository-wide search covered Vortex Shell, Start Menu, desktop/task
switching, Control Panel/About, login/lock surfaces, boot resources, application
bundles, and documentation. Active identity findings were:

| Location | Finding | Result |
| --- | --- | --- |
| Vortex top bar | Material `sunny` glyph stood in for product branding. | Uses theme-aware Horizon artwork. |
| Vortex Start Menu | Product header contained text without the official mark. | Uses the shared Horizon resolver. |
| Control Panel build | About logo was converted from legacy `docs/images/SunlightOS-Logo.png` into a generated TGA. | Legacy conversion removed; About resolves Horizon SVG directly. |
| Vortex Rabbit | Generic browser icon was used for Rabbit. | Centralized as the current fallback; an app-specific SVG is still missing. |
| Vortex Wise Owl | Start Menu used bundle artwork but running-app mapping fell back to a generic icon. | Running/task-switching mapping now uses the bundle icon. |
| Melody Mina | Existing regular SVG was duplicated between shell sites. | Shared through `app_icons.rs`. |
| README | Product screenshot header referenced `docs/images/SunlightOS-Logo.png`. | Updated to the official Horizon SVG. |
| Login/lock and boot | Existing login background and boot resources do not contain a separate legacy logo path. | No change required by this audit. |

The audit identified **four legacy branding references**: three active runtime
references in the Control Panel conversion path (source PNG, generated TGA name,
and include site) plus the product-facing `README.md` image. All four were
removed or updated. Historical references in
`docs/architecture/sunlight-icons-01-migration.json` remain as migration
inventory. Five runtime brand surfaces were updated or centralized in this
change: the Vortex top bar, Vortex Start Menu header, Control Panel About
initialization, and both Control Panel About render paths. The three first-party
application mappings were centralized separately in `app_icons.rs`.

## Theme and rendering rules

- Dark theme: `sunlightos.svg` is parsed and rasterized at the destination size.
- Light theme: `sunlightos-symbolic.svg` is parsed and rasterized at the
  destination size.
- Fixed-color panel usage should call `brand::horizon_for(HorizonVariant::Panel)`.
- All assets remain transparent SVGs; no recoloring, aspect-ratio changes, or
  runtime filesystem dependency is introduced.
- Application icons remain distinct from the Horizon operating-system logo.

## Qualification

Completed checks:

- `cargo test -p sunlight-ui --features app,svg --target x86_64-unknown-linux-gnu brand::tests`
- `cargo check -p sunlight-ui --features app,svg --target x86_64-unknown-linux-gnu`
- `cargo test -p sunlight-vortex-shell --features native-svg --target x86_64-unknown-linux-gnu app_icons::tests::first_party_regular_identity_is_available -- --exact`
- `cargo test -p sunlight-control-panel --features native-svg --target x86_64-unknown-linux-gnu --no-run`
- `git diff --check`
- `./tools/vm/dev.sh update --headless` completed as generation 49; expected,
  installed, and running payload hashes match (`f4d61a114226bb00ade9a9bac9476882fb82ce60492379047347ca35c90aff28`).
- `./tools/vm/dev.sh verify` passed the boot-source, SSH authentication, and
  native-shell gates.

The Vortex and Control Panel binaries use the repository's native-target entry
points and do not expose a host `main` under the ordinary Linux target, so a host
`cargo check` reports the pre-existing `main function not found` configuration
error. The VM verification probe reported `desktop_ready_at_probe: false`, so
Light/Dark screenshots and real launcher/taskbar capture remain unqualified.
