# SUNTERM-03 · Console hosting and Sunrise

**PARTIAL.** See the [gate ledger](SUNTERM-03-results.json) and [evidence](sunterm-03-evidence/). Based on Dos Navigator by RIT Research Labs.

## Baseline and scope

The starting tree at 0177a60fb6e0c0c788a5f1009183cd7e9dd56e77 included uncommitted reliability and unrelated work. [01A](SUNTERM-01A.md) introduced TerminalView over a backend and terminal grid. [01B](SUNTERM-01B.md) introduced ChronosView over a guest Session and direct guest video. [02](SUNTERM-02.md) brought both into one CSD window. Each pane retains its own runtime or PTY. The host routes input to the active pane, services background work, limits the window to eight tabs and two guests and confirms closure of live sessions.

[02A](SUNTERM-02A-results.json) explicitly withheld sign-off. Generation 4 had eight local masters and seven authenticated external PTYs. Further public key authorization encountered account-file lookup errors before PTY admission. Earlier sustained runs predate final pointer and TTY logout fixes. Heap growth, early input, Navigator restore and sustained output verification remain open. The local and SSH pools remain eight each in the SSH build. Master notification, read sequence retries, foreground relay and bounded input batching are unchanged.

The only guest used is .sunterm-02-vm, UUID 027e2ea7-2a55-44ae-a3a2-34141f9a19cc, installation 8e5d2848-c29e-48b4-85e2-861406ec1b15, SSH 22953, two TCG vCPUs, 4096 MiB, VirtIO 1280×800. [Generation 4 verification and settlement](sunterm-03-evidence/before.txt) confirmed the installed build and live Terminal bank 0. Offline qcow2 checks passed. The [desktop](sunterm-03-evidence/desktop-before.png), [original stream prompt](sunterm-03-evidence/terminal-before.png), [applications and root home](sunterm-03-evidence/packages-before.png) and [Navigator](sunterm-03-evidence/navigator-before.png) were captured on the scene head. No reference attachment was available in the conversation. The requested colors and existing symbol registry guided the new prompt. No independent Home or Applications volume is configured here. The pre-existing Wise Owl namespace startup error also appears in the preceding generation's serial log. It is separate from the VFS shutdown barrier.

## Package and data

Logical source sizes count regular file bytes including licenses and build inputs. RAMFS embeds a subset. The pre-existing development packaging uses static entries in sunlight-fs/src/ramfs.rs. No new port, separate runtime, online publication or repository installation is implied.

| Bundle | Before | After |
| --- | ---: | ---: |
| ChronosDosShell.sunapp | 11 files, 57,012 B | 74 files, 1,866,711 B |
| DosNavigator.sunapp | 66 files, 1,810,630 B | retired |
| SunlightMines.sunapp | 6 files, 4,904 B | retired |
| Btop.sunapp | 6 files, 2,768,813 B | 7 files, 2,778,086 B |

Keep org.sunlight.chronos.shell and its historical directory. Version 0.2.0 uses the 386 real-mode profile. Program maps directly to C so existing absolute paths work. SUNSH.EXE, AUTOEXEC.BAT and the original tests remain there. The 63 original DN files include DN.COM, DN.PRG, ancillary directories and README.TXT with conditions and disclaimer. Run `python3 tools/dos_navigator_package.py` to check the pinned program inventory and static paths. The two original Sunlight Mines copies matched the baseline TESTS/SUNMINE.EXE (SHA-256 269e6b62de7adad85549bee002f822604a2f7e640504609c7c431984547096d4). Legacy artwork and manifest samples under tools/fixtures/chronos are outside installation. No replacement guest software was fetched.

Use Ctrl+Shift+2 for Chronos. Run `DN.COM` or `TESTS\SUNMINE.EXE` from C:\. The DOS EXEC stack permits two suspended parents for SUNSH → DN.COM → DN.PRG. The direct Ctrl+Shift+3 Navigator profile remains available. Esc exits Mines. The desktop Chronos action selects Terminal. Explicit standalone sun-exec chronos remains available for the old host and its separate overlay. Vortex's Start, suggestions and search tables and SunExec registry drop the independent apps. Internal lifecycle enum slots remain for index compatibility. No sweep of Desktop, existing installed packages or user shortcuts occurs. No matching generated shortcut files were observed on the baseline.

Terminal validates the installed Chronos entry, imports a fixed read-only base into each guest and provides a private writable C overlay. D has no imported host documents. T is temporary. First open takes the lowest free numbered workspace in ~/.config/sunlight/chronos/org.sunlight.chronos.shell/terminal, using exclusive creation of cN.lock. There are eight workspace names across processes. A missing cN starts empty. A malformed snapshot fails closed. Guest paths are data in a bounded SCOW01 record stream, never host path components. The snapshot contains changed entries, attributes and tombstones. Closing saves through an exclusive temporary file and rename before releasing ownership. Save failure keeps the live tab open. The 512 KiB snapshot budget limits saves. A crash can leave a lock or .new file. Preserve these files for manual recovery while all sessions are stopped. There is no automatic stale lock removal.

Package installation, replacement and removal do not write those directories. Existing guests run from their imported bytes. On reopening, an overlay takes precedence over the new base. The legacy standalone overlay and user-installed apps are left alone. There is no automatic import. Persistence across reboot requires durable Home. A simultaneous non-atomic package replacement during the import itself is unqualified.

## Console contract

Format 1 already describes a console via application.kind = "terminal" and runtime.type = "helios". The [btop manifest](../../Btop.sunapp/Manifest.toml) retains org.sunlight.helios.btop. Optional entry.arguments is a literal array of up to eight nonempty strings, at most 96 bytes each, with no escapes or control characters. Spaces and shell metacharacters stay literal. Git's --version desktop default now lives in its manifest. Omission selects no arguments. Optional entry.working_directory supports "Program" with canonical path verification. Otherwise the session inherits its starting directory. Terminal's font, symbols, history and sizing apply. Unsupported runtimes keep their prior dispatch. No Windows loader changes.

The active desktop calls SunExec. A validated system console bundle can be offered to Display as a packed basename up to 24 bytes. Display authorizes the active unlocked Vortex caller and selects a Terminal window in the same session and epoch. The kernel's existing bus peer observation supplies only an embedded Terminal classification to trusted Display for its current IPC caller. This is the provenance check user space cannot make using a title or PID alone. Display retains up to eight requests per window and rechecks the owner incarnation on consumption. A bit in the existing snapshot signals work. No new wake timer or service. Terminal decodes the canonical name and validates the bundle again before opening a fresh PTY. Full or closing tabs can refuse a request. Queue admission does not guarantee process start. Concurrent cold launches before window registration can create separate windows.

Without an eligible host, the launcher uses the existing --terminal-app= argument. SunShell is the PTY relay and launches the declared program via the normal foreground spawn path with structured argv. It never evaluates command text or presents a shell after the application exits. Terminal retains a status pane. App tabs derive their label and bounded TGA artwork from the installed manifest. The ordinary interactive command btop continues to use the current shell. Only desktop requests from Vortex use the existing-instance channel.

The old registered SVG exists and the manifest path was correct. The running dock skipped the static icon provider when its theme had no override. The desktop directory loader also assigned ordinary .desktop files generic file artwork and the baseline contained no generated btop shortcut. The dock now consults the registered fallback. The system registry can opt in via application.desktop_shortcut = true. Vortex synthesizes an installed shortcut using Presentation and its owned image cache, suppressing duplicates by name or identity. No desktop file is written. The 48 px TGA is a conversion of the packaged SVG so the native Terminal can use the same icon without linking the SVG stack. Unrecognized tab artwork falls back to the profile icon.

## SunShell

Use `prompt set sunrise` for two lines, `prompt set compact` for one, `prompt set classic` or `prompt set plain`. Midnight and Minimal remain. Use `prompt list`, `prompt preview`, `prompt segment git on`, `prompt segment privilege on`, `prompt segment time off`, `prompt threshold 1500` or `prompt reset`. Theme, threshold and segment masks are saved in ~/.config/sunlight/prompt. The graphical Alpha default is Sunrise. SSH starts in Classic without a saved preference. TTY retains its bounded text footer. TERM=dumb and nonempty NO_COLOR select plain output.

SunShell builds a snapshot from the authenticated account, /etc/hostname, working directory and optional status, time and duration. Git reads only a bounded .git/HEAD in the current directory when enabled. The stream renderer chooses RGB, indexed or basic ANSI and asks the existing MaterialV1 registry for Sunlight and PowerlineRight only with advertised symbols. Otherwise it uses ASCII. TerminalView already draws the separator across a cell. Width calculations exclude SGR and count only the last row for editing. Very narrow lines fall back to text. Existing limitations include resize midway through editing, complex clusters, and the ASCII console footer.

## Hosted qualification

[Filtered output](sunterm-03-evidence/hosted.txt) uses x86_64-unknown-linux-gnu. Separate crate runs avoid feature unification. The combined Terminal/libc test selected the native dynamic heap and failed eight allocation tests and one directory test even serialized. The independent libc suite passed all 161. Chronos core passed 206 with one ignored, including snapshot and replacement. ChronosView passed nine, including the actual shell launching both guest applications. Terminal passed six ordinary tests. SSH-enabled PTY broker passed 14. SunShell passed 41. TerminalView passed 5 unit, 10 grid/view and two ordinary hosted PTY tests.

The direct_console_cycles test used Linux printf and a literal payload through 100 fresh PTYs in 176.789 ms. Descriptors returned to four, RSS 3272 → 3680 KiB. The separate Terminal profile reached its first shell canvas in 7.514 ms and ended 100 cycles at 14,724 KiB and five descriptors. Snapshot-to-stream Sunrise generation took 38.679 ms for 10,000 renders, about 3.87 µs each, excluding filesystem and IPC. The width sweep covers six themes, six widths and 100 repetitions. These are host observations.

## Native qualification

All captures are from the dedicated installed guest. Logs and images in this section use the [evidence directory](sunterm-03-evidence/). Generation 5 build 89f4f0aa84797badbb11336ccad3997a3d0c2bcc74237ccb0eced529135fcfe2 ran [Terminal PID 53](sunterm-03-evidence/terminal.txt). Generation 6 build ae93e8afd3e4d3675a3255a8a5cdc8c3554ecef7f30c3ce76f685905005044e2 ran [Terminal PID 51](sunterm-03-evidence/terminal6.txt) and then 173 with the same digest. The full deployment verified staging and the selected embedded Terminal matched the independent build. See [generation 5 serial](sunterm-03-evidence/native5.txt) and [generation 6 serial](sunterm-03-evidence/native6.txt). The second build changes Mines, snapshot record count enforcement and failed save retries. Tests below identify the generation actually exercised.

### A · SunShell

Generation 5 showed [two lines](sunterm-03-evidence/sunrise.png), [compact](sunterm-03-evidence/compact.png) and [a new shell retaining compact](sunterm-03-evidence/compact-restart.png). The [maximized shell](sunterm-03-evidence/wrapped-final.png) shows a Home insertion producing pwd, /bin, failed commands, a wrapped echo and cancellation with status 130. The pcd line came from malformed injected input. The [TTY](sunterm-03-evidence/tty-tested.png) exercised Home insertion, history and cancellation with its own footer. [Two interactive SSH sessions](sunterm-03-evidence/ssh.json) used the user account, ASCII separators, Sunrise, persisted Compact, plain and Classic. Input sent immediately behind false can reach the foreground relay. Commands were also submitted separately. Native narrow-width and Unicode directory coverage and a full editing matrix on each endpoint remain incomplete.

### B · btop

Generation 5 showed the [desktop shortcut](sunterm-03-evidence/desktop-after.png), [cold launch](sunterm-03-evidence/btop-cold.png), [btop controls](sunterm-03-evidence/btop-menu.png), [exit](sunterm-03-evidence/btop-exit.png), [warm launch](sunterm-03-evidence/btop-warm.png) and [three btop tabs after maximizing](sunterm-03-evidence/btop-resized.png). The active PTY changed from 106×25 to 141×36. The trial included closing a live application tab. Generation 6 showed the [application menu](sunterm-03-evidence/app-menu.png), [single search result](sunterm-03-evidence/app-menu-result.png), [cold](sunterm-03-evidence/app-menu-btop.png) and [warm](sunterm-03-evidence/menu-warm.png) menu launches. Closely spaced palette launches reached [four simultaneous btop tabs](sunterm-03-evidence/four-btop.png). One early Enter left the palette open, requiring another Enter. These were serialized desktop events. Simultaneous IPC senders, cross-session rejection under load and saturation remain unqualified.

### C · Chronos

Generation 5 showed [Navigator](sunterm-03-evidence/workspace-navigator.png), [Alt+X](sunterm-03-evidence/navigator-quit.png) and [return to DOS after Enter](sunterm-03-evidence/dos-return.png). A created ST03 directory was [empty on reopening](sunterm-03-evidence/persist-dir.png) and [absent from a second guest](sunterm-03-evidence/parallel-now.png). Generation 6 copied AUTOEXEC.BAT to SAVE.TXT, exited DOS, reopened the profile and [read the copy](sunterm-03-evidence/g6-restore.png). This tests session persistence. The controlled base revision is a hosted DriveTable test. The installed RAMFS image has no independently replaceable package store or persistent Home for a live update trial.

Generation 5 [exposed invisible Mines text and tiles](sunterm-03-evidence/mines-before-fix.png). NASM reproduced the original hash before editing. The guest used black foreground for full blocks and MUL destroyed DX holding the string color. The NASM source now preserves that attribute and uses gray blocks. Build with `nasm -f bin guest/sunmine/sunmine.asm -o ChronosDosShell.sunapp/Program/TESTS/SUNMINE.EXE`. The shipped SHA-256 is 4b4e7415059ad5bfb66cbe0c7bd4e1eb86fc50f64d40859257c769b69770ee02. The [hosted regression](sunterm-03-evidence/mines-hosted.txt) checks title and tile attributes. Generation 6 showed [the board](sunterm-03-evidence/mines.png) and [numbered cells after a click](sunterm-03-evidence/mines-play.png). Esc returned to the shell and DN.COM ran in the same guest.

### D · Workspace and cleanup

Generation 5 used the requested [shell](sunterm-03-evidence/workspace-shell.png), [btop](sunterm-03-evidence/workspace-btop.png), [Navigator](sunterm-03-evidence/workspace-navigator.png) order. Generation 6 switched between [Sunrise](sunterm-03-evidence/g6-shell.png), [Navigator](sunterm-03-evidence/g6-navigator.png) and [btop](sunterm-03-evidence/g6-btop.png). The post-desktop [SSH verification](sunterm-03-evidence/post-desktop6.txt) succeeded with five local PTYs in use. Ten native btop launches produced ten main process reaps, four on generation 5 and six on generation 6. Confirmed window close with live guests and foreground jobs restored 16 free PTYs, 44 tasks and 128 descriptors.

| Measurement | Observed |
| --- | --- |
| Generation 6 Run → Terminal visible | 250 ms |
| Cold desktop shortcut → first Terminal draw, generation 5 | 300 ms |
| Cold btop tab construction | 160, 150 ms |
| Existing instance tab construction | 70–110 ms |
| First alternate-screen canvas from application metadata load | 1,060–2,660 ms, ten samples, excludes scanout |
| [Generation 5 idle QEMU](sunterm-03-evidence/idle.txt) | 562 ticks over 10.004 s at 100 Hz, 56.2% of one host core, whole TCG guest |
| Generation 6 mixed workspace | 313,810,944 B used, 49 tasks, 140 descriptors |
| Generation 6 after final close | 283,168,768 B used, heap 5,454,944 B |

[Generation 5 samples](sunterm-03-evidence/mem5.txt) show heap 5,405,752 B after the window versus [5,112,448 B before](sunterm-03-evidence/memory-before.txt). Resource counts recovered but heap growth remains open. This run does not requalify sustained output, all eight SSH admissions or every readiness race. The combined hosted libc failure remains recorded. The [first](sunterm-03-evidence/shutdown5.txt) and [final](sunterm-03-evidence/shutdown6.txt) shutdown records show storage errno zero, no unresolved mappings, VFS settlement before S5, stopped state and clean offline image checks. No daily-use or unrelated VM was operated.
