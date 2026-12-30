# TTY-SPLIT-01 · System console panels

**PARTIAL.** See the [gate ledger](TTY-SPLIT-01-results.json) and [native evidence](tty-split-01-evidence/). Keep the ordinary single panel for recovery. A split is optional after TTY login.

## Using the console

| Keys | Action |
| --- | --- |
| Ctrl+F1 / Ctrl+F2 | System console / authenticated desktop or its login |
| Ctrl+T / Ctrl+W | New tab / close a tab and both its panels when another tab remains |
| Ctrl+1 … Ctrl+9 / Ctrl+0 | Select visible tab 1 … 9 / 10 |
| Ctrl+Alt+V | Vertical divider, left and right panels |
| Ctrl+Alt+H | Horizontal divider, upper and lower panels |
| Ctrl+Alt+N / Ctrl+Alt+P | Next / previous panel. Both toggle in a pair |
| Ctrl+Alt+− / Ctrl+Alt+= | Move the divider one cell toward the start / end |
| Ctrl+Alt+M | Maximize or restore |
| Ctrl+Alt+X | Close the focused half and expand its peer |
| Ctrl+Up / Ctrl+Down | Scroll the focused history by one row |
| Page Up / Page Down | Scroll by a page in the line editor |
| Esc | Show shell shortcut hints |

Use left Alt for the physical key chords. AltGr remains subject to the input layout. Repeating an orientation command on a pair changes its layout. The amber rule marks the panel that receives input. Click in a panel to focus it or drag the gap to move the divider. The existing footer follows focus. A foreground application retains its own cursor and receives ordinary VT input. The last tab keeps its close guard. Type `exit` to retire one shell. The last exit returns to login.

## Ownership audit and decision

The live path is the keyboard service → authenticated KEY_EVENT → local SunInput translation in [tty_server](../../services/tty_server/src/main.rs) → active shell editor or tty_stdin_push. The TTY session chord filter consumes Ctrl+F1/F2 before ordinary routing. The desktop branch forwards to Display, which owns graphical focus. The auxiliary and USB pointer paths share PointerSurface. Login, desktop handoff, lock/UAC gates and login power controls retain their original entry points.

| Option | Consequence |
| --- | --- |
| A. Existing numbered TTY shells (selected) | Each existing ShellTab already has the process endpoint, editor, foreground PID, buffered input and Console. Group slots for presentation and retain their independent kernel rings. |
| B. PTYs | Desktop Terminal opens NativePtyBackend through pty_server. Its authenticated master/slave lifecycle, stream editor and TerminalView are useful for applications. Migrating would require a new login handoff and consume local broker capacity. |
| C. Common transport | A new abstraction would have to reconcile completed-line IPC and asynchronous PTY streams without a second transport consumer in the system console. |

The legacy sunlight-tty mux with BuiltinShell is outside the boot path. The selected implementation adds no service, PTY, compositor client, framebuffer allocation or shell interpreter. It uses sunlight-tty Console and TerminalGrid with the existing VT parser, main and alternate screens, cursor and 64 history rows. The desktop and system painters share Powerline geometry through sun-font. No optional application is added to the image.

### Lifetime and security

Session Manager consumes the one-use login proof through SESSION_CREATE_TTY. SunShell handles SPAWN_TAB using the normal numbered executable path, inheriting the restricted identity and cwd. Each new process initializes its own environment. Session Manager tracks siblings under the same account reference, checking the trusted TTY badge, live parent credentials, child uid/gid, process generation and inherited account membership. The last tracked shell releases the login authority. The TTY never receives a transferable account reference.

The additional kernel checks concern facts owned by the scheduler. SessionGetCredentials checks membership against a supplied reference for Session Manager. ValidateSessionCaller lets a low-ring shell authenticate its current synchronous TTY caller. The stdin push and stdout pull syscalls restrict published low rings to the trusted TTY. PTY routing starts at 128. TTY IDs are monotonic within a boot to prevent stale endpoint or ring reuse. Up to ten simultaneous shell slots are shared across tabs. Failed or ambiguous spawns can consume an ID. A reboot is required after low IDs run out.

ShellTab slots are compacted together with viewport and geometry state. Tab order and each tab's focused slot are independent. Closing a shell requests its own exit because tree termination at the parent would also target sibling tabs launched from that shell. The foreground process tree has its own cleanup path. A periodic liveness check handles unexpected shell death. Both visible grids are drained in the existing IPC maintenance loop, along with hidden foreground rings. Painting is coalesced after draining, with the original Smart Bar refresh. From generation 21, output-only updates skip unchanged peer grids. Layout and focus changes still repaint the console. The seat check blocks a different login while a TTY remains attached and fails closed on a failed lock query.

### Geometry and text

Use the existing terminal_dims and cell metrics after the header, tab strip, margins and footer. One cell separates the two rectangles. Minimum panel size is 16 columns by 3 rows. A too-small surface keeps the focused panel visible. Each resize publishes cell and pixel dimensions under its own shell ID and attempts SIGWINCH for the foreground PID. Sequential output uses bounded history reflow on shrink. VT screens preserve the overlapping rectangle. History can evict old lines. Widening rejoins breaks introduced by panel resize. It keeps existing hard lines and ordinary VT wrapping separate.

SunShell loads the same ~/.config/sunlight/prompt and ~/.config/sunlight/sunlight.json as the desktop shell. The graphical-sunrise default uses the shared Compact layout for the one-line footer. The shell owns user, hostname, directory, timing, exit status, palette and ANSI formatting. One snapshot is returned in chunks of up to 24 bytes because the register ABI carries four words including length. The TTY feeds the completed stream into the shared grid parser and caches the resulting cells. A missing atlas or failed stream falls back to the original short shell request. Malformed palettes use SunShell's built-in palette fallback.

The TTY still runs sunshell::stream::Editor locally and replays a submitted line over shell IPC. History and completion remain local to each editor. UI-TEXT-01 shapes equal-style Arabic spans within a row. Foreground VT cells retain individual addressing. Combining marks, ZWNJ, bidirectional cursor movement and full visual reordering remain outside this milestone.

### Backend and profiles

The existing VirtIO backing and scanout take precedence when setup succeeds. Otherwise the initial Limine address, dimensions and pitch remain in use. Neither path requires desktop activation. Boot geometry is fixed for the TTY service lifetime. Login without desktop activation in Alpha exercises console operation independently of Vortex. A packaged Server edition needs separate image and startup evidence.

## Hosted checks

The [host log](tty-split-01-evidence/hosted.log) records the first runs. The [final rerun](tty-split-01-evidence/hosted23.log) covers the grid changes. [Keyboard tests](tty-split-01-evidence/keyboard.log) passed 18 cases with one timing sample ignored. Target x86_64-unknown-linux-gnu, offline Cargo. Run from the repository root.

```sh
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-kbd --lib
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-tty -p sunlight-tui --features shaped-grid --lib -- --nocapture
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted,gallery,demo -p sunlight-tui --features shaped-grid -p sunlight-tty
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-ui-terminal --features hosted,gallery,demo --test hosted -- --ignored --test-threads=1 --nocapture direct_console_cycles profile
cargo test --offline --target x86_64-unknown-linux-gnu -p sunshell --no-default-features --lib
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-sessiond -p pty_server
cargo check --offline -p sunlight-tty-server --features uac-gui,input-diagnostics -p sunlight-sessiond -p sunshell --features sunshell/graphical-sunrise
```

The ordinary grid and shaped TUI passed 57 and 28 tests. The combined Unicode-enabled grid, TUI and Terminal run passed 111 tests. Of its five ignored cases, the two serialized PTY tests passed separately. The external clipboard, Wayland and packaged btop cases remain unrun. SunShell passed 43 library tests, Session Manager 27 and PTY 14. The Session Manager binary has no hosted integration tests. The new checks cover odd, minimal and undersized rectangles, repeated layout changes, independent text, compaction after nonfocused death, tab retention, admission boundaries, guarded framebuffer pixels and actual grid allocation. The model checks cannot establish native IPC authorization, cleanup or driver behavior.

## Resource accounting

| 1280×800 layout | Grid cells | Allocated buffers including history (bytes) | History alone (bytes) |
| --- | --- | ---: | ---: |
| Single | 138×37 | 518,328 | 211,968 |
| Columns | 69×37 + 68×37 | 514,572 | 210,432 |
| Rows | 138×18 twice | 722,016 | 423,936 |

These are hosted Vec capacities for the ordinary TTY cell type. Columns returned to 514,572 bytes after 100 round trips. Both main and alternate screens and the paint cache count toward the totals. Each stacked panel retains 64 full-width history lines. Reflow scratch, transient prompt parsing, input, fonts, kernel rings, process heaps and allocator fragmentation are separate. The 1,024-byte input and 8,192-byte output rings are preallocated in the kernel. No additional PTY broker slots are requested. The serialized Linux PTY comparison returned to four descriptors after 100 cycles. Its timing is specific to Desktop Terminal's hosted backend.

| Standalone release ELF | a50224d19 bytes | cf05435df bytes | Change |
| --- | ---: | ---: | ---: |
| sunlight-tty-server | 5,063,856 | 5,072,048 | +8,192 |
| sshl | 721,848 | 726,408 | +4,560 |
| sunlight-sessiond | 139,784 | 143,880 | +4,096 |
| sunlight-init | 45,568 | 45,568 | 0 |

Matched source exports used the same embedded service linker flags and release target, with uac-gui, graphical-sunrise plus ssh-dev, and ssh-shell-fixture respectively. Combined increase was 16,848 bytes. The kernel, other shared-library consumers and packed Server image are excluded. The earlier installed generation predates this comparison and is unsuitable for attributing total payload changes.

## Installed guest runs

All captures are QMP scanouts of the installed Q35 guest on TCG with two vCPUs and 1 GiB RAM. Installation `8be80a3d-5873-43d0-b1bd-2aee5cf96488` was isolated under `vm-helios-pulse-01`. The verification records include the boot source and SSH user probe. Compare expected, installed and running payloads in the version receipts. Builds include working tree documentation, so use the recorded digests to identify the tested payloads.

* Generation 19 supplied the [original console](tty-split-01-evidence/before.png). It ran an earlier Alpha build. Global used and private bytes were 241,864,704 and 71,327,744. It had 41 tasks and 117 descriptors. The Smart Bar showed 12% CPU in this frame.
* Generation 20 exercised [Sunrise](tty-split-01-evidence/sunrise.png), [columns](tty-split-01-evidence/columns.png), [rows](tty-split-01-evidence/rows.png), [independent commands](tty-split-01-evidence/commands.png), [Top](tty-split-01-evidence/top.png), [resize](tty-split-01-evidence/resize.png), [maximize](tty-split-01-evidence/max.png), [restore](tty-split-01-evidence/restore.png) and [multiple tabs](tty-split-01-evidence/tabs.png). The single and column frames had 13% and 16% CPU respectively, subject to sampling noise. Adding a second shell increased global used bytes by 1,724,416, private bytes by 1,683,456, kernel heap by 52,840, tasks by one and descriptors by three. See [paired counters](tty-split-01-evidence/single-columns.log).
* Generation 21 added selective redraw, seat checks and allocation preflight. [Four samples](tty-split-01-evidence/measure21.log) follow single, columns, rows, single order. After one close the system returned to 41 tasks, 117 descriptors and the starting private byte count. Repeated exits exposed two problems. Shell 22 could not register because dead names still occupied the 64-entry registry. The kernel also retained a process slot for each child's unconsumed exit status, despite physical page reclamation. Kernel heap rose about 10,400 bytes per cycle. [Failure evidence](tty-split-01-evidence/failure21.log) records the first failure.
* Generation 22 includes b9199a2ed. When full, init checks the existing endpoint capability and ID against the kernel before reclaiming a stale name. Kernel entries and live registrations remain protected. A shell exits on failed registration and the console reports startup failure if the unresolved panel disappears. Before another spawn or fresh prompt, the parent collects the status of exited panel children with nonblocking waitpid. This leaves foreground jobs alone. A final receipt can remain until the next request or parent exit.

### Sustained output

[Two Top processes](tty-split-01-evidence/dual.png) ran from 20:33:49 through 21:03:51 UTC on 2026-12-30 in generation 20. Both refreshed independently while a second split tab remained available. Every 17 seconds the driver switched focus, used the list arrows, stepped the divider both ways, changed to rows and back, maximized and restored, returned focus, then switched tabs and back. The [geometry trace](tty-split-01-evidence/geometry20.log) has 1,060 publications for 106 rounds. The [focus samples](tty-split-01-evidence/focus20.log) check the amber rule on both sides. Totals were 212 focus switches, 212 divider steps, 212 orientation changes, 106 maximize/restore pairs and 212 tab switches. The arrows exercised TUI scrolling. This run did not stress scrollback eviction with a sustained append-only stream.

[System counters](tty-split-01-evidence/load20.log) held at 132 descriptors, 46 tasks and one account session. Used bytes rose from 271,572,992 to 272,359,424. Private bytes rose from 81,547,264 to 82,333,696. Kernel heap rose from 5,054,800 to 5,063,488. The samples settled by round five. The initial and [final](tty-split-01-evidence/end.png) CPU indicators read 13% and 15%. These are whole-system snapshots. They cannot isolate renderer cost or prove cache attribution. Both programs exited with status zero. Closing the other split tab and exiting the original shell left a [working survivor](tty-split-01-evidence/survivor.png) in /tmp. The [settled sample](tty-split-01-evidence/settled20.log) had 41 tasks and 117 descriptors. The sustained run predates selective repaint and the registration fixes.

### Lifecycle regression on generation 22

The VirtIO run paired each Ctrl+Alt+V with a successful endpoint lookup before typing exit and waiting for physical reaping. [100 registered children](tty-split-01-evidence/split22-events.log) all used scheduler slot 41. Each exited with status zero and published a new right-hand geometry, with 100 corresponding expansions of the original shell. The earlier linear heap growth disappeared. [Samples](tty-split-01-evidence/split22-counters.log) after cycles 1 and 100 show 74,461,184 private bytes, 117 descriptors, 41 tasks and one session throughout. Kernel heap moved from 4,819,504 to 4,822,720 bytes in two steps. The final three samples agree. The small residual has no allocator attribution.

Host measurements include QMP, guest scheduling, serial buffering and roughly 30 ms polling. Creation ends at the TTY lookup success marker, before greeting completion. Cleanup starts at Enter for exit or Ctrl+W for a tab, and ends at the scheduler's process_reaped marker. Percentiles use the nearest rank.

| Operation | N | Min ms | Median ms | P95 ms | Max ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Split creation | 100 | 144 | 183 | 212 | 215 |
| Exit cleanup | 100 | 34 | 37 | 72 | 74 |
| Tab creation on VGA | 100 | 102 | 138 | 141 | 144 |
| Tab cleanup on VGA | 100 | 67 | 109 | 113 | 115 |
| Character or backspace to visible change | 20 | 33 | 39 | 43 | 44 |
| Divider step to visible change | 20 | 155 | 165 | 177 | 180 |

The [visible latency samples](tty-split-01-evidence/latency.log) measure host sendkey to a changed QMP pixel crop, including capture and comparison. Ten rounds alternated x and Backspace in the editor and minus and equals with Ctrl+Alt at the divider. These are end-to-end observations with capture overhead. Isolated paint time, baseline timings, tail latency under load and general performance equivalence remain unknown.

At [ten tabs](tty-split-01-evidence/capacity.png), 100 attempts interleaved with digit shortcuts, 110 direct chords and 100 individually paced down/up sequences produced no new geometry, process creation or reaping. The [limit notice](tty-split-01-evidence/limit.png) matched 26, 70 and 76 footer crops respectively. [Counts and hashes](tty-split-01-evidence/reject22.log) list QMP replies, lifecycle events, initial and final counters, then ImageMagick signatures of 1100×38+0+762. All runs stayed at 50 tasks, 144 descriptors, one account session and 5,292,480 kernel heap bytes. Some attempts showed the editor, including [literal input](tty-split-01-evidence/reject22.png) during rapid tab changes. A persistent notice can appear in successive frames. There is no per-rejection serial acknowledgment, so 100 distinct deliveries remain unconfirmed. Nine tab closes returned to 41 tasks and 117 descriptors.

[Pointer drag and focus](tty-split-01-evidence/mouse.png) changed 69/68 columns to 74/63 and routed pwd to the left side. The right side used SunInput scalar composition to create and [list a Persian filename](tty-split-01-evidence/persian.png) and [echo Arabic and box drawing](tty-split-01-evidence/arabic.png). The serial bytes preserve logical order. Ctrl+F2 presented [desktop authentication](tty-split-01-evidence/seat.png). [Guest selection](tty-split-01-evidence/guard.png) was blocked while root retained the seat. The same account entered the [desktop](tty-split-01-evidence/desktop.png) and Ctrl+F1 [restored both panels](tty-split-01-evidence/return.png).

[55 complete round trips](tty-split-01-evidence/switch-events.log) followed, with 110 recorded Display handoffs. The SSH probe timed out when the QMP loop occupied the monitor. [Verification after release](tty-split-01-evidence/desktop22.log) confirmed the same running payload and SSH user shell. The desktop remained running in the background.

[btop](tty-split-01-evidence/btop.png) requested 80×24 at 63×37. After 22 divider steps it redrew at 85×37 beside the [independently responding shell](tty-split-01-evidence/btopid.png). Only the shell and monitor appeared in the process list. No process access rules changed. This verifies application response to changed dimensions. It does not distinguish polling from signal delivery. Quitting returned [status zero](tty-split-01-evidence/console22.log) and the two exits reaped both shells and returned to [login](tty-split-01-evidence/logout.png). These checks used the installed root fixture. They do not establish non-administrator inheritance, hostile-client isolation, UAC, screen locking or stale-authority rejection.

### Framebuffer and Server scope

On the second generation 22 boot, standard VGA forced [Limine fallback](tty-split-01-evidence/console22-std.log) at 1280×800. Display deferred its own buffer. The user never started a desktop. The same payload passed SSH and [single-panel login](tty-split-01-evidence/stdsingle.png). The [100 Ctrl+T / Ctrl+W cycles](tty-split-01-evidence/tab22-events.log) registered and physically reaped 100 children. The [settled counters](tty-split-01-evidence/tab22-counters.log) held at 117 descriptors, 41 tasks and 66,007,040 private bytes. Kernel heap rose from 4,773,864 to 4,777,080 bytes, the same residual as on VirtIO.

[ifconfig and Top](tty-split-01-evidence/stdcolumns.png) exercised networking and live telemetry beside a shell and [changed to rows](tty-split-01-evidence/stdrows.png). Ctrl+Alt+X terminated Top and its panel, leaving the network output intact. Ctrl+W closed a [two-shell tab](tty-split-01-evidence/stdtab.png) and both children were reaped. Ctrl+F2 to the desktop form and Ctrl+F1 back [preserved the split](tty-split-01-evidence/stdf1.png). The [last exit](tty-split-01-evidence/stdlogout.png) left 40 tasks, 114 descriptors and zero account sessions. [S5 shutdown](tty-split-01-evidence/shutdown22-std.log) was followed by a verified cold start. This is console-only use of Alpha. Display and other base services still start. No Server image, dependency inventory or equivalent service exclusion was verified.

### Narrow-panel regression and final scope

Generation 22 at 800×600 showed [progressive fragmentation](tty-split-01-evidence/fragmentation22.png) as a divider moved one cell at a time. Each step had treated the previous resize's line endings as hard breaks. Generation 23 (cf05435df) marks only breaks created by console reflow and compacts those rows in the bounded resize scratch buffer. The ordinary Cell size and allocation measurements stayed unchanged. Earlier VT wraps can remain after widening. The [16-column repeat](tty-split-01-evidence/narrow23.png) shows the rewrapped greeting and the compact footer. The [geometry and identity trace](tty-split-01-evidence/console23.log) records the distinct boot resolution, both shell IDs and UID/GID 1000 in each. The Guest card uses the ordinary bootstrap user account.

[Independent environments](tty-split-01-evidence/env23.png) show an empty marker in /home/user and an exported marker in /tmp. The [failed command](tty-split-01-evidence/status23.png) produced status 1 in the focused footer. The compact prompt omits some fields, including host information shown by the Smart Bar. Both shells were reaped and the guest reached zero sessions before [shutdown](tty-split-01-evidence/shutdown23.log). The isolated VM was left stopped with VirtIO and automatic resolution restored.

The full milestone remains **PARTIAL**. Evidence spans multiple verified generations. The 30-minute test ran on generation 20, the lifecycle and VGA gates on generation 22, and the final narrow-screen and unprivileged checks on generation 23. The final build has no complete repeat of the earlier matrix. Remaining gaps include rapid shortcut delivery under capacity pressure, a verified Server profile, native security and Desktop Terminal regressions, live mode changes, native palette and missing-resource tests, and matched baseline performance and image measurements. The [gate ledger](TTY-SPLIT-01-results.json) distinguishes scoped successes from missing evidence.
