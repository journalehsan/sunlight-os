# Sunlight native CLI design guidelines

Ship a common presentation policy through [sunlight-tui](../../sunlight-tui/src/lib.rs). Keep formatting separate from collection, filesystem traversal, process identity, permission checks, network requests and service mutations. A utility should build only its typed view model, select a descriptor profile, then render to a byte sink. Keep the default framebuffer feature off for new CLI consumers; enable `native` only when needed and initialize the environment at entry. Ratatui belongs on sustained interactive screens such as Top, rather than one-shot output.

## Compatibility contract

| Destination / mode | Color | Icons | Layout and units |
| --- | --- | --- | --- |
| Interactive human report | `auto` uses known capability; nonempty `NO_COLOR` disables automatic SGR | `auto` uses negotiated supported symbols only | Responsive; human units only when compatible or explicitly selected |
| Unknown TTY / `TERM=dumb` | Plain for dumb, conservative for unknown | None | ASCII layout and safe width; never truncate data fields in legacy mode |
| Pipe, capture, redirected file | No added ANSI by default | None | Existing records, delimiters, ordering, whitespace, units, encoding and status |
| `--color=always` | Explicit SGR override, including a pipe, if supported | Independent | Preserve the chosen record layout; no cursor controls |
| `--color=never` | No SGR | Independent | Same selected layout |
| `--icons=always` | Independent | Use negotiated profile with fallback; explicit decoration allowed only on eligible human reports | Measured cell widths; no unassigned PUA guesses |
| `--icons=never` | Independent | None | No empty icon columns |
| `--plain` | No SGR; overrides presentation options | None | Existing stable layout, with any legacy decorative exception identified and tested explicitly |
| JSON, byte transform, path filter | No styling switches on machine records unless a separate human renderer exists | None | Exact schema or bytes; no implicit human layout |

Evaluate each descriptor independently. A tty on stderr does not authorize color on redirected stdout, and vice versa. Explicit safe presentation options override environment defaults, with `--plain` highest priority and last explicit choice within the same option family. `NO_COLOR` governs color rather than icon selection or a deliberate data format. Do not automatically add decoration to data, and keep legacy results byte stable. For example, current redirected `sysfetch` includes ANSI; an explicit new plain mode can provide a clean stream, but removing legacy redirected color by default requires a measured compatibility decision, release note and byte fixtures. `clear` is itself a control operation. Preserve existing stderr/stdout placement even when a legacy error is written to stdout. Test status and write errors independently, including broken pipes and partial writes.

Extend option parsing per command, after checking aliases, clustering, `--`, positional operands and script dispatch. `ls` currently scans every option byte (some proposed long switches can silently activate `-a` or `-l`); add exact long parsing before clustering and define migration for ignored tokens. `free -h` means human units, not help. `echo` prints option-like text; `printf` takes a format and `grep` patterns; do not inject common options into literal/stream tools. `fold -w` is a data transform width. `sysfetch` ignores args today, so record intentional changes to ignored-argument behavior. Keep JSON flag semantics for `lsblk`, `storagectl devices` and `devicectl` independent. SunShell must pass the effective output sink to its built-in renderer, including child built-ins, without probing the parent PTY for redirected output.

## Shared components

| Capability | Available | Next change needed |
| --- | --- | --- |
| Semantic color | `Role`, `Output::style`, ANSI16/256/RGB, status and file roles | Map warm logo roles, contrast-test on light and dark backgrounds; never encode status by color alone |
| Detection | Native `isatty`, winsize, `TERM`, `COLORTERM`, nonempty `NO_COLOR`; pixel geometry is an RGB heuristic | Explicit descriptor and renderer profile; width and glyph profile independent; use ASCII on unknown surfaces |
| Buffered writes | `Buffered` handles short writes and counts sink operations | Document flush/partial and retry policy; existing adapter maps write error to fmt error; add byte-safe path and backpressure tests before adopting |
| Units | Fixed `Text`, `Bytes`, `Percent`, `Duration`, checked basis point helpers | Legacy units and explicit rounding, unknown vs zero, physical vs logical and measured versus estimated labels |
| Columns | Grapheme cell `width::Field`, `prefix`, `columns` | Pure stream row planner; safe escaped display names separate from raw bytes; column allocation/stable ordering and width negotiation |
| Glyphs | ASCII/Unicode `Glyph`, semantic `Icon`, `SymbolProfile` width metadata | Branch glyph family, versioned glyph-set capabilities and ANSI-free ASCII paths |
| Meters | Plain percent meter; Ratatui `Screen::meter` and `segments` | Stream segmented meter with deterministic remainder apportionment, bounded width and no data on unverifiable denominators |
| Tables | Width fields and Ratatui `TableRow` | Stream table row emitter and responsive field priorities without retaining unbounded directory data |
| Interactive | Optional Ratatui core, session/keyboard/backend and screen widgets | One profile policy across both backends; ordinary reports need none of these dependencies |

Prefer one bounded buffer and one set of semantic roles, with a raw bypass for data. Align before applying SGR. Keep all data accessible through stable original output even where a compact view hides a column. Sanitize controls and quote unusual filenames only in the opt-in human view; preserve literal filename bytes in legacy streams. Reject or fall back on unsupported width profiles; renderer width and grapheme width may differ.

## Proposed layouts

These are visual sketches; angle-bracket fields require data from the indicated owner.

```text
sysfetch compact                      sysfetch detail (side by side at ≥76 cols)
* SunlightOS <release>                     ;   :   ;        <user>@<host>
  Kernel  <name / release>              .  \_,!,_/  ,      OS          <release>
  Arch    <arch>                         `.,'     `.,'      Kernel      <release>
  Uptime  <duration>                      /         \       Arch / CPU  <values>
  CPU     <model>                    ~ -- :         : -- ~  Uptime      <duration>
  Memory  <used / total>                  \         /       Memory      <used / total>
                                          ,'._   _.'`.      Display     <resolution / backend>
                                          '  / `!` \  '     Shell       SunShell
                                             ;  :  ;        Terminal    <known client>
                                                            Palette     <optional swatches>

ls compact                           ls long
Applications/  bin/  etc/  home/      MODE        SIZE  NAME
note.txt       tools/                <verified>   4 KiB  note.txt
                                     <verified>       —  bin/

free summary                         free detail (verified snapshot only)
RAM   [########----]  <used / total>  tracked  <managed + pinned boot>
Swap  <used / total>                 shared   <unique backing>
                                     pinned   <measured separately>

lsblk                                storagectl mounts
DEVICE  TYPE  CAPACITY  FS  MOUNT     MOUNT  DEVICE  PROTECTED  TARGET
<id>    <bus> <bytes>   <fs> <path>   <id>   <id>    <yes/no>   <path>

networkctl                           sunlightctl list
<interface>   <kind>                 SERVICE        STATE     POLICY   PID
  Link     <carrier>                 <service>      <state>   <policy> <pid or —>
  Address  <CIDR>
  Gateway  <address / unavailable>
```

Use the original SunLight ASCII artwork from `sysfetch.rs` with amber rays and warm orange outline; keep the compact `*` mark usable with MiniType. Primary values neutral, labels muted, warnings warm. Keep scope explicit: source/CPU/IP/DNS are optional today, Display fields require bounded read-only Display metrics, Terminal identity requires explicit client information and no claim on console/unknown. Report graphics backend and pixel format only if supplied; do not infer a GPU model or driver. Swatches are interactive and optional. Share counters with Top when available; preserve legacy sysinfo fallback and label it.

`ls` can gain semantic directory, executable, link and device colors with actual metadata. Do not color synthetic mode bits as if measured. Retain suffixes or type text for monochrome. Initial implementation may preserve the current traversal limit; a subsequent traversal qualification must prove full enumeration, order, metadata cost and bounded memory before enabling adaptive sorting or columns by default. `stat` and `file`: optional key/value reports, leave script output. `z`: optional ranked list if the existing query route permits it; preserve parent-shell cwd. File mutations remain quiet on success; do not add prompts.

`free` must use Top's conserved snapshot model for any segmented physical breakdown: tracked = managed + measured pinned boot; unique shared is not sum of process maps; physical zRAM is separate from logical swap. Preserve current `-h/-m/-g` stream behavior. `memoryctl` keeps verification and full ledger; opt-in concise rows may use the same formatter with sequence and nonexact state still visible. `uptime` may gain concise duration labels, `uname` stays canonical, and Top's existing view remains independent. Only show private resident and CPU percentages where the process census and sample interval make them meaningful; do not derive a `ps` command from Top.

No native `tree`, `df`, `du`, `ps`, `ip` or `mount` was found in the audited image. If separately scoped in future: tree branches `├──` / `└──` with `|--` / ``--` ASCII, explicit depth and bounded traversal; df uses authoritative filesystem-used and available space with named filesystem and mount; du sorts only when explicitly requested and compares like quantities; ps labels states, hierarchy and resident/CPU data when the census supports them. Use existing `storagectl mounts` for mount facts; do not calculate filesystem free space from `lsblk`. On capacity meters require an authoritative denominator; print the numeric percentage with warning text. Leave these absent spellings outside the implementation milestones.

`ifconfig` may compact its existing IPv4 block, but its literal `eth0: UP` is not measured link state. `networkctl` supplies interface kind, admin state and carrier separately; retain unavailable values and offline cases. `resolvectl` groups origin and servers, `ping` keeps sequence and exit semantics, `fetch` may use a bounded stderr progress line when that stream is a TTY. `sunlightctl` and session/device/power/thermal/time/locale reports can share aligned fields; preserve enables, lifecycle requests and identifiers exactly. Show pending/unavailable explicitly. `id`, `whoami`, KV/query payloads and text processing remain data; format help separately. `audioctl status` can share key/value and percentage formatting; no decoration of capture data. `help` can group dispatch categories without treating the hard-coded help string as the source of truth. Wise Owl controls and diagnostics with their own parsers retain request IDs and output contracts; audit individually before offering human styling.

## Symbols and prompt

| Class | Production MiniType | Fira Code pilot / limit | Fallback |
| --- | --- | --- | --- |
| Light box drawing | Shared procedural strokes for common junctions | Same painter; mixed, dashed, heavy, rounded and double strokes not fully qualified | `+`, `-`, `|` |
| Blocks | Shared quadrants/shades; selected block masks | Pilot adds procedural fractional blocks | `#`, `-` plus text |
| Braille | Procedural 8-dot rendering | Same; avoid assuming other terminals have it | ASCII meter |
| Powerline | No production profile contract | Two pilot procedural separators; no general PUA support | `<`, `>`, `|` |
| File types / Nerd Fonts | No negotiated symbol set | Existing font files and a survey Nerd Font do not prove rendered glyph or width | Text type, suffix or semantic ASCII marker |
| Sunlight logo | Existing multiline ASCII portrait usable | Wide sun glyph may occupy two cells or clip; do not make it required | `*` or full ASCII sun |

Use `Icon` as semantic identity, with a versioned compact Terminal profile and declared columns. Add a small licensed subset or procedural marks only after testing masks, mapping, copy behavior, widths and fallback on real terminals. Keep the mapping renderer-owned and opt-in until negotiated; avoid automatic PUA output and bundling a general icon font. Font cmap presence differs from painter coverage, width ownership and final raster. Production remains MiniType; 14 and 16 px Fira are pilot configurations.

Dynamic Sunrise prompt can proceed in ASCII: `user@host:cwd$` base, optional warm role, then an explicit status/notification extension. Preserve SunShell's OSC prompt boundary, no profile escapes in stdout, no change to PTY/editor semantics, right alignment, input cursor mapping or command status. Hold icons and live visual alignment on the symbol and renderer contract.
