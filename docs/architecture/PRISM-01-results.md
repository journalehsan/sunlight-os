# PRISM-01 qualification — 2026-12-30

## Commands and outcomes

Run from the workspace root. The first command ran after each part, with
`-- --nocapture` for C and D. Counts sum Cargo's test binaries within a run.
The additional suites overlap.

| Part | Passed | Failed | Ignored |
| --- | ---: | ---: | ---: |
| A | 250 | 0 | 8 |
| B | 251 | 0 | 8 |
| C | 255 | 0 | 8 |
| D | 258 | 0 | 8 |

```sh
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features sunlight-ui-terminal/hosted -p sunlight-terminal -p sunlight-ui-chronos -p chronos-core -- --nocapture
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-chronos --features hosted -p sunlight-ui-terminal -p sunlight-tty -p pty_server -p sunlight-chronos -p chronos-core
cargo test --target x86_64-unknown-linux-gnu -p sunshell --lib
cargo test --target x86_64-unknown-linux-gnu -p sunshell --no-default-features --features std
cargo test --target x86_64-unknown-linux-gnu -p sunlight-terminal chrome::tests::profile -- --ignored --exact --nocapture --test-threads=1
cargo test --target x86_64-unknown-linux-gnu -p sunlight-terminal prism_profile -- --nocapture
cargo check -p sunlight-terminal --features default-fira
git diff --check
```

The expanded Chronos, TTY and PTY server run passed 346 with 7 ignored.
SunShell passed 45 library tests and 43 + 27 in the std configuration.
The serialized profile run reported `cycle=100 rss_kib_fd=(9464, 5)`.
The native check finished successfully. The whitespace check was silent.

## Acceptance

The following lines are excerpts from the hosted test output. Each row
describes what the corresponding test asserted.

| Check | Result and observed output |
| --- | --- |
| A · Fake input round trip, resize, one interrupt, repeated close, stable EOF 7 | PASS · `test round_trip_resize_interrupt_close_sticky_eof ... ok` |
| A · No PTY types or syscall references in view source | PASS · `test view_is_transport_independent ... ok` |
| A · Explicit PTY SIGINT, trap exits 42 | PASS · `test explicit_interrupt_signals_the_pty_foreground_group ... ok` |
| A · Existing PTY shell and Chronos | PASS · `test concurrent_output_resize_and_exit ... ok`, `test chrome::tests::mixed_tabs ... ok`, `test shell_runs_packaged_guests ... ok` |
| A · Nonblocking reads and idle budget | PARTIAL · `test chrome::tests::prism_profile_builtins_child_interrupt_and_exit ... ok` checks a positive idle timeout. Console pipes use zero-time readiness probes and hosted PTYs use O_NONBLOCK. Native PTY reads retain synchronous broker IPC with a 100 ms timeout. No native idle CPU measurement. |
| B · Menu order, unknown kind, malformed and missing fallback, changed ANSI value loaded from JSON | PASS · `test profile::profile_data_and_palette_override ... ok`. The test passes edited bytes to the loader. No guest filesystem override was exercised. |
| B · Profile launches and palettes | PARTIAL · `test chrome::tests::mixed_tabs ... ok` and `test chrome::tests::prism_profile_builtins_child_interrupt_and_exit ... ok`. The latter checks the Moonlight table and console backend. Remote profile login remains unverified. Native SSH selection returns Launch. |
| C · Exact Hello, Sanlight! line, cursor on next row and canvas paint | PASS · `test conhost::tests::fake_client_widget_resize_control_and_exit ... ok` |
| C · Cursor at origin, red rectangle, one changed cell then zero changes | PASS · `test conhost::tests::red_rect_only_changes_one_cell ... ok` |
| C · Resize from 80×24 to 90×30, inclusive window (0,0,89,29) | PASS · `test conhost::tests::fake_client_widget_resize_control_and_exit ... ok` |
| C · CTRL_C_EVENT received by fake client, status 7 | PASS · `test conhost::tests::fake_client_widget_resize_control_and_exit ... ok`, `test ctrl_c_is_a_single_event_without_input_bytes ... ok` |
| C · 3,200,000 byte screen cap | PASS · `100000 lines: 279360 bytes`, `test conhost::tests::bounded_hundred_thousand_lines ... ok`. Measured grid allocations at 80×25, including both screens, paint cache and 64 history rows. Oversized grids are rejected. This is not a process RSS limit. |
| C · Editing, echo, wide and combining glyphs, tab, backspace, VT and OSC filtering | PASS · `test conhost::tests::editing_echo_unicode_controls_and_vt ... ok`, `test oversized_osc_cannot_write_to_clipboard_or_inject_text ... ok`. TerminalCore supports one combining mark per cell. |
| C · Native process group control delivery | PARTIAL · Hosted process group interrupted successfully. Native kill targets one PID. No PE or multi-client handler test. |
| D · Windows tab, echo, directory, prompt, built-ins and program status | PASS hosted · `test chrome::tests::prism_profile_builtins_child_interrupt_and_exit ... ok`. Grid excerpt below. |
| D · Ctrl+C during sleep and resumed prompt | PASS hosted · `^C`, `/tmp !130` and `resumed` below. |
| D · exit 7 | PASS hosted · `test chrome::tests::prism_profile_builtins_child_interrupt_and_exit ... ok` asserts the exact end message `Process exited with status 7`. |
| D · Installed Windows tab | BLOCKED · The native ELF compiled. Guest verification failed before deployment. |
| E · Record PE follow-up only | PASS · See [Next](PRISM-01.md#next). |

### Hosted grid excerpt

```text
hello
* ehsantor@sunlight /tmp + 14:20 > help
Prism Shell   cd  pwd  echo  set NAME=value  help  exit [0-255]
* ehsantor@sunlight /tmp + 14:20 > pwd
/tmp
* ehsantor@sunlight /tmp + 14:20 > set FOO=bar
* ehsantor@sunlight /tmp + 14:20 > set
FOO=bar
* ehsantor@sunlight /tmp + 14:20 > /bin/sh -c 'exit 23'
* ehsantor@sunlight /tmp !23 14:20 > /bin/sh -c 'echo running-$FOO; exec sleep 30'
running-bar
^C
* ehsantor@sunlight /tmp !130 14:20 > echo resumed
resumed
* ehsantor@sunlight /tmp + 14:20 >
test chrome::tests::prism_profile_builtins_child_interrupt_and_exit ... ok
```

## Native build and deployment

```sh
./tools/vm/dev.sh status
./tools/vm/dev.sh apps
./tools/vm/dev.sh update --headless
./tools/vm/dev.sh ssh
./tools/vm/dev.sh version
./tools/vm/dev.sh build terminal
```

The full build completed before the final Ctrl+C routing refinement.
The final standalone native Terminal build reported
``Finished `release` profile [optimized] target(s) in 9.67s``
and SHA-256 `abc1648c43f33735b7ff28cd49bfb55207aa68b941fac617f84e33a50e8c3c6a`.
The running guest remained on generation 63, revision `7a2634d64`.
The VM update stopped at `vm: ACPI request timed out; use shutdown in guest Terminal`.
The existing QMP helper `tools/voice_recorder_qmp.py` selected Shutdown on
the login screen via the scene display. Status remained `"state": "running"`.
The same error predated this attempt. Guest serial and SSH excerpts follow.

```text
[VFS-SHUTDOWN] synchronization failed; recovery required lease=1
[VFS-SHUTDOWN] settlement refused errno=5
[SSH2B-UAC] account file unavailable
user@127.0.0.1: Permission denied (publickey).
```

No forced shutdown, disk replacement, reinstall or identity changes.
Native screenshots and installed payload verification remain outstanding.

## Files by commit

```text
dbba233b9 refactor(terminal): own pull backends independently of attached views

sunlight-ui-terminal/src/backend.rs
sunlight-ui-terminal/src/hosted.rs
sunlight-ui-terminal/src/lib.rs
sunlight-ui-terminal/src/native.rs
sunlight-ui-terminal/src/view.rs
sunlight-ui-terminal/tests/backend.rs
d5c5e53ef feat(terminal): register execution profiles and load Moonlight palette data

Cargo.lock
services/sunlight-terminal/Cargo.toml
services/sunlight-terminal/src/chrome.rs
services/sunlight-terminal/src/main.rs
services/sunlight-terminal/src/pane.rs
services/sunlight-terminal/src/profile.rs
sunlight-ui-terminal/src/view.rs
sunshell/src/prompt.rs
sunshell/src/prompt/palette.rs
sunshell/themes/moonlight.json
34307d34d feat(terminal): bridge bounded console screens and input events over pipes

Cargo.lock
services/sunlight-terminal/Cargo.toml
services/sunlight-terminal/src/conhost.rs
services/sunlight-terminal/src/conhost/pipe.rs
services/sunlight-terminal/src/conhost/tests.rs
services/sunlight-terminal/src/main.rs
sunlight-tty/src/grid.rs
ec93f59c1 feat(terminal): run native Prism Shell through the console API in Windows tabs

services/sunlight-terminal/src/chrome/tests.rs
services/sunlight-terminal/src/conhost.rs
services/sunlight-terminal/src/conhost/runtime.rs
services/sunlight-terminal/src/main.rs
services/sunlight-terminal/src/pane.rs
services/sunlight-terminal/src/prism.rs
services/sunlight-terminal/src/transport.rs
sunlight-ui-terminal/src/backend.rs
sunlight-ui-terminal/src/view.rs
sunlight-ui-terminal/tests/backend.rs

E · Documentation
docs/architecture/PRISM-01.md
docs/architecture/PRISM-01-results.md
```
