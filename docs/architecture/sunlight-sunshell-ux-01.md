# SUNSHELL-UX-01 — Sunrise

**Opt-in implementation; partial qualification.** See [commands](../terminal/sunrise-prompt.md)
and [results](sunlight-sunshell-ux-01-results.json). Artifacts live in
`target/sunshell-ux-01/`. No kernel mechanism or authorization change.

## Ownership and transport

Previously native sshl built a 128-byte prompt, including a literal
@sunlight, and sent OSC 9001;prompt. Terminal retained 64 bytes, measured
MonoRegular pixels and clipped to half the footer. tty_server independently
constructed a root-path label. The hosted std binary uses its own readline;
it is not the native desktop or console. No existing native prompt builtin
or utility installation was found.

SunShell now owns configuration, data collection, status and segment order.
`prompt::Config` holds the theme, overrides and threshold. `Snapshot::render`
takes borrowed data and returns Classic text or a semantic frame. The
new OSC 9001;style payload starts with s/m/l/p (Sunrise/Midnight/Minimal/plain)
and tab-delimited fields a/u/r/d/g/k/e/b/t/i (logo, identity, UID-zero
mark, directory, branch, success, failure, elapsed, time, input). Values
replace control and directional formatting characters. Payloads stop at a
UTF-8 boundary within 480 bytes of a 512-byte parser. Treat all PTY
display data as untrusted; a footer does not authenticate a session.
Classic retains its original operation. Graphical appearance uses TUI
roles, Material V1 Sunlight when available, geometric wedges, ASCII
fallback and separate foreground/background painting. Preview uses TUI
RGB/indexed/basic/plain styling, not cursor movement. No Ratatui feature.

Terminal owns display and editing. It fits fields on redraw, reserves
editor columns, clips the edit canvas between left and right content,
and measures the editable prefix separately. Styles never enter the edit
buffer or width. The existing single-line editor scrolls; no multiline
editor or new wrapping mode. Tab still uses nonce-bound completion against
the shell environment and cwd. History, UTF-8 cursor movement, foreground
ownership, app_done, final-child selection and WAIT_SLAVE_READABLE remain
on existing paths. Console requests ShellMsg::PROMPT (9) on attachment,
inline completion or foreground return; word zero is length and seven
words carry up to 55 ASCII bytes. Redraw reads the cache. Console lacks
graphical styling and may clip long combinations.

The shell times nonblank submissions with monotonic_now_ns, excluding
editor wait. It observes existing $? after execution and foreground
settlement. Duration is whole ms, strictly above threshold. No external
command, timer worker, refresh write or directory scan. Local time uses
the timezone client on demand; failures omit time. The hostname is read
once per session on demand. UID checks are display hints only. No identity
repair or authority inference from HOME, USER or root spelling.
The cwd stays intact; HOME is a display boundary. Helios Git is packaged
separately. The optional reader opens only cwd/.git/HEAD (160-byte
buffer); the guest fixture verifies symbolic HEAD parsing, not Git history
or an end-to-end checkout. No persistence or startup dependency.

## Evidence

Host shell 34 + 27 tests, Terminal 34, TTY 49 and TUI 25. Split OSC,
Unicode deletion and narrow/wide editor bounds are covered. KVM2 auto
clockevent, ordinary scheduler, independent disposable disks. main1 shows
wide Fira 14, home, root, /usr/share, pwd, failed cd (!1), themes,
sysfetch, ls icons, tree, Top and restored footer (2142ms). four1 is
KVM4 Fira 16 narrow. show1 places a second Terminal with Top behind the
first. reg1 exercises pipe, redirection/readback, editing/history, Tab,
cat stdin and Ctrl+D. tty1 is the authenticated text console. mini1 is
ordinary MiniType with Ctrl+Q; efi1 is Q35 OVMF. Other graphical runs
use Alt+F4. Closure checks require detachment, Terminal reap and PTY
destruction; shutdown uses a new Terminal. These checks do not establish
a complete resource ledger. The pilot predates the final preview color
and pipeline dispatch refinements; release includes both. git1 failed
on the harness colon key; git2 displays main. movie2 is a key-stepped
guest recording, not a latency measurement. showhd1 lacked the ELF alias.
showhd2 hit the old 1280x800 capture assertion. showhd3 captured the
1920x1080 VirtIO desktop with the resolution check corrected.

Host benchmark: 1001 optimized samples per theme of formatting and wire
construction at /usr/share with precollected inputs. See bench.rs and
bench.txt. Median ns / allocation calls including growth / wire bytes:
Classic 467/9/41, Sunrise 792/15/58, Midnight 792/15/58, Minimal 429/9/33.
Native release sshl 624480 bytes vs UX-03 release2 609456 (+15024).
Warm default dynamic path: zero VFS calls, one timezone lookup and one
query when enabled, one logical PTY submission. Host cache miss and
optional Git each add at most open/read/close. These are source counts,
not measured IPC retries. No prompt refresh while blocked. Guest latency,
allocator traffic, render cost, idle CPU and keyboard latency remain
unqualified. Host times exclude transport and service waits. No exhaustive
script, Ctrl+C, Unicode glyph, deep-path, long-line or command-path matrix.

## Decisions

| Gate | Decision |
| --- | --- |
| Sunrise default | Hold for native performance and broader regressions |
| Persistent preferences | Hold for verified per-user durable configuration |
| Automatic sysfetch | Hold; keep explicit invocation |
| Terminal appearance settings | Hold; no settings integration qualified |
| Production Fira Code | Hold; pilot evidence only |
| Further customization | Allow bounded session-local experimentation only |
