# SUNLIGHT-UTILS-UX-01C — file lists and trees

[Measurements](sunlight-utils-ux-01c-results.json) · [native captures](../../target/utils-ux-01c/screenshots/) · [icons off/on](../../target/utils-ux-01c/screenshots/comparison.png) · [MiniType/Fira branches](../../target/utils-ux-01c/screenshots/branches.png)

## Contract and ownership

Reviewed [01B](sunlight-utils-ux-01b.md), [native streams](sunlight-utils-posix-01.md),
[TUI](sunlight-tui-01.md), [Terminal pilot](sunlight-terminal-icon-01.md), [registry](sunlight-symbol-registry.md)
and the prior native gallery and listing. No tree applet was installed. Find
already traverses by ordinal, but has search predicates and no sibling
lookahead. The new /usr/bin/tree row uses the same RAMFS marker and
executable resolver macro as free, dispatching by basename to sunlight-utils.
No new executable image, font, Ratatui dependency, service or authority.

* ls still defaults to /, last operand, icons off. Existing -a/-A, -F,
  -1/-C/-l and -h combinations retain their layout and filtering rules.
  Use `ls --icons=auto` in `terminal --symbols=14` or `--symbols=16`.
* Auto uses the existing tty, TERM and SUNLIGHT_SYMBOLS negotiation.
  Always forces Material on a tty, even if the terminal lacks those glyphs.
  Never omits marks. No mode puts marks in pipes. Color is independent:
  nonempty NO_COLOR disables auto; explicit --color=always retains the
  existing ANSI override, even off tty. --plain wins over both switches.
  Unstyled ordinary ls redirects keep the original byte writer and legacy
  long format. Terminal filenames escape controls and bidi overrides.
* One mark and one space share the filename's style. Width adds two cells
  before the page-local column search; SGR never enters the count. Wide names
  wrap rather than truncate. Long sizes align within each page. No whole
  listing buffer, extra stat, content sniff or per-file IPC.
* Directory V1 validates only file and directory kinds. Directory metadata
  wins over suffixes; home and .git are name hints, not account lookups.
  The TUI classifier handles explicit executable/link kinds for callers
  with that metadata. Extensionless files in /bin are not presumed executable.
  ELF and SunApp labels are suffix hints. No link, inode or device identity
  is available to prove alias cycles or follow symlinks. Do not infer actual
  permissions, app validity or link support from these screenshots.
* Tree defaults to . and negotiated icons. -a includes hidden names except
  dot and dot-dot, -d filters files, -L 1..32 limits child levels. Each
  active level has one 4096-byte page and one pending name to distinguish
  the final visible sibling across page boundaries. One bounded path buffer
  is shared. Only FT_DIR descends. Dot components are skipped; V1 rejects
  embedded slash and NUL. Depth and path bounds terminate descent even
  without inode identity. Read failures report the path on stderr, keep
  siblings and return failure. Counts exclude the starting path.
  The pilot gets connected box drawing; plain, redirected, dumb and
  unnegotiated terminals get ASCII branches. MiniType retains colored names.

## Qualification

Local evidence under target/utils-ux-01c uses disposable BOOT and MEDIA copies,
KVM2, clockevent=auto, production scheduler and the existing foreground relay.
Actual clock selections are in the ledger. The pilot keeps MiniType by default.
run.py records typed commands and serial offsets in each run.json. In fira
and mini, frames 0–5 show ordinary ls, -la, -lh, /, /bin and /usr/bin;
6–9 show the demo with marks disabled, auto, -la and -lh; 10–13 cover tree,
-L 2, -d and -a without marks; 14–17 cover auto on system paths and repeat.
The resized sets use 0–5 for demo 6–11. Geometry comes from the guest winsize
probe: 54, 80, 97, 120 and 139 columns. Completion expanded /usr/bi to
/usr/bin/. Screens show prompt return; Ctrl+Q (mini) and Alt+F4 (Fira)
have separate window, PTY, reap and subsequent S5 evidence. The comparison
pairs use actual captures of the off/on modes, not reconstructed screens.

check.py compares independently exported pipe bytes to fixture definitions
and FAT directory manifests, preserving duplicates and case. n is ls and b
is tree -L 1; keys 0..6 are empty, FAT 1024, tmpfs 128, tmpfs 512, FAT 49,
mixed tmpfs and FAT 4096. FAT short names follow native uppercase spelling;
directory slashes belong to ls. The mixed set includes 255 bytes, a shared
64-byte prefix pair, Persian, spaces and punctuation. Nested and hidden
examples also appear in the interactive demo. All 14 comparisons passed.
V1 reads including EOF for 128/512/1024/4096 were 2/5/8/30 for ls.
The 4096 fixture contains 111 directories and 3985 files.

Retained attempts: audit established identical 100-byte root files for
direct, cat pipeline and forced-icon redirection before its shell exited 1
at the FAT output step; the harness subsequently timed out. auditv and
auditv2 had later nonzero command statuses during repeated file capture;
the first also used a reserved exporter prefix. Cause of the later failures
is unresolved. These are not successful large file redirections. auditvp
instead reads the ordinary pipes with a disposable stdin hex exporter,
checking producer exits separately. No backend restriction was changed.

## Cost and decisions

The saved prior multicall ELF is 197168 bytes; the pilot is 213552 (+16384
including tree). Both formatters use stack storage, no heap allocation in
the listing algorithm. No allocator high-water instrument. The release
host benchmark alternated 30 measured pairs after two warmups over 4096
synthetic source names at 80 RGB columns. Median complete times were 1.946
and 2.049 ms; first sink 33.8 and 33.5 µs. The 160/192 batches are host
sink calls, not native writes. Both made 33 page calls including EOF.

The disposable native probe calls the actual V1 listing and stdout writer
loop six times per mode in separate Fira guests. 667 versus 757 bytes,
one successful PTY write and two reads each. Terminal close reported
47 versus 59 misses and 6704 versus 8175 mask bytes for the entire windows.
Native elapsed samples are tick-quantized, with different auto clock selections.
Zero samples are below resolution. They do not prove a speedup. Process
launch latency and isolated Terminal paint CPU remain unmeasured. Reaps,
cache snapshots and zero VFS descriptions at shutdown are bounded evidence,
not a long-duration leak test.

Opt-in ls and the shared classifier are ready within V1 limits. Tree is
ready for bounded native use on these backends. Keep default ls activation
off pending stronger performance and redirection evidence. UX-03 sysfetch
can prototype with the shared profile; Sunrise can reuse the capability
check but needs independent prompt width, editing and redraw qualification.
Neither follow-on is implemented here.
