# SUNTERM-01B · ChronosView

**PARTIAL · 2026-12-29.** Real DOS Navigator 1.51 ran in two embedded sessions on the isolated installation. [Machine-readable gates and build identities](SUNTERM-01B-results.json) accompany [native evidence](sunterm-01b-evidence/). Hold SUNTERM-02 production integration until the input, resize and performance gaps below are addressed.

[Standalone](sunterm-01b-evidence/baseline.png) · [Fit](sunterm-01b-evidence/fit-final.png) · [Original](sunterm-01b-evidence/original-final.png) · [Integer](sunterm-01b-evidence/integer-final.png) · [Two sessions](sunterm-01b-evidence/dual-final.png)

## Audit and boundaries

* The checkout began at 670df4247880ef7e96afb131a560cc648070e512 with local SUNTERM-01A, SunApp and Windows work. [01A](SUNTERM-01A.md) has a working companion crate, broker adapter and Linux PTY. Its native launch, dual shell, hide, reopen and production smoke passed. It reports an early lost character, incomplete transport failure and physical keyboard coverage, and a polling limitation. Chronos reuses the companion-crate pattern, App, Event, Rect, Canvas and host-owned panes. A TTY grid would miss direct video stores.
* In chronos-core, Runtime owns the real-mode CPU, 1 MiB guest address space, DOS process/EXEC state, drives, BIOS, mouse and keyboard state. The text surface decodes B800:0000 character/attribute words. Mode 13h uses A000 memory with dirty rows and DAC generations. INT 10h exposes a BIOS font and cursor shape. The only modeled text screen is 80×25. Font queries for 8×8 do not imply 50 rows. INT 33h uses guest-selected ranges. The keyboard translator tracks physical make, break and modifier sides. The runtime can wait for input, yield to an INT 28h timer, stop or trap.
* sunlight-chronos/src/main.rs owns bundle argument parsing, capability-limited imports and overlay persistence, scheduling, window and diagnostics. The standalone 840×592 client has a 48 px title/subtitle band, 24 px footer, 18 px outer pad and 6 px inset. Its 720×400 text origin is (60,108). It paints 9×16 Fira Code cells via display_char and a custom palette. [The baseline](sunterm-01b-evidence/baseline-down.png) shows dots and question marks at borders. Graphics cache converted rows, with integer enlargement and a software pointer. The baseline was captured on the unchanged standalone app after isolated provisioning, before publishing the demo. [DN-29](../audit/chronos-dn/dn-29/README.md) already demonstrated native selection and exit. All 66 DN-27 hashes matched here.
* Native Display owns decorations, input authorization and close. Window interleaves display polls with bounded local ticks. Linux Wayland maps xdg surfaces onto SHM buffers and translates xkbcommon presses. Its current keyboard adapter omits releases. Both paths can rotate buffers. The demo redraws complete panes on requested frames. A host with preserved canvas contents can reuse text cells. No kernel changes, new service, direct device access, Terminal source dependency or modified guest binary.
* The demo reads the fixed DN-27 program list, SUNSH and SUNMINE via ordinary read-only file APIs. Each open creates an independent in-memory C drive, no host documents and no writeback. This is a development fixture loader. Future production launchers must retain SunExec admission, bundle permissions, storage policy and lifecycle. Based on Dos Navigator by RIT Research Labs. See [fixture provenance](../apps/dos-navigator.md).

## Integration

Use the no_std plus alloc [companion](../../sunlight-ui-chronos/src/lib.rs). This example assumes a host-authorized, initialized runtime. Retain the view between frames.

```rust
use sunlight_ui::{Canvas, Event, Rect};
use sunlight_ui_chronos::{ChronosView, Runtime, Session};

fn mount(runtime: Runtime, bounds: Rect) -> ChronosView {
    let mut view = ChronosView::default();
    view.layout(bounds);
    view.attach(Session::new(runtime));
    view.focus(true);
    view
}

fn step(view: &mut ChronosView, event: Event, now_ms: u64) -> bool {
    let redraw = view.update(event);
    if let Some(session) = view.session_mut() {
        session.pump(now_ms);
    }
    redraw || view.needs_paint(now_ms)
}

fn draw(view: &mut ChronosView, canvas: &mut Canvas, bounds: Rect, now_ms: u64) {
    view.layout(bounds);
    view.paint(canvas, now_ms, false);
}
```

* Route shortcuts first, call focus(false) on the previous target, then focus(true) on the new target. Forward pointer loss and focus loss even during drags. Native hosts should enable Window::use_physical_keyboard_controls. The guest receives BIOS words, committed ASCII and modifier snapshots. A release updates state without queuing a duplicate word. No global grab. Observe Session::status for exits and traps. Session::display provides the immutable runtime, including video_mode_generation, video_mode, cursor and mouse. viewport returns the current destination. Take the session with detach before dropping a view to preserve it. attach returns the previous session. into_runtime returns ownership to the launcher. Dropping an attached session frees it.
* Schedule every session with a monotonic clock. Use the minimum Session::timeout across guests capped at 200 ms for blink and input. Each pump runs at most 2048 instructions with a 16 ms cooperative timer. Running presentations coalesce at 16 ms. A stopped guest can flush immediately. show(false) releases input and discards presentation caches. Continue pumping according to host policy. Restore, focus separately and invalidate the host rectangle. Invalidate after changing geometry, scale, padding or attachment. Clear the old bounds when moving a widget.
* Fit defaults to centered nearest-neighbor 720×400 text and 4:3 presentation of the 320×200 VGA raster. Text keeps the established cell aspect. Original centers native pixels with symmetric clipping for small panes. Integer selects the largest whole factor or Fit below 1×. AdaptiveText resolves to Fit. No fabricated rows or BDA changes. Padding defaults to zero. Empty, oversized or unrepresentable layouts are rejected. The inner clip and the full centered destination determine mouse mapping, including clipped Original. Black letterboxing belongs to unused pixels only.
* The renderer uses the runtime's [CC0 CP437 font](../../chronos-core/fonts/README.md), VGA line-character ninth column, classic 16 colors, background intensity, 500 ms blink phases and cursor scanlines. The display is synchronous, with no queued frame references after detach. A fresh cache, palette or mode change forces graphics conversion. Retained text compares glyph, decoded colors and cursor per cell. Retained mode requires the previous frame at the same location. The high-level App API has no per-widget damage callback.

## Reproduction and safeguards

Only the new private .sunterm-01b-vm was used. The daily installation, SUNTERM-01A and SUNINPUT VMs were left alone. Created an empty 16 GiB disk with 4 GiB RAM, 2 vCPUs, TCG, UEFI, VirtIO 1280×800 and private loopback port 22952. Installed the initial SSH build with no version bump, saved a stopped installed snapshot, then built, deployed and verified generation 1. Boot media 0, installation 6305b81d-5f3f-4a7e-903d-29a557fe106c. No deployment storage or synchronization failures were observed.

```sh
export SUNLIGHT_VM_DIR="$PWD/.sunterm-01b-vm"
tools/vm/dev.sh status
# Start this existing VM if stopped, then verify the running identity.
tools/vm/dev.sh verify
SUNLIGHT_CHRONOS_VIEW_DEMO=1 tools/vm/dev.sh update terminal
# Open Run with Super+R, type terminal and press Enter.
tools/vm/dev.sh verify terminal
# Close with Alt+F4 and wait for process retirement.
tools/vm/dev.sh rollback terminal
# Rollback selects the previous bank. Check it before any further rollback.
# Reopen terminal and compare the selected and live hashes.
tools/vm/dev.sh version terminal
```

The opt-in build uses the existing development Terminal bank only at this exact private VM root. It builds the separate chronos-view-demo binary. Normal builds retain the Terminal. Capture the scene device using tools/empires_m1_qmp.py with the isolated dev/qmp.sock and hmp -- screendump ABSOLUTE_PATH -f png scene. Set QMP_DISPLAY_DEVICE=scene for goto. The default VGA head can show a stale boot splash.

[Demo](../../sunlight-ui-chronos/src/demo.rs) controls use Ctrl+Alt with digits. 1 Original, 2 Integer, 3 Fit, 4 AdaptiveText fallback, 5 split or collapse, 6 change target, 7 hide or restore, 8 close or reopen, 9 release input, 0 start Mines in an empty pane. Click to focus or reacquire. Ctrl+Q and Alt+F4 close the host. A collapsed second guest continues running. No production tabs or profiles.

```sh
host=x86_64-unknown-linux-gnu
cargo test --target "$host" -p chronos-core -p sunlight-chronos -p sunlight-ui-terminal -p sunlight-terminal
cargo test --target "$host" -p sunlight-ui-chronos --features hosted
cargo test --target "$host" -p sunlight-ui-chronos --features hosted --bin chronos-view-demo profile -- --ignored --nocapture
cargo test --target "$host" -p sunlight-ui-chronos --features hosted --bin chronos-view-demo qualification::wayland -- --ignored --nocapture
cargo run --target "$host" -p sunlight-ui-chronos --features hosted --bin chronos-view-demo
```

## Observations

| Gate | Result | Native or host evidence |
| --- | --- | --- |
| Standalone regression | PASS | Native PIDs 49 and 56 both exited with code 0. [Repeat run](sunterm-01b-evidence/standalone-active.png). Host core 205 passed, 1 ignored. Standalone 38 passed. |
| Embedding and visual fidelity | PASS | [Fit 960×540](sunterm-01b-evidence/fit-final.png) shows a 960×533 destination. Borders, panels, selection, names, function row and prompt fit without a second header. Original and Integer both use 720×400 at this size. Host verified 2× and clipping. The native screen cannot fit 1440×800 inside its work area. |
| Keyboard | PASS | [Down](sunterm-01b-evidence/down.png), [directory](sunterm-01b-evidence/directory.png), [Tab](sunterm-01b-evidence/tab.png), [F10](sunterm-01b-evidence/menu.png), [Ctrl+F3](sunterm-01b-evidence/shortcut.png), [Alt+X](sunterm-01b-evidence/quit.png). Host BIOS tests cover navigation, Enter, Escape, Tab, Backspace, Alt, Ctrl, F10 and Shift breaks. |
| Directory round trip | PARTIAL | Down and Enter entered [COLORS](sunterm-01b-evidence/colors-final.png). Enter on the parent entry left [the same path](sunterm-01b-evidence/parent-final.png). [Backspace](sunterm-01b-evidence/ascent-final.png) and Ctrl+PgUp also left COLORS visible. A cd command briefly showed the launcher failure before the panels returned. Do not count this as successful ascent. |
| Native pointer | PARTIAL | [Click in Navigator](sunterm-01b-evidence/mouse.png) left COLORS selected. [Down moved to ENG](sunterm-01b-evidence/after-mouse.png). Navigator left the driver cursor hidden and logged zero INT 33h state queries. Runtime deliberately rejects such text-mode input. [Mines](sunterm-01b-evidence/mines.png) requested the driver. [Right-click at (679,248)](sunterm-01b-evidence/flag.png) placed F in cell (31,3) and changed 10 to 09. The black 0xDB foreground on 0x70 covered cells blends into black surroundings, unlike the standalone font substitution. This is a pointer check only. |
| Visibility | PASS | [Hidden](sunterm-01b-evidence/hidden-final.png), [restored](sunterm-01b-evidence/restored-final.png) with COLORS retained. Frames stayed at 104 from 632080 to 637080 ms. Guest CPU remained active. |
| Two guests | PASS | [Different directories](sunterm-01b-evidence/dual-final.png), [right input](sunterm-01b-evidence/focused-final.png), [left click and Down](sunterm-01b-evidence/dual-click.png), [per-pane Original clipping](sunterm-01b-evidence/dual-scale.png), [right closed](sunterm-01b-evidence/closed-final.png). Layout changes split a shared width evenly. No draggable divider. |
| Exit and reopen | PARTIAL | Natural Alt+X and Y led to [SUNSH](sunterm-01b-evidence/prompt-final.png). Closed the shell and [reopened Navigator](sunterm-01b-evidence/reopened-final.png) in PID 55. SUNSH is a fresh runtime. Launching DN.COM under SUNSH displayed “Not able to run DN.PRG” because Runtime::exec allows one child level. No nested EXEC or shared storage was added. |
| Responsive sizing | PARTIAL | [Maximized 1278×735](sunterm-01b-evidence/max-final.png), [restored](sunterm-01b-evidence/return-final.png), [888×468](sunterm-01b-evidence/compact.png), [672×300](sunterm-01b-evidence/small.png). Earlier build reached resize generation 15. Selection survived. Small glyphs lose strokes below 1×. No continuous native latency trace. |
| Adaptive Text and fullscreen | BLOCKED | No runtime 80×50 setter. No fullscreen action in the shared WindowAction interface. Maximization was tested separately. |
| Wayland | PARTIAL | Private kwin_wayland --virtual --no-lockscreen compositor, separate runtime and D-Bus. Real DN, 10 drawn frames, 2600 events. The smoke injected toolkit events, asserted keyboard selection, hid/restored, changed canvas width and exercised Mines mouse delivery. Physical Wayland events, key-up fidelity and compositor-driven resizing remain open. Two UI Wayland regressions passed. |
| Terminal regression | PASS | Production host tests 31, TerminalView 5 unit and 8 integration. Existing SUNTERM-01A changes preserved. |
| HIG | PARTIAL | Standard Display frame and close, no custom icons, no host chrome in the widget. Guest colors stay fixed across themes. Host empty-state text uses theme colors. Dark desktop tested. Light theme, touch, low-resolution desktop and logout were not qualified. |

## Resource and reliability results

[Serial extract](sunterm-01b-evidence/native.log.txt) uses guest milliseconds and process CPU basis points of total machine capacity. Samples are approximate TCG observations. PID 52 was the first verified demo. PID 55 added diagnostics, explicit resize invalidation, same-pane focus preservation and the Mines fixture. Screenshots ending in -final plus mines and flag are PID 55. Other demo shots are PID 52. Standalone images are independent. The unmodified standalone was sampled again with the empty demo observing public telemetry.

* Standalone PID 56 used 9,498,624 private bytes. Samples near idle and navigation were 10.51% and 11.01%. Demo PID 55 used 17,195,008 private bytes with its 16 MiB arena. One guest showed 8.89% at 606810 ms and 10.39% around navigation at 617010 ms. Dual samples reached 15.68%. Empty demo samples settled at 0.05–0.09%. DN polls its CPU even without user input. Samples span mixed phases and cannot establish a speedup.
* One guest requested 3,610,832 live bytes including a 16,000-byte text cache. Hidden and restored readings differ by 16,000. Two used 7,221,262. Returning to one left 3,610,430, SUNSH used 1,077,204 and closing all left zero live allocations, zero requested bytes and zero failures. The heap arena remains mapped until process exit. Mode 13h uses a lazy 192,000-byte RGB cache. Frame count includes host repaints. Around idle it advanced by ten in five seconds.
* Hosted Linux [profile](sunterm-01b-evidence/profile.txt) measured 192 bytes inline per view, including the optional 32-byte session slot. Boxed runtime 4752 bytes excluding owned data. DN reached the function row after 4,507,648 instructions in 85.23 ms. 10,000 execution slices took 401.46 ms. 100 full 960×540 canvas paints took 166.69 ms (about 600/s), 100 unchanged retained paints 1.33 ms. Median/p95 over 200 resize paints were 1118/1608 µs. Thirty arrow-to-changed-cell plus retained paint samples were 635/644 µs. These omit window presentation and device latency. RSS and descriptors stabilized at 6696 KiB and four at every tenth cycle through 100 fresh DN loads, first slices and detaches.
* Eight integration tests plus the DN boot test passed. The lifecycle test creates and exits 100 interactive guests with 400 resize/scale transitions. Additional tests cover 200 focus changes, held Shift cleanup, hidden B800 writes, pending exit, failure isolation, invalid dimensions, blink, CP437 lines, 13h framebuffer transitions, mapping and capture release. Wayland and profiling ran separately. Native stress at those counts, baseline presentation timings, native frame-time percentiles and physical input latency remain unmeasured.

**Recommendation.** Continue toolkit-level work with both views. Hold production SUNTERM-02. Resolve the 01A startup input and transport failure gaps, verify directory ascent and decide how to present the single-level EXEC limitation. Repeat native pointer, resize, lifecycle and latency qualification before production adoption.

## Settlement

[Native log](sunterm-01b-evidence/native.log.txt) and [host regressions](sunterm-01b-evidence/tests.txt) record both verification scopes. Closing PID 55 released 4203 frames. Rollback selected the earlier demo in bank 1, verified live as PID 59. After closing that instance a second rollback selected bank 0. [Production Terminal](sunterm-01b-evidence/production.png) PID 63 matched the base digest, showed its shell prompt and released 4834 frames on Alt+F4. Generation 1 passed post-desktop SSH verification. VFS reported settlement before ACPI S5 and the isolated VM is stopped.
