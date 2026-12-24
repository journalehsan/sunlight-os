# SUNLIGHT-FILES-UI-01

[FILES-PREVIEW-01](sunlight-files-preview-01.md) supersedes the bottom
preview geometry below. The listing and sidebar now span the content height;
the optional right dock shares the account KV path with sidebar preferences.

[ICONS-03](sunlight-icons-03.md) implements part of FILES-UI-02:
semantic navigation, editable breadcrumbs, loaded-directory filtering,
view and preview toggles, action menu and storage identity. The original
measurements below describe the earlier sidebar.

## Baseline source audit

Files is a native `sunlight_ui::App`. Display owns input, resize, and
composition. Files owns a client-local layout, paged directory listing,
navigation, selection, menus, and the preview below the listing. The old
sidebar has fixed width (224 px), static indices, independent scroll, and
arrows that scroll without selecting a row. It displays placeholder USB rows
before Places. Back and Forward in the toolbar are disabled; Up and clickable
breadcrumbs navigate through native directory resolution.

The home and Volumes cards formerly treated every child directory of
`/mnt` as a volume, independently of the USB-specific StorageCtl snapshot.
VFS owns committed mount state, and the storage registry owns source IDs.
`INVENTORY` and `INVENTORY_MOUNTS` are public observations. Root and the
explicit StorageAdmin capability are required for mutations; the existing
embedded `storagectl` executable receives the grant for root launches.
The VFS file channel already supports authenticated STATFS and returns the
mount incarnation with filesystem type and capacity. There is no capability
in the existing inventory record for a user-defined name or device eject.

Files and the session's `sunlight-vortex-shell` (Vertex desktop surface)
already share `sunlight_libc::file_ops`, Display's session-scoped typed PATHS
clipboard, and the native `sun_open` resolver. Presentation, selection, and
clipboard sequencing remain local to each client. See
[file operations](sunlight-file-operations.md) and
[Vertex integration](sunlight-vertex-file-integration.md).

The Files thumbnail client submits bounded requests to `sunlight-thumbd`;
the bottom pane uses the existing thumbnail, text, audio, and document paths.
The app selects the light palette through `SUNLIGHT_THEME`, and consumes
the standard dark palette otherwise. Native evidence uses QMP input, native
scanout and process settlement through `tools/desktop_tty_ux_gate.py`.

The reference is `FileManager.webp`, supplied with the milestone. The
working-copy baseline screenshot was captured on the original Files binary
before layout changes; the matched repeat is
[`files-original.png`](../../target/files-ui-01/before-matched/files-original.png).

## Implemented sidebar

`sunlight-files/src/sidebar.rs` owns the visible row list, focus, scrolling,
tooltips, collapse, and preference state. Places resolve through Files'
existing Home and user-directory convention; optional directories appear only
if VFS confirms them. There is no session-wide Recent provider or supported
network browsing destination in the current Files app, so neither appears
in the sidebar. A Trash path alone provides navigation, not move-to-trash
or restore semantics. The default layout uses a 224 px rail, 37 px Places
rows, 44 px storage rows, and a 300 px content reserve. The divider has a
148–340 px range when the window permits it. Tab puts focus in the rail;
the arrow keys and Home/End change the focused row, and Enter activates it.
The visible selection follows the current directory. Ctrl+B and the toolbar
button toggle the rail. Keyboard focus and active selection are independent.

Width, visibility and collapsed-group bits use a bounded four-byte record
in KV's authenticated account namespace. The application writes after a
toggle or completed resize and retries a failed write on orderly close.
KV selects its established session or durable backend; reopening during a
session and persistence across a reboot are separate qualification gates.

The reference's gold accent, spacing, section hierarchy and low contrast
borders are carried through the native theme and symbolic font. The content
area, preview position, file grouping and toolbar remain the existing
implementations. When Places consumes the display height, the Drives
section becomes visible by scrolling or keyboard navigation. Capacity bars
are drawn only where the filesystem provides valid data.

## Storage ownership and failure handling

`sunlight-files/src/removable.rs` joins the public read-only StorageCtl
inventory and the committed VFS mount table. The boot-local source ID
identifies an available volume and the mount incarnation identifies an
attachment. A mounted label is display data only. Two identical labels can
therefore map to different source or mount rows. FAT exposes the printable
boot label where present; the next name comes from known source geometry,
then the device class or ID. VFS currently provides no user-defined label
field, no general pre-mount label probe, and no physical eject operation.

An additive `VOLUME_INFO` observation uses the same retained VFS namespace
and caller scope used for STATFS and mount inventory. The caller verifies
the returned incarnation against the inventory row. The wire format
leaves existing records unchanged. FAT uses its bounded cached free-space
measurement; unsupported or stale observations can omit capacity. The
app checks free/total and unit arithmetic before painting. Its tooltip
shows the mount path, filesystem type, read-only state, and known total,
used and available space.

Files refreshes inventory on a four-second bound and metadata on a
30-second bound, with immediate reconciliation on working-state changes.
Painting does no filesystem queries. Cached metadata is indexed by mount
incarnation and path. No new worker is started for discovery. For supported
operations, the app launches the existing privileged `storagectl`
executable as an asynchronous child. VFS retains authority and denies
busy or protected attachments. Files suppresses repeat requests while
pending, reads the child's diagnostic after exit, and confirms the outcome
against authoritative inventory before navigating. Loss of an active
attachment clears stale listing, selection and preview before returning
Home. The Files mount command uses the existing reserved `/mnt` target
when it is free. Files can show multiple VFS attachments; automatic
choice of other targets would require an explicit mount-target policy.

## Qualification and rollback

For follow-up qualification, startup repairs and retained limitations, see
[SUNLIGHT-FILES-UI-01A](sunlight-files-ui-01a.md). The original measurements
and evidence below still describe the SUNLIGHT-FILES-UI-01 release.

See [the results manifest](sunlight-files-ui-01-results.json) for exact
configurations, evidence paths, measurements and historical failures.
Run `./tools/build.sh --release target/files-ui-01/manual` and then
`python3 tools/test_sunlight_files_ui_01.py target/files-ui-01/manual.iso
target/files-ui-01/manual-run --candidate --storage --symbols
target/files-ui-01/manual.sym` (on one line). Use a fresh output directory.
Add `--exercise-storage --partitioned-storage` for disposable FAT mount
lifecycle checks. The raw FAT fixture follows the boot path and is not an
eligible candidate for manually reattaching after unmount.
No physical disk or persistent development VM is required.

To roll back the UI, restore the pre-milestone Files sources and repackage
the ordinary release, or boot the baseline ISO without attaching an
existing development disk. The additive metadata opcode can be left in
place for older clients. If reverting the full series, revert the Files
and Vertex consumers together with the shared action identifiers and then
the metadata implementation, keeping distinct worktree changes intact.
The old release ignores the sidebar preference key.
