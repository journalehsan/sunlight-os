# SUNEDIT-UI-01

## Audit at f470798b3

* sunlight-edit/src/main.rs owns a single document, an optional launch path, temporary backing, UTF-8 validation (512 KiB open limit), VFS writes, native Open and Save As dialogs with overwrite confirmation, and Save/Discard/Cancel on close. New and Open replace the current document after confirmation.
* The toolbar and hamburger dispatch New, Open, Save, Save As, Find, Replace, Select All, Cut, Copy, Paste and Editor Info. Find supports previous/next and replacing one or all. Ctrl+N launches a separate process. Escape dismisses transient UI or requests close.
* sunlight-edit/src/text_buffer.rs re-exports Sunlight UI's line-oriented TextBuffer. It normalizes CRLF to LF and uses Unicode scalar columns. TextEditor and TextEditorState own editing, navigation, pointer selection, context menu, clipboard and vertical scrolling. Undo and redo are unavailable. The app supplies line numbers, search overlays, position, selection and counts. The 2 MiB bump allocator never reclaims allocations.
* Normal Display decoration surrounds a second document header and a six-button toolbar. The app builds Material glyph TGAs locally. Window::run selects the dark theme. Sun Font supplies Inter UI roles and Fira Code MonoRegular.
* rappid-rabbit/src/chrome.rs uses WindowDecoration::Client, horizon::layout_controls, HorizonPalette and draw_control. App::take_window_action passes drag, minimize, maximize toggle and close to Window::run_with. Display owns outer geometry, resize, stacking, rounded floating frames and shadows. The client owns interactive exclusion regions. The browser has its own tab and navigation targets.

## Implementation

The application still launches as `sunlight-edit`. Sunlight UI now exposes Rabbit's three-control layout, hit testing and paint as `HorizonLayout::client`, `client_hit` and `draw_client`. Both consumers use the same Horizon geometry, state palette and WindowAction values. The editor sends Drag on press in unclaimed header space and MaximizeToggle on a nearby second press within 400 ms. It requires a matching press and release for menu, tab and control activation. Display authorizes each operation and routes managed close back to the editor. Display now reserves a six-pixel resize margin outside floating CSD surfaces with no explicit input region. Rounded cutouts, client pixels, shaped input, maximized and fullscreen surfaces keep their existing behavior. No kernel or protocol changes.

The title and tab strips share their geometry with pointer routing. Below 640 logical pixels the four menus become a single list over the same command table. F10 opens it, arrows navigate, Enter executes and Escape dismisses. The document list defaults to 18% of the width, clamped to 156–220 px, and hides by default below 540 px. Ctrl+T creates a document, Ctrl+Tab and Ctrl+Shift+Tab cycle, Ctrl+W closes one and Ctrl+Q requests a window close. The wheel over either document list changes tabs. Overflow keeps the active item visible.

The active Document and ordered inactive documents own the shared buffer, caret, TextEditorState, scrolling, path, save point and undo/redo history. Each edit records a UTF-8 snapshot with scalar cursor and selection. Undo history is limited to 128 entries and 2 MiB of text capacity per document. This trades an O(document size) copy per edit for straightforward whole-operation undo, including Replace All. The reclaiming libc adaptive document heap replaces the fixed bump allocator. New and Open leave existing buffers intact. Window quit walks dirty documents, and cancelled or failed saves leave the current document open.

UTF-8 remains the only accepted encoding. Status reports the output line separator. Uniform CRLF is preserved, otherwise the shared buffer's LF normalization applies. Paths with a nonzero reported mode lacking write bits use selectable read-only mode. VFS remains authoritative. Save As can create an editable copy. Character, word and line counts are available through Help → Editor Info.

The shared text widget clips each visible line, tracks a horizontal pixel offset for caret reveal and hit testing and accepts an optional current-line highlight. Search uses the same offset. Geometry separates title strip, tabs, search, optional navigation, editing area and status. Future panels can reserve part of the editing area before constructing the widget. No syntax, terminal, AI, project or language-server UI is present.

## Native evidence

The existing isolated KVM guest at `/tmp/sunlight-devvm03-isolated` was stopped before the work. The canonical VM was left stopped. Its disk was never copied. The isolated loader initially rejected the editor build due to a stale ABI. Full updates used `dev.sh update --headless` with SUNLIGHT_VM_DIR pointing to the isolated guest. Editor iterations used `dev.sh update text-editor`, normal close and Run launches followed by app version and digest checks. See [the results](SUNEDIT-UI-01-results.json) for build identities and separate qualification stages.

| Native 1280 × 720 capture | Observations |
| --- | --- |
| [Before](sunedit-ui-01/before.png) | Generation 65, PID 51. Separate Display title, document header and toolbar. |
| [Dark](sunedit-ui-01/dark.png) and [Light](sunedit-ui-01/light.png) | Generation 66, PID 89. Three real files opened from Run, main.rs selected, Ln 6 Col 1. The View menu switched themes without restarting. |
| [Persian](sunedit-ui-01/persian.png) | PID 96. Filename and document use the same fallback as Files. SSH cat returned the edited text `سلام دنیا!!`. |
| [Large search](sunedit-ui-01/search.png) | PID 112. 8,192 matches in a 524,288-byte document. |
| [Rabbit](sunedit-ui-01/rabbit.png) | PID 81. Native maximized browser. Restore and Ctrl+Q followed. |

All captures are unmodified QMP scene output converted losslessly to PNG. The two reference scenes use the same three filenames, the same Rust text, a narrow Open Documents rail, warm active underline, current-line fill and right-aligned status. The native window is 900 × 640 within the desktop. The official themes give a more neutral charcoal dark surface and a cooler gray light canvas than the references. Document icons use the semantic outline File glyph. Tabs use equal bounded widths and the OS controls have tighter spacing. The desktop, shadows and rounded frame remain visible.

## Performance

| Empty Run launch | Before | Redesigned |
| --- | ---: | ---: |
| Run request to visible, serial trace | 70 ms | 100 ms |
| Private memory, Top | 3.0 MiB | 2.5 MiB |
| Idle CPU, Top | <0.1% | <0.1% |
| Release ELF | 1,053,304 B | 2,388,600 B |
| Typing burst, first sampled line / settled line | 43 / 44 | 43 / 44 |
| One upward wheel detent | 3 rows | 3 rows |

Generation 65 PID 51 and generation 66 PID 92 are single observations, with different system builds and cache conditions. Startup uses Run traces 74020 and 575080. CPU and memory are rounded guest readings. The ELF includes shaping and licensed fallback faces. The initial reserve of the old allocator is gone. The QMP burst sent 43 pairs of a and Enter at approximately 45 ms intervals with 18 ms holds. The first screen request followed the final interval by 60 ms. Both reached line 44. The final editor showed rows 21 then 18 after a wheel step, the original 15 then 12. These samples do not establish input-to-photon timing or statistical performance.

## Regression record and HIG review

* **Hosted PASS.** 17 editor tests include Unicode round trips, directional caret stops, cancellation during multi-document quit, menu focus and narrow layout, independent histories, large documents and replace undo. Sunlight UI passed 303 library tests with app, rich-label and svg enabled. Without svg the existing brand asset test reported SvgUnavailable. Display required the sunlight-ui/app feature for its publication tests and passed 134 with 6 ignored. All 64 Rabbit binary tests passed, including chrome press/release exclusions and tab retention.
* **Interaction PASS for exercised paths.** Generation 66 included independent iterations. The pre-shaping editor exercised new tabs, both cycle directions, dirty close and cancellation, select all, copy/paste, undo/redo, save and Save As. The SSH user independently read `HelloHello` followed by two line feeds from /tmp/notes.txt and /tmp/copy.txt. The shaped build exercised the real Open dialog, Persian edit and save, and horizontal caret reveal at column 127. Find is case-sensitive. Replacing and read-only mutation rejection were tested in hosted code.
* **Large file PASS.** SSH wc confirmed 8,192 newlines and 524,288 bytes before and after the edit. Ctrl+End reached the trailing empty line 8,193. Editing the first character of line 8,192 and saving changed the last nonempty line from a digit prefix to `x234567890`, independently read with SSH cat. Search for abc returned 8,192 hits. This does not benchmark very long single-line search.
* **Lifecycle and resources PARTIAL.** Display detached the last window and the scheduler reaped each of PIDs 89, 92, 96 and 112, releasing 659, 659, 724 and 1,883 user frames respectively. This checks process settlement. It does not establish system-wide leak freedom or cover logout while a dialog is open.
* **Appearance and identity PARTIAL.** Qualified the existing Run command and native window, both official theme constructors, default-scale contrast by inspection and a live View menu switch. Launch also observes SUNLIGHT_THEME=light as Files does. No desktop-wide appearance subscription or scale protocol was added. Nondefault scale, launcher search and all file associations were not requalified.
* **Authority PARTIAL.** File dialogs and VFS remain the policy owners. No production authorization change. Native write failure injection, write stalls and crash recovery were not tested. Direct truncate/write is inherited and is not atomic.
* **Window and small display PASS at the tested sizes.** A generation 66 drag moved the window. Double-clicking unclaimed title space maximized it below the desktop panel and restored it. Pointer edge dragging initially failed because Display classified the full CSD surface as client input. The generation 67 fix was tested on both sides. The editor shrank from 900 × 640 to [444 × 640](sunedit-ui-01/narrow.png) using the right edge. F10 and Enter opened a second tab from the collapsed menu. Escape cancelled a dirty Ctrl+W. Growing back restored the sidebar. Undo, redo, copy, paste, minimize, dock restore and CSD close with Discard worked. [Rabbit resized](sunedit-ui-01/rabbit-resize.png) from the left edge, opened and closed a tab and quit. Its process was reaped.
* **Read-only presentation PASS.** On generation 67 the [read-only document](sunedit-ui-01/read-only.png) rejected typing and Delete, allowed selection and copy, and became editable after Save As. SSH cat returned `Sunlight` and a line feed from the new file, then `Sunlight`, a line feed and `!` after Ctrl+S. Escape cancelled a second Save As. The original still appeared in the directory, but SSH cat could not reopen it after chmod, so its independent post-test contents remain unverified.

Generation 67 used revision 1f0b6be1e. Expected, installed and running build IDs agreed and post-desktop SSH verification passed. The editor was byte-identical to the independently deployed generation 66 build. Live verification passed for PIDs 51 and 61. Both exited, the app version report showed no remaining instances, and the isolated guest was stopped.

## Remaining limits

* The Sun Font atlas alone drew question marks for Persian. The editor now uses Sun Font rich-label with the licensed Inter and Noto Naskh Arabic faces already used by Files. The fallback covers Arabic-script lines up to the existing 4,096-byte shaping limit. Editing commands still use logical Unicode scalar positions. Mixed-direction visual arrow navigation, grapheme-aware deletion and full font coverage remain unqualified. The separate Open dialog still displayed question marks for the Persian filename even though it passed the correct path.
* Horizontal scrolling follows the caret. There is no independent horizontal wheel gesture. The menu supports keyboard and wheel overflow. Very short windows, alternative scale factors and long names beyond the clipped label area need further review. The restore glyph tracks client toggle requests because the resize event provides dimensions without a maximized flag.
* Resource and latency figures are samples. No claim is made for worst-case search, unbounded tab counts or system-wide CPU changes. Per-document history evicts older snapshots as it fills. Startup files remain subject to the existing argument, path and UTF-8 limits.
