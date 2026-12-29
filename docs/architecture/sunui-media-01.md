# SUNUI-MEDIA-01 — reusable media surfaces and controls

2026-12-29 · c4cf26ede792fc942338486cddd737aae22dc719 plus local SUNSCENE-01B · [Results](sunui-media-01-results.json)

**PARTIAL overall.** Hosted playback, Canvas presentation and the Wayland smoke test passed. The native example linked. Native execution, audible output, and production qualification remain open. No VM was authorized for this milestone. No guest, package, kernel, browser, Scene or Mina files changed.

PASS means the named check succeeded, PARTIAL means only part of its scope was demonstrated, FAIL means an observed failure, BLOCKED identifies an unmet prerequisite and NOT_RUN means no execution. A successful build carries no runtime credit.

## Ownership and dependencies

The working tree already contained [SUNSCENE-01A](sunscene-01a.md), [01B](sunscene-01b.md), new uncommitted sunlight-media/src/video_session.rs, its export and supporting AVI changes. **Integration prerequisite** — land the complete 01B media API before or with this companion crate. The base revision alone lacks it. The 01B native evidence concerns Scene only. Its Home picker failure and frame drop outliers still need follow-up. No concurrent edits to those files.

Before this change

```text
Scene → local cursor → BufferedSource → AviDemuxer → JPEG pool
      → VideoSession / VideoClock → Scene pixel loop → Canvas
Mina → MelodyMediaController → sunlight_media::MediaPlayer
     → streaming decoder → resampler → packetizer → audiod → device
Golden Fish nodes → Rabbit document lifecycle → layout → document Canvas
```

With the opt-in workspace member [sunlight-ui-media](../../sunlight-ui-media/)

```text
trusted host → Controller → generation + bounded mailbox → adapter worker
                    ↑                                         ├ VideoSession → DecodedFrame
                    │                                         ├ native MediaPlayer → audiod
                    └ latest Snapshot + optional Arc<Picture> ← └ hosted WavDecoder
                                                               → PcmPacketizer → AudioSink
snapshot → MediaView alone or MediaPlayer { view, Button, Slider, status }
         → existing window Canvas → Display SHM / Wayland wl_shm
external VideoSession → MediaView.draw_frame → same Canvas
```

No reverse dependency from sunlight-ui. Ordinary clients keep their existing feature sets. The companion uses the workspace's locked spin mutex for small mailbox operations. No I/O, decode, canvas draw or audio write runs under that lock. The dependency graph adds no service, decoder, codec, privilege, IPC protocol or window per widget. Container validation, leases, media deadlines and audio output contracts stay in Sunlight Media. See [ownership](ownership-boundaries.md), [04B timing](sunlight-media-04b.md) and [AUDIO-MEM-01](sunlight-audio-mem-01.md). The design avoids Mina's historical eager 16 MiB initial allocation and whole-track discovery.

## Using the API

Depend on sunlight-ui-media alongside sunlight-ui. The host owns the controller and routes events to the focused surface. [Session API](../../sunlight-ui-media/src/session.rs) · [widgets](../../sunlight-ui-media/src/widgets.rs) · [example](../../sunlight-ui-media/examples/demo/main.rs)

```rust
// Linux application initialization. The closure opens on the worker.
let mut transport = Controller::default();
transport.load(Source::video(move |_| LocalFile::open(&path)))?;
let mut player = MediaPlayer::default();

// Event loop. Schedule paint on change, including accepted input.
let changed = transport.poll();
let response = player.update(event, bounds, &mut transport)?;
player.draw(canvas, bounds, theme, transport.snapshot());

// A custom embed may share the same controller and current picture.
let view = MediaView::default();
view.draw(canvas, content_box, viewport_clip, transport.snapshot(), None);
// In the host's play action after Ready
transport.command(Command::Play)?;
```

* MediaView takes an absolute Rect and a separate clip. It centers nearest-neighbor Contain by default. Cover crops and Stretch fills. The caller paints any bars. Supply an optional Picture poster for Idle, Loading and Ready. Picture::copy accepts a validated DecodedFrame. For an existing frame owner, draw_frame borrows the frame and allocates nothing. Hidden views skip paint and composite input. Hiding, showing and dropping a view have no transport side effects. An intentionally playing shared session keeps advancing. Pause or cancel explicitly when the host no longer needs it.
* MediaPlayer needs 320 × 96 or more. At smaller sizes it yields to the host's compact layout. It uses toolkit colors, text, semantic play/pause and music symbols, labeled buttons, focus outline, timeline and volume slider. A progress bar without a thumb is read-only. Unknown duration displays --:--. Tab and Shift+Tab traverse enabled actions, Enter activates a button, Space toggles transport, M toggles mute, and arrows adjust the focused slider. Sliders accept clicks, without drag preview. Fullscreen defaults to unavailable. Set fullscreen to Some(actual) only with a real host implementation, handle Response::Fullscreen(bool) from Full, F or Escape, and confirm separately. Neither tested window backend exposes true fullscreen via WindowAction. The demo leaves it disabled. No screen-reader or manual contrast qualification.
* Source::video accepts a reopenable factory for an owned MediaSource. It receives a cancellation Generation. Use NativeFile::open on native or LocalFile::open for trusted Linux paths. Source::audio_file uses the native MediaPlayer. Hosted Source::wav takes a factory for a WavSource and a backpressured AudioSink. Gain is 0–100. Mute applies zero while retaining the selected level. The audio adapter takes time from consumed frames. No video allocation for audio.
* Idle → Loading → Ready → Playing ↔ Paused → Ended. Play from Ended replays. Stop resets to Ready at zero, reopening video on the worker to recover the first frame. The source must still be authorized and available. Errors retire the backend and publish Error with a message. Load can replace any active or failed source. No visibility autoplay. Seek takes milliseconds and requires a seekable stream. seek_epoch reports completed seeks. There is no backend buffering notification or network stall support.
* poll consumes the latest change without waiting for decoding. A successful command means admission, not completion. Unsupported, InvalidState, Busy and Worker are explicit rejection results. Snapshot carries state, position_ms, optional duration_ms, audio stream metadata, picture dimensions, volume, mute, seek_epoch and error. The video API reports playable tracks only. VideoSession does not expose a skipped AVI audio stream, source title or full container metadata.
* One pending load, one latest snapshot and at most 16 FIFO commands per controller. Replacement cancels the previous generation and clears pending commands and presentation before accepting publication. The worker checks cancellation under the mailbox lock. A load in progress may finish its current call. The native single-command player is polled for acknowledgement before dispatching another command. Seeking or playback changes can coalesce between polls. Applications retaining cloned snapshots also retain their pictures.
* cancel clears presentation and signals termination without joining. close also joins and permits reuse. Drop calls close. Close before native ProcessExit. Hosted join can wait for an in-flight call. Supply cooperative, bounded sources and sinks. Native alloc-only thread startup uses a 512 KiB stack and shared descriptors. Cleanup checks the same thread-reaped ABI as libc pthread_join for up to 3 s before releasing stack and TLS. Timeout or unknown identity leaves mappings intact. The nested native audio worker inherits its existing 256 KiB stack, 2 s shutdown policy and possible retained mappings. Repeated native audio replacement and timeout settlement remain unqualified.

## Capability and backend matrix

| Path | Linux | Native x86_64-unknown-none |
|---|---|---|
| Classic MJPG AVI | PASS two clips, silent, no seek | PASS link, runtime NOT_RUN |
| 48 kHz stereo PCM16 WAV | PASS streamed capture and ALSA null | PASS link to existing player, runtime NOT_RUN |
| Other supported WAV, MP3, single-stream Ogg | BLOCKED in hosted adapter | Existing player only, runtime NOT_RUN, Vorbis regression FAIL |
| Timeline seek, mute and gain | PASS hosted WAV | Delegated to native snapshot and commands, NOT_RUN |
| Fullscreen | PASS request/exit tests, window integration BLOCKED | No true WindowAction, BLOCKED |
| Multiplexed synchronized A/V, MP4, WebM, network buffering | BLOCKED | BLOCKED |

Native uses the adaptive allocator, existing Window::run and Display commit path. VideoSession supplies rational deadlines, expired-frame handling, pause rebasing and final hold. Like 01B the native epoch uses monotonic_millis × 10⁶, with relative sleep_for_ns waits capped at 20 ms for command service. Paused native workers still check the mailbox. No high-resolution scheduling or scanout guarantee. Linux uses Instant and park_timeout/unpark. Wayland handles its normal configure, SHM release, keyboard and redraw flow. The Linux demo alone links libasound, supplies a stereo S16 sink and queries PCM delay. Device errors propagate. Its null device has no real-time pacing. The hosted library has no ALSA linkage requirement.

## Demonstration and verification

Run from the root with the installed nightly toolchain. The requested assets/video/first-light.avi and blue-world.avi spellings were absent. Used both exact 01B derivatives in target and the tracked 5 s Scene and 6 s Mina fixtures. No conversion, staging or installation. Without derivatives, omit both paths for the tracked sample.

```sh
h=x86_64-unknown-linux-gnu
cargo test --locked --offline --target "$h" -p sunlight-ui-media
cargo test --locked --offline --target "$h" -p sunlight-ui-media --test playback -- --ignored --nocapture
for mode in direct controller; do
  cargo test --locked --offline --target "$h" -p sunlight-ui-media --test resources -- --ignored --nocapture --test-threads=1 --exact "$mode"
done
cargo build --locked --offline --target "$h" -p sunlight-ui-media --example demo
WAYLAND_DEBUG=client target/"$h"/debug/examples/demo --smoke 'target/sunscene-01b/First Light.avi' 'target/sunscene-01b/Blue World.avi'
RUSTFLAGS='-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone' cargo build --locked --offline -p sunlight-ui-media --example demo
```

Remove --smoke to interact. Play A drives the custom view. B has standard controls. Audio B and Video B replace the source. Theme switches light/dark. The two columns stack below 660 px. Ctrl+Q or the title-bar close route retires both controllers. The native example uses the existing /usr/share/sunlightos/media sample paths. It is not registered, packaged or independently deployable.

* **PASS** 8 hosted default tests including invalid open, recovery, rapid transitions, replay, paused close, active replacement, stale completion, cancellation during a blocked frame read, resource release, controls, poster, clipping, hidden state, resize, both themes, unknown duration, unsupported video commands and real WAV decode with a capture sink. The optional paired run reached 15,000 ms on each source in 15.002 s, 361 changed snapshots per controller including transport changes. Snapshot counts are not frame acknowledgements.
* **PASS** Wayland smoke. 30 paint calls at the video checkpoint. A paused at 500 ms, B continued to 1,208 ms, then B switched to WAV and drained to ALSA null at 6,000 ms. Protocol trace counted 33 surface commits including setup and a surface destroy. Manual pixel review, audible device output, compositor timing, interactive resizing and native screenshots NOT_RUN.
* **PASS** native and hosted dev links, hosted Clippy for the companion with --all-targets --no-deps -D warnings. Existing dependencies emitted warnings. Native desktop 512 MiB and 2 GiB NOT_RUN. No authorized disposable identity, payload hashes or boot evidence. No protected VM operations.
* **PASS** combined hosted sunlight-ui 315 passed, 1 ignored. Separate wayland-keyboard without SVG failed the Horizon SVG test with SvgUnavailable. With wayland-keyboard,svg the library passed 309 with 1 ignored. Scene 6 passed, 1 ignored. Golden Fish 50 passed. Rebuilt golden-fish-test release and ran the supported suite per [GF-HARNESS-01](../browser/GF-HARNESS-01.md), 17 PASS. No browser-facing behavior changed.
* **FAIL** sunlight-media 67 passed, 1 failed, 1 ignored. Full bundled Vorbis decode returned 9,346,368 frames versus 9,345,828 expected. Melody Mina --lib 25 passed, 2 failed in library discovery order/title and missing expected MP3 cover. Its native binary test is BLOCKED on Linux by native-only imports and duplicate panic_impl. These suites do not depend on the companion and those files were left untouched.

## Resource observations

One optimized dev test process per case on Linux. Same bounded file cursor, 320 × 180 Canvas, 5 s fixture, 2 s pause, approximately 10 ms observation loop. Direct borrows VideoSession frames. Controller paints published pictures. Sampled /proc/self/smaps_rollup private clean plus dirty and RSS, process stat at 100 ticks/s, task and descriptor directories including the enumeration FD, then sampled again 100 ms after close. Figures include harness and sampling. No compositor, speaker or native physical-page accounting.

| Metric | Direct | Controller |
|---|---:|---:|
| Idle / sampled peak / closed private KiB | 1416 / 2056 / 1692 | 1436 / 2560 / 1740 |
| Idle / sampled peak / closed RSS KiB | 3416 / 4120 / 3756 | 3436 / 4624 / 3996 |
| Playback CPU ticks / approximate single core | 37 / 7.4% | 41 / 8.2% |
| Paused CPU ticks | 0 | 0 |
| Elapsed including pause, ms | 7006 | 7008 |
| Largest Canvas paint, µs | 1170 | 1257 |
| FDs idle / peak / closed | 4 / 5 / 4 | 4 / 5 / 4 |
| Tasks idle / peak / closed | 2 / 2 / 2 | 2 / 3 / 2 |

Controller poll maximum 76 µs. Private growth 1124 versus 640 KiB, a 484 KiB observed difference. RSS is a resident proxy with shared pages. Zero ticks is below measurement resolution. Memory remained above idle after close. No proof of a long-run plateau or unique physical high-water mark. No paired audio, hidden CPU or native performance measurement.

Inline sizes on this host in bytes were MediaView 2, MediaPlayer 16, Controller 128, Snapshot 88 and direct VideoSession with LocalFile 696. Empty construction starts no thread. Video uses the existing 4 KiB input, ≤1 MiB compressed packet, ≤128 KiB JPEG scratch and two decoder leases. A 320 × 180 picture costs 230,400 bytes. The asynchronous adapter copies each published picture once because VideoSession only lends the current frame. The consumer, latest mailbox and incoming copy can transiently hold three distinct pictures beyond the leases. Cloned observers should release old snapshots promptly. Canvas scaling writes destination pixels directly. Display and Wayland may incur further copies. Audio uses bounded decoder output and the existing 4 KiB packetizer. Hidden draw does no painting, detached views retain no subscription. The demo polls at 12 ms during load/play and 100 ms at rest without unconditional repaint.

## Browser design only

[Golden Fish](../../golden-fish/src/node.rs) supplies nodes and attributes. Rabbit currently has document generations, image metrics and render objects, document Canvas, resource authorization and fixture dispatch. No active audio/video playback owner was found in rappid-rabbit/src. CSS media queries are unrelated. Keep the explicit fixture bridge and ordinary SunJS admission separate.

| HTML concept | Future browser-owned mapping |
|---|---|
| src, source children, canPlayType | Resolve candidates against the document, check MIME and codecs conservatively, authorize each redirect and range. Unsupported combinations get an empty answer. Require demux validation. |
| play(), pause(), paused, ended | Maintain HTML intent separately from worker state. Check user activation and autoplay permission. Resolve or reject pending promises through the document task queue. Ended follows observed EOF with loop handling. |
| currentTime, duration | Convert seconds to checked milliseconds and back. Unknown duration becomes NaN. Publish seekable ranges from actual capability only. No live Infinity inference. |
| volume, muted | Preserve DOM floating value and mute independently. Quantize at the sink boundary. Preserve requested settings before load and across replacements. |
| videoWidth, videoHeight, poster | Intrinsic dimensions from accepted metadata or picture, zero until known. Browser fetches and decodes the authorized poster separately. |
| readyState, networkState | Combine metadata, decoded data, buffered ranges and loader progress. Ready alone cannot establish future data or enough data. A local error cannot classify every network failure. |
| controls, autoplay, loop, preload | Browser controls use its own focus and event rules. Visibility never starts transport. Policy selects no fetch, metadata probe or bounded prefetch. Current video open decodes a first frame. Replay only on authorized loop intent. |

Use an element record keyed by document generation, node identity and load generation. On replacement, removal, navigation or policy revocation invalidate pending callbacks, cancel the resource and controller, retire workers off the event path and settle promises. Never pass web strings into LocalFile, NativeFile or audio_file. A browser-owned factory can implement MediaSource over a size-capped authorized range cache with independent cursor, cancellation and redirect/origin checks. AVI requires seek and known extent. Temporary starvation needs an explicit resumable loader contract. Current short reads and errors cannot model all buffering. Native audio needs a capability-bound cursor entry point before browser use.

Add a replaced render object alongside Rabbit image metrics in layout and render.rs. Style computes content box, intrinsic aspect, object-fit and object-position. Translate through scroll offsets, intersect ancestor and viewport clips and paint in document order on the existing Canvas. Map centered contain, cover and fill to the view. Handle none, scale-down, noncentral crops and transforms in browser geometry. Invalidate only visible damage, reflow on intrinsic size changes and let document policy throttle background video. Browser fullscreen changes the element's layout and focus after permission and restores the original box on exit. No per-element native windows.

**Event design.** Toolkit responses are local input results. Add an ordered, generation-checked transition channel before DOM integration because latest snapshots can skip transitions. Queue loadedmetadata when tracks and duration become available, loadeddata at the first usable data and canplay when playback can start. Queue play on accepted intent and playing on actual progress, pause after accepted pause, and rate-limit timeupdate with final position updates. Pair seeking with the matching seek_epoch for seeked. Fire ended after terminal drain or final hold unless looping, volumechange for effective DOM property changes and error after source selection fails. The browser owns ordering, promise semantics, error classification, event dispatch and stale-event rejection. Future fixtures must cover blocked origins, redirect denial, native path denial, revoked document loads, autoplay, event ordering, scrolling and fullscreen. No HTMLMediaElement implementation or HTML5 compliance claim.

## Follow-up order

1. Land 01B. Replace only Scene's pixel loop with draw_frame first. Preserve picker, launch, timing and transport ownership. Compare native drops, startup, stack and heap settlement before adopting the worker. Qualify 512 MiB and 2 GiB with matching authorized disposable payloads.
2. Resolve Mina metadata and Vorbis failures. Expose a shared audio transport adapter preserving seek acknowledgement, visualization and playlist intent. Reuse its player across replacements and verify native stack/TLS reclamation and timeout handling. Qualify real sinks and gain.
3. Add a transferable bounded frame lease, native event wake and ordered transport notifications. Measure hidden and multi-session load, real fullscreen and accessibility. Add AVI audio demux and consumed-frame synchronization only after drift and drain tests.
4. Implement a Rabbit document-owned loader and element registry, then Golden Fish DOM APIs, policy regressions, supported fixtures and integrated browser smoke. Keep browser controls and JavaScript separate from toolkit widgets.
