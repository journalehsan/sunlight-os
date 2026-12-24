# Sunlight Files transfer architecture

Files and Vertex already use `sunlight_libc::file_ops`. SUNLIGHT-FILES-UI-01
adds common action IDs and labels there. Each client still chooses which
actions belong in its menu and passes the selected paths to the shared
operation. The existing VFS and clipboard authorization gates still apply.

| Action | Current production behavior |
| --- | --- |
| Open | Both clients use `sun_open` and the installed app catalog. No general Open With chooser is wired to their file menus. |
| Copy / Cut | Each records absolute paths and copy or cut intent in Display's typed PATHS clipboard. Copy Path publishes TEXT. Neither preparation mutates files. |
| Paste | Both enqueue a bounded native job using the shared transfer window. Copies to tmpfs publish only a completed, retained destination object. |
| Move | Cut and paste use atomic no-replace rename on tmpfs with retained source and destination-parent identities. The clipboard daemon consumes only successfully moved entries in the claimed item. Cross-filesystem moves are unavailable. |
| Rename / Delete / Trash | VFS has mutation APIs. The current Files and Vertex context menus offer no general rename, delete, trash or restore operation. The desktop Trash shortcut resolves its existing folder. |
| Create / Refresh | Shared exclusive creation, with each client responsible for refreshing its own listing and reporting errors. |
| Properties | Files owns its selection-specific dialog. Vertex does not offer the same dialog. |

## SUNLIGHT-FILES-OPS-01

[SUNLIGHT-FILES-OPS-01](sunlight-files-ops-01.md) replaces both graphical
call sites with the app-owned worker and documented publication contract.
The synchronous helper is retained for historical callers and tests; it
is not a fallback for a transfer the new engine cannot publish safely.
FAT destination publication, cross-filesystem moves and overwrite require
separate backend qualification.
