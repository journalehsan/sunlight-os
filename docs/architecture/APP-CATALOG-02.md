# APP-CATALOG-02 · Desktop application identity

## Review scope

The source is [journalehsan/sunlight-os](https://github.com/journalehsan/sunlight-os) at
`5fe9d7980af2fccac84ae0b89fd6e05fa9b55fe2` on main. The checkout was clean.
The other advertised heads were feat/dynamic-tab-titles-top-mem,
fix/net-shm-bulk-transfer, helios-stack-01b and linux-process-01. No newer Vortex
or SunExec work was found there. No kernel branch was merged. Recent menu
work includes 39dc922a4 (Unicode labels), 3e1e61126 (Terminal) and 295375e6b
(branding). See the [review branch](https://github.com/journalehsan/sunlight-os/tree/app-catalog-02).

[Inventory](app-catalog-02-inventory.json) · [Qualification gates](app-catalog-02-results.json) ·
[Surface matrix](app-catalog-02-evidence/surfaces.csv) · [Test excerpts](app-catalog-02-evidence/hosted.txt) ·
[Checksums](app-catalog-02-evidence/SHA256SUMS)

| Measured population | Before | After |
|---|---:|---:|
| Independently authored Vortex app lists (Dock initialization, Start, Search) | 3 | 1 |
| Tracked numeric application slots | 27 | 27 |
| Start All Apps, distinct built-ins | 25 | 25 |
| Search, distinct built-ins | 24 | 25 |
| Duplicate built-in IDs within All Apps or empty Search results | 0 | 0 |
| Missing asset references among visible built-ins | 0 | 0 |
| Invalid TGA files in the eight associated shipping bundles | 1 | 0 |
| Additional 2×2 placeholder-sized TGA files in those bundles | 2 | 0 |

The baseline had 26 search rows. Sound and Date & Time were intentional
Settings actions, already deduplicated by AppId. Certificate Manager was
absent. Different titles for Files, Settings and other apps came from the
independent lists. Home sections may intentionally repeat a pinned or recent
application. There is no guest evidence establishing the reported duplicate
count. The two static lists, eight manifest overlaps and the two process
identity projections were competing sources of identity. The old desktop
shortcut test could suppress *different* applications with equal names.
The Dock checked a single primary PID and could show a second running tile
for another tracked process of a pinned app. The new lookup requires a unique
tracked owner and retains the existing window and instance lifecycle.

The original Start cache searched by address. Copying any of the 25 records
broke that lookup. The baseline layout ordinarily held static references, so
this failure mode alone does not establish a native screenshot defect. Welcome
used generic fallback art outside Start. The Chronos TGA was three bytes.
The bundle resources for Chronos, Wise Owl and Welcome now use the existing
terminal, owl and about artwork rasterized by the Monitor build at 24 px.
The two diagnostic Chronos lab fixtures retain their placeholder resources.
Light-theme hosted inspection also identified pale microphone and clock
glyphs. These use theme foreground tint on light surfaces.

## Ownership and discovery

The design combines the existing SunApp catalog with compile-time Rust
projections. A standalone shared library would duplicate the libc and
shell-appstate boundaries. A generator would add another build step. A new
service would need a startup order, IPC, invalidation and ownership protocol
without a demonstrated need. The selected approach adds no daemon, wire
format, timer, kernel hook, external dependency or server startup work.

* `sunlight-libc/src/desktop_records.rs` declares each desktop app once.
  The compact libc identity view contains exact IDs, names, paths and asset
  references. Vortex embeds the search and art data. Monitor builds small
  rasters from those paths. Consumers that never need launcher art do not
  embed the Vortex image table.
* Canonical strings and explicit manifest aliases survive renaming,
  localization, themes and upgrades. Append numeric slots in
  `sunlight-shell-appstate`. The compile-time order assertion prevents
  accidental slot drift. Search words, window titles and executable hints
  do not authorize launches. SunExec keeps its narrower command and locale
  alias allowlist. Built-in launch destinations use registered commands or
  explicit paths. A static desktop record does not grant Wise Owl permission.
* Vortex calls `sunapp_catalog::with_snapshot` at desktop startup and on
  desktop F5. It scans system and home Applications directories through the
  existing bounded reader (1,024 bundles and 256 KiB manifest budget).
  The merged snapshot retains one entry per exact ID, system before user
  under the current roots. The shell orders by ID, prefers system scope,
  and breaks same-scope ties by path. Protected IDs, known manifests,
  registered aliases and built-in entry paths cannot replace trusted tiles.
  Unrelated equal names remain distinct. Background, diagnostic and legacy
  DOS entries stay hidden. User Helios and Windows GUI launches are excluded
  to match the available SunExec launch modes.
* Start and Search share one immutable Arc snapshot, at most 64 additional
  entries. Tile indices are valid only within that generation. The shell
  rechecks the manifest ID before handing the path to SunExec. The view
  rejects overflow, retains the prior generation on failed replacement,
  and checks removed paths for a real deletion. An invalid new manifest
  may be skipped by libc. An oversized initial snapshot leaves built-ins
  available. Installation notifications have a protocol but no active
  shell subscription in this revision. Use F5 after changes. There is no
  directory scan on redraw, on normal focus changes for the launcher
  snapshot, or per keystroke. Existing desktop file refresh remains separate.
* Embedded source handles are cached by AppId once per process. The toolkit
  caps SVG trees at 128 and size-specific rasters at 256 with a 4 MiB raster
  budget. Theme changes apply tint at paint time. A valid bundle-local SVG,
  TGA, SIMG or PNG uses the existing bounded decoder, up to 2 MiB input and
  64×64 cached output. Refresh replaces the owned images. Invalid art falls
  back to the generic application icon. Desktop file proxies retain their
  existing theme fallback. Running windows honor explicit icon overrides,
  then known owner artwork, legacy resource hints and generic fallback.
  File paths and titles used for artwork never establish process ownership.

## Consumer coverage

| Consumer | Behavior and limits |
|---|---|
| Start and Search | Shared built-ins and installed snapshot. Stable slot order, paged All Apps, bounded filtered Start grid, ranked built-in results, installed matches appended in ID order, Settings actions and calculator retained. |
| Dock and workspaces | Shared slot, name and icon. The 11 default pins keep their order. Known secondary PIDs participate in owner checks. Untracked clients still have per-window tiles. |
| Desktop | Preserves explicit files, labels and positions. Automatic shortcuts retain the existing manifest opt-in and SunExec scope. Compare by target or installed identity. btop routes through the common launcher. |
| Recent | Session-only move-to-front list, 12 visible built-ins. Installed IDs are not persisted or tracked here. |
| Open With | Existing sun_open MIME bindings use shared destinations. Light Lens remains an image handler. No independent graphical chooser was found. |
| Monitor | Exact canonical or manifest telemetry keys map to shared names and art. Legacy registry hints remain. Raw process rows and telemetry keys stay intact. Unknown bundles are not promoted to known process groups. |
| Wise Owl | Planner uses the existing SunExec allowlist with shared names and targets. No expansion of command authority or change to confirmations. |
| Terminal | Chronos opens the existing Terminal profile. btop and Git retain Helios terminal hosting. SunShell, Prism and other profiles remain Terminal choices. Mines and DOS Navigator keep their legacy slots. |
| Installer | Existing manifest inspection and execution checks remain authoritative. No automatic deployment or extra package database. |

No KV migration is required. Pins are static, history is in memory and shortcut
files, associations, themes and persisted user layout are untouched. The
inventory includes Cargo targets, manifest and staging evidence, actions and
SunExec-only IDs. Target roles outside the launcher are heuristic. Review
unclassified service and CLI targets before changing their visibility.

### Download Manager

No standalone crate, executable, launch action, manifest, or registered
Download Manager was found. Rapid Rabbit has same-origin download review
in `rappid-rabbit/src/download_review.rs`. Files and Vortex use
`sunlight-ui/transfer_window.rs` for file operations. Neither exposes the
requested manager. Theme download glyphs exist. No fake tile or engine was
added. Once the actual source is available, use the GUI example below with
its real ID, validated destination and approved resource. For a shell-owned
window, bind its existing open-or-raise action in `open_app_from_ui` instead
of inventing a binary. Verify repeated opens against a live transfer.

## How to register a new application in SunlightOS

For a first-party GUI app, stage the binary with the normal image build,
append a stable numeric AppId and update its count and iterator. Add a row
to desktop_records.rs in the corresponding slot. The existing Calculator
row illustrates the complete declaration.

```rust
AppRecord {
    app_id: AppId::Calculator,
    canonical: "calculator",
    manifest: None,
    name: "Calculator",
    category: "Utilities",
    aliases: &["calc", "math"],
    keywords: &["arithmetic", "numbers"],
    path: "/bin/calculator",
    command: b"calculator",
    trace: "app=calculator",
    icon: asset!("docs/icons/SunlightOS/apps/48/galculator.svg"),
    visible: true,
},
```

Use the absolute staged path for a new unregistered command. Only add a
SunExec alias when it should be independently exposed under that policy.
Do not add another Start, Search, Monitor or Dock metadata row. A new pin
is a separate product decision. Set visibility false for a retained hidden
slot. A normal service needs no desktop record.

For a terminal-hosted application, see `Btop.sunapp/Manifest.toml` and the
Btop record. Its canonical command is `btop`, manifest ID is
`org.sunlight.helios.btop` and destination is `/Applications/Btop.sunapp`.
Supply the actual Program payload. The console validates the bundle again
and Terminal owns tab activation. Do not register another Terminal for a
profile. The hosted fixture `installed::tests::one_fixture_reaches_both_launchers`
injects one synthetic candidate without shipping a test application.

For a new installed GUI bundle, a minimal format-1 Manifest.toml is shown
below. Use a unique ID, place the executable in Program and the icon in
Resources, and install through the existing SunApp workflow. No built-in
slot is needed.

```toml
[bundle]
format = 1
[application]
id = "org.example.notes"
name = "Notes"
version = "1.0"
kind = "windowed"
icon = "Resources/icon.svg"
[runtime]
type = "native"
[entry]
executable = "Program/notes"
```

## Reproduction and installed continuation

Run from the repository root with Python 3.11+, Git, Cargo and the project
toolchain. The checker uses offline Cargo metadata for JSON output.

```sh
python3 tools/check-app-catalog/check.py --self-test --json /tmp/catalog.json
python3 -B tools/check-app-catalog/qualify.py
cargo test --target x86_64-unknown-linux-gnu -p sunlight-libc --features sunlight-libc/file-ops -p sunlight-shell-appstate -p sunlight-ui --features sunlight-ui/svg --lib
cargo test --target x86_64-unknown-linux-gnu -p sunlight-tasks
cargo test --target x86_64-unknown-linux-gnu -p sunlight-tasks --features monitor-icons
cargo test --target x86_64-unknown-linux-gnu -p wiseowl-brain --lib
cargo test --target x86_64-unknown-linux-gnu -p sunlight-fs --lib tmpfs
export RUSTUP_TOOLCHAIN=nightly-2026-06-06
bash tools/build_svg_apps.sh -p sunlight-vortex-shell
for app in sunlight-tasks sunapp-installer sunlight-runner
do
  RUSTFLAGS='-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone' cargo build --release -p "$app"
done
```

For the existing isolated installed DevVM only, set SUNLIGHT_VM_DIR to its
absolute private root and DEVVM_UUID to the independently verified VM UUID.
Never select the daily-use VM. The shared shell and libc changes require a
system update. The following command checks the installation files and UUID,
runs hosted preflight, updates the existing guest, verifies version and
payload, then prompts for interactive QMP captures with live UUID checks.

```sh
python3 -B tools/check-app-catalog/qualify.py --devvm "$DEVVM_UUID" --update
```

Omit --update for an already deployed, running and verified guest. Inspect
each page and search alias, confirm labels, visibility, group counts and
launch results against the matrix. Use an approved test bundle for install,
upgrade and removal. Press F5 after each step and inspect both launchers.
Test existing file associations, restore theme and close apps normally.
Record resource settlement and keep the private target/catalog-* evidence
directory local. Screenshots require human review. The command never creates
an installation or modifies VMware.

## Qualification limits

The Cloud executor supplied 4 CPU equivalents, 16 GiB memory and about
30 GiB free disk initially. Rust and Cargo were initially absent. Hosted
tests used isolated nightly 8fa4b7bfc and native builds used the required
8954863c8 overlay. Dependencies resolved. QEMU, OVMF, xorriso, KVM, a
Wayland display and an installed guest were absent. The repository Wayland
widget demo does not host Vortex. No ISO, boot, guest interaction or
native screenshots are claimed.

The [dark first page](app-catalog-02-evidence/dark-all-1.png),
[second page](app-catalog-02-evidence/dark-all-2.png) and
[search](app-catalog-02-evidence/dark-search.png) are actual hosted Canvas
output at 1280×800. Matching light frames are in the same directory.
The tests also painted 1024×768 and 1920×1080. The host has no session account.
See the results JSON for executable sizes, test counts and gaps. The
standalone time proof fails on both baseline and branch with missing IPC,
TLS, open and openpty symbols. Runner and installer define their own panic
handlers and cannot be tested directly as hosted binaries. Their native
links succeeded. No unrelated harness or runtime changes were made.

## Results

The [32-gate matrix](app-catalog-02-results.json) records each outcome.
There were 903 passing Rust test executions including repeated feature
configurations, plus six negative checker mutations. On equivalent release
builds against main, Vortex grew from 7,467,896 to 7,481,792 bytes and
Monitor from 1,180,280 to 1,229,432 bytes. The latter includes the larger
set of built-in icons. The 27 static records occupy 4,536 bytes, cached
handles 1,080 bytes and localized alias slices 432 bytes. These figures
exclude artwork, string contents and renderer caches. Two owned generations
can briefly coexist during refresh.

In one optimized hosted run, 10,000 ranked queries took 92.62 ms, 27,000
ID resolutions 978.38 µs and 27,000 handle lookups 88.05 µs. A thousand
seeded, shuffled 50-ID projection cycles including update and removal took
68.26 ms in total. These synthetic timings exclude disk scans, IPC and
guest rendering. The harness exercised a warm cache. No cold-start, idle,
resident-memory or guest throughput claim follows from these numbers.

[Draft pull request 3](https://github.com/journalehsan/sunlight-os/pull/3)
targets main. The review remains open for installed qualification.
