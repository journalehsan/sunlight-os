# GF-HTMLMEDIA-01 · Silent video in Rapid Rabbit

[Gate results and identities](gf-htmlmedia-01-results.json) · [Gallery](../../tools/golden-fish-test/fixtures/media/gallery.html) · [Server](../../tools/golden-fish-test/fixtures/media/serve.mjs)

## Qualification on 2026-12-29

**PASS for the two-film demonstration on Manjaro Wayland and 2 GiB native Display.** Both browsers retrieved the gallery and both silent AVIs over HTTP. **FAIL at 512 MiB** during Rabbit startup. Script support is PARTIAL. The results only cover the specified profile.

| Final concurrent run | Elapsed ms | Decoded | Published | Clock drops | Distinct browser paints |
|---|---:|---:|---:|---:|---:|
| Wayland First Light | 15,005 | 360 | 360 | 0 | 360 |
| Wayland Blue World | 15,010 | 360 | 360 | 0 | 360 |
| Display First Light | 15,010 | 360 | 357 | 3 | 357 |
| Display Blue World | 15,000 | 360 | 357 | 3 | 356 |

Elapsed time runs from Play admission to the UI observing Ended. Each media timeline reached 15,000 ms. Counts include the initial ready frame. Node 20 is First Light and node 28 is Blue World. The gallery has no poster. These figures come from uninterrupted passes. Paused runs include user dwell in elapsed time.

**Wayland PASS.** Manjaro 27.2 per pacman manjaro-release 27.2-1, /etc/manjaro-release and /etc/lsb-release, CachyOS 7.2.4 kernel, Hyprland 0.57.2. The conflicting /etc/os-release says Ubuntu 24.04. Used a separate workspace, compositor pointer and key dispatch, actual Rabbit release window, WAYLAND_DEBUG and window-bounded grim captures. [Playing](gf-htmlmedia-01/wayland.png) · [Both ended](gf-htmlmedia-01/ended-wayland.png) · [500 × 410 after Page Down](gf-htmlmedia-01/scroll2.png) · [Errors](gf-htmlmedia-01/errors2.png) · [Transitions](gf-htmlmedia-01/wayland2.log).

Both clips replayed without navigation, paused independently at 1,250 and 1,958 ms and resumed. Ctrl+R during playback produced generation 2 with fresh Ready snapshots. Ctrl+T and Ctrl+Tab returned to a paused transport. Resuming and closing the active tab reduced four threads to two, leaving Rabbit and Tokio with five descriptors. Ctrl+Q during simultaneous playback destroyed the Wayland surface and the process exited. A separate paused-tab close was exercised natively.

[Process samples](gf-htmlmedia-01/proc) give Unix ms, user ticks, system ticks, threads, RSS KiB, descriptors and cumulative surface commits. In the first 15,777 ms, 139 ticks at 100 Hz correspond to 8.8% of one core. Sampled RSS went from 32,800 to 34,596 KiB. 464 additional surface commits served both elements and other window damage. During 1,020 ms paused, CPU ticks and commits were unchanged. RSS remained 35,700 KiB after tab close. This short run cannot establish a memory plateau.

**SunlightOS 2 GiB PASS.** Fresh 16 GiB disk in a private directory outside the repository, unique firmware, SSH State, keys and UUID, KVM, two CPUs, UEFI, VirtIO 1280 × 720, QEMU user network. No changes to protected generation 60. The disposable installer ran once, followed by full staged deployments. [First payload](gf-htmlmedia-01/version1) · [Final payload](gf-htmlmedia-01/version2) · [Boot verification](gf-htmlmedia-01/verify2) · [Server requests](gf-htmlmedia-01/server.log). dev.sh verified before desktop login. The regular user then signed in and launched the browser from interactive SSH. QMP supplied native pointer and keyboard input.

[Generation 1](gf-htmlmedia-01/native1.log) exercised [pause and scroll](gf-htmlmedia-01/native-paused1.png), resume, replay, tab switching, paused tab disposal, process exit and [error handling](gf-htmlmedia-01/native-errors1.png). First Light dropped zero frames, Blue World one. An initial replay counter could include the previous final frame again. Generation 2 corrected that count and updated the control bar. [Final playback](gf-htmlmedia-01/native-2048.png) · [End of both streams](gf-htmlmedia-01/ended-2048.png) · [Maximized after reload](gf-htmlmedia-01/resize.png) · [Final log](gf-htmlmedia-01/native2.log). Ctrl+R stopped an active replay and both elements returned to zero. Blue World played through a viewport change from 1070 × 526 to 1270 × 616. Ctrl+Q with First Light active detached the window, reaped the workers and reaped PID 48. Native pause was exercised on Blue World. Separate First Light pause and active-tab close were exercised on Wayland.

Guest-wide DEV-MEM used bytes before, during and after the final browser run were 279,379,968, 430,850,048 and 279,388,160 in selected samples. Per-process native CPU and peak physical memory were not measured.

**SunlightOS 512 MiB startup FAIL, playback NOT_RUN.** The [same payload](gf-htmlmedia-01/version512) booted and [verified](gf-htmlmedia-01/verify512). The [serial log](gf-htmlmedia-01/native512.log) shows PID 48 requesting 32,768 pages for Rabbit’s existing 128 MiB heap. mmap failed with NoMemory and the process exited 101 before navigation. The disposable VM was stopped and retained. No workaround changed the heap or the guest configuration under test.

## Regression and build record

* HEAD c4cf26ede792fc942338486cddd737aae22dc719, dirty, rustc 1.98.0-nightly (8954863c8 2026-06-05). [Starting tree](gf-htmlmedia-01/before) · [Relevant file hashes](gf-htmlmedia-01/inputs) · [Initial binaries](gf-htmlmedia-01/initial.sha). The result JSON records final binary and payload identities. The harness-only poster adapter and poster fixture were added after the native build. No browser source changed after it.
* [Rust tests](gf-htmlmedia-01/tests.log) passed. Default Rabbit 187 library and 68 binary, fixture-enabled Rabbit 192 and 71. Six focused tests including both opt-in HTTP tests passed. Also passed Golden Fish 50, sunlight-fetch 36, sunlight-ui-media 8 and sunlight-ui 309. Ignored tests are listed separately. Shared changes expose VideoSession counts in Snapshot, add the optional DocumentCanvas painter and provide filtered bounded range transport.
* [Gallery and poster fixtures](gf-htmlmedia-01/fixtures.json) PASS, supported suite 17 PASS. The harness originally skipped video posters. After using its existing image loader the [actual poster pixels](gf-htmlmedia-01/poster-final.png) show a 160 × 90 CSS box clipped to 130 × 75 with following text below it. The fixture file URL is never loaded. Cross-origin, path and scheme denial, unsupported MIME, redirects, oversized responses, cancelled reloads and stale delivery have regression coverage. Three repeated HTTP cycles released old pictures on reload. Replacing and removing active records retired ownership. The loopback server returned 404 for /Cargo.toml and 416 for an unbounded AVI GET.
* [Fixed target comparison](gf-htmlmedia-01/comparison.json) PASS for baseline preservation. Wikipedia Rust at 1280 × 720 and 500 × 844 retained 21.818% and 18.622% initial pixel differences versus Firefox. Each retained one structural FAIL alongside 13 structural and two interaction passes. Median CPU paint deltas were −13,432 and −2,947 µs on these runs. No performance claim or reference update.


## Scope and implementation

Golden Fish already preserves ordinary video and source elements, attributes, child order and node identity. Rabbit owns the browser side of the engine, including the cascade, replaced content, live resource policy, tabs and document lifetime. The existing [SUNUI-MEDIA-01](sunui-media-01.md) companion and [SUNSCENE-01B](sunscene-01b.md) session were present as local changes. Both are prerequisites for this tree. The base commit alone lacks them. The 01B native Scene results do not qualify this browser.

```text
chrome::Browser
 └─ RabbitApp per tab
     ├─ navigation worker → Golden Fish Document → StyleContext
     │                    → layout::ImageResource (video, poster)
     │                    → retained image slot + owner + ancestor clip
     ├─ committed DocumentRenderState → Videos::sync → node → Controller
     │     └─ Source::video → HTTP cursor → sunlight-fetch → HTTP(S)
     │           │                 └─ same origin + Shield Media before DNS
     │           └─ VideoSession → AviDemuxer → JPEG pool → VideoClock
     │                           → latest Snapshot + Arc<Picture>
     ├─ native click / Space → Controller::command
     └─ Tick → poll → DocumentCanvas::draw_scene → ReplacedPainter
                        → MediaView + web controls → window Canvas
                        → Wayland SHM or SunlightOS Display
```

[Tab registry](../../rappid-rabbit/src/media.rs) · [Cursor](../../rappid-rabbit/src/media/http.rs) · [Range exchange](../../sunlight-fetch/src/backend.rs) · [Canvas](../../sunlight-ui/widgets/document_canvas.rs)

The layout arena uses the existing replaced image rules, CSS precedence over HTML dimension hints, proportional auto sizing, normal flow and overflow. Video fallback children do not produce extra boxes. The initial intrinsic fallback is 320 × 180 for this profile, with poster dimensions when available. It does not reflow to arbitrary stream metadata. Posters enter the ordinary image queue. The retained scene reports an image placeholder or decoded poster, so image diagnostics alone cannot establish video presentation. DocumentCanvas calls the optional painter at that object’s paint order after translating scroll and intersecting clips. Controls share the video rectangle and use the browser font and toolkit symbols. The browser owns hit testing, focus and time display. The composite MediaPlayer widget would reserve additional space and expose unrelated controls. No extra native window, file handoff, audio engine, service or kernel change is needed.

## Resource contract

* A direct src wins. Otherwise select the first policy-compatible child source in DOM order. The only positive MIME hint is video/x-msvideo, case insensitive, without parameters. Unsupported declared types are skipped. There is no retry of later sources after a selected stream fails. Silent classic MJPG still requires demux and frame validation.
* Resolve relative URLs against the final document URL. Require the same HTTP(S) scheme, host and effective port. Reject cross-origin, credential-like and non-HTTP inputs. Apply Shield Media to every exchange. The filtered single-hop GET uses the existing transport and body limiter. Redirects, 200 responses, missing lengths, transfer coding, content coding, mismatched ranges, weak or changed validators and excess extent fail closed. No URL becomes a native path. Only loopback HTTP was exercised.
* Up to four element records per tab. Each open permits 128 requests, an 8 MiB declared extent and a 128 KiB window. A refill can transiently retain the previous and incoming windows plus transport scratch. A strong ETag and exact 206 Content-Range are mandatory. The cursor supports absolute demux seeks, including the AVI trailer and return to movi. The browser exposes no user seek. No progressive starvation recovery, adaptive streaming, disk cache or whole-film allocation.
* Metadata preload opens the AVI and decodes one picture. None defers until activation. Controls-free elements have no interactive transport in this slice. No autoplay. Click the visible video to toggle or use Space after clicking. Replay reopens through policy. Every session has its own existing 4 KiB input buffer, bounded packet, JPEG scratch and two decoder leases. A 320 × 180 BGRA picture costs 230,400 bytes. The controller copies the borrowed frame once for asynchronous presentation. The browser borrows the snapshot and holds no history of pixel buffers.
* Switching tabs pauses the old tab with explicit resume. The active tab requests a 12 ms poll during load or play and returns to the ordinary browser interval at rest. Idle polling does not force redraws. Snapshot coalescing and full browser repaints are possible. Counters distinguish decoder publications from distinct frame IDs drawn through MediaView. A draw can be clipped or occluded. Neither a draw nor a Wayland commit acknowledges physical scanout.
* DOM revisions reconcile connected nodes and selected URLs. Navigation and policy changes clear the registry. Cancellation invalidates the controller generation and checks between receives and reads. Drop joins the workers. DNS, header reads or an in-flight transport call may delay teardown. The Linux exchange sets a two-second socket timeout without a total request deadline. Native uses existing IPC budgets. No hostile-server liveness guarantee.

## Reproduction

Use the approved 01B conversions in target/sunscene-01b. Neither lowercase asset path was present. The separate assets/video/Blue World.avi is 12 FPS. Nothing was converted or overwritten. The server verifies both inputs by streaming their hashes and refuses mismatches. It binds only IPv4 loopback on 8765, with a fixed route list, no directory browsing and no general path lookup. QEMU user networking reaches this same listener at 10.0.2.2.

| 01B input | Bytes | SHA-256 |
|---|---:|---|
| First Light.avi | 2,770,370 | 3e41b78caeedd0f31bb83c9abf356cbde4ee5993edadae166571cd0027d2f1f2 |
| Blue World.avi | 4,576,172 | f3c190f1bc4f6fb579045ed48bc227465e11c8a5070c270a18166f2abe4db786 |

ffprobe found one Baseline MJPEG stream per AVI, 320 × 180, yuvj420p, 24/1 FPS, 360 frames, 15.000 seconds, no audio. The identical gallery is served at / and /gallery.html. Open /errors.html for unsupported type, invalid data and missing response.

```sh
node tools/golden-fish-test/fixtures/media/serve.mjs
# In another terminal
h=x86_64-unknown-linux-gnu
cargo build --offline --locked --release --target "$h" -p rappid-rabbit --bin rappid-rabbit
WAYLAND_DEBUG=client tools/run_rappid_rabbit.sh --release http://127.0.0.1:8765/
cargo test --locked --offline --target "$h" -p rappid-rabbit --features js-dom-fixture --bin rappid-rabbit media:: -- --include-ignored
cargo build --locked --offline --release --target "$h" -p golden-fish-test
gf=target/$h/release/golden-fish-test
"$gf" run tools/golden-fish-test/fixtures/media/gallery.json
"$gf" suite tools/golden-fish-test/fixtures/supported
```

For native execution use an independently provisioned disposable Alpha SSH DevVM. Set SUNLIGHT_VM_DIR explicitly to its absolute private directory outside target for every VM command. The default installation is protected. Rabbit is outside the independent loader. Verify expected, installed and running hashes with dev.sh version and dev.sh verify. Sign into the desktop, then launch through an interactive user SSH shell with `rappid-rabbit http://10.0.2.2:8765/`. Use the scene device on the disposable QMP socket for VirtIO screenshots. The default VGA plane can still show the boot splash.

## Scripting and standards boundaries

Ordinary navigation never invokes SunJS. The [fixture bridge](../../rappid-rabbit/src/dom_fixture/media.rs) installs video-only accessors on controlled wrappers. [Fixture turns](../../rappid-rabbit/src/media/fixture.rs) convert observed state changes to non-bubbling events on the owning node. The integration test checks an actual activated transport against loopback with document and revision guards. Script cannot start networking or grant itself activation. Snapshot transitions may coalesce. A listener mutation invalidates pending observations. These callbacks are a subset for controlled testing.

| Surface | Status | Boundary |
|---|---|---|
| paused, ended, currentTime, duration, videoWidth, videoHeight | PARTIAL | Read-only sampled fixture values, seconds and pixels. Unknown duration is NaN. |
| canPlayType | PARTIAL | maybe for the exact AVI MIME hint, empty otherwise |
| loadedmetadata, play, playing, pause, timeupdate | PARTIAL | Observed by fixture listeners. Time samples cross 250 ms buckets. |
| ended, error | PARTIAL | Transport states verified. Fixture dispatch paths present. |
| play(), pause(), writable currentTime | BLOCKED | No ordinary page host, activation bridge or playback Promise settlement |
| muted, volume, audio tracks, A/V sync | BLOCKED | Video-only adapter |
| seeking | BLOCKED | No reliable cancellable playback seek |
| MP4, WebM, H.264, VP9, AV1, adaptive streaming | NOT_RUN | No support advertised |

## Next steps

1. Add an ordered media task queue and activation-aware Promise settlement before enabling script transport. Cover event mutation, rapid commands and policy revocation.
2. Add stream-driven intrinsic size updates, CSS object positioning, keyboard traversal, accessible control semantics and visible-region damage tracking.
3. Add interruptible transport deadlines, range cache validation under adverse networks and long-run memory and worker settlement measurements. Qualify synchronized audio and indexed seeking separately.
