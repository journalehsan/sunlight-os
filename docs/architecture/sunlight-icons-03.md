# SUNLIGHT-ICONS-03 — PARTIAL

Follow-up: [ICONS-03A qualification](sunlight-icons-03a.md). The original
matrix below is historical. The copy timeout was reproduced and traced to
Edit gaining focus during the next test. The corrected harness verifies
Files detachment and reaping before starting that test. See the
`icons03a` object in the results for current gates.

Files is the second production consumer. FILES-UI-02 toolbar objectives are
partially complete. See [results](sunlight-icons-03-results.json). Evidence
below is local to target/icons03, collected from optical disposable guests.
The installed developer VM was not used. FileManager.webp was unavailable;
visual review used the written brief, HIG and guest scanouts.

## Reproduce

Run serially with the prepared Alpha cache. Clear all selectors first.

~~~sh
CARGO_NET_OFFLINE=true ./tools/build.sh --release target/icons03/final
SUNLIGHT_ICON_PROVIDER=legacy CARGO_NET_OFFLINE=true ./tools/build.sh --release target/icons03/legacy
SUNLIGHT_ICON_VIEWER=1 CARGO_NET_OFFLINE=true ./tools/build.sh --release target/icons03/viewer
SUNLIGHT_FILES_ICON_BENCH=1 CARGO_NET_OFFLINE=true ./tools/build.sh --release target/icons03/timed
python3 tools/qualify_sunlight_files_ui_01a.py target/icons03/final.iso target/icons03/new-tour toolbar
python3 tools/qualify_sunlight_files_ui_01a.py target/icons03/final.iso target/icons03/new-life cycles
~~~

Viewer command: sunlight-tasks icons. Viewer hosted tests ran; new Viewer ISO
NOT_RUN. Legacy selects the old Monitor provider and Files bitmap/text and
SVG paths, with modern interactions. Do not combine release selectors.
Build Files separately from Monitor: Cargo feature unification can otherwise
select the wrong pack. Source refresh uses the pinned ICONS-02 archive and
tools/prepare_icons.py; player-eject is the physical eject symbol. Plug and
plug-off mean mount and unmount. Physical eject is not exposed. New Tabler
entries without verified Material equivalents remain unavailable there.

## Migration inventory

| Original surface / class | Current owner and mapping |
|---|---|
| Back/Fwd/Up pills, inert Search, segmented text, sidebar geometry: actions | toolbar.rs, packs/files.txt: 20 px navigation, NewFolder, ascending/descending name order, Grid/Details, Preview and Menu; Filter 18, Close 16 |
| Inline path separators and separately estimated hits | one measured suffix of complete path segments, Next 16, VFS directory resolution; Ctrl+L selects the actual path, Ctrl+C/V, Enter, Escape, Alt+Left/Right; 64 history entries |
| Places and Drives UiSymbol, hand chevrons, Unicode eject and ellipsis: location/device/status | sidebar.rs: 18 px places and storage, 16 px Next/Expand, Unmount/Busy, neutral scroll thumb, gold selection |
| Text context menu | 16 px action bindings shared with F10 menu; selection, clipboard snapshot and existing volume guards; backend rechecks at execution |
| Embedded SVG place art (old TGA helper naming), HDD placeholder: identity | Places desktop/documents/downloads/pictures/music/videos, Devices disk/volume/usb. Cached capacity, available bytes and read-only flag; no new capacity IPC in paint |
| Listing SVG exact/family fallback: file type and special folders | 24 px Details and 48 px Grid. Home-scoped Desktop, Documents, Downloads, Pictures, Music, Videos, Public, Templates, Trash; other directories generic. sun_open MIME plus extension hints for source, ELF and ZIP; text, JSON, PDF, audio, image, video and generic document |
| PNG/image/PDF thumbnails and lower preview: content | ready grid image wins; existing worker, preview and file associations retained |
| Properties/preview fallback, empty states, network, Home heading and shared transfer window | legacy specialized art and small UiSymbol uses remain; no application PNG toolbar or new decorative image. Transfer dialog unchanged |

Filtering projects the loaded listing only. Ctrl+F accepts decoded characters,
matches UTF-8 bytes with ASCII case folding, and Escape restores entries.
Selection is matched by name. Refresh reloads and clears the filter. The
status defect was a 24-byte output buffer, independent of the clip rectangle.
A larger buffer, singular suffixes and measured summary space replace it.
At 800×600 the original 960×620 client clipped the menu. The final build
uses Display metrics and initially hides the lower preview below 520 px
client height. It can be re-enabled. The last Home drive can still be partly
covered on short displays. No new preview persistence or recursive search.

Monitor maps the raw inventory stem (optional .service), never the translated
description. sunlightd derives identities from ExecStart. Added timezone_service,
sunlight-sessiond, sunlight-clipd, sunlight-sm, sunlight-kv and ssh-dev-worker.
Existing VFS, network, display/GPU, audio, device, power, account and UAC
mappings remain. No independent notification or manager self-row established;
unknowns use Services. No lifecycle policy changes.

## Release and measurements

| Bytes | Fresh baseline | Final | Delta |
|---|---:|---:|---:|
| Files | 3722904 | 4034280 | 311376 |
| Monitor | 1167992 | 1167992 | 0 |
| SUNRES01 | 89783838 | 89783838 | 0 |
| ISO | 214304768 | 214616064 | 311296 |

Files 12060 mask bytes + 276480 RGBA bytes (24 identities × 24² and 48²
× 4) = 288540. Monitor 36116. Identical data shares offsets; aliases are
lookup keys. Matched Files, Monitor, embedded Terminal and SUNRES01 bytes
inside both ISOs. The loose 975480-byte Terminal was not the packaged binary;
the 1745528-byte embedded one matched both. Verified production notices and
absence of viewer/benchmark markers in the production sample. RAMFS command
stubs unchanged; independent RAMFS byte delta NOT_RUN.

KVM 2 vCPU, 2048 MiB, 1280×720, 3 s settle, 10 s sample. Home private
21.4609375 → 21.75390625 MiB (+300 KiB); visible 140 → 130 ms, first draw
marker 120 → 120 ms, ready done 150 → 190 ms. CPU 0.0585 → 0.0796% of one
core. Single samples, other guests active; no stable CPU or startup conclusion.
Shared telemetry includes thread-shared address space; do not sum per-thread
charges. No isolated symbolic RSS or peak physical residency claim.

Opt-in timed build, timing2/toolbar/serial.log. 21 batches, black-boxed,
median empty timer pair subtracted. monotonic_now_ns reported 10 ms resolution.
Batch averages in ns per operation (median/p95); tails are across batches,
not individual calls. First-use and timer overhead below resolution BLOCKED.
Lookup scans names, mask indexes immutable coverage, draw includes mask lookup.
No runtime rasterization. Zero allocator-count changes in measured loops.

| Symbol | Lookup | Mask | Draw | Approx draws/s |
|---|---:|---:|---:|---:|
| Next 16 | 19/19 | 2/3 | 305/915 | 3278689 |
| Home 18 | unresolved/19 | 2/4 | 1220/2136 | 819672 |
| Grid 20 | 95/133 | 2/4 | 2136/3051 | 468165 |
| SaveAs 24 | 38/57 | 2/4 | 1831/2746 | 546149 |

Lookup 524288, mask 8388608, draw 32768, surfaces 128 per batch.
Home toolbar 78/234 µs, sidebar 234/313 µs. Allocator peak 108944 B
during loop, 4495168 B by close; no matched allocator baseline.
Repeated scrolling, theme transition and sidebar navigation latency NOT_RUN.

## Evidence and limits

Original base-sample/{files-home,image-directory}.png. Production tour/toolbar/
contains home, grid, preview, details, filter, menu, hidden-preview, hidden-sidebar,
up, back, forward, breadcrumbs, parent and location PNGs. light/files-light.png,
storage2/files-{busy-unmount,mixed-inventory,mounted-again}.png,
copy2/files-copied-bytes.png, monitor-native/services.png. low/scanout showed
clipping; small/scanout/files-native.png is the corrected 800×600 capture.
hd and qhd scanout cover 1920×1080 and 2560×1440. Gold selection, dark ink,
folder readability, mounted label, thumbnail and separator alignment inspected.
Disabled controls are relatively faint. Complete SaveAs optical comparison and
all provider pairs PARTIAL; hosted coverage is separate from optical acceptance.

Production before the final startup bounds adjustment: life/checks.json
30 ordinary closes, checkpoints 1/10/20/30 each 38 tasks, 321.53515625 MiB
tracked, same before and after. No measured increase here; the earlier
116 KiB remains unexplained. VFS pre-S5 and ACPI passed; endpoint, SHM,
surface, heap and VFS reference counts per cycle not independently measured.
Storage busy rejection, unmount, Home fallback, remount and navigation PASS.
Vertex byte comparison PASS. copy2 verified bytes then timed out awaiting
window detachment; keep this PARTIAL. Multi-file, recursive, cut, pause,
resume, conflict, cancellation and graph native matrix NOT_RUN. Existing
persistent publication/replacement and cross-filesystem removal remain BLOCKED.

Preserve b-tour (decoded Enter), timing (OCR KEER.TXT), copy (Desktop comma),
storage (combined resize/drive coordinates), initial pack test failures and
low capture. Follow up with lifecycle and timing closure, then shared transfer
controls and Vertex before wider migration.
