# SUNLIGHT-TERMINAL-FONT-01 — Native Terminal typography pilot

The 9×20 MiniType viewport remains the production default. The pilot
is isolated to Terminal. Build with `SUNLIGHT_TERMINAL_FONT_PILOT=1`
and launch `terminal --font-pilot=14` from Desktop Run (Super+R).
The other accepted physical pixel sizes are 12, 16 and 18. A launch
without the argument uses MiniType even in the pilot image. The separate
build output prevents a pilot ELF from being reused in an ordinary image.
See the [results ledger](sunlight-terminal-font-01-results.json) and
[local evidence](../../target/terminal-font-01/README.md).

## Ownership and existing capabilities

Graphical Terminal owns the viewport. It reads the PTY master, demuxes
shell OSC messages for its ASCII prompt and editor, feeds the remaining
bytes to `sunlight_tty::TerminalGrid`, resolves each cell's attributes,
and paints changed cells to a native Canvas. Display retains focus,
window resize, composition and close authority. TTY/PTY and SunShell
retain transport, foreground relay, job lifetime and input semantics.
The prompt editor, window chrome and tab labels still use MiniType;
the pilot sizes only the output grid and its published PTY winsize.

TerminalGrid holds distinct main and alternate screens, a bounded
scrollback ring, UTF-8 state across chunks, and a bounded VT parser.
It already handles SGR (including RGB and 256 colors), cursor movement,
erase, save/restore, alternate screen and cursor visibility. The
ordinary model assigns a column to each printed scalar. There is no
graphical output selection or copy/paste integration in this client;
the prompt editor's byte-oriented input is a separate contract. The
framebuffer console's glyph atlas and TermCell adapter remain independent.

MiniType uses build-generated alpha masks (it already has grayscale
antialiasing), including Fira Code and its OpenMoji fallback. The plain
ASCII bitmap path and framebuffer helpers remain available. sunlight-ui
owns Canvas clipping/blending and the VecText widget interface.
sun-font advanced registers application-supplied OpenType bytes, uses
Rustybuzz/ttf-parser and ab_glyph_rasterizer for outlines, and has separate
mask and line caches; its RichLabel paragraph path adds grapheme handling
and bidi. There is no native font discovery service. Build-time sources,
RAMFS font resources, and Helios font discovery are distinct; see
[font backend architecture](../graphics/font-backend-architecture.md).
sunlight-tui provides symbolic marks, ASCII fallbacks, display-width
formatting and terminal output policy. Its grapheme width helper is useful
for formatting but does not define terminal cursor ownership.

## Pilot behavior

Register the existing static Fira Code Regular and Bold files in one
window-owned font context. Use cmap lookup and masks directly, without
cross-cell shaping or programming ligatures. Cell advance rounds up
from the regular face's advance; both weights use the same baseline.
The height is the larger of 20 pixels or the rounded vertical metrics.
Paint opaque SGR backgrounds, then blend grayscale ink, clipping it to
the owner span. Underline is a grid line; inverse and cursor use the
model's foreground/background swap. Fall back through MiniType (including
single-scalar monochrome emoji) and its question-mark replacement.
Window resize invalidates the previous pixel cache and preserves the
font context; it uses the existing grid resize, scrollback reset and PTY
winsize publication.

The opt-in grid uses unicode-width scalar widths with ambiguous
characters narrow. A wide lead owns the following continuation; overwrites
and erase expand to both halves. A wide character wraps before a short
right edge and resize drops a cut lead. The graphical cursor can address
either column and inverts the whole owner. There is storage for one
zero-width mark on a preceding visible owner, no extra column for
format controls, and a replacement in a one-column grid. Mark placement
uses the face's mark bearing, not GPOS; uncovered marks are omitted.
ZWJ, variation and skin-tone sequences and regional pairs are not
grapheme-cluster layout. This avoids shifting following cells for the
tested scalar cases, but does not establish a general Unicode policy for
terminal applications. Selection and copy must eventually serialize the
lead once, include retained marks, skip continuation cells and follow
an independently tested policy when crossing rows. Clipboard support
is unimplemented here.

The shared painter handles light solid box junctions, quadrants, shades
and all Braille patterns. The pilot adds procedural fractional blocks and
two optional one-column Powerline solid separators. Box characters outside
the existing procedural subset fall through to the face or bitmap; double,
heavy, mixed, dashed and rounded stroke fidelity is not qualified.
The fixture includes those differences. CJK and Arabic/Persian in the
fixture demonstrate missing-glyph behavior and cell positions. The
existing Noto Naskh Arabic resource can supply those outlines, but its
proportional joining/positioning and visual order are a separate problem.
Do not infer Persian support from cmap coverage or RichLabel success.

## Font and symbol choices

Fira Code is already maintained in the repository and used for the base
MiniType role. The pilot's regular and bold source faces total 608,992
bytes, with the existing [OFL notice](../fonts/FiraCode/OFL.txt) kept
with the assets. File size is not process residency. The rows in the
local survey record exact file size and sample cmap coverage; they do
not imply native readability, timing or raster equivalence.

| Candidate | Redistribution and decision |
| --- | --- |
| Fira Code | SIL OFL 1.1; minimum asset churn and established build path. Native pilot at 12/14/16/18 px; 14 px is the comparison with the 9×20 default. |
| JetBrains Mono | SIL OFL 1.1; natural second candidate for small sizes, but another family needs paired native evidence. |
| Iosevka Term | SIL OFL 1.1; narrow fixed advance and selectable build profiles. Qualify the exact build; do not assume default Iosevka and Term variants have identical metrics. |
| Hack | MIT plus Bitstream Vera notices and naming conditions. A compact conventional option with broad terminal symbols. |
| Cascadia Mono | SIL OFL 1.1; actual Mono variant avoids the Code ligature choice. No native pilot for it. |
| DejaVu Sans Mono | Bitstream Vera, DejaVu and applicable additional notices; check naming conditions. A useful symbol/script coverage comparator. |
| Source Code Pro | SIL OFL 1.1; compact traditional code face. Coverage varies by release and style. |

The desktop SVG/TGA catalog is UI art, not a terminal font or a codepoint
assignment. The Material Icons/Symbols PUA maps are existing resources
but lack a terminal width contract and several development semantics.
Nerd Fonts Symbols Only is a useful reference (the inspected mono face
is ~2.61 MB), with multiple upstream symbol licenses. Do not adopt
its complete repertoire for this pilot. The shared `Icon` identifiers,
`SymbolProfile`, and one-/two-column values keep semantic identity
independent of transport assignment. Every identifier has an ASCII
fallback. No utility emits icons because of this change. Future
emitters should require an interactive output profile and fall back to
plain text for files, pipes and unknown terminals. Start with a small
licensed Sunlight Symbols subset, or procedural glyphs for junctions and
separators; qualify the chosen coverage and width table together.

## Cache and performance boundaries

The window reuses the shared mask cache keyed by registered face, glyph
ID and physical size. Style is represented by face identity. The
raster configuration is invariant (unhinted grayscale, unit pixel
phase); any later variations, fractional phases or hinting must become
part of the key or replace the cache. The pilot uses at most 256 entries
and 128 KiB of accounted mask allocations. The queue, metadata,
allocator overhead, transient miss scratch and readonly font mappings
are separate. The line cache stays unused. Hits reuse the alpha mask
without glyph allocation; cold misses allocate raster scratch and a
mask. Font selection is per launch; window close releases the owning
process. Workload samples in the ledger are for the whole process or
the explicit cache counters as labeled; they cannot establish peak RSS.

On the optimized KVM2 pair, both renderers had a 660 ms median producer
time for three 1 MiB writes. This is a PTY producer receipt, not a
presentation fence. Terminal used 9.36% of machine capacity for bitmap
continuous output and 8.09% with outlines; Display used 8.60% and 8.25%,
respectively. In the same short observations, outline Ratatui Top in
tree view was 0.89 percentage points below its prompt guest CPU, inside
the +2 pp ceiling for that observation. Idle aggregate CPU differed
by about four points between the two guests; these ten-second windows
support no general idle performance conclusion. Task CPU, RSS
endpoints, both timer receipts and earlier pairs are in the ledger.

The optimized 14 px Terminal exit recorded 1,770,904 warm hits, 120
misses and 17,080 accounted bytes. A separate native batch probe recorded
roughly 11–35 μs per cold ASCII mask (including insertion), 141 ns per
warm retrieval, and 41,847 accounted bytes after forcing eviction with
754 lookups across faces and sizes. This is cache time, excluding
viewport paint and Display. Guest private RSS for the Terminal
process was 20,570,112 bytes at the sampled endpoints in both modes;
those samples do not isolate font residency or measure the peak.

VirtIO scanouts cover four sizes, both backgrounds, source and color
fixtures, fractional blocks, Braille, Powerline, the ASCII icon profile
and Ratatui Top's normal, memory and tree views. The 54-frame recording
includes typing, scrolling and window geometry changes. KVM4 passed
the visual and exit smoke test. Alt+F4 detached the focused Terminal,
destroyed its PTY and reaped its process in both matched modes.
The supplemental minimized restore attempt lacked a confirmed Top
exit; its partial measurements are retained without a lifecycle pass.

IDLE-04C's relay was left intact. Terminal still polls the master at its
existing 16 ms idle / 1 ms recent-output settings; the 530 ms caret
phase can trigger a new frame even without incoming text. The viewport
compares content and cursor state before raster lookup. Display commits,
paint time, and confirmed input-to-scanout latency require separate
measurement. QMP keyboard injection is useful for lifecycle and receipt
checks, with no claim of physical key-to-photon latency. Short guest
observations are pilot results, not production qualification.

## Decisions

- **SUNLIGHT-TERMINAL-FONT-02:** ready for a targeted qualification
  cycle; production enablement is held. Optimize scrolling, repeat
  matched measurements, qualify all stroke classes, clipboard/selection,
  broader grapheme handling and supplementary coverage before changing
  the default. Keep the same shared rasterizer and explicit fallback order.
- **SUNLIGHT-UTILS-UX-01:** ready for ASCII-first ls/tree formatting and
  semantic icon plumbing. Hold automatic graphical or PUA output until
  the interactive profile is negotiated.
- **SUNLIGHT-UTILS-UX-02:** ready for optional formatting and presentation
  work with byte-checked redirects and existing utility behavior.
- **SUNSHELL-UX-01:** ready to design a plain-safe Sunrise prompt. Hold
  automatic symbols, font-dependent padding and any change to PTY
  relay/editor semantics.

Future appearance settings should choose validated sizes and registered
face IDs before first PTY geometry publication, with explicit damage and
cache invalidation for live changes. Future ligatures require opt-in and
cell-to-cluster mapping that survives overwrite and selection. Future
Persian/RTL needs independent joining, visual-order, bidi controls,
mixed-direction cursor/selection/copy, scrolling and resize tests.
