# SUNSCENE-02A — Scene as a shared MediaPlayer consumer

**PARTIAL · 2026-12-29** · [Machine results](sunscene-02a-results.json) · [Build and input hashes](sunscene-02a/hashes)

Both films completed in the actual Manjaro Wayland window. The native executable linked. Native Display acceptance remains blocked pending an explicitly authorized disposable DevVM.

| Gate | Result | Scope |
|---|---|---|
| Shared ownership and widgets | PASS | One controller, one shared player and its contained view |
| Sample identity | PASS | Exact 01B hashes in the earlier staging directory |
| Wayland playback, picker, resize and controls | PASS | Both films, including replay and active replacement |
| Hosted lifecycle | PASS | 20 real window cycles and repeated in-process replacements |
| True fullscreen and scanout timing | NOT_RUN | No corresponding window action or presentation feedback |
| Native build | PASS | x86_64-unknown-none dev link |
| Native 512 MiB and 2 GiB | BLOCKED | No authorized identity for deployment, Files, picker, playback or cleanup |
| Performance | PARTIAL | Hosted measurements only |
| Focused regressions | PASS | Scene, shared controls, video, resolver, Wayland UI with SVG and Rabbit |
| Full default UI and media suites | FAIL | Existing SVG feature and Vorbis failures |
| Proposed distribution budget | FAIL | Separate from playback, ISO delta NOT_RUN |

## Starting point and migration

HEAD `c4cf26ede792fc942338486cddd737aae22dc719` was dirty. The local [01A audit](sunscene-01a.md), [01B implementation](sunscene-01b.md), [native evidence](sunscene-01b-native/README.md), [SUNUI-MEDIA-01](sunui-media-01.md) and [GF-HTMLMEDIA-01](gf-htmlmedia-01.md) were already present. Reproduction requires those local media, workspace and resolver changes, including Snapshot video counters. The pre-edit Scene main.rs SHA-256 was `3304e6abebf216bab482c24c90db9a92a3f2d3cc75fa698c7d670a0460a12ca5`. Changes here cover Scene, its lockfile dependency edge and this report. Existing browser, service, media and VM edits were preserved.

**Before** — Scene held an optional VideoSession, scheduled deadlines itself, polled decode synchronously, scaled BGRA pixels in a nested loop and drew its own play, stop and timing UI. Linux Open selected an embedded fixture. The app already used the shared demuxer, JPEG pool and VideoClock.

**After** — [SceneApp](../../sunlight-scene/src/main.rs) owns one [Controller](../../sunlight-ui-media/src/session.rs) and one [MediaPlayer](../../sunlight-ui-media/src/widgets.rs). Only Scene opts into sunlight-ui-media. The standard component draws its MediaView, themed controls, position, duration and read-only progress. Below 320 × 96 Scene calls player.view.draw directly with a clip and retains Open and keyboard transport. Both layouts use Contain and black bars. The wide video-only row leaves room for Scene's Open button. No second decoder, frame cache, clock, service or kernel change.

- Files calls open_file_with_resolver → sun_open::open_path → sun_exec → /bin/sunlight-scene. The AVI extension maps to video/x-msvideo, with video/avi accepted for dispatch. The bounded single absolute document argument and dialogd Home/Videos request remain in Scene. Content validation stays in the media library. No history, preferences or menu subsystem existed to migrate.
- Controller::load takes Source::video with a reopenable NativeFile::open or LocalFile::open factory. Replacement retires the generation and clears pending commands and snapshots. The single worker owns VideoSession, including VideoClock deadlines, pause rebasing, frame expiration and final hold. Controller::poll supplies snapshots. Only Loading → Ready requests autoplay. MediaPlayer::update handles standard input. S requests Stop. F retains maximize toggle. Escape, Ctrl+Q and window closure use orderly disposal. Controller::close cancels and joins before native exit, with Drop as a backstop.
- Stop now returns to shared Ready with a first-frame preview and an open file. Earlier Stop held just a path. EOF closes the file and keeps the final picture and idle worker for replay. Close releases both. This intentional resource difference is included in the census. Video has no audio controls or seek thumb. No synchronized A/V, streaming or seek claim.
- The [Linux picker](../../sunlight-scene/src/hosted.rs) uses optional Zenity 4.2.2 and the GTK portal. A blocking trial triggered Hyprland's unresponsive-window warning. Polling the child and reaping it on disposal fixed that during the recorded trials. Missing picker support reports an error. CLI paths still work. Native uses dialogd. Window::run retains Display SHM commits and wayland::run retains wl_shm presentation. Both remain Ring 3 clients.

## Samples

Neither requested lowercase assets/video path existed. Before testing, sha256sum matched both 01B derivatives and ffprobe -count_frames independently reported one silent Baseline MJPEG stream per AVI, 320 × 180, yuvj420p, 24/1 fps, 15.000000 s and 360 frames each.

| File under target/sunscene-01b | Bytes | SHA-256 |
|---|---:|---|
| First Light.avi | 2,770,370 | `3e41b78caeedd0f31bb83c9abf356cbde4ee5993edadae166571cd0027d2f1f2` |
| Blue World.avi | 4,576,172 | `f3c190f1bc4f6fb579045ed48bc227465e11c8a5070c270a18166f2abe4db786` |

The separate assets/video/Blue World.avi has 180 frames at 12 fps and was excluded. The qualified pair totals **7,346,542 bytes** against a proposed 2,097,152. All masters, derivatives and packaging remain unchanged.

## Wayland evidence

Manjaro 27.2 from pacman manjaro-release 27.2-1 and /etc/lsb-release, with a conflicting Ubuntu 24.04 /etc/os-release. Hyprland 0.57.2, workspace 92, compositor keyboard dispatch and window-bounded grim captures. Launched Scene without a document. O opened the picker, Ctrl+L selected the absolute First Light path, then Return confirmed. After EOF, Space replayed, paused at 1,083 ms and resumed. O paused playback at 1,708 ms for Blue World selection. Resized from 800 × 520 to 540 × 430 and back during playback. Replayed Blue World, stopped at zero with S, restarted and quit during playback. A reopened Scene completed First Light again and replayed.

[First Light](sunscene-02a/first.png) · [Ended](sunscene-02a/ended.png) · [Paused replay](sunscene-02a/paused.png) · [Resized Blue World](sunscene-02a/blue.png) · [Truncated AVI](sunscene-02a/malformed.png)

| Film | Ready to Ended ms | Decoded | Published | Clock drops | Distinct paints | Surface commits | Max paint gap ms | One core |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| First Light | 15,007.437 | 360 | 360 | 0 | 360 | 361 | 52.938 | 15.78% |
| Blue World | 15,005.159 | 360 | 360 | 0 | 360 | 363 | 53.243 | 16.41% |

[Paint and commit trace](sunscene-02a/paints.log) records elapsed µs, state, position ms, decoded, published, dropped and canvas dimensions. Count distinct publication ordinals from Ready through first Ended. Nominal interval was 41.667 ms. Protocol submissions include redraws from Ready up to but excluding Ended. Physical presentations are unknown. [Reopen and recovery](sunscene-02a/reopen.log) also shows recovery from a truncated RIFF header, cancellation of a second picker, resume and Escape exit.

[Process samples](sunscene-02a/process.log) give Unix ms, cumulative CPU ticks at 100 Hz, tasks, FDs, private clean plus dirty KiB, RSS KiB and system MemAvailable KiB. Approximate alignment uses the first sample as launch. CPU used 236 ticks over 14.959 s and 245 over 14.928 s. Both peaked at 12,188 KiB private and 14,468 KiB RSS with two tasks including sunui-media. The window initially configured at 1920 × 1200 before floating. Window buffers and tracing are included. MemAvailable ranged from 17,744,732 to 18,342,060 KiB across playback samples. This is system context only. No controlled pressure or unique physical-page measurement.

## Comparison and settlement

[Matched First Light tests](sunscene-02a/comparison.log) used optimized dev test binaries, streamed files, 800 × 520 dark Canvas, no compositor and approximately 60 ms process samples. Played in before, after, after, before order. All four decoded and painted 360 with zero drops. The historical 01B reference was 15.00023 s, 12.24% of one core and 3,608 KiB private.

| Path | Seconds | Approximate one-core CPU | Peak private KiB | Test tasks |
|---|---|---|---|---|
| Pre-edit 01B | 15.00081 / 15.00031 | 10.8% / 12.8% | 3,584 / 3,608 | 2 |
| Shared | 15.00365 / 15.00224 | 12.9% / 11.2% | 4,080 / 4,108 | 3 |

The CPU ordering reversed on repeat. Two trials cannot establish a stable CPU penalty. The 496–500 KiB private increase is consistent with the extra worker and owned snapshot pictures at 230,400 bytes each. The existing direct/controller resource probes independently measured 640 versus 1,124 KiB idle-to-peak growth on the five-second fixture and zero sampled pause ticks. Exact attribution needs allocator tracing.

[Window cycles](sunscene-02a/cycles.log) show cycle, last paint, destroy count and peak tasks, FDs and private KiB. All 20 Ctrl+Q exits destroyed the surface, ten playing and ten paused. Peak private ranged from 11,884 to 11,988 KiB. [Isolated in-process census](sunscene-02a/settlement.log) ran 20 additional replacements and closes. Every close returned from three tasks and five descriptors to two and four including enumeration. Private KiB rose from 1,356 idle and stabilized at 1,848 closed for the final 12 iterations. Weak picture references expired after replacement and close in the rapid-command test. Shared tests cover stale open completion and cancellation during a blocked frame read. No independent timer census or worst-case I/O timeout measurement.

## Native gate and follow-up

Only dev.sh status was queried. Protected installation 38c48f7a-43bb-4dc0-ab08-68c4d3eb546f was stopped at generation 60, revision 3dba64dec13aaf79500d1314825edc24bf210108. No running identity or matching payload was available. Neither prior milestone's guest was authorized. No boot, install, deployment, native screenshots or native performance data. Scene is outside the documented independent loader.

1. Qualify on a dedicated authorized disposable guest with a verified full payload at both RAM sizes. Repeat Files → Videos, dialogd Home traversal, resizing, replay, 20 lifecycle cycles, worker reaping, physical pressure and commit timing. Recheck the 01B Home picker failure and drop outliers.
2. Profile shared picture retention and stopped-state file lifetime under native pressure. Keep fullscreen, seeking, audio synchronization and distribution changes separate.

## Reproduction and regressions

Rust 1.98.0-nightly (8954863c8 2026-06-05). Run from the workspace with the verified pair already in place.

```sh
h=x86_64-unknown-linux-gnu
cargo build --locked --offline --target "$h" -p sunlight-scene
SUNSCENE_TRACE=1 WAYLAND_DEBUG=client target/"$h"/debug/sunlight-scene
RUSTFLAGS='-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone' cargo build --locked --offline -p sunlight-scene
for p in sunlight-scene sunlight-ui-media sunlight-ui sunlight-media rappid-rabbit; do
  cargo test --locked --offline --target "$h" -p "$p" --no-fail-fast
done
cargo test --locked --offline --target "$h" -p sunlight-ui --features wayland-keyboard,svg
cargo test --locked --offline --target "$h" -p sunlight-libc --lib sun_open::tests
SUNSCENE_SAMPLES="$PWD/target/sunscene-01b" cargo test --locked --offline --target "$h" -p sunlight-scene --bin sunlight-scene -- --ignored --nocapture --test-threads=1
cargo test --locked --offline --target "$h" -p sunlight-ui-media --test playback -- --ignored --nocapture
```

[Results](sunscene-02a/tests.log) include Scene 6 default passes plus separate timing and settlement passes, resolver 6, companion 8 plus paired EOF, UI with Wayland keyboard and SVG 320, Rabbit 307 and media 67. Default UI failed Horizon with SvgUnavailable and media failed bundled Vorbis with 9,346,368 versus 9,345,828 frames. Both predate this migration. Browser behavior and shared APIs were unchanged.
