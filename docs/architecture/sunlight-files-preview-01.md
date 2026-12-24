# SUNLIGHT-FILES-PREVIEW-01 — PARTIAL

The bottom strip (92–132 px) is gone. In a 960 px client the original
listing gains 132 px vertically and gives up 240 px plus a 10 px splitter
at the initial setting. Hiding Preview returns the entire post-sidebar
rectangle. Compare native screenshots baseline.png and final-home.png in
target/files-preview-01/screenshots/ (different window origins).

## Ownership and geometry

FilesApp arranges toolbar, body and status. The body allocates navigation
first; dock.rs splits the rest into listing and inspector. A future bottom
panel can reserve a row before this split, with separate focus, input,
lifetime and qualification. No terminal, new worker or new service.

The existing Tabler Preview_20 eye and menu action share the toggle.
Accent marks actual visibility; hover names the action. The independent
build used --package and previously missed the -p icon check; both now
select the existing Files pack. The shared provider is unchanged.

The divider consumes the gap, highlights on hover and uses ResizeHorizontal.
A drag clamps the width to 240 px through 40% of remaining space, reserving
300 px for listing. The minimum yields to that cap; below 180 px possible
width or 220 px body height the dock temporarily collapses. Default 30%.
Unchanged widths skip layout. The host emits Click instead of MouseUp on
left release; the first native run exposed a stuck drag and selection loss
(dragged.png, button.png). The fix consumes either release and is covered by
the regression test and final-wide.png. Blur and client resize cancel a drag.

Sidebar's four-byte KV transport now also serves account:<uid>:P (little
endian thousandths, hidden byte, version 1). Only toggling or finishing a
changed drag writes. Automatic clamps never replace the preference. Invalid
records fall back to defaults. KV failures log an unconfirmed save.
Directory, history and selection remain session state; startup opens Home.

The existing details renderer stacks media over measured, ellipsized rows.
It displays the bounded text buffer already populated on selection. Image
and PDF requests, worker ownership, cache, generation checks and shutdown
remain in thumbnails.rs. Hidden selections still load; toggling and dragging
do not request a selection preview. Grid reflow can expose new thumbnail
candidates. The existing file-operation engine remains the only transfer owner.

## Evidence and gates

Paths below relative to target/files-preview-01/. Installed generation 15,
UEFI KVM, four vCPUs, 2 GiB. Native captures use QMP scene scanout. Compare
lifecycle/baseline and lifecycle/final, small, medium for live digests.
Use regression/release2 and files3 for final results. Earlier captures
include failed probes and intermediate builds; before.png is legacy.
No ISO built. Stopped VM restored to 1280×720; final Files override selected.

| Gate | Status | Evidence and limits |
|---|---|---|
| Right layout, empty Home, full-height navigation | PASS | baseline, final-home |
| Toggle and current selection | PASS | final-hidden, repeat, final-unsupported: traversed /etc then /bin hidden; basename was current on show |
| Drag and bounds | PASS | hit, final-wide, final-details; hosted minimum, maximum, selection and proportion checks |
| Restart persistence | PASS | restart hidden, width-restart visible at previous wide setting; medium-home after reboot |
| Image, metadata, text | PASS | final-image, medium-image, filter (locale.conf); selected image retained across drag and F6 |
| Unsupported fallback | PARTIAL | /bin/basename is a readable launcher stub; wallpaper fallback observed on intermediate build only |
| Keyboard, Ctrl+L, Ctrl+F, Grid/Details | PASS | sample pictures, /etc, filter, small-image and small-details |
| Breadcrumb and history | PARTIAL | hosted geometry and navigation; native breadcrumb activation NOT_RUN |
| Context menu | PARTIAL | small-menu and medium-context did not capture an open menu |
| 1280×720, 1024×768, 800×600 | PASS | final-home, medium-home, small-home and corresponding image captures; 800 uses two grid columns and truncated Home labels |
| Main window resizing | PARTIAL | hosted resize passes; medium-resize shows desktop after Escape, not a native resize |
| Dark and light | PARTIAL | dark at all sizes, final-light and filter at 1280 only. Dark gaps visible on light; no live theme transition |
| Scrolling and hover | PARTIAL | hosted scroll and visible divider hover; exhaustive native scrolling NOT_RUN |
| Files UI, preview, thumbnail, navigation | PASS | regression/files3: 39 passed, one ignored host image writer |
| Icons, Monitor, UI | PASS | regression/icons 4, monitor 22, ui 296 plus 5 doc tests |
| Copy and move engine | PASS | regression/ops 15 including nested copy, cut, partial move and failure handling |
| Native copy/move | NOT_RUN | prior ICONS-03A transfer results are not candidate results |
| Lifecycle and shutdown | PASS | lifecycle/native PIDs 60, 64, 70 detached and reaped; medium-close includes worker and process |
| Cache and stale results | PARTIAL | hosted LRU, stale generation, priority and navigation pass; no synchronized native pending-close observation |
| Offline production Files and VM deployment | PASS | CARGO_NET_OFFLINE=true ./tools/vm/dev.sh update files; verify files matched 5bf85c33… at each resolution |
| Whole-system packaging | NOT_RUN | independent app deployment; no fresh ISO |
| Performance and leak exclusion | PARTIAL | snapshots below; no high-water or exhaustive race proof |
| Complete qualification | PARTIAL | missing measurements and native interactions above |

## Measurements

Matched Tabler release ELF 4,034,280 → 4,039,904 bytes (+5,624).
Home DEV-MEM samples (performance/baseline tick 11899, performance/final
tick 46944): guest private 122,589,184 → 122,601,472 bytes (+12 KiB),
used 281,432,064 → 281,444,352, shared 5,992,448 unchanged, tasks 44 → 44.
These are system counters. Reaped Files user frames 5,569 → 5,572,
20 page tables each. Before final launch and after final close, ticks
46444 and 57744: 42 tasks, used 256,237,568, private 99,778,560,
shared 3,710,976, page tables 1,818,624 bytes. Heap used differs by
123,864 bytes; no attribution to Files. Repeated toggling exercised five
successive native clicks and twenty hosted hide/show pairs.

Per-process peak private memory BLOCKED by snapshot-only evidence.
Native thumbnail request counts, selection-to-ready latency and resize CPU
NOT_RUN. Screenshot delays are not timings. Keep ICONS-03/03A pending
thumbnail, baseline Grid timing, transfer and optical limitations open.
Next: qualify native pending-close, request counts, latency and drag CPU
alongside transfer, context menu, resize and remaining theme coverage.
