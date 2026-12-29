# SUNEDIT-ENGINE-01

## Audit and ownership

The starting point is [SUNEDIT-UI-01](../apps/SUNEDIT-UI-01.md) at
`727494d62`. Its [measurements and captures](../apps/SUNEDIT-UI-01-results.json)
remain the historical reference. See the [new results](SUNEDIT-ENGINE-01-results.json)
for this extraction.

* [TextBuffer](../../sunlight-ui/widgets/text_buffer.rs) already owned UTF-8
  lines, logical navigation, search and range operations. The editor crate's
  text_buffer module is a compatibility re-export. Keep the line vector.
  The measured bottleneck was snapshotting and reparsing on every edit and
  undo. A rope, gap buffer or piece table would still pay those costs.
  Bulk insertion now splits once at the insertion point and splices rows
  together. Empty-range replacement respects the requested insertion point.
* [EditorDocument](../../sunlight-ui/widgets/editor_document.rs) owns a
  buffer, TextEditorState, save point, history, revision and decorations.
  There is one per tab. Unrelated sessions share only the allocator of
  revision numbers. The old borrowed TextEditor constructor remains available
  for hosts managing their own history.
* [TextEditor](../../sunlight-ui/widgets/text_editor.rs) already handled
  pointer selection, menu, wheel, caret reveal, clipping and clipboard.
  It now routes typed input, paste, cut, deletion, Ctrl+Z/Y/Shift+Z and menu
  commands through the owned session when present. Ctrl+arrows and Ctrl+Home/End
  share navigation with the widget. Keyboard events go to the focused instance.
  Hosts can route clicks to each instance and send FocusChanged on focus loss.
* [Native document](../../sunlight-edit/src/document.rs) retains labels,
  paths, temporary backing, tab order and close policy. The [application](../../sunlight-edit/src/main.rs)
  still owns Run arguments, dialogs, file authorization, encoding checks,
  512 KiB open limit, saves, query UI, status and CSD. Replace All is one
  whole-range edit. The app supplies its [font](../../sunlight-edit/src/typography.rs)
  through VecText, retaining Fira and the bounded Inter/Noto Arabic fallback.
  The toolkit does not embed those assets or depend on the app.
* TextInput remains the bounded single-line search control. TextView is a
  scrolling display, and DocumentEditor owns rich-document formatting.
  None needs another plain-text implementation. Native Window and the
  Linux Wayland host deliver Event and Canvas. The existing app clipboard
  adapter uses native IPC or wl-copy/wl-paste on Wayland. The Wayland click
  timer uses a hosted monotonic clock. The model requires only core and alloc.

## Embedding

Run the [two-pane example](../../sunlight-ui/examples/two_editors.rs) with
`cargo run -p sunlight-ui --target x86_64-unknown-linux-gnu --example two_editors`.
It draws into one hosted framebuffer and checks independent focus and undo.

```rust
use sunlight_ui::{Event, Rect, widgets::{EditorDocument, TextPosition, TextRange}};

let mut doc = EditorDocument::new("one\r\ntwo");
let start = TextPosition { line: 1, col: 0 };
doc.edit(TextRange { start, end: start }, "new ");
doc.select_range(start, doc.buffer().cursor());
doc.selection.focused = true;
let bounds = Rect::new(0, 0, 480, 320);
let response = doc.widget(bounds).with_gutter_width(48).update(Event::Key('X'));
assert!(response.changed);
assert_eq!(doc.encoded(), "one\r\nXtwo");
assert!(doc.step(false));
```

Use `load_text` to reset a session, `buffer().lines()` for borrowed access
and `encoded()` for output. Uniform CRLF is preserved. Mixed newlines become
LF. `set_crlf` changes output policy and dirty state independently of normalized
text revisions. Call `mark_saved` after successful persistence. Check
`EditorDocument::dirty` for the save point including separator changes.
Set `read_only` to block edits and history traversal. Host replacement
remains explicit and preserves that flag. Use `can_step` and `step` with
false for undo and true for redo, or dispatch TextCommand through the widget.

Use `set_cursor`, `select_range`, `selection_range` and
`selection.clear_selection()`. TextPosition uses zero-based logical lines
and Unicode scalar columns. Ranges exclude the end. `byte_in_line` and
`position_at_byte` convert line-local UTF-8 offsets. `is_grapheme_boundary`
lets callers check extended clusters. As in UI-01, arrows and deletion use
scalars and can split clusters. With rich-label, EditingLine maps byte
stops to visual positions and emits selection or highlight segments.
Mixed-direction visual arrow traversal, arbitrary script coverage and
Arabic shaping beyond the app's 4096-byte line limit remain outside coverage.

Rebuild the inexpensive widget borrow for each event or draw. Supply the
same bounds, `with_font`, `with_gutter_width` (zero hides numbers),
`with_menu_bounds` and `with_clipboard_source`. Use `with_current_line`,
`with_caret_visible` and a custom or system Theme for painting. Use
`scroll_to(row, pixels)` for independent scrolling and
`ensure_cursor_visible` after programmatic moves. Wheel input changes three
rows per detent. Horizontal reveal follows the caret. Draw the surface,
optional sorted `draw_search` matches and context menu in that order, or
use `draw` for the combined surface and menu. Only visible rows are painted.
The host owns invalidation, focus, blink scheduling and frame presentation.

## Provider contract

Poll `last_change()` after mutations. It reports previous and new revisions,
the old range and the new range. Read inserted text from the current buffer.
If the previous revision differs from the consumer's snapshot, resynchronize.
Only the latest transition is retained. Loads, edits, undo and redo issue
fresh process-local revision tokens. Selection and scrolling keep them valid.

Capture the revision with the needed text. On a worker, build
`DecorationLayer::new(revision, items)` with Decoration ranges and styles
(Foreground, Background, Diagnostic underline, Search or Gutter).
Return the owned layer through the host's queue. On the UI thread call
`install_layer(id, layer)`. It rejects stale or cross-document tokens,
replaces one layer, or removes it for an empty result. Higher IDs paint
later. Sorting and prefix indexing happen during preparation. The index
retains overlaps across the viewport boundary. `set_layer` is synchronous
convenience for small results. Every text transition invalidates all layers.
Providers should coalesce outstanding work and bound their own results.
No worker, parser or external service is started by the widget.

## Resource model

Undo and redo move the same entries. At most 128 operations and 2 MiB of
combined inserted and removed string capacity are retained per document,
plus entry metadata. A larger single edit applies and clears the undo chain.
New edits clear redo. One normalized save point, row offsets and a set of
changed rows support exact content equality. Regular edits check affected
rows only. Returning to the saved line count after structural edits can
rescan all rows. Long lines still require scalar scans, newlines can shift
the line vector, and full replacements, search and serialization can touch
the entire document. No cap is imposed on host-owned tabs or provider data.

## Hosted qualification

**PASS** on x86_64 Linux. The app passed 19 tests including the original
17, mixed Persian/Latin layout and keyboard history through a line join.
Sunlight UI passed 309 library tests with app, rich-label and svg, and 311
with wayland-keyboard added. One additional opt-in test passed separately
on a virtual KWin compositor with a private runtime directory and D-Bus
session. It transferred mixed text with wl-copy and wl-paste, exercised
read-only copy and independently undid cut and paste. The two-pane example
ran successfully. A default-feature check for x86_64-unknown-none passed.
The Wayland tests cover backend integration and clipboard, without a Linux
port of the native application. The session test dropped 256 pairs of
editors. It checks isolation and behavior, not allocator settlement.

### Release samples

Run this command at `8f14630fd` and `d02c6a18e` to repeat the comparison.

```sh
cargo test -p sunlight-edit --target x86_64-unknown-linux-gnu --release --bin sunlight-edit -- editor_sample --ignored --nocapture --test-threads=1
```

Before → after, times in microseconds. The four rightmost columns show
the middle line. The JSON also includes the first and trailing empty rows.
Dashes denote an unavailable undo or redo.

| Size | Init | Load | Private KiB | 100 wheels | Insert | Backspace | Undo | Redo |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 KiB | 10.76 → 12.58 | 7.59 → 4.17 | 1668 → 1588 | 1.88 → 1.98 | 0.88 → 0.98 | 1.76 → 0.76 | 0.91 → 0.20 | 0.82 → 0.21 |
| 100 KiB | 1.10 → 1.22 | 223.83 → 193.84 | 2144 → 2032 | 1.73 → 1.62 | 7.27 → 0.84 | 37.87 → 0.56 | 130.61 → 0.17 | 94.44 → 0.16 |
| 1 MiB | 1.84 → 2.10 | 1937.64 → 1769.23 | 6432 → 5512 | 2.05 → 1.31 | 186.22 → 1.12 | 418.34 → 0.61 | 1046.66 → 0.24 | 950.34 → 0.20 |
| 10 MiB | 3.42 → 2.62 | 12417.62 → 13374.55 | 50352 → 41364 | 1.47 → 1.34 | 2384.23 → 0.79 | 2149.03 → 0.51 | — → 0.12 | — → 0.15 |
| 16 MiB | 2.67 → 2.27 | 14201.88 → 16762.83 | 90288 → 67212 | 0.99 → 1.01 | 3119.34 → 0.63 | 3440.01 → 0.43 | — → 0.12 | — → 0.12 |

Each version ran once in its own process with ascending sizes and 63 ASCII
bytes plus LF per row. Init constructs EditApp. Load accepts an in-memory
string. Private memory is Linux smaps_rollup for the entire test process
after load, including source, allocator retention and previous test sizes.
Wheel events use the editor handler and advance 300 rows except at 1 KiB
where the content fits. Typing and backspace include event dispatch and
status updates. History samples call step directly. Timings exclude disk,
paint and presentation. These are individual observations subject to cache,
timer and scheduling variation. Large loads were slower in these samples.
At 10 and 16 MiB the old snapshot exceeded the budget on the first edit.
Both sizes now retained undo and redo at all three positions. These sizes
exercise the toolkit through the hosted app model, bypassing native open.

## Disposable native qualification

The existing isolated KVM installation at `/tmp/sunlight-devvm03-isolated`
was stopped at generation 67. The canonical VM stayed stopped. No disk
was copied or reinstalled. The manager rejected an initial build when its
inputs changed during compilation. A full `dev.sh update --headless`
from fixed sources installed generation 68. The dirty flag reflects the
untracked Markdown draft. The expected, installed and running system
identities matched. The independent editor build matched the base image
and the running hashes for PIDs 55, 60 and 66. SSH verification passed
before and after desktop login. See the JSON for payload digests.

### Generation 68 at d02c6a18e

All captures are lossless QMP scene output at 1280 × 720, default scale.

* **Appearance and layout PASS at the sampled size.** [Dark](sunedit-engine-01/dark.png)
  and [light](sunedit-engine-01/light.png) show the same open documents,
  Horizon controls, menus, active tab, sidebar, current line and status.
  F10, Right twice, Down and Enter switched themes live.
  [Search](sunedit-engine-01/search.png) shows the selected match on line 4.
* **Interaction PASS for exercised paths.** Opened two paths via Run,
  cycled tabs, attempted typing and Delete in the [read-only tab](sunedit-engine-01/readonly.png),
  selected all, copied, pasted into the editable document and checked undo
  then redo. Inserted a newline, typed and backspaced, saved with Ctrl+S,
  searched, created a tab, typed and undid three characters and closed it.
  Ctrl+Q exited. A new process [reopened the file](sunedit-engine-01/reopen.png)
  and appended an exclamation mark to the mixed-direction first line.
* **Authority and persistence PASS for these files.** SSH cat and wc
  independently verified the exact saved text including the intervening
  blank line, three LF bytes and no final newline. The first save was 44
  bytes and the second 45. SSH cat could not open the chmod fixture even
  after a restore attempt, as in UI-01. The directory showed 10 bytes and
  [desktop terminal cat](sunedit-engine-01/cat.png) independently returned
  the original text. Existing non-atomic writes and failure handling were
  unchanged. No crash, power-loss or write-failure injection.
* **Identity, window and lifecycle PASS for Run and ordinary close.**
  Display detached the last window and removed the app instance for all
  three verified PIDs. Scheduler reap released 660, 725 and 725 user frames.
  The loader reported zero live instances. Two empty native temporary
  backing files remained in /tmp after closing untitled documents.
  This inherited behavior and allocator caches preclude a leak-free claim.
* **Resources PARTIAL.** Empty Run request to visible was 80 ms (trace
  30290), compared with 100 ms in the UI-01 generation 66 sample. Guest
  Top again showed 2.5 MiB private and below 0.1% idle CPU. The release ELF
  grew from 2,388,600 to 2,392,712 bytes. Sending 43 pairs of a and Enter
  with 18 ms holds and approximately 45 ms between key requests reached
  line 43 at the first capture and 44 when settled. One upward wheel detent
  shifted the top row from 21 to 18. Both observations match UI-01. These
  are single runs on different system builds, without input-to-photon timing.
* **Small displays PARTIAL.** Hosted shrink, grow, narrow menu, zero-size,
  caret and scroll tests passed. The previous native resize evidence remains
  in UI-01. Movement, resize, maximize, nondefault scale, launcher search,
  every file association and logout were not repeated in this extraction.

### Final regression at 97ad5547a, generation 69

Review found that retyping a selected character with the same value could
leave the selection active. The widget now collapses the selection without
creating a content revision or undo entry. The final hosted totals above
include that regression. The JSON's `performance.final` repeats the release
sample on this revision. At 10 MiB the middle insert took 671 ns, the load
13.32 ms and process private memory was 40,020 KiB.

The isolated VM filesystem lacked space for deployment scratch. The two
staged payload files were temporarily moved to private host storage, then
restored after the manager's verified deployment. The installed disk stayed
in place. The dirty flag reflects documentation and captures. Expected,
installed and running build IDs agreed, the base and independently built
editor matched both live digests, and post-desktop SSH verification passed.

[Dark after save](sunedit-engine-01/final-dark.png) and
[light with search](sunedit-engine-01/final-light.png) show PID 54.
Typed into the read-only tab and attempted Delete, copied its unchanged
contents into the other tab, undid and redid paste, then typed x, selected
it backwards, retyped x and typed y. SSH cat returned the three lines
`سلام abc`, `Read only` and `xy`. SSH wc confirmed two newlines and 25 bytes.
Two undos removed both letters. Two redos restored them. Find reported
one match. PID 59 reopened the saved file. Both processes detached and
were reaped, each releasing 725 frames. The loader reported no instances.
The isolated guest was stopped and its stopped state confirmed.
