# Vertex file integration

The desktop surface is implemented by `services/sunlight-vortex-shell`.
Display owns composition, focus, and the authenticated session clipboard.
The shell resolves Desktop and Trash from the session and user home, scans
the Desktop through the same paged VFS reader as Files, and leaves internal
shortcuts and synthetic system icons outside the set of transferable files.
Opening files uses `sun_open`; open availability, icon positions, selection,
and context menus are the desktop's responsibility.

SUNLIGHT-FILES-UI-01 reuses the same operation and clipboard paths as before
and shares menu action identifiers and labels. Files still owns its preview,
properties, rendering, and directory state. Vertex still owns its desktop
icon placement, system shortcuts, shell actions, and notifications. Cut,
Copy, and Copy Path only appear for real desktop entries. Paste and New
Folder/File target the user's Desktop, not an arbitrary path supplied by
compositor input.

## SUNLIGHT-VERTEX-FILES-01

Desktop paste now uses the same controller and transfer dialog as Files
([SUNLIGHT-FILES-OPS-01](sunlight-files-ops-01.md)). Vertex owns jobs it
starts. Paste still targets the resolved Desktop path. The shared clipboard
daemon arbitrates cut claims for Files and Vertex in the same session.
Vertex reloads its icons when its own jobs settle; a Files job targeting
the Desktop may require Refresh in Vertex. Refer to the milestone's
results ledger for which cross-client paths were exercised natively.

Use the typed action IDs to share eligibility rules where context matches.
Keep shortcut icons outside mutations. Reuse the transfer job and dialog
described in [file operations](sunlight-file-operations.md). Preserve
clipboard generation and session scoping across the two clients. Reload
desktop entries after successful mutations and use an existing VFS change
source if one is added. Until then use explicit refresh and a bounded
refresh point. Reuse icon and thumbnail providers with bounded caches keyed
by file identity and content version. VFS permission denial still takes
precedence over a visible affordance.

## SUNLIGHT-VERTEX-STACKS-01

Group an in-memory snapshot of real desktop files by type, extension, or
modification bucket. Keep each existing icon's original position and the
membership keyed by files, and store stack anchors separately. A stack row
can carry a count, collapse state, and a representative thumbnail obtained
through the same bounded thumbnail client. Store per-user grouping mode and
expanded stack IDs through KV; an empty group disappears without erasing
its members' positions. Changing mode, grouping, and expanding are purely
visual; none creates directories, renames paths, or moves files.
