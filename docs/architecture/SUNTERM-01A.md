# SUNTERM-01A · TerminalView

## Pre-change audit

Baseline 670df4247880ef7e96afb131a560cc648070e512 with pre-existing local changes in the workspace manifest and lock, SunExec, SunApp catalog, sunpkg, SunShell and untracked Windows fixtures. Host Linux nightly 1.98.0 8954863c8. The Terminal and TTY host tests passed 31 and 50 respectively. The existing terminal_preview_and_small_window_clipping test exported 900×580 shell and Top frames to target/sunterm/baseline-{shell,top}.ppm. These are synthetic host frames. The unstripped Terminal test executable was 30,097,792 bytes. The two suites took 4.557 s including build.

* services/sunlight-terminal/src/main.rs owns up to six tabs. Each has a grid, scroll offset, shell PID, OSC 9001 parser and separate footer editor/history. A bounded tick-driven spawn sequence creates a broker session, disables canonical echo, attaches a slave, spawns and registers the foreground process. The active tab receives keys, including foreground control bytes. Wheel input changes the offset. The viewport compares painted cells and cursor state, uses MiniType or Fira Code plus optional symbols, and lacks pointer selection and clipboard routing. All tabs drain on ticks (16 ms idle, 1 ms streaming, 4 ms drain budget). Hangup precedes SIGTERM fallback.
* sunlight-tty/src/{grid,vt100}.rs already own fragmented UTF-8, CSI, SGR (bold, inverse, underline, indexed and RGB), cursor visibility, delayed wrap, alternate screen and 64 preallocated history rows. Baseline resize discards history. Unicode mode carries double-width continuations and one mark. No scrolling margins or bracketed paste state. Reuse this core and extend its parser.
* /bin/sshl is Sunlight Shell, /bin/sh its alias, /bin/sshlN the internal numbered route. ssh is a separate client. sunshell/src/main.rs binds the foreground owner, waits on WAIT_SLAVE_READABLE, runs commands and emits OSC prompts for the footer. Its existing stream echo path is tied to SSH build flags and login checks. Local embedding needs the stream presentation with local login policy. Session Manager and the PTY broker retain authorization, generation, role capabilities, signal and lifetime checks. The kernel retains the TTY rings and privileged process operations. Master reads use bounded IPC with optional shared memory and an inline fallback. There is no master-ready wait in the UI loop.
* Sunlight UI uses App, Event, Rect, Canvas, Theme and caller-owned widget state. Display routes focus and input to SGP Window. The Linux xdg-toplevel runner polls Wayland, draws SHM buffers and optionally translates xkbcommon events. Both expose Tick deadlines. app.rs dispatches desktop shortcuts before raw keys. clipboard.rs provides native service access and bounded wl-copy/wl-paste integration. Keep clipboard actions user-initiated. The Wayland translator lacks several navigation, Alt and function keys.
* A companion library follows sunlight-ui-media. sun-font depends on sunlight-ui and sunlight-tty reaches it through sunlight-uac, so putting those dependencies into the base toolkit would cycle. Extract shared native transport, shell launch and glyph painting. Keep the existing app's footer, spawn scheduling, chrome, cache and tab policy private.

## Public API and ownership

Add `sunlight-ui-terminal` alongside `sunlight-ui`. The library is no_std plus alloc. The default `fira` feature enables the shared Fira Code painter and optional symbol masks. Disable defaults for MiniType only. Enable `native` for the broker client or `hosted` for Linux PTYs and Wayland keyboard support. The development host additionally enables `demo`. No dependency on the Terminal binary, new service, permanent command, launch marker, or new capability is required.

```rust
use sunlight_ui::{Event, Rect, Canvas, Theme};
use sunlight_ui_terminal::{Error, Terminal, TerminalSession, TerminalView};

fn dispatch<S: TerminalSession>(
    view: &mut TerminalView, terminal: &mut Terminal<S>, event: Event,
) -> Result<bool, Error> {
    match event {
        Event::Tick => terminal.pump(),
        _ => view.update(event, terminal),
    }
}

fn paint<S: TerminalSession>(
    view: &mut TerminalView, terminal: &mut Terminal<S>,
    canvas: &mut Canvas, bounds: Rect, theme: &Theme,
) -> Result<(), Error> {
    terminal.resize(view.layout(bounds))?;
    view.draw(canvas, theme, terminal.core());
    Ok(())
}
```

Construct a view with `TerminalView::new(PilotFont::new(14))` or `TerminalView::new(None)`. Fira supports 12, 14, 16 and 18 px. Set `palette = Some([…; 16])` for custom ARGB ANSI colors. Slots 0 and 7 double as background and foreground. The default palette follows the two standard Sunlight themes. The focused view shows a border and a block cursor when the core enables it. The renderer clips cells inside the inset surface and repaints on demand. A caller presenting fresh Wayland buffers need not retain prior pixels. Production Terminal retains its incremental paint cache.

Use `let size = view.layout(bounds)` with a nonnegative client rectangle. The application opens a backend at this size, then calls `Terminal::new(backend, size)?` and `view.set_focus(true)`. The native caller passes the resolved PTY capability to `native::NativePtyBackend::open(cap, size, Some(14))`. The backend passes the issued slave authority to the existing numbered shell route. The explicit local stream flag selects the existing stream prompt and password-aware echo after local account initialization. It does not opt into SSH login. The hosted caller supplies a Command to `hosted::LinuxPtyBackend::spawn`. See [the executable example](../../sunlight-ui-terminal/examples/terminal_view.rs) and [shared host](../../sunlight-ui-terminal/src/demo.rs).

Keep the Terminal owner alive when detaching the view. Deliver ticks to every session regardless of visibility. The core retains bounded screen state even without paint. A transfer drains up to 4096 bytes and attempts one short write. Input is accepted atomically into an 8192-byte queue or returns Backpressure. Do not retry an uncertain transport failure as a new keystroke. Exited carries the exit code when available. Stop scheduling failed sessions, report the error and explicitly close the owner. Native close uses generation-qualified CLOSE_SESSION and scoped SIGTERM fallback. Hosted close drops the master and waits for the direct child. Neither view destruction nor focus changes close a session.

Wayland hosts should return borrowed live master descriptors from App::wayland_inputs. The runner wakes on readiness or timeout. The demo uses a 60 s fallback when idle, shorter deadlines for queued input and child settlement. Native uses existing timed SGP polls, 100 ms idle, 8 ms streaming and 4 ms with input queued. These deadlines are a compromise until a master-readiness event can wake the same UI wait. No thread per widget or timer inside the widget.

## Interaction and limits

Broadcast pointer and window focus events to sibling views. Handle toolbar events first. Each view filters text and physical keys by focus. Return None from App::desktop_shortcut for terminal-owned chords. Ctrl+C submits ETX. Ctrl+Shift+C and Ctrl+Shift+V invoke the toolkit clipboard, subject to its own limits. Mouse drag selects physical cells. Wheel changes the history offset by three lines in the platform's existing Terminal convention. History remains anchored during output until eviction. Resize crops or pads physical rows without reflow. The grid retains the newest 64 history rows. Margins support CSI r and scrolling at the bottom on newline and wrap. DEC 2004 frames paste, stripping embedded ESC and NUL. The native adapter recognizes the existing OSC 9001 app_done marker to restore the normal screen after interruption. The core discards other OSC payloads, including OSC 52. No terminal mouse reporting, clipboard escape access, arbitrary cursor shapes, complete DEC modes or xterm claim.

Unicode tests cover split UTF-8, width-two cells and one combining mark. Persian scalars survive the grid path in logical order. Cell painting does not perform Arabic joining, paragraph bidi, grapheme clustering or font fallback for every script. Persian display and editing remain unqualified. The local stream editor has different history and completion behavior from the production footer. Foreground programs determine how to interpret the submitted keys.

## Reproduction

Run from the checkout with `SUNLIGHT_VM_DIR` explicitly exported to the absolute private `.sunterm-01a-vm` directory for **every** VM command. The new isolated TCG VM uses port 22951 and a stopped installation snapshot. Use dev.sh build, stop, deploy, start --headless, version and verify for the system. For the demo only, use `SUNLIGHT_TERMINAL_VIEW_DEMO=1 tools/vm/dev.sh update terminal`. This intentionally selects the development demo in the existing authorized Terminal slot for future launches. Reopen through Run with `terminal` and use `tools/vm/dev.sh verify terminal`. Close with Alt+F4, then use `tools/vm/dev.sh rollback terminal` and reopen to check the original base digest. Never use that override on the daily VM.

```sh
cargo run --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted,demo --example terminal_view
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted,demo
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted,demo --test hosted profile -- --ignored --nocapture
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted,demo --test hosted wayland_smoke -- --ignored --nocapture
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui --features svg,wayland-keyboard
cargo test --target x86_64-unknown-linux-gnu -p sunlight-terminal -p sunlight-tty
```

The first four demo controls also respond to Ctrl+Alt+Shift+1 through 4. They switch between one and two views, move focus, close or reopen the active session, and switch theme. A hidden second session remains attached. The test-specific chords are reserved only by the demo.

## Baseline and comparison

The private TCG installation was created from the initial SSH build without version updates. Its installation ID is d2e8787b-fc12-4e8c-aca7-37d20eb48ba6. Boot source was media 0. I used the standard login and Run surfaces on the VirtIO 1280×800 desktop. The initial production Terminal showed the Sunrise prompt and returned /home/user for pwd. Tab creation to first tab frame took 310 guest ms (81950 to 82260). After Alt+F4 the log reported 4834 user frames released for Terminal and 401 for sshl129. Released pages include process overhead and are not private allocation measurements. The pre-change host Terminal test process showed a sampled high-water mark of 15596 KiB. Neither that value nor wall time under TCG represents bare-metal resource use.

The shell and Top preview frames matched their pre-extraction SHA-256 values exactly. Re-running the UI suite without SVG support exposed the existing Horizon SVG test's SvgUnavailable failure. With svg and wayland-keyboard enabled, 309 library tests, 6 integration tests and 5 doctests passed, one ignored. No references were changed.

## Measurement method

The serialized hosted profile opens real /bin/sh PTYs, waits for a marker, resizes each ten times and closes it. Linux process RSS comes from /proc/self/status, descriptor counts include the open directory being counted. The library stores a preallocated 64 × columns history, the main and alternate grids and the existing TermCell conversion buffer. At 80 × 24 with 28-byte cells and 12-byte TermCells that is 143360 history bytes and 130560 screen/conversion bytes, excluding vector overhead, font cache, allocator rounding, pending input, backend and window. Continued output overwrites the ring in place. The throughput test feeds 4 MiB of ASCII into the core. The paint burst feeds 4096 bytes per frame. Latency spans toolkit character submission, PTY echo and drawing to a memory canvas. It excludes hardware input, compositor scheduling and scanout.

An initial interactive Wayland process sample over five idle seconds showed unchanged user/system CPU ticks (1/1 at both endpoints), 14612 KiB RSS for the single-view demo process and 4652 KiB RSS for its shell. RSS includes shared mappings. This is a sample below tick resolution, not evidence of zero wakeups. The Wayland smoke test opens a real compositor surface, injects toolkit events after presentation and exercises two real PTYs. It does not inject physical keyboard or pointer events or modify the host clipboard.

## Qualification decision · PARTIAL

Use the foundation for SUNTERM-01B prototyping. Hold production integration pending startup input investigation, native key and failure coverage and native performance measurements. The [machine-readable results](SUNTERM-01A-results.json) classify individual gates, identify the binaries and hash the [evidence](sunterm-01a-evidence/). All native images are guest captures.

The dedicated two-vCPU 1024 MiB TCG guest advanced from generation 0 to generation 1. Expected, installed and running alpha-ssh 0.3.12438-alpha.3 identities matched. The dirty checkout makes the payload and independent app digests essential. The system ID was `0df6208e4aba91087a83e21bee7e1310ce107788da4989e9151e29c844332f3e`. The installed SSH check passed as UID/GID 1000 with a user PTY. After testing the demo I rolled back its slot, published the ordinary Terminal build without the demo feature, verified its live digest and stopped the guest with that normal build selected. No daily or unrelated VM was modified.

[Baseline](sunterm-01a-evidence/baseline-pwd.png) · [Single light view](sunterm-01a-evidence/one.png) · [Dual dark views](sunterm-01a-evidence/two-dark.png) · [Selection](sunterm-01a-evidence/selection.png) · [Hidden pane](sunterm-01a-evidence/hidden-final.png) · [After maximize](sunterm-01a-evidence/max-return.png) · [Production](sunterm-01a-evidence/production.png)

| Native gate | Result | Observation |
|---|---|---|
| 1. [Launch](sunterm-01a-evidence/one.png) | PASS | Verified demo PID 268 through the installed app loader |
| 2. [Local prompt](sunterm-01a-evidence/one.png) | PASS | Sunlight Shell as user |
| 3. [Commands](sunterm-01a-evidence/two-dark.png) | PASS | pwd and uptime in different shells |
| 4. [Colors and attributes](sunterm-01a-evidence/top-final.png) | PASS | Prompt and Top colors visible. Attribute coverage also uses host paint tests |
| 5. [Long output](sunterm-01a-evidence/long.png) | PASS | ls -l /bin scrolled through multiple screens |
| 6. [Scrollback](sunterm-01a-evidence/wheel2.png) | PARTIAL | Wheel returned to earlier rows. Anchoring during additional output verified in a host test only |
| 7. [Keys and interrupt](sunterm-01a-evidence/after-c.png) | PARTIAL | Ctrl+C ended Top with code 130 and restored the prompt. Early input and full key matrix remain open |
| 8. [Selection and clipboard](sunterm-01a-evidence/paste.png) | PASS | Dragged pwd, copied, pasted and executed it again |
| 9. [Resize](sunterm-01a-evidence/maxtop.png) | PASS | 105×23 single, 52×23 dual, 69×33 maximized in both broker slots |
| 10. [Two shells](sunterm-01a-evidence/two-dark.png) | PASS | Independent live numbered shell routes |
| 11. [Isolation](sunterm-01a-evidence/top-final.png) | PASS | Different commands and screens stayed in their respective views |
| 12. [Focus](sunterm-01a-evidence/two-dark.png) | PASS | Pointer and keyboard focus changes routed commands to their intended shell |
| 13. [Hidden session](sunterm-01a-evidence/visible-final.png) | PASS | Top advanced while its view was hidden |
| 14. [Exit and failure](sunterm-01a-evidence/exited.png) | PARTIAL | Exit code zero displayed, sibling survived. No controlled broker failure on final build |
| 15. [Reopen and cleanup](sunterm-01a-evidence/reopened.png) | PASS | Fresh prompt, 100 lifecycle cycles and empty broker after close |
| 16. [Production smoke](sunterm-01a-evidence/prod-tabs.png) | PASS | PID 378 ran pwd, Ctrl+T, Ctrl+W and Alt+F4 |
| 17. [Themes](sunterm-01a-evidence/one.png) | PASS | Light and dark readable at 1280×800 |

One rapid QEMU input sequence sent during startup produced `wd` for `pwd`. Repetition after prompt presentation succeeded. The source of that early loss remains unresolved. One early maximize capture showed a black surface before both panes settled. Earlier demo builds exposed stream prompt formatting, transport stalls and stale alternate-screen content after Ctrl+C. The final adapter sets TERM_PROGRAM, tolerates transient read timeouts and handles the shared app completion marker. Controlled transport failure and recovery still need a native test. The broker lacks a master-ready wake in the combined UI wait, so complete native idle wake suppression remains blocked.

## Measurements and regression coverage

* The [guest log extract](sunterm-01a-evidence/native.log.txt) covers both live app hashes, stress samples, resize, interrupt, process retirement and PTY inventory. Ctrl+Alt+Shift+5 starts the demo's hidden native probe. Each of 100 shells resized from 80×24 to 64×18 and back, ran pwd and exit, reported zero and closed. The run took 51.93 guest seconds. Visible layout changes affected early samples. Cycles 60 through 100 settled at 3408 live allocations and 1526477 requested bytes with zero allocation failures. All 16 slots were free after closure.
* System private memory rose by 1675264 bytes between one and two sessions, including the second shell and mapping changes. After the probe it was 32768 bytes below that dual sample. Top showed the active demo at 17.6 MiB private and 1.0% CPU during updates. Native idle utilization, sustained throughput and physical input-to-display latency were not measured. The production first tab frame again took 310 guest ms and the same Terminal and shell frame counts were released. Single observations cannot establish a speedup.
* Hosted debug profiling measured 25.53 MiB/s through the parser, 248.248 ms for 100 rapid canvas frames and 744/1212 µs median/p95 echo to canvas across 25 samples. History stayed at 64 rows. The view occupies 312 bytes inline and the Terminal 408 including its 48-byte Linux backend. RSS moved from 6560 to 7208 KiB with a PTY active. All ten checkpoints across 100 cycles and 1000 resizes settled at 6688 KiB and four descriptors. Separate Linux tests covered concurrent streams, exit status, winsize and close during pending output.
* Terminal passed 31 tests, TTY 51, the companion 5 unit and 8 integration tests and Linux 2 ordinary tests. Three explicit hosted tests passed separately. The Wayland smoke drew 15 frames and verified distinct streams and clean exits. Physical Wayland key and pointer delivery remains untested. For the clipboard test use a disposable private XDG runtime and D-Bus session running `kwin_wayland --virtual --no-lockscreen --socket sunterm-disposable`. In that same environment run `WAYLAND_DISPLAY=sunterm-disposable cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted,demo --test hosted isolated_clipboard -- --ignored --nocapture`. The selection crossed real wl-clipboard into a second PTY.
* The production check covers the local shell, tabs and normal close. Broad application, SSH client, low-resolution and Session Manager regression matrices remain unrun. No kernel scheduling, IPC protocol or storage changes were made.
