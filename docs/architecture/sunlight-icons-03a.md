# SUNLIGHT-ICONS-03A — PARTIAL

**Hold broader migration.** The reproduced copy timeout was a harness
error. There was no reason to change production Files, Monitor, the icon
provider, the preview or Vertex. Sampled cleanup passed; this is not a
proof of race freedom or a physical peak residency measurement.

## Environment and evidence

2026-12-25, dirty checkout 750727d92e0e7181d69f62ca33da3c97be45cb05.
Paths below are relative to `target/icons03a/`. See `environment/before`,
`images`, `payloads` and `installed.json` in that directory's environment
folder. The installed VM was stopped on a different SSH image, generation
15. No running installed identity was verified. Used the original hash-matched
ICONS-03 optical images because these gates require matched symbols, alternative
providers, boot firmware and disposable media. Only the missing Viewer ISO
was built. The original JSON retains the initial results; use its icons03a
section for the follow-up.

QEMU 11.2.0, offline virtio, 2 vCPUs, 2048 MiB, KVM SeaBIOS 1280×720
unless specified. Each run has its own directory, QEMU command, serial log
and checks.json. Functional guests could overlap. Performance pairs ran
serially. No user disks were mounted. Historical images are in
`target/icons03/`; the original production image was not rebuilt.

## Lifecycle and ownership

`lifecycle/anchored` — three launches, location editing to /usr/share
and /mnt, Details, filtering to one file, Grid, preview off/on, menu,
PNG selection and Ctrl+Q. Per-cycle telemetry and frame ownership:

| PID | Tasks before/open/settled | Tracked MiB before/open/settled | Private MiB open |
|---|---|---|---|
|44|38/40/38|321.53515625/345.5625/321.53515625|21.75390625|
|48|38/40/38|321.53515625/345.5625/321.53515625|21.75390625|
|52|38/40/38|321.53515625/345.56640625/321.53515625|21.75390625|

Three seconds after each close, neither Files task remained. The old
30-cycle series is separate; the earlier 116 KiB observation is unexplained.
No invalid callback or window fault observed. No direct endpoint census
or allocator lifetime tracing. Earlier runs mixed and repeated stopped
on OCR of the Details filename and the scrolled-away Places heading;
the revised test checks the count and measures geometry at Home.

Files refuses close during media work; Media drop closes pending output.
Thumbnails drop sets stop, wakes an Arc-backed worker and destroys its
endpoint without an explicit join. Process cleanup is observable, but
close during a proven pending thumbnail reply remains unqualified.
TransferWindow owns queue, dialog and worker. First close warns, second
clears queued jobs and cancels active work. Shutdown cancels too. Settlement
joins before reporting; drop cancels and joins. Published items survive
cancellation. No detached continuation is required by this policy.

## Transfer investigation

Both original copy2 and transfers/replay show a 36-byte Completed result,
successful cmp and Terminal detachment. The next scenario reused Desktop
instead of Home. Its stale navigation match and Enter opened KEEP.TXT in
Edit (PID 53, see files-hidden.png and serial.log). Ctrl+Q had the wrong
target while the harness waited for Files PID 44. In transfers/focused the
harness closes and waits for the owner immediately after Terminal, then
reopens Home. PID 44 detached, exited and was reaped. Three subsequent
ordinary closes and S5 succeeded. No longer timeout or forced close.

* tree: seven items, 4,194,370 bytes; cmp on LARGE.BIN, SEED.TXT,
  EMPTY.TXT and TREE/SUB/NOTE.TXT, ls on TREE/EMPTY. The progress window
  detached with one host window remaining, as expected.
* conflict: repeat 1 MiB paste, Skip, CompletedWithErrors, one skipped,
  destination cmp passed. This alone cannot detect identical-byte replacement.
  Hosted no-replace checks supplement the native result.
* cancel: 64 MiB input, details graph, pause/resume, Cancel at 6,127,616
  bytes, zero items. shutdown: S5 cancellation at 1,818,624 bytes.
* close: 64 MiB input, first Alt+F4 warning then confirmed cancellation at
  7,004,160 bytes. Both windows detached (1 then 0), owner reaped, 38 tasks
  and 321.53515625 MiB restored. after-close.txt reports destination absent.
  The smaller tree and conflict tests use session shutdown for final cleanup.

## Optical review

Compare ../icons03/base-sample/files-home.png with optical/tour/toolbar/home.png.
The new toolbar removes text pills, keeps glyphs centered and distinguishes
enabled navigation from faint disabled controls. Gold marks active view,
preview and rail selection. Grid gives the ready image priority; Details
aligns smaller icons with filenames. Location and filter focus rings, full
breadcrumb separators, hamburger actions, singular/plural status and the
lower image preview are visible. Storage now shows drive artwork and
capacity. Light Home retains the gold accent; disabled ink is faint.
The 800×600 toolbar fits, but the bottom Boot card is partly clipped;
the preview also crowds the last drive row at 720p. No quantitative
contrast certification. FileManager.webp was unavailable; no substitute.

The original storage click hit File System after the sidebar scrolled.
regression/selected lost the label to OCR and gold used the wrong RGB.
mounted locates the actual selected band before hitting Unmount. The held
file caused rejection; release allowed unmount, Home fallback and remount.

## Performance and memory

Matched profile mode: 3 s settle, 10 s guest CPU delta per task identity,
sum CPU only. QMP frame-owner counts exclude separately pinned resources.
Home and Monitor measured separately; sum their deltas, not thread-shared
mappings. Single samples cannot establish sustained CPU or startup trends.

| Metric | Base | Final |
|---|---:|---:|
|Files private MiB (Home, Grid, Details)|21.4609375|21.75390625|
|Monitor private MiB|1.6484375|1.6484375|
|Files shared bytes per task|24887296|25092096|
|Monitor shared bytes|2637824|2637824|
|Files visible/ready ms|120/130|110/130|
|Monitor visible/ready ms|100/100|70/80|
|Files idle % one core|0.0589|0.0683|
|Monitor idle % one core|0.3616|0.3539|
|Files ELF bytes|3722904|4034280|
|Monitor ELF bytes|1167992|1167992|

Combined +300 KiB vs 512 KiB limit. Files pack 12,060 mask + 276,480
RGBA bytes; Monitor 36,116. Static pack bytes do not measure RSS.
Monitor Services shows aligned glyphs including the Clipd change and
generic service rows; exact_service_identity passed on host.

Wheel timing: /usr/bin, alternating down/up, host request through first
scanout with >1000 changed pixels above 30 grayscale levels in listing
crop. Includes QMP, scanout and image processing; not render time.
Details median/nearest-rank P95 (10 samples) 151.5/417 → 100/291 ms.
Grid final 109/156 ms (10); baseline 203 ms then no detected change in
2 s. Baseline profile failed after collecting both layouts. No reliable
Grid regression conclusion. Files chooses SUNLIGHT_THEME at launch.

Timed image: median/P95 ns per operation across 21 batch means, 10 ms
clock. Allocation counter unchanged over first invocation and loops.
First use and clock overhead unresolved. Compare original ICONS-03 table;
the 16 px draw shift from 305 to 610 is one additional clock tick per
batch, not evidence of a precise twofold change.

|Symbol|Lookup ×524288|Mask ×8388608|Draw ×32768|
|---|---:|---:|---:|
|Next 16|19/19|2/3|610/915|
|Home 18|19/19|2/2|1220/1525|
|Grid 20|95/114|2/2|2136/2441|
|SaveAs 24|38/38|2/3|1831/2441|

Toolbar 78125/78125 and sidebar 234375/390625 ns (128 per batch).
Allocator high water during loops 108944 bytes, not peak physical memory.

## Reproduction and inventory

Use fresh output directories. Run python3 tools/qualify_sunlight_files_ui_01a.py
ISO OUT with `cycles --cycles 3 --exercise`, `toolbar`, `scanout` or `profile`.
Use base then final for profile, timed for batch toolbar, legacy for rollback,
and viewer mode on the offline SUNLIGHT_ICON_VIEWER=1 release. For scanout
use --resolution, --uefi or --accel tcg as listed below. Use
tools/test_sunlight_files_ui_01.py ISO OUT --candidate --storage --symbols
target/icons03/final.sym with --exercise-files, --exercise-files --exercise-vertex,
--exercise-light or --exercise-storage. For tools/test_sunlight_files_ops_01.py
ISO OUT with the same symbols, use --multiple --mib 4, --conflict --mib 1,
--multiple --unicode-names --mib 1, --visual --cancel, --close-active or
--shutdown-active (default 64 MiB). Hosted cargo test used --offline
--target x86_64-unknown-linux-gnu and separate packages with native-svg,files-icons
for Files, files or viewer for icons, monitor-icons for tasks, app for UI,
default Terminal and libc --features file-ops --lib file_ops.

See `target/icons03a/optical/index.txt` for numbered PNG paths, including
failed probes. Key sets: optical/tour/toolbar, optical/light/files-light.png,
regression/small/scanout, regression/mounted, performance/{base,final}/profile,
regression/gallery/viewer and transfers/{close,cancel,conflict}.

## Gate matrix

Failed attempts are retained separately from corrected gates. Next: add
a pending thumbnail barrier and peak residency accounting, resolve Grid
measurement loss, and qualify outstanding transfer and optical cases before
expanding either consumer's migration.

|Status|Gate|Evidence or limit|
|---|---|---|
|PASS|Repeated launches, navigation, Grid/Details, filters, menus, preview|lifecycle/anchored (3 cycles); optical/tour|
|PASS|Settled task and tracked memory restoration|lifecycle/anchored; transfers/close|
|PASS|Single copy, owner detachment and reaping|transfers/focused|
|PASS|Multiple, nested, recursive, empty file and directory|transfers/tree|
|PASS|Repeat paste, conflict Skip and destination comparison|transfers/conflict|
|PASS|Progress, graph, pause, resume, cancellation|transfers/cancel|
|PASS|Active host close and session shutdown|transfers/close, shutdown|
|PASS|Private budget, executable sizes and pack accounting|performance/base, final; environment/payloads|
|PASS|Batched icons and allocator counters|performance/batch|
|PASS|Files, pack, Viewer, Monitor, UI, Terminal, file operations|regression logs: 37 (1 ignored), 4, 9, 22, 296 + 5 docs, 30, 15|
|PASS|Offline release with developer Viewer; gallery and comparison|regression/viewer-build.log, gallery|
|PASS|Legacy Files rollback|regression/rollback|
|PASS|KVM SeaBIOS 800×600, 1280×720, 1920×1080, 2560×1440|regression/small, optical/tour, regression/hd, qhd|
|PASS|KVM OVMF and TCG SeaBIOS 1024×768|regression/efi, tcg|
|PASS|Busy unmount, release, Home fallback and remount|regression/mounted|
|PASS|Vertex clipboard bytes|regression/vertex|
|PASS|ACPI S5 and storage reconciliation|lifecycle/anchored, regression/mounted, transfers/shutdown|
|PASS|Unicode café-東京.txt|transfers/unicode: nine items, 1048750 bytes; guest script cmp PID 61|
|PARTIAL|Worker cleanup and callback safety|No observed orphan; no direct stale callback, pending thumbnail or endpoint census|
|PARTIAL|Transfer matrix|No full settlement census per variant; busy transfer destination distinct from busy unmount|
|PARTIAL|Idle CPU, launch and repeated scrolling|Single paired idle/startup samples; baseline Grid transition missing|
|PARTIAL|Optical and Monitor mappings|Visible rows only; bottom clipping and faint disabled controls; provider pairs incomplete|
|PARTIAL|Legacy Monitor rollback|Hosted default 20 tests; native legacy Monitor not exercised|
|FAIL|Original detachment probe|transfers/replay; addressed by focused|
|FAIL|Original storage and lifecycle selectors|regression/storage, selected, gold; lifecycle/mixed, repeated; addressed by mounted and anchored|
|FAIL|Baseline Grid transition detector|performance/base; one timeout, cause unresolved|
|BLOCKED|Peak physical RSS, isolated pack residency|Frame snapshots are not high water marks|
|BLOCKED|First use and empty timer pair|10 ms clock|
|BLOCKED|Live theme switch|Files selects theme at launch; light launch is not a live transition|
|BLOCKED|FileManager.webp|Missing|
|BLOCKED|Persistent replacement and cross-filesystem removal|Unsupported paths remain outside native guarantees|
|NOT_RUN|Busy transfer destination, native publication race, cut and Keep Both|Only Skip exercised natively; hosted conflict/race tests separate|
|NOT_RUN|Close with confirmed outstanding thumbnail callback|No in-flight barrier|
|NOT_RUN|Installed VM, fresh ordinary production rebuild, RAMFS delta|Original matched images reused|
|NOT_RUN|Host framebuffer preview writer|Ignored by Files tests|
