# Sunlight Files transfer architecture

Files and Vertex already use `sunlight_libc::file_ops`. SUNLIGHT-FILES-UI-01
adds common action IDs and labels there. Each client still chooses which
actions belong in its menu and passes the selected paths to the shared
operation. The existing VFS and clipboard authorization gates still apply.

| Action | Current production behavior |
| --- | --- |
| Open | Both clients use `sun_open` and the installed app catalog. No general Open With chooser is wired to their file menus. |
| Copy / Cut | Each records absolute paths and copy or cut intent in Display's typed PATHS clipboard. Copy Path publishes TEXT. Neither preparation mutates files. |
| Paste | Both synchronously call `file_ops::transfer`. Then they call `clipboard::finish_cut` with the completed prefix; the clipboard generation protects a newer clipboard item. |
| Move | Cut and paste use the native atomic no-replace rename with retained source/destination paths. Same-name moves are refused; cross-filesystem rename is not replaced by copy plus delete. |
| Rename / Delete / Trash | VFS has mutation APIs. The current Files and Vertex context menus offer no general rename, delete, trash or restore operation. The desktop Trash shortcut resolves its existing folder. |
| Create / Refresh | Shared exclusive creation, with each client responsible for refreshing its own listing and reporting errors. |
| Properties | Files owns its selection-specific dialog. Vertex does not offer the same dialog. |

## SUNLIGHT-FILES-OPS-01 proposal

[SUNLIGHT-FILES-UI-01A](sunlight-files-ui-01a.md#readiness) found no
sidebar dependency that blocks starting the shared job and dialog.
Production asynchronous cancellation still requires the output ownership,
publication, and VFS settlement contract below.

`transfer` builds a bounded plan of at most 8,192 nodes and 64 levels.
Execution occurs synchronously in the UI event call; a slow backend can
delay presentation and close input until it returns. There is no detached
operation lifetime, queue, pause or safe cancel API. A read, write, or close
failure attempts to unlink the current incomplete destination file. Earlier
successful files and created directories remain. A process killed during a
copy cannot guarantee that cleanup runs. The source is never deleted as
fallback for cross-filesystem rename.

1. Split planning, execution, and reporting inside the existing shared
   implementation. Keep the bounded plan and no-replace rules. Define which
   completed outputs remain on cancellation, and which per-file temporary
   destinations can be removed safely. Do not unlink an unrelated replacement
   after a race. Keep cross-filesystem move a separate transactional design.
2. Count accepted destination write bytes; if the IO path only reports
   `write_all` success, advance on successful chunks. Separate copied bytes
   from synchronized and published files. Use checked totals from the plan
   and mark uncertain totals indeterminate. Rename has item progress, no
   transferred bytes. Carry operation ID, source and destination, current
   item, counts, terminal outcome, and an ordered sequence.
3. Execute as a bounded job in the initiating user's authority. Prefer an
   app-owned worker with orderly close requesting cancellation or waiting
   for settlement. Check pause and cancel between IO chunks and file
   boundaries; an outstanding VFS request must finish or be explicitly
   cancelled by its owner. Revalidate the destination and its incarnation
   before retry or conflict resolution. Finish the cut clipboard only for
   successfully published moves.
4. Keep a latest progress snapshot plus a wake edge, with at most 5–10
   publications per second and a guaranteed terminal notification. Derive
   throughput from byte deltas over the monotonic clock; exclude pauses,
   smooth current rate, and show ETA only when total and rate are known.
   Reuse the same compact and detailed dialog in Files and Vertex; a bounded
   ring of samples feeds the gold graph.
5. Consider a user-session operation broker only if product requirements
   make operations survive both clients or need shared conflict
   arbitration. It would need explicit ownership delegation, cancellation
   and shutdown settlement. An independent privileged service is not
   justified by current requirements.
