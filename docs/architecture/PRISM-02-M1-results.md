# PRISM-02-M1 qualification

The Windows profile opens Prism inside Terminal's existing TerminalView with
Moonlight. The native PRISM-01 conhost process remains the session owner.
The window renders tabs itself. Closing a live Windows tab detaches it.
Ctrl+Shift+T or the Windows menu entry reattaches the most recently detached
session in that window. Detached sessions continue polling and count toward
the eight-session limit. Confirmed window quit ends the sessions.

Console output uses ordered cell, cursor, resize and prompt records on the
existing pipes. Only title metadata reaches the OSC title parser. Physical
key edges retain their scan code and flags through ReadConsoleInputW.
Terminal and desktop shortcuts still belong to the UI. At the prompt Ctrl+C
does not echo. An interrupted foreground program retains PRISM-01's status
130 and resumed prompt. Resizing retains the existing 64-row history bound.
Narrowing wraps completed lines, and widening does not join old physical rows.

## Change inventory

Paths in the first two columns are relative to services/sunlight-terminal/src
and sunlight-ui-terminal/src respectively. The first-parent implementation
includes the formatted changes retained by merge 54d532439. The other
parent 12dbbbc1d had captured an unfinished subset of the same changes
during a workspace version bump. The merge added no files relative to
55f3e6bc0.

| Commit | Terminal | Shared widget | Other |
| --- | --- | --- | --- |
| ccef70591 | chrome/tests.rs, conhost/tests.rs | | |
| 55f3e6bc0 | chrome/tests.rs, conhost.rs, conhost/cells.rs, conhost/pipe.rs, conhost/runtime.rs, main.rs, pane.rs, prism.rs, transport.rs | osc.rs, view.rs | sunlight-tty/src/grid.rs |
| eecdb733d | conhost/tests.rs | | |
| 96dff6d44 | chrome/tests.rs, conhost.rs, conhost/cells.rs, conhost/pipe.rs, conhost/runtime.rs, conhost/tests.rs, prism.rs, transport.rs | contract.rs, lib.rs, osc.rs, view.rs | sunlight-tty/src/grid.rs, tools/prism-test/src/lib.rs |

The first test commit failed to compile with E0599 for worker_id,
interrupts and prompt_width. The first implementation run exposed a
wrapped command because the hosted prompt included the full checkout
path. The fixture now starts at 120 columns and retains the expected
marker row, cursor row and resize targets. Both original tests passed.
The second test commit pinned key ordering, fragmented records and a
wide character crossing column 112 before the corresponding fixes.

## Final hosted run

```sh
cargo test --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features sunlight-ui-terminal/hosted -p sunlight-terminal -p sunlight-tty -p sunlight-ui-chronos -p chronos-core -- --nocapture
cargo run --manifest-path tools/prism-test/Cargo.toml --target x86_64-unknown-linux-gnu --bin console_conformance
cargo check -p sunlight-terminal --features default-fira
```

The suite totaled 315 passed, 0 failed and 8 ignored. Terminal's test
binary and the standalone console check printed the following excerpts.

```text
test conhost::tests::prism_m1_child_title_is_session_local ... ok
test conhost::tests::prism_m1_fragmented_cells_and_titles ... ok
test conhost::tests::prism_m1_input_records ... ok
test conhost::tests::prism_m1_physical_keys_and_interrupt ... ok
Prism foreground child PID before=670 after=670
test chrome::tests::prism_m1_last_tab_keeps_live_child ... ok
Prism worker=ThreadId(27) scrollback=8000 cells cols=112,132,160
test chrome::tests::prism_m1_tab ... ok
test chrome::tests::prism_profile_builtins_child_interrupt_and_exit ... ok
test result: ok. 20 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.41s
cmp before/after Ctrl+C: 0, interrupts=1, Eof exit_status=42
    Finished `dev` profile [optimized + debuginfo] target(s) in 0.33s
```

Hosted conhost runs on a thread. PID 670 identifies its foreground shell
child. The tests also compare the conhost thread identity, visible cells,
cursor and all saved scrollback cells across reattachment. The Prism tab
test checks exit 7. Status 42 belongs to the independent console fixture.

The existing PRISM-01 pressure fixture exercises the console host separately
from the widget. It ran with the following command and output.

```sh
cargo run --release --manifest-path tools/prism-test/Cargo.toml --target x86_64-unknown-linux-gnu --bin console_pressure
```

```text
history=64 bytes=143360 rss_base=2375680 rss_peak=2707456 growth=331776
width=112 frames=8 border cursor history OK fresh_allocations=0
width=178 frames=8 border cursor history OK fresh_allocations=0
width=132 frames=8 border cursor history OK fresh_allocations=0
width=160 frames=8 border cursor history OK fresh_allocations=0
```

## Native verification blocked before deployment

The shared widget and grid changes required a full development VM update.
The clean release build at 96dff6d44 succeeded. The installed and running
identities reported by `./tools/vm/dev.sh version` both remained on
generation 63 at 7a2634d64. The guest refused to settle storage on ACPI
and again on the login screen's Shutdown action. The VM remained running.
The existing SSH identity was also rejected. Native tab appearance,
conhost PID retention and guest exit status remain unverified.

```text
    Finished `release` profile [optimized] target(s) in 4m 17s
built f2256e372014ea413f176f51d93374aa765798867282be2d28feb9da880f89b8
vm: ACPI request timed out; use shutdown in guest Terminal
[VFS-SHUTDOWN] synchronization failed; recovery required lease=1
[VFS-SHUTDOWN] settlement refused errno=5
[SSH2B-UAC] account file unavailable
user@127.0.0.1: Permission denied (publickey).
```
