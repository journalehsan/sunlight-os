# Repository Guidelines

## Project Structure & Module Organization

SunlightOS is a Rust workspace for a small OS kernel and supporting crates.
The root `Cargo.toml` lists the workspace members. Kernel code lives in
`kernel/src/`, with architecture-specific
x86_64 code under `kernel/src/arch/x86_64/`, memory management under
`kernel/src/memory/`, and scheduler code under `kernel/src/sched/`. Shared IPC
types belong in `ipc/src/`. The `drivers/` crate is a stub. Active drivers
live in the kernel, shared crates, and user-space services. Helios code spans
`compat-linux/` and kernel syscall and process code. Wise Owl cognitive
services live in `wiseowl-memory/`, `wiseowl-memorydb/`, `wiseowl-index/`, and
`wiseowl-brain/`. Build and boot helper scripts are in `tools/`, and bootloader
configuration is in `limine.cfg`.

Wise Owl's canonical hybrid cognitive architecture is documented in
`docs/wiseowl/COGNITIVE-ARCHITECTURE.md`, with milestone ordering and
`OWL-LOGIC-01` criteria in `docs/wiseowl/COGNITIVE-ROADMAP.md`. Treat language
as one capability, preserve deterministic computation and structured reasoning
as first-class paths, keep SunLLM optional, and reuse existing Guidance,
Muscle Memory, Brain, Knowledge, and Memory boundaries. A logical capability
does not automatically require a new service process.

## Kernel and User-Space Ownership

For system installation, optional features, image upgrades, patches and live
service updates, follow the [official system servicing policy](docs/architecture/sunlight-system-servicing.md)
and [update roadmap](docs/architecture/sunlight-system-update-roadmap.md).
Keep the system-image lifecycle separate from SunApp distribution and preserve
capability-scoped protected mutations and independent Home/State storage.

Read the [ownership boundaries](docs/architecture/ownership-boundaries.md)
before changing syscall routing, drivers, filesystems, networking, or service
startup. Trace the normal entry point through dispatch to the code that owns
the live state. Check ordinary builds and relevant feature-gated paths.

- Extend the existing user-space owner for service behavior, protocol logic,
  and policy. Reuse its IPC interface or extend it when needed.
- Keep kernel additions scoped to the privileged operation or mechanism that
  requires ring 0. For a new kernel responsibility, document the reason and
  the interface exposed to the user-space owner.
- Avoid adding a parallel kernel implementation or a silent kernel fallback
  for a service-owned operation. During a migration, identify which build
  enables each path, who owns the state, and when the legacy path can be retired.
- Update the ownership inventory when the change moves a responsibility across
  the boundary.

## Default native development and integration

Reuse the installed development VM across tasks. From the repository root:

```sh
./tools/vm/dev.sh status
./tools/vm/dev.sh update --headless  # build, stop, deploy, start, verify SSH
./tools/vm/dev.sh version            # expected, installed and running payload
./tools/vm/dev.sh verify             # installed boot, payload hashes, user PTY
./tools/vm/dev.sh start          # or start --headless
./tools/vm/dev.sh info           # after kernel entry: verify boot source
./tools/vm/dev.sh ssh            # alternatively: ssh -F vm/ssh/config sunlight-dev
./tools/vm/dev.sh reboot         # ACPI shutdown followed by a cold start
./tools/vm/dev.sh stop
```

Use the canonical private `vm/` (or export an absolute `SUNLIGHT_VM_DIR`
outside Cargo targets). Keep one installed `dev/disk.qcow2`, its firmware,
manifest, SSH keys and `ssh/state.raw` together. Reuse the incremental caches
and single staging ELF/resource pair. For separate steps use `dev.sh build`,
`dev.sh stop`, `dev.sh deploy`, then start and verify. Deploy changes before
native verification. Report a stale or unavailable guest identity explicitly.
Use `dev.sh recover` while stopped to restore the previous system generation
after a failed deployment. Never duplicate the installed disk. See
[DEVVM-01](docs/architecture/sunlight-devvm-01.md) for evidence and limits.
Reserve live ISO builds for installer, bootloader, recovery or compatibility
work that needs them. Run focused regression tests; avoid one-off automation.
Use interactive SSH for guest commands and existing QMP facilities on
`dev/qmp.sock` for graphical verification. On shutdown timeout use the
guest's Shutdown action and confirm stopped. Never recreate missing identity
or reinstall automatically. The installed payload is independent of local
builds: never claim a source change was verified there without matching the
running installation and payload hashes to the tested build.

Preserve incremental caches; never automatically run cargo clean per task.
No per-milestone images by default, one-off Python tests or dedicated
screenshot scripts. Prefer shared tools and tests relevant to the changed
subsystem. Reserve fresh installs and broad matrices for explicit qualification.

## Independent desktop application development

For application-only edits use independent deployment by default whenever
`./tools/vm/dev.sh apps` reports support. The expanded loader covers
`system-monitor`, `files`, `calculator`, `text-editor`, `calendar`, `terminal`
and `voice-recorder`. Use `./tools/vm/dev.sh update files` (or separate
`build files` and `deploy files`). Use `version files` to compare base,
expected, selected and live hashes. Close existing instances normally,
reopen the listed executable through Run, then `./tools/vm/dev.sh verify files`.
Deployment changes future launches only. Use `rollback files`
and reopen for the prior selection. Check its live digest against deployed;
verify expects the last build. Use existing SSH/QMP and focused UI checks.

Use full `./tools/vm/dev.sh update --headless` for initial loader installation,
unsupported applications, kernel, ABI, shared dependencies, loader or system
resource changes. See [DEVVM-02A](docs/architecture/sunlight-devvm-02a.md).

## Build, Test, and Development Commands

- `./tools/run.sh --build` builds and launches the Alpha release. Use
  `--debug-build` for the previous development build or omit both options
  to reuse the existing ISO.
- `./tools/build.sh --release` packages the ordinary Alpha hybrid ISO with
  pinned SUNRES01 resources, demand-backed native main stacks, the contiguous
  adaptive Display arena, Ratatui Top, graphical Fira Code 14 px and Sunlight
  Symbols, negotiated listing icons and Sunrise. Keep sysfetch explicit,
  Tasks Monitor separate and foreground relay event-driven.
- `SUNLIGHT_PROFILE=compatibility ./tools/build.sh --release target/previous`
  restores embedded resources, eager stacks, fixed Display, legacy Top,
  MiniType and Classic. See [independent rollback](docs/architecture/sunlight-alpha-rollback.md).
  Build profiles serially. Bare Cargo and debug builds are not release packaging.
- `cargo build --package sunlight-kernel`: builds the kernel ELF using the
  configured `x86_64-unknown-none` target and linker script.
- `cargo check --workspace`: quickly type-checks all workspace crates.
- `./tools/build.sh`: builds the kernel, prepares a Limine ISO at
  `target/sunlightos.iso`, then launches QEMU with serial output.
- `./tools/test.sh`: runs the automated QEMU boot gate and verifies expected
  serial messages such as `[PMM]`, `[VMM]`, and `Phase 1 OK`.
- `./tools/disk.sh`: creates `target/sunlightos_disk.img`; this uses loop
  devices and requires `sudo`.

## Coding Style & Naming Conventions

Use Rust 2021 style with `rustfmt` defaults: four-space indentation, snake_case
modules/functions, CamelCase types, and SCREAMING_SNAKE_CASE constants. Keep
kernel-facing crates `#![no_std]` unless there is a deliberate architecture
reason to change that. Prefer small modules that match subsystem boundaries
already present in `kernel/src/`. The kernel denies warnings, so remove unused
items or gate unfinished code deliberately.

## Runtime installation

### SunApp-first distribution

Follow the [SunApp-First Distribution Policy](docs/packages/SUNAPP-FIRST-DISTRIBUTION.md)
for new ports and releases: **Port → Build → Package → Qualify → Publish →
Install**. Distribute every newly ported third-party application as an
independent SunApp through the official repository. Keep optional applications
and their application-specific icons and resources out of RAMFS, boot-seed
resources, and the base image; include those assets in the bundle. Every port
needs a reproducible build recipe, exact upstream version, license information,
compatibility metadata, and functional qualification of the packaged artifact.
Use the existing SunApp packaging, authorized installation, and repository
infrastructure for development and qualification. Only essential system
components may enter the base image, with documented architectural
justification. Preserve existing ownership, execution authorization, and
repository trust boundaries.

Classify installed executables by purpose. Keep the shell and essential
commands in `/bin`, essential administration in `/sbin`, other public commands
in `/usr/bin`, and other administration in `/usr/sbin`. Keep internal helpers
out of the default command search path. Follow the
[runtime hierarchy](docs/architecture/sunlight-filesystem-hierarchy.md) and
[installation mapping](docs/architecture/sunlight-installation-manifest.md).
Never publish a repository crate or staging directory as a command namespace.
Register both the filesystem entry and the executable source, declare explicit
parents, and verify both embedded and module profiles. Keep command names,
entry modes, capability and session checks, and boot ownership intact. Record
any compatibility spelling and its consumer instead of copying an ELF. Do
not add writable directories to the default command search path.

## Testing Guidelines

For live-image boot qualification use the QEMU gate in `./tools/test.sh`. Update
its `EXPECTED` messages when intentionally changing boot output. For pure Rust
logic in non-kernel crates, add normal `#[cfg(test)]` unit tests near the code
and run them with `cargo test --workspace` when the target supports it. Keep
boot tests deterministic and serial-output based.

## SunlightOS Native UI and Human Interface Guidelines

Use [semantic icons](docs/design/sunlight-icon-system.md) for standard actions.
Declare exact sizes in a consumer pack and keep color identity separate.
Avoid application-local font codepoints, duplicate geometry and viewer assets.

For graphical work only, read the [Sunlight HIG](docs/design/sunlight-human-interface-guidelines.md)
before creating or substantially changing an application, desktop surface
or native widget. Inspect existing widgets, themes, icons and reference
apps first. Avoid framework rewrites for isolated changes.

- Prefer Display-managed decorations. Preserve system control of the outer
  window for specialized and client-decorated surfaces.
- Follow the standard layout where useful: toolbar, left navigation, main
  content and optional right inspector. Prefer a top-right hamburger menu;
  retain professional menu bars where justified. Reuse actions across surfaces.
- Use theme tokens and native assets. Support light and dark themes,
  keyboard access and responsive layouts. Verify low-resolution usability.
- Limit CPU, memory, repaint and IPC costs. Respect capability boundaries,
  application lifecycle and the desktop shortcuts below.
- Use the HIG checklist. Capture genuine native screenshots for significant
  visual changes where possible. Document unsupported features, qualification
  gaps and justified deviations.

## Desktop lifecycle shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl+W | Close the active tab |
| Ctrl+Shift+T | Reopen a closed tab where supported |
| Ctrl+T | New tab |
| Ctrl+N | New window |
| Ctrl+Q | Request orderly application quit |
| Alt+F4 | Close the focused window through the title-bar close path |
| Ctrl+Tab | Next tab |
| Ctrl+Shift+Tab | Previous tab |

Display owns window close and routes application shortcuts to focused
clients. Use `sunlight_ui::DesktopShortcut` for application bindings and
preserve document confirmation, cancellation, and input owned by Terminal
PTY applications. Ctrl+W must not close a non-tabbed window. Desktop tests
must use the appropriate close action and verify window detachment and
process settlement. See [desktop shortcut testing](docs/desktop/lifecycle-shortcuts.md).

## Commit & Pull Request Guidelines

Recent history uses Conventional Commit-style subjects, for example
`feat: Phase 1 interrupts ...` and scoped prefixes such as `kernel:` or `init:`.
Use short imperative subjects and include the subsystem when helpful. Pull
requests should describe the changed subsystem, note boot/test results, mention
new dependencies or privileged tooling, and link related issues. Include serial
output snippets for kernel boot behavior changes.

## Security & Configuration Tips

Do not commit generated artifacts under `target/`, downloaded Limine sources, or
local disk images. Keep privileged operations inside scripts explicit, especially
loop-device, mount, and `sudo` usage. Toolchain and linker behavior are defined
by `rust-toolchain.toml` and `.cargo/config.toml`; update both with care.

## Golden Fish and Rapid Rabbit development

For HTML, DOM, styles, layout, paint, or SunJS fixture behavior, read the
[engine architecture and qualification boundaries](docs/browser/GF-HARNESS-01.md)
and locate the nearest [regression fixture](tools/golden-fish-test/fixtures/).
Add or update a focused fixture for the intended behavior. Run it with
`golden-fish-test run`, examine the actual DOM, styles, layout, or pixels, then
run the supported suite and record changed capabilities and known limitations.
Keep unsupported cases explicit. Review PNG reference changes against actual
pixels and geometry before replacing an expected image.

Use headless qualification for changes fully covered by the document
pipeline. Also run Rapid Rabbit's integrated smoke tests when changing
browser integration, including navigation, tabs, input routing, or compositor
presentation. Keep ordinary page scripting and the explicit SunJS fixture
bridge within their existing admission boundaries. Every browser-facing
capability change must include a focused negative security regression covering
origin, document lifecycle, native capability, or resource authorization as
applicable. Do not qualify general untrusted browsing from API-level tests
alone.

After focused GF-HARNESS-01 regressions, run the relevant
[fixed rendering targets](docs/browser/GF-RENDERING-TARGETS-01.md) and
compare with the preserved baseline. Review visual, structural and
interaction differences, and record compatibility changes separately from
performance. Keep reviewed references and earlier browser identities
available when a new fixture or reference version is adopted. Use observed
target failures to improve reusable engine behavior under the existing
HTML, CSS, DOM and browser security contracts.
