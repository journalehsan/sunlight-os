# SUNTERM-02 · Unified Sunlight Terminal

## Architecture and usage

[Terminal](../../services/sunlight-terminal/src/main.rs) owns a single client-decorated window. Display owns movement, resize, shadows, outer corners and window state. The header uses the same Horizon control layout as Rapid Rabbit. It shares the application icon and action masks through sunlight-icons. The header is 38 px high. The remainder is a single widget surface. There is no client command field.

Each [profile](../../services/sunlight-terminal/src/profile.rs) supplies a stable ID, name, symbol and typed launch choice. The [pane](../../services/sunlight-terminal/src/pane.rs) owns either a TerminalView with a Terminal and PTY, a ChronosView with a Session, or a terminal status message. A closed or failed backend drops independently. Only the active pane draws. A hidden guest releases held keys and its paint cache, while its runtime continues to receive scheduled slices. Hidden PTYs still drain output. A running DOS guest can use substantial CPU. Linux registers PTY descriptors with the Wayland event loop. Native schedules bounded PTY calls at a 75 ms idle interval and a shorter interval for active sessions. A combined native master readiness wait remains unavailable.

| Action | Binding |
| --- | --- |
| New default tab | Plus, Ctrl+Shift+T or Ctrl+T at a SunShell prompt |
| Select profile | Chevron or Ctrl+Shift+P, then pointer or Up, Down, Enter. Escape dismisses |
| Sunlight Shell, Chronos, Chronos with DOS Navigator | Ctrl+Shift+1, 2, 3 respectively |
| Next or previous tab | Ctrl+Tab, Ctrl+Shift+Tab or wheel over the header |
| Reorder | Drag a tab over a visible sibling |
| Toggle window palette | Ctrl+Shift+L |
| Close tab | Tab cross, Ctrl+Shift+W or Ctrl+W at a SunShell prompt |
| Copy or paste | Ctrl+Shift+C or Ctrl+Shift+V in a PTY |
| Close window | Alt+F4, title control or Ctrl+Q at a SunShell prompt |

The active tab stays visible when the strip overflows. Narrow tabs use profile symbols and stable numbers. The limit is eight tabs including at most two guests to bound pressure on the 16 MiB native heap. Ordinary control letters pass through to DOS and native foreground applications. A close request targeting a running session requires confirmation. Choose Yes or press Y to terminate, No or Escape to cancel. Enter defaults to cancellation. The last tab closes the window. Natural exit leaves a closable status tab. DOS changes are disposable.

### Preferences

The host reads up to 4096 bytes of simple key/value settings from `$HOME/.config/sunlight/terminal.toml` at startup. Save the file in the user's Home. Persistence across boots depends on Home storage. There is no settings writer. The previous application used build defaults and launch flags. Existing `--symbols=N`, `--font-pilot=N`, `--cwd=/...` and SunExec Terminal application arguments retain priority.

```toml
default_profile = "shell"
theme = "system"
font_size = 14
scrollback = 64
scale = "fit"
# cwd = "/home/user"
```

Profile IDs are shell, chronos and navigator. Theme supports system, light and dark. Fira builds accept 12, 14, 16 or 18. Use `font = "MiniType"` without font_size for the built-in face. Scrollback limits the visible history to 0–64 physical rows. The core retains its bounded ring. DOS accepts fit, integer and original. No dynamic DPI override.

### Session boundaries

The numbered /bin/sshl route receives the broker-issued slave authority, generation and local stream flag. Session Manager and the PTY broker retain existing account, role and lifetime checks. The broker still cancels the scoped foreground process on ETX. When an authenticated master interrupts a shell blocked on slave readability, the broker also delivers ETX to its idle editor. The existing slave wait and foreground relay remain event driven.

[SunShell](../../sunshell/src/stream.rs) owns editing and bounded history on the interactive stream. Password collection and foreground programs bypass the editor. Prompt rendering reuses the shell snapshot and sanitized segments at prompt boundaries. Git is opt-in via `prompt segment git on`. Structured frames are converted to terminal text or ANSI. Existing console IPC, scripts and redirected execution paths remain separate. The legacy native TTY front end still has its own editing path. Editing across wrapped rows and complex graphemes is incomplete.

[Chronos bundles](../../sunlight-ui-chronos/src/bundles.rs) are opened through fixed installed paths. SunExec checks the normalized bundle, manifest, app identity, CPU, icon and executable. No arbitrary host executable, writable document drive or shared overlay is exposed. Shell imports SUNSH.EXE and AUTOEXEC.BAT. Navigator uses the DN-27 program list and a fresh 386 real-mode runtime. Launch it directly through the profile selector because the single child EXEC level prevents nesting its loader under SUNSH. See [fixture provenance](../apps/dos-navigator.md). Hosted tests read the corresponding repository fixtures. Standalone Chronos retains its own persistent overlay and launch behavior.

## Prerequisites and baseline

Both [01A](SUNTERM-01A.md) and [01B](SUNTERM-01B.md) were PARTIAL. The former recorded early character loss, limited failure injection and native polling. The latter recorded incomplete directory ascent, a hidden INT 33h mouse driver in Navigator, one-level EXEC, and missing native stress and latency coverage. No new DOS emulation was introduced.

[Original Terminal](sunterm-02-evidence/baseline.png) and [serial measurements](sunterm-02-evidence/baseline.txt) were captured on the new isolated installation before edits. First tab creation to frame took 290 guest ms. Terminal and shell released 4834 and 401 user frames. The original host suite passed 31 tests and sampled 17124 KiB maximum RSS. Preview frames were also exported locally. Test-process RSS, released frames and live heap bytes measure different things.

## Reproduction

Use only the dedicated private installation. All VM commands below assume the export is active in that shell. The initial ISO was built with tools/runs.sh --ssh --build-only --no-version-update and the private SSH directory. The installation was created once on an empty 16 GiB disk, then snapshotted while stopped. No daily-use disk or firmware was copied. Use the existing installation for subsequent runs.

```sh
export SUNLIGHT_VM_DIR="$PWD/.sunterm-02-vm"
tools/vm/dev.sh status
tools/vm/dev.sh version
# Start if stopped, then verify the installed generation
tools/vm/dev.sh start --headless
tools/vm/dev.sh verify
tools/vm/dev.sh version terminal
# After login launch terminal through Run
tools/vm/dev.sh verify terminal
```

For app-only updates close the existing Terminal normally and use tools/vm/dev.sh update terminal before reopening. For system changes use the full build, orderly stop, deploy, start and verify sequence. Check VFS settlement before proceeding with any recovery. Capture the scene head with tools/empires_m1_qmp.py and the isolated dev/qmp.sock. The VGA head may retain an earlier image.

```sh
host=x86_64-unknown-linux-gnu
cargo test --target "$host" -p sunshell --lib
cargo test --target "$host" -p sunshell --no-default-features --features std
cargo test --target "$host" -p sunlight-ui-chronos --features hosted -p sunlight-ui-terminal -p sunlight-tty -p pty_server -p sunlight-chronos -p chronos-core
cargo test --target "$host" -p sunlight-terminal --features default-symbols
cargo test --target "$host" -p sunlight-terminal --features default-symbols profile -- --ignored --nocapture
cargo test --target "$host" -p sunlight-terminal --features default-symbols wayland -- --ignored --nocapture
cargo run --target "$host" -p sunlight-terminal --features default-symbols
```

Use a disposable runtime directory and D-Bus session with kwin_wayland --virtual --no-lockscreen --socket sunterm-disposable for Wayland. With WAYLAND_DISPLAY=sunterm-disposable the independent clipboard test is `cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted,demo --test hosted isolated_clipboard -- --ignored`. It changes that compositor's clipboard. The hosted shell is /bin/sh -i. The tests dispatch toolkit events after presentation. No physical input or actual compositor resize is implied. Use separate SunShell test commands because testing its default freestanding binary against the host test harness produces a duplicate panic_impl.

## Native evidence

The installation is 8e5d2848-c29e-48b4-85e2-861406ec1b15, UEFI, VirtIO 1280×800, TCG, two vCPUs and 4096 MiB RAM. Port 22953 is loopback-only. The initial SSH builder wrote ssh_config for 2020. I created the isolated config and a port-adjusted known_hosts_22953 using the same pinned host and client keys. No key regeneration, disabled host checks or external VM changes. The first verification failed on the missing config. Subsequent pre- and post-desktop [identity checks](sunterm-02-evidence/identity.txt) passed. This desktop used the existing root fixture login, with ordinary Run and no elevation request. SSH used the ordinary user account. Graphical non-root execution remains unqualified.

Generation 1 was built from f925f1423c847fd3dc0187861e0e6342810fff64 plus workspace changes. Build ID 5d7722bfd816f1a82d810ac3c352009c2d49e78e552b43c4f717c9c12f500dfe. Both independent app publications ran on that same generation. [Serial extract](sunterm-02-evidence/native.txt) includes resize generations, broker inventory, guest timings and retirement. Run Ctrl+Shift+P for the selector and Ctrl+Shift+L to toggle this window's light/dark palette. This override is session-only. System follows the supplied App theme, currently dark by default on both runners.

* **Bank 1, PID 52.** [Editing and history](sunterm-02-evidence/editing.png), [menu](sunterm-02-evidence/menu.png), [Navigator](sunterm-02-evidence/dn.png), [keyboard selection](sunterm-02-evidence/down.png), [uptime in Shell](sunterm-02-evidence/uptime.png), [restored Navigator](sunterm-02-evidence/restored.png), [light](sunterm-02-evidence/light.png), [Top](sunterm-02-evidence/top.png), [Ctrl+C and 130](sunterm-02-evidence/interrupt.png), [maximized](sunterm-02-evidence/max.png), [two surviving shells](sunterm-02-evidence/two-native.png), [DOS shell](sunterm-02-evidence/dos-shell.png), [DOS exit](sunterm-02-evidence/dos-settled.png).
* **Bank 1, continued.** [Eight shells](sunterm-02-evidence/eight.png), [compact overflow](sunterm-02-evidence/shrunk.png), [selection](sunterm-02-evidence/select.png), [paste and execution](sunterm-02-evidence/paste-exec.png), [listing](sunterm-02-evidence/scroll-start.png), [wheel](sunterm-02-evidence/scroll-a.png), [idle interrupt](sunterm-02-evidence/idle-int.png), [inactive close](sunterm-02-evidence/inactive.png), [compact Navigator](sunterm-02-evidence/compact-dn.png), [window confirmation](sunterm-02-evidence/window-confirm.png), [closed](sunterm-02-evidence/closed.png). The compact view was 720×328 after resize generation 13. Below 1× some DOS glyphs lose strokes. Horizon's maximize toggle restores correctly but the app does not receive a maximized state to change the glyph.
* **Bank 2, PID 72.** Added stable tab numbers for duplicate profiles and human-readable shell exit text. [Single](sunterm-02-evidence/new-single.png), [two shells](sunterm-02-evidence/new-two.png), [selector](sunterm-02-evidence/new-menu.png), [mixed](sunterm-02-evidence/new-mixed.png), [pointer](sunterm-02-evidence/new-click.png), [Down](sunterm-02-evidence/new-down.png), [first directory](sunterm-02-evidence/new-pwd.png), [restored selection](sunterm-02-evidence/new-restored.png), [second directory after closing Navigator](sunterm-02-evidence/new-cwd.png). Clicking a different panel did not visibly transfer selection. Navigator mouse support is still unqualified. The other bank's tests were not all repeated after the labeling change.
* **SSH.** [OpenSSH in the hosted Terminal canvas](sunterm-02-evidence/ssh.png) is a real interactive connection through the Linux PTY to this guest. It is an app canvas capture. The [external client transcript](sunterm-02-evidence/ssh.txt) includes left-arrow correction, history and redirected execution. The SSH login starts in Classic for compatibility with the verifier. Run `prompt set sunrise` to select the same prompt. Redirecting `sshl -c pwd` produced exactly 11 bytes, /home/user and a newline. App markers in the transcript surround foreground work on the outer PTY.
* **Capacity.** At eight live local PTYs an incoming SSH session authenticated and disconnected before launch. The existing remote admission check in services/pty_server rejects requests at MAX_SESSIONS/2. With seven local PTYs, SSH launched and ran the redirection check. No change to broker quotas. Keep a slot available when remote access is needed.
* **Final lifecycle.** [Moved window](sunterm-02-evidence/moved.png), [completion of pw to pwd](sunterm-02-evidence/completion.png), [last Ctrl+D](sunterm-02-evidence/last.png), [last tab closed](sunterm-02-evidence/last-closed.png). Both shells exited with status 0. Terminal was reaped and the broker reported all 16 slots free. [Standalone Chronos](sunterm-02-evidence/standalone-dir.png) executed DIR, then exited with code 0 via Alt+F4. Ctrl+F1 opened the native console. [History](sunterm-02-evidence/tty-history.png) repeated pwd and [Sunrise](sunterm-02-evidence/tty-prompt.png) rendered in the console's existing bottom editor. After Ctrl+F2 and a final successful SSH verification the system confirmed VFS settlement before S5. The isolated VM is stopped.

## Measurements

These are individual samples. Guest times use the TCG clock. Window visibility and backend creation have different endpoints from the baseline first-tab frame. There is no comparable native prompt or keystroke latency measurement. The first pwd sent after a host delay succeeded. The early-input race from 01A still needs a controlled test.

| Quantity | Bank 1 | Bank 2 |
| --- | ---: | ---: |
| Launch to visible, guest ms | 800 | 500 |
| First shell creation, guest ms | 50 | 70 |
| First Navigator creation, guest ms | 600 | 940 |
| Live requested bytes, first shell | 959576 | 959584 |
| Two shells and Navigator | 5524347 | 5526693 |
| Two shells after Navigator | 1943648 | 1936430 |
| Zero tabs before host teardown | 10880 | 5472 |
| Terminal user frames released | 4595 | 4595 |

Bank 1 recorded 4550059 and 9325627 requested bytes at four and eight shells. The DOS shell opened in 50 guest ms with 3298748 bytes total including two shells. Window sizes varied. These are app allocator readings and exclude separate processes and kernel resources. Shell processes typically released 402 user frames.

The [Linux PTY run](sunterm-02-evidence/profile.txt) measured 5916, 10888 and 14728 KiB RSS at one, four and eight tabs. Creation took 1.18–3.00 ms. First text through canvas paint took 9.05 ms for the first tab. A single echo through paint took 3.63 ms including sampling. A hundred switches including fresh 960×560 canvas allocations and painting took 138.46 ms total. Eight independent command results arrived. During 100 create, output and close cycles the test alternated 480×320 and 960×560 canvases 200 times. Descriptor count returned to five each cycle including the enumeration descriptor. RSS sampled every ten cycles went from 14732 to 14736 KiB and held from cycle 20 through 100. The [Wayland idle sample](sunterm-02-evidence/idle.txt) from the earlier build showed 8212 KiB RSS and no change in process user or system ticks over five seconds. This cannot rule out wakeups.

[Focused results](sunterm-02-evidence/tests.txt) cover SunShell, PTY, TTY, Chronos, both widgets and the tab host. The five regular host tests include 400 mixed switches, hidden Navigator progress without a paint request, two isolated Navigator guests, reorder, failed launch and recovery, and 100 dropdown interactions over five widths. The separately selected Wayland test presented nine frames. The clipboard probe used a private compositor. The 200 canvas changes do not qualify compositor window resizing or native stress.

## Qualification decision

**PARTIAL. Hold release sign-off.** See the [SUNTERM-02A corrective qualification](SUNTERM-02A.md) for subsequent native admission, readiness, mouse and stress results. The table below records generation 1. See the [machine-readable results](SUNTERM-02-results.json) for build digests and individual gates.

| Gate | Result | Scope and remaining work |
| --- | --- | --- |
| A · Native shell | PARTIAL | Prompt, ANSI, editing, command completion, history, listing, copy/paste, scrolling, resize, foreground interrupt and status 130 observed. Native master still polls. |
| B · Mixed sessions | PARTIAL | Keyboard navigation and retained selection worked. Pointer targeting in Navigator and directory ascent remain unresolved. Dual guests exercised on host only. |
| C · Portability | PARTIAL | TTY and SSH ran commands. TTY retains separate input and SSH defaults to Classic. SSH admission at eight local PTYs failed. |
| D · Appearance | PARTIAL | Native light and dark, maximize, restore, compact overflow and drag covered. Automatic system transitions and high DPI unqualified. |
| E · Lifecycle | PARTIAL | Active, inactive, last and window closure covered. Failure recovery tested on host. Native startup failure injection outstanding. |
| Hosted Wayland | PARTIAL | Toolkit events on a live surface. Physical input, compositor resizing and system theme transitions outstanding. |
| Performance and stress | PARTIAL | Hosted churn settled. Native long runs, idle CPU, scanout timing and guest resource trends outstanding. |
| Isolation | PASS | Dedicated installation only, matched running payload and orderly shutdown. |

Recommend SUNTERM-02A for native master readiness, early-input regression coverage, TTY editing parity and capacity-aware local admission that preserves remote access. Qualify those changes with native churn, mixed guest input and measured prompt and presentation latency before expanding the profile set.
