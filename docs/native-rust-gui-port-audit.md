# Native Rust GUI port audit: Iced and libcosmic

**Verdict: Iced first, with a small SunlightOS shell around the widgets and CPU renderer.** The native SDK already exposes a real window, a writable CPU canvas, input, resize, close, and frame submission. Stock Iced's Winit platform gate excludes the native target. Libcosmic can omit its desktop shell, but its widget build retains more configuration, theme, localization, and asset dependencies.

The audit inspected the working tree at `ffd522f021617fa53af69868b08b4edcbecbf00f`, including existing local changes. It inspected source and existing ELF files; it did not build either toolkit or boot a guest. Historical guest evidence is identified separately.

## Native reference path

| Stage | Source evidence |
| --- | --- |
| Build and package | `tools/build.sh:27` sets user linker flags and `tools/build.sh:99` builds the Calculator for the workspace's `x86_64-unknown-none` target. `kernel/src/main.rs:415` embeds the ELF, `sunlight-fs/src/ramfs.rs:2237` publishes the launcher, `kernel/src/process/spawn.rs:2219` resolves it, and `services/sunlight-vortex-shell/src/main.rs:2378` maps the menu item to `/bin/calculator`. |
| Create and draw | Calculator's `_start` connects and runs the window (`sunlight-calculator/src/main.rs:576`); its label font and widget event handling are at lines 367 and 497. `Window::connect_with_flags` resolves `display_server`, sends `CREATE_WINDOW`, and maps the returned SHM capability (`sunlight-ui/app.rs:401`). `Window::canvas` lends a mutable slice, dimensions and pixel stride (`sunlight-ui/app.rs:1038`, `sunlight-ui/paint.rs:14`). |
| Deliver input and resize | `Window::poll_event_timeout` takes a synchronous `EVENT_POLL` snapshot. Left release becomes `Event::Click`; press is a separate event. `poll_window_snapshot` maps the replacement surface, updates geometry, stride and generation, frees the old mapping, and exposes `WindowEvent::Resized` (`sunlight-ui/app.rs:562`, `sunlight-ui/app.rs:665`, `sunlight-ui/app.rs:729`). The default loop redraws on resize or application request. |
| Submit and present | `Window::commit_reply` and `present_pending` publish a full frame or negotiated, generation-tagged damage. The SDK copies from the hidden half when present (`sunlight-ui/app.rs:820`, `sunlight-ui/app.rs:858`). Display owns composition and output (`services/sunlight-display/src/main.rs:9694`, `services/sunlight-display/src/main.rs:10458`, `services/sunlight-display/src/main.rs:4000`, `services/sunlight-display/src/main.rs:5304`). The app should use the SDK, and a commit reply by itself does not prove scanout. |
| Close and idle | The SDK checks close or window invalidation; `Window::drop` sends best-effort `CLOSE_WINDOW` and releases SHM and the idle endpoint (`sunlight-ui/app.rs:1145`, `sunlight-ui/app.rs:1344`). Calculator explicitly exits and skips Rust destructors; use normal main return as in `sunlight-docview/src/main.rs:8`. On empty snapshots the SDK blocks for the remaining timeout and then emits `Tick` (default 200 ms). This is timed blocking with periodic input snapshots; input does not have a demonstrated immediate wake path. |

## Rust build and runtime

The std userspace target is `x86_64-sunlightos`, defined by `tools/targets/x86_64-sunlightos.json`. It uses `rust-lld`, `services/user-space.ld`, static relocation, System V x86-64 with x87/SSE2, and aborting panics. `tools/build_native_std.sh` stages the pinned overlay and builds real `std` and `panic_abort` with their `core` and `alloc` dependencies. `sunlight-libc` supplies the native startup path. The kernel selects the ELF personality and loads program segments (`kernel/src/process/spawn.rs:257`, `kernel/src/process/spawn.rs:556`, `kernel/src/process/elf_loader.rs:1138`). Calculator is a separate freestanding baseline; the native Document Viewer is the relevant std GUI reference.

Observed commands and results:

- `rustc -Vv`: `1.98.0-nightly`, commit `8954863c81df429ebf96ea38a16c76f209995833`, matching the overlay pin.
- `rustc -Z unstable-options --print cfg --target tools/targets/x86_64-sunlightos.json`: `target_os="sunlightos"`, ELF, and no `unix` cfg or Unix target family.
- `readelf -h -l target/x86_64-unknown-none/release/calculator` and `readelf -h -l target/x86_64-sunlightos/release/sunlight-docview`: both existing artifacts are ELF64 `EXEC` with `LOAD` segments and no `INTERP`.

[Native std and Hayro](native-std-foundation.md) records earlier guest evidence for startup, allocation, clocks, TLS, threads, futex synchronization, and CPU rendering. It does not qualify arbitrary Unix libc, Linux syscalls, native libraries, or OS-specific events and file APIs on this target.

## Pinned toolkit paths

### Iced

The inspected published `iced 0.12.1` identifies revision `992572910aa33a2b2ac1ba9621b5dfeddfedb876`. The cached release-family sources inspected separately were `iced_widget 0.12.3`, `iced_runtime 0.12.1`, `iced_tiny_skia 0.12.1`, and `iced_winit 0.12.2`. These are source references, not the result of resolving a native lockfile.

- Stock control: defaults off, `fira-sans` on. The top-level manifest still requires `iced_winit/application`. Winit `0.29.15` sets platform aliases in `build.rs` and excludes this target in `src/platform_impl/mod.rs:67` with `compile_error!`. A parallel build could report a dependency failure before Winit.
- Port: use core/widgets/runtime and CPU rendering, omit Winit, GPU, optional image/SVG and optional async integrations. `iced_runtime/src/user_interface.rs` exposes `build`, `update`, `draw`, and `into_cache`, usable with a no-op clipboard. The runtime enables a futures thread pool feature; avoid async work and check the thread dependency in the resolved target build.
- `iced_tiny_skia/src/backend.rs` exposes `Backend::draw`, but its Softbuffer window module and `softbuffer = "0.4"` dependency are unconditional. The defaults of inspected Softbuffer `0.4.8` enable X11/Wayland/KMS dependencies under a negative platform predicate that matches SunlightOS. That can reach `rustix`, whose non-Linux branch selects the libc backend. No native SGP Softbuffer backend was found. Cargo feature unification cannot remove a dependency's defaults from the consumer.
- `iced_graphics/src/text.rs` embeds Fira Sans with `fira-sans`. Select it explicitly or supply embedded font bytes. Cosmic Text `0.10` defaults to std, Swash and font configuration. Unix fontconfig code is target-gated, `memmap2` selects a stub on this target, and `sys-locale` has a fallback. Use in-memory font data and avoid filesystem discovery and mapping in the demo.

### libcosmic

Inspected libcosmic revision `b126d48f19c658ee51058606ef1d65f783c9e74d` and its `pop-os/iced` gitlink `0fd022eb8c086ca9c6a0312adb2e0597977beb25`. The proposed build uses `default-features = false` with no added features. Its manifest still selects Iced `advanced`, `image-without-codecs`, `lazy`, `svg`, `web-colors`, and `tiny-skia`, plus widget `canvas`.

- `src/lib.rs:107` gates `app`, `Application` and `ApplicationExt` on Winit, so the stripped build retains widgets, layout, theme and renderer but loses the stock application runner.
- Target-gated D-Bus and freedesktop dependencies are excluded by the lack of `unix`; applets, portals, desktop/process helpers and Tokio can be omitted. `cosmic-config`, `cosmic-theme`, localization, and image support remain. `cosmic-config/Cargo.toml` unconditionally includes `notify` and git `atomicwrites`; their native behavior and the full target link are unverified.
- The host `build.rs` generates bundled icons for non-Unix targets and needs the `cosmic-icons` submodule. An incomplete checkout fails there. With assets present, the first target compiler failure is unverified. The Iced fork's TinySkia still depends on the forked Softbuffer `cosmic-4.0` tag. `src/font.rs` selects a themed face name but does not supply the font bytes.

## Route comparison and patch ownership

1. **Existing backend:** [The authenticated Helios Wayland endpoint](apps/helios-qt-production-wayland.md) has historical evidence of two visible SHM frames from its wire client, and the same report records a Qt client stopping in dispatch before its first frame. A Linux-target Iced Wayland control would use Winit's loop, the Wayland socket/callbacks for input and wakeups, and Softbuffer for SHM. That would be useful compatibility evidence but would not satisfy the native milestone. No sufficient native X11 or stock Winit backend was established.
2. **Native shell (recommended):** keep the loop, widget cache, cursor state and redraw flags in the demo. Translate native press and left-release click to the Iced button sequence. Handle ownership and resize before rebuilding layout. Empty ticks should do no rendering. Use SDK timed blocking; add an SDK/display wake contract only if a demonstrated future need requires it.
3. **Backend port:** Winit would own the main loop and need native window/events, a wakeable event-loop proxy and redraw scheduling. Software presentation would still need a native presenter or Softbuffer backend. This adds framework maintenance beyond the counter; reconsider if multiple apps need stock Winit APIs.

| Priority | Proposed work and owner |
| --- | --- |
| Build | Toolkit adapter/upstream: bypass `iced_winit`, separate the window module and Softbuffer dependency in `tiny_skia/Cargo.toml` and `tiny_skia/src/lib.rs`, and gate the renderer wrapper if it imports the window module. Try binding widgets directly to TinySkia if the types allow. Pin the small feature patch and avoid a permanent shell fork. Escalate a toolchain gap only if the reduced build isolates one. |
| Launch | Demo packaging/native runtime: follow `tools/build_docview.sh` and the native embedding at `kernel/src/main.rs:490`. Prove startup with the native CRT and normal process exit before testing windows. Use normal launch resolution and verify session access to `display_server`; log and exit on failure. No additional loader blocker was found. |
| First window | Demo shell: proposed `tools/iced-native-counter/src/{main,shell,pixels}.rs`. Keep pixel conversion and event translation local. Start opaque at scale 1. Native words are XRGB/straight ARGB (`0xAARRGGBB`, BGRA bytes on little-endian) with a pixel stride; TinySkia storage is tightly packed and premultiplied. Iced 0.12's Softbuffer route reverses channels in `backend.rs:780`; verify red, blue, white and glyph edges to avoid a second swap. Copy rows using actual stride, force opaque alpha, release the canvas borrow before committing, and discard old dimensions and storage on resize. Start with full commits. |
| Deferred | SDK or toolkit maintainers: damage/zero-copy optimizations, richer wakeups, clipboard, IME, accessibility, portals, applets, audio, GPU and transparency. Promote demo code into the public SDK only once a reusable API need is demonstrated. |

## First experiment and acceptance

The first expected stock failure is Winit's target gate. In a disposable checkout, use the existing wrapper with a one-button Iced control and a pinned lockfile: proposed `bash tools/build_native_std.sh check --locked -p iced-native-counter`. Then check the reduced widget/runtime/TinySkia graph with Softbuffer excluded and link a renderer-only native binary. If that exposes an unavoidable unsupported runtime primitive, make that named prerequisite the first task. Prefer libcosmic only if a locked native widget build shows a smaller patch and runtime footprint.

Existing commands below were **not run** in this audit:

```bash
RUSTFLAGS='-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone' \
  cargo build --locked -p sunlight-calculator --release --target x86_64-unknown-none

qemu-system-x86_64 -cdrom target/sunlightos.iso -m 1024 -smp 2 -serial stdio
# In the authenticated desktop, open Calculator or run /bin/calculator.

bash tools/build_docserv.sh
DOCVIEW_BACKEND=native bash tools/test_docview_launch.sh
```

The existing ISO may predate the audited sources. The viewer gate packages `target/docview-launch-test.iso` with `key_inject,native_document_viewer` and runs `tools/docview_launch_gate.py`; its dialog-request marker does not qualify counter interactions. The ordinary full packaging command, `bash tools/build.sh`, auto-updates tracked versions and was left unrun.

Proposed guest sequence, using a QMP/serial gate modeled on `tools/docview_launch_gate.py`:

1. Build and launch the native ELF in a no-window mode; require native personality, a startup marker and zero exit.
2. Present a red/blue/white test pattern in the native SDK canvas; verify the actual window with a QMP screenshot.
3. Draw the Iced button and readable `Count: 0` in that window using bundled fonts. Offscreen rendering is diagnostic only.
4. Send press/release on the button; require one widget message and captured `Count: 1`. Click outside and require the count to stay at one.
5. Resize through the window manager; verify new surface dimensions, layout and preserved count. Close via window decoration and require window removal and zero process exit.
6. During a quiet interval, record polls, commits and blocked or scheduled CPU time. Require bounded snapshots, no extra commits and time spent blocked. Send another click to show input still makes progress.
