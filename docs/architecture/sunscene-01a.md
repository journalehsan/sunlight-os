# SUNSCENE-01A — Scene and native media readiness

2026-12-29 · main · `c4cf26ede792fc942338486cddd737aae22dc719` · [Machine ledger](sunscene-01a-results.json)

## Decision

**PARTIAL for integration. BLOCKED for distribution.** Scene builds and contains a real streaming video path. The default dialog disables AVI files, Files has no association, and Scene ignores document arguments. Even the existing five-second sample cannot be selected through the ordinary picker. The 120-frame host test bypasses that picker, the native filesystem, scheduling and Display.

**Smallest safe implementation** — After review, convert First Light offline to silent 320×180/24 classic MJPG AVI and stage one copy in the test user's Videos folder. Teach the existing shared resolver the AVI MIME type so Scene's dialog admits it. Keep the existing decoder and canvas. Connect the existing VideoClock through a small, single-owner video session in sunlight-media, fix replay and teardown, and use the existing adaptive allocator. Qualify this path independently of sound. Opening via Files also needs its MIME-to-app mapping and safe document argv handling. That second entry point can ship separately.

Status applies to the stated scope. PASS means demonstrated or directly implemented at that boundary, PARTIAL means incomplete, FAIL means contradicted or missing, BLOCKED identifies a dependency, and NOT_RUN means no current execution. Historical results carry no current guest credit.

| Acceptance gate | Result | Evidence |
|---|---|---|
| G1 Linux and native dev link | PASS | Both Scene binaries built |
| G2 Bounded fixture decode | PASS | 120 frames and focused memory tests |
| G3 Select AVI in Scene | FAIL | Conjunctive MIME filter |
| G4 Launch AVI from Files | FAIL | Missing association and document handling |
| G5 Clocked Scene presentation | PARTIAL | Canvas wired, absolute scheduler disconnected |
| G6 Controls and release | PARTIAL | Pause and seek exist, replay and cleanup gaps |
| G7 Current native sample and resource qualification | NOT_RUN | No authorized disposable guest |
| G8 Release sample provisioning | BLOCKED | No qualified derivatives or measured release delta |

Eight gates, two PASS, two FAIL, two PARTIAL, one NOT_RUN and one BLOCKED. G4 and G8 are outside the first in-app demonstration.

## Current ownership and call path

Paths below are repository-relative. The application and media library run together in Ring 3. VFS owns files and permissions, Display owns windows and composition, and audiod owns device playback. Preserve [ownership](ownership-boundaries.md) and [independent Home servicing](sunlight-system-servicing.md).

```text
Vortex → Scene → dialogd → sun_open MIME check [AVI disabled]
Files → sun_open → sun_exec [AVI mapping missing] → Scene [argv ignored]

Given a path
VFS → NativeFile → BufferedSource → AviDemuxer → borrowed MJPG packet
    → VideoFramePool → JpegFrame → PendingFrame → DecodedFrame
    → Scene tick / relative milliseconds → Canvas → SHM → Display → desktop
native_timed only → VideoClock decisions → Canvas → observed commit

Separate audio path
MediaPlayer → streaming decoder → S16 → resampler → packetizer
    → SunlightAudioSink → audiod FIFO / mixer → HDA or ES1371
AVI auds → presence flag only, wb skipped
```

1. Root Cargo.toml includes sunlight-scene, sunlight-media, sunlight-audio, sunlight-ui and services/sunlight-audiod. SunlightScene.sunapp/Manifest.toml declares a single-instance window, startup disabled. Vortex's services/sunlight-vortex-shell/src/{main.rs:1928,2332,2368,search_palette.rs:292,start_menu.rs:318} launches /bin/sunlight-scene. kernel/build.rs:1671, kernel/src/main.rs:458, kernel/src/process/spawn.rs:2307 and sunlight-fs/src/ramfs.rs:677 register one ELF with /bin and /usr/bin spellings.
2. **First broken edge.** sunlight-scene/src/main.rs:161–180 requests avi plus video/avi or video/x-msvideo. services/sunlight-dialogd/src/main.rs:315–350,421–445,533–542,667–690,1665 starts at its detected HOME (fallback /root), caps listings at 96, requires both extension and MIME, and refuses unselectable rows. sunlight-libc/src/sun_open.rs:33–58,228–248 falls through to application/octet-stream. Fix that shared lookup, retain content validation. Verify the signed-in user's directory explicitly. sunlight-files/src/main.rs:1177–1249 calls sun_open::open_path, whose lines 125–135 would launch with one path via sun_exec. No AVI app mapping exists. TUI extension coloring and search keywords do not register handlers.
3. Given a valid selection, Scene open_path → sunlight-media/src/source.rs:151–300,326–400 NativeFile::open (read-only, close-on-exec, same-FD regular-file stat, size snapshot, seek) → BufferedSource → avi.rs:188–318,339–435 AviDemuxer::buffered. It validates RIFF extent, hdrl/avih, strl/strh/strf, one movi and trailer, then seeks back. Limits include 16 streams, 4,096 header chunks and 1 MiB pre-movie region. First matching vids/MJPG requires 24-bit MJPG bitmap header and consistent dimensions. idx1 structure is checked without using offsets. No OpenDML/AVIX or palette changes.
4. avi.rs:450–550 scans movi/rec, handles padding and returns one borrowed dc/db packet. PTS uses stream start plus ordinal in scale/rate seconds. Stream length declares duration, actual movi bounds determine EOF. Scene next_frame:68–91 calls video.rs:67–169 VideoFramePool::decode_mjpeg → sun-img/src/jpeg_frame.rs:7–21,90–258 JpegFrame::inspect/decode_into (strict zune JPEG, dimension recheck, opaque top-down BGRA8, grayscale expanded in place). generation.rs:31–68 and PendingFrame::publish guard publication against stale generations.
5. sunlight-ui/app.rs:601–765,1178–1344 Window::run_with polls Display, emits Click on left release, invokes update and redraws dirty views. Scene tick decodes synchronously when due, then view draws. Window::commit_observed_internal:930–970 copies hidden to visible if a second half exists and issues synchronous COMMIT_FRAME. services/sunlight-display/src/main.rs:11324ff handles commit, mark_surface_commit:5018 and composite_window_in:5111 handle presentation work. Scene gets no per-frame acknowledgement report from the generic loop. A reply alone cannot establish scanout time.
6. Audio uses sunlight-media/src/player.rs:190–205,294–405,456–557,579–780,823–975. LoadedMedia::open selects RIFF/WAVE, MP3 or Ogg by signature. AudioDecoder in decoder.rs:19,70–130,463ff, mp3.rs:89–250 and ogg_input.rs:115ff provide WAV, nanomp3 and Lewton paths. LinearResampler in resampler.rs:14–73 converts supported mono/stereo input to 48 kHz stereo. output.rs:13–65,89–190,279ff packetizes S16LE, applies stream gain and tracks consumed frames via AudioSink/SunlightAudioSink. services/sunlight-audiod/src/{lib.rs,main.rs:136,539,1183} handles client IPC, submit_pcm and pump_period using sunlight-audio/src/{pcm,backend,hda,es1371}.rs. MediaPlayer has no AVI video session. Its RIFF branch expects WAVE.

## Scene functionality

References in this table are lines in sunlight-scene/src/main.rs. PASS here describes wiring, with native and Wayland interaction NOT_RUN.

| Capability | Status | Current behavior |
|---|---|---|
| Native entry | PASS | 1–29,688–708 no_std _start for none/sunlightos, launch tracing, client-decorated 900×620 Window::connect/run. Only x86_64-unknown-none built. |
| Linux | PARTIAL | 711–726 wayland::run, sunlight-ui/wayland.rs:92–131,270. Host open always uses MemorySource over SAMPLE_BYTES, ignores path. Other targets empty main. |
| Open and replace | FAIL | 117–139,156–213,511–531,586–596 starts empty, idle click opens filtered dialog. Sample caption supplies no native shortcut. No replacement action with decoder present. |
| Drop and document argv | FAIL | 544–655,688–697 no drop handling, argv used for tracing only |
| Surface, resize and aspect | PASS | 366–397,478–483,675–683 nearest-neighbor per-pixel fit centered in remaining area, fixed title/control reservations even when hidden. Assumes square pixels. |
| Play, pause, resume | PARTIAL | 213–229,320–364,597–615 autoplay and boolean toggles. Space can toggle empty state. No frozen clock rebase. |
| Stop and replay | FAIL | No explicit stop. EOF holds decoder and last frame. Play click opens hardcoded system sample, Space leaves demuxer at EOF. |
| Seek | PARTIAL | 254–318,572–582,621–638 bar press or ±500 ms arrows regenerate, rewind and decode prefix synchronously to first PTS ≥ target or EOF. No index or input processing during scan. |
| Duration and position | PARTIAL | 86–90,219–237,399–433,471 actual packet PTS truncated to ms, declared duration with 5 s default/fallback. No start normalization or observed EOF correction. |
| Volume and mute | FAIL | 134–137,434–465,589 speaker and fixed 70 slider if audio flag, otherwise Silent sample. No sound, gain binding or mute. |
| Fullscreen | FAIL | 564–566,604–620,639–651 F, button and Escape use local hint and MaximizeToggle. Chrome persists. |
| Errors and closure | PARTIAL | 172–210,299–303,349–352,531–542,661–670 errors drawn, cancel tolerated. Failed replacement could retain canceled decoder. Ctrl+Q requests close. Window loop notifies Display on self-close, ProcessExit skips stack Drop (app.rs:1320–1344,1532). No explicit session retirement before exit. |

## Compatibility at this revision

Y = implemented, N = absent in this path, — = inapplicable. Native column describes frame submission capability. Historical playback identifies its actual consumer. No current native end-to-end pass.

| Format | Recognize | Metadata | Video decode | Audio decode | Native frame | Seek | End to end |
|---|---|---|---|---|---|---|---|
| Baseline JPEG | Y | dimensions, tables | one image | — | probe | — | PASS frame only, historical 03A |
| Independent MJPEG packets | packet API | JPEG + supplied PTS | Y | — | via AVI | no raw index | PARTIAL, no standalone stream reader |
| Classic AVI MJPG | Y | Y | Y | N | Scene code and probe | rewind/scan | PARTIAL, historical timed probe, Scene open fails |
| AVI MJPG + PCM | Y | audio presence | Y | skipped | video only | video scan | FAIL synchronized playback |
| Raw YUV/RGB, raw AVI, other AVI codecs | RIFF shell only for AVI | no usable track | N | N | N | N | FAIL |
| BGRA8 DecodedFrame | memory layout | stride, PTS | already pixels | — | Y | — | PASS internal transfer only |
| SIMG v2, TGA, PNG | Y | dimensions | still image | — | image tools | — | PASS still path only |
| MP4/MOV incl. AVC/AAC | N | N | N | N | N | N | FAIL |
| WebM/MKV incl. VP8/9, Opus | N | N | N | N | N | N | FAIL |
| RIFF WAV PCM16, supported extensible PCM | Y | Y | — | Y | — | frame offset | PASS historical Mina HDA |
| Bare PCM | no file demux | caller format | — | direct S16LE | — | caller | PARTIAL output contract |
| MPEG Layer III | Y | frame scan | — | Y | — | restart/discard | PASS historical Mina HDA |
| Single-stream Ogg Vorbis | Y | pages/granules | — | Y | — | restart/discard | PARTIAL historical output, current count FAIL |
| FLAC, AAC, Opus, chained/multiplexed Ogg | no supported track | N | — | N | — | N | FAIL |

Scope is the shared native playback stack. See the dispatch above, sun-img/src/lib.rs:125–190, sunlight-media/{Cargo.toml,README.md} and [earlier candidate survey](sunlight-media-audit.md). Host FFmpeg and proposed ports add no guest support. The bounded JPEG path requires complete 8-bit SOF0 pictures with tables, grayscale or three-component 4:4:4, 4:2:2 or 4:2:0 and accepted markers. Progressive, missing-table and arbitrary camera MJPEG inputs are outside this contract.

## Timing, memory and prior qualification

Scene schedules one decode on Tick at now + floor(1000 × scale/rate), 41 ms at 24 fps. Each late poll moves the next deadline. Input can displace Tick. The 16 ms timeout persists while paused or idle, with no decode while paused but continued IPC and pointer redraws. Linux tick and now_ms even use separate Instant origins. There is no late-frame decision or measured CPU utilization here.

Reuse sunlight-media/src/{timing.rs:21–94,video_clock.rs:32–160}. VideoClock anchors first PTS, rounds elapsed rational time up to nanoseconds, distinguishes Wait/Due/Late/Expired at the next boundary, rejects obsolete/cancelled tokens, freezes and shifts the anchor across pause/resume, supports paused step, observed-count finish, loop carry and stop. A seek needs a fresh generation and anchor. examples/native_timed.rs:128–132,210–212,289–350,513–551 demonstrates the policy, strict presentation or optional expired non-final drop, input checks, commit_observed and explicit teardown. Its production-independent clock input is monotonic_millis × 10⁶, with optional HR03 inspection. native_foundations, native_video_frame and native_avi exercise source lifetime, pictures and extraction respectively. Keep probe instrumentation out of the app.

ipc/src/monotonic.rs:39–46,110–124 exposes sleep_until_ns, clock information and monotonic_now_ns. ipc/src/lib.rs:5471 offers ipc_recv_until. Neither Scene nor its ordinary window loop integrates an absolute high-resolution event wait. Use a single monotonic epoch, recompute remaining budget after input and work, and keep bounded UI polling. Avoid blocking the UI in an unconditional sleep. For future A/V, AVI must emit validated timed PCM, coordinate flush/seek/EOF and use measured consumed audio frames with timestamped observations, underrun handling and bounded video correction. No drift or lip-sync measurement exists.

### Evidence by environment

Reviewed each linked report and its sibling `-results.json`. These are older builds and different workloads.

* **2 GiB** — [MEDIA-03A](sunlight-media-03a.md) PASS native JPEG pixels. [03B](sunlight-media-03b.md) PASS sequential video and visual probe. [04A](sunlight-media-04a.md) PASS primary 320×240/24 KVM, 600/600 over five runs. WIDE 640×360/30 took 5,150 ms for 5 s. TCG missed timing and cleanup. [04B](sunlight-media-04b.md) PARTIAL. KVM2 serial MAIN 4,987.73 ms, interval P95 50.13 ms. Solo WIDE 5,001 ms with one expired interval, commit P95 20.28 ms and snapshot P95 15.04 ms. Under concurrent load all 750 strict WIDE frames submitted but 0/5 runs met one-frame tolerance (5,397.02–8,488.95 ms). Sustained WIDE 63,580.77 ms for 60 s, 1,774/1,800 expired, not dropped. VFS tails and synchronous Display costs vary and overlap. Twelve MAIN EOFs held four FDs and zero leases at each boundary, 907,544 bytes peak backing excluding SHM. These probe results do not include Scene's large scaled view. AUDIO-MEM-01 full workload passed before and after at 2 GiB.
* **512 MiB** — No Scene timings or RSS established. [AUDIO-MEM-01](sunlight-audio-mem-01.md) found Mina's first 24-byte allocation triggered an eager 16 MiB mapping and physical-frame exhaustion. Whole-track tag discovery then failed separately. Adaptive 256 KiB initial extent, smaller worker stack and bounded reads helped reduce sampled WAV/MP3 resident memory from 22.13 to 3.66 MiB and Vorbis peak to 4.16 MiB. Full WAV shutdown passed 10/10. HDA consumption was observed for all three formats. Ogg reference correlation remained below 0.99 and one close trace had an underrun.
* **Clock evidence across guests** — [TIME-HR-03](sunlight-time-hr-03.md) PASS scoped reads including coarse fallback. [HR-04](sunlight-time-hr-04.md) PARTIAL periodic absolute waits, 660/660 samples without early or duplicate IDs, coarse P95 9.9 ms on settle2 and 79.9 ms on tcg2, admission failures at larger worker counts. [HR-06B](sunlight-time-hr-06b.md) still gates default multimedia migration. Read precision alone gives no wake or presentation guarantee.

### Current resource bounds

* source.rs:9–10 and ipc/src/vfs_rpc/file_transport.rs:283 give 4 KiB input. One reusable compressed payload ≤1 MiB. buffer.rs:7,76–116,152 caps live leases at two but allocates and zeros a fresh Vec on acquisition. At 320×180 each needs 230,400 bytes, at maximum 921,600. Current plus incoming picture, maximum packet, 128 KiB scratch and input total 1,644,544 bytes at sample resolution, 3,026,944 at maximum, excluding allocator overhead, metadata, stack and surfaces. No whole native video load. One 900×620 four-byte surface adds 2,232,000 bytes per plane. Scaling, control text allocation and full redraw occur in the UI thread.
* Scene Cargo.toml selects dynamic-heap-16m without adaptive-heap. sunlight-libc/src/alloc.rs:21,124–147,464–477 requests the full region on initialization. This repeats Mina's risk. A bounded decoder alone cannot ensure low physical memory use. No video worker exists. Cancellation cannot interrupt an in-flight read, JPEG or commit. Keep a single owner and bounded work per event.
* Audio has one 256 KiB stack worker, bounded PCM scratch, 4 KiB transfer page, 64 KiB FIFO and HDA period ring. MP3 scans headers, Vorbis caps packets at 2 MiB. Diagnostic WAV preload is separate. player.rs:415–444 signals shutdown and waits up to a shared 2 s deadline, leaking shared state on timeout to avoid premature free. This is no unconditional join guarantee.

## Offline profiles and sample policy

**Proposed commands only, NOT_RUN.** The tracked assets/video/sunlight-scene-sample.avi is 291,122 bytes, 120 baseline MJPG frames at 320×180/24, full-range yuvj420p, no audio. The exact dimensions pass the host decoder. The nearest timed native reference is 320×240/24. None of the originals has been qualified. First Light, Blue World and the observed Aslan master are 1280×720 H.264/AAC, 360 frames at 24 fps. Preserve masters outside release inputs.

Start with First Light and Blue World, reserve Aslan for later. For these 16:9 sources, use FFmpeg n9.1, classic AVI, self-contained baseline MJPG and square pixels. Quality 4 is a starting point from tools/generate_media03b.py:41–46, not a measured setting for the bundled clip. Use a fresh output directory and never overwrite masters.

```bash
mkdir -p target/sunscene-samples
for title in 'First Light' 'Blue World'; do
  ffmpeg -nostdin -n -i "assets/video/$title.mp4" -map 0:v:0 -an -sn -dn \
    -map_metadata -1 -vf 'fps=24,scale=320:180:out_range=full,setsar=1,format=yuvj420p' \
    -frames:v 360 -c:v mjpeg -threads:v 1 -q:v 4 -vtag MJPG -f avi \
    "target/sunscene-samples/$title.avi"
done
```

Future A/V experiment only, **BLOCKED** for Scene. Same video with 48 kHz stereo S16LE PCM adds 2,880,000 bytes per 15 s plus interleave overhead (roughly 3.75 MB total at fixture density).

```bash
ffmpeg -nostdin -n -i 'assets/video/First Light.mp4' -map 0:v:0 -map 0:a:0 \
  -t 15 -map_metadata -1 -vf 'fps=24,scale=320:180:out_range=full,setsar=1,format=yuvj420p' \
  -c:v mjpeg -threads:v 1 -q:v 4 -vtag MJPG -c:a pcm_s16le -ar 48000 -ac 2 \
  -f avi 'target/sunscene-samples/First Light AV.avi'
```

**Budget.** The fixture contains 282,480 packet bytes (maximum 2,354), 8,642 bytes other data. Scaling the entire file by three gives a planning proxy of 873,366 bytes per 15 s, 1,746,732 for two or 2,620,098 for three. Cinematic content may cost substantially more. Measure each derivative and decode every frame before selection. Proposed two-clip aggregate cap 2 MiB (2,097,152 bytes including metadata), based on the two-clip proxy plus about 350 KB margin. If over budget, shorten excerpts or increase q after visual review, otherwise defer extras. Actual derivatives and ISO delta NOT_RUN.

* sunlight-fs/src/ramfs.rs:118–124,527–562 defines Videos and a separate /usr/share/sunlightos/media sample. Scene lines 31–32 also include the bytes for host use. Native linker duplication has not been demonstrated. Keep the fixture separate from release derivatives.
* tools/build.sh:8 → tools/alpha-release.sh:12–21,96–100,123 → sunlight-fs/examples/pack_boot_resources.rs:10–64 packs INITRAMFS into SUNRES01, deduplicating equal data and keeping smaller LZ4 blocks. sunlight-fs/src/boot_resources.rs:4–10 uses 4 KiB blocks and 12-byte descriptors. tools/make_hybrid_iso.sh:78–93 stages the module and builds the ISO. Compatibility uses embedded resources. Avoid multiple archive or ELF copies.
* services/vfs_server/src/boot_root.rs:25–75,81–136 filters template /home/user when private Home is configured and provisions seed directories. tools/vm.py:356–391,427 creates a fresh private FAT Home with Videos and copies documents, pictures and music only. Files uses its home-relative Videos entry (sunlight-files/src/main.rs:1378). A RAMFS alias cannot reliably populate mounted Home.
* Prefer one optional local sample pack provisioned once into fresh user Home through authorized setup, **0 bytes additional ISO payload**. Existing Homes require opt-in import, never overwrite or reseed at boot. If offline ISO inclusion is required, use one installer source, copy once, and enforce ≤2 MiB actual ISO growth including overhead against matched builds with identical profile and toolchain. Compare ISO, module and ELF bytes and hashes, check both profiles and installed file hashes. Defer other titles to optional downloads.
* Proposed versioned sidecar per pack with stable id, relative filename, title, description, duration_ms, width, height, fps_num, fps_den, container, video_codec, pixel_format, nullable audio_codec, size_bytes and sha256 of final AVI. Generate from verified outputs, keep source hashes and recipe in build records. No catalog process.

## Dependency order and SUNSCENE-01B

1. **01B — one silent local clip via Scene Open.** After review, create one test derivative, validate 360 complete packets and decode all with the actual library. Stage only in an authorized disposable user's Videos directory. Fix MIME and test mixed case, wrong content, inaccessible path and cancel. Resolve the user's Videos folder when readable. Keep dialogd's filter semantics.
2. Within 01B, move the small packet/clock coordination into sunlight-media. Scene supplies time and input, renders the latest accepted frame and requests the next bounded poll. Use first PTS as origin, keep at most current and pending, skip expired nonfinal frames with counters, hold the final interval, rewind the same source on replay. Make seek incremental with cancellation or disable seeking in this first profile. Reset on error, stop or close, explicitly release the source and leases before exit. Enable existing adaptive heap. No new service, kernel change, worker, format or packaging.
3. **Proposed acceptance**, on matching installed payload hashes, KVM two vCPUs, 1280×720, separately at 512 MiB and 2 GiB. Three uninterrupted runs per size must open First Light via the picker, show correct first/middle/last pictures with aspect preserved after resize, reach EOF in 15,000 ± 42 ms from first presentation, reconcile 360 unique ordered ordinals with at most three counted drops, zero duplicates/stale frames and zero failed commits. Record acknowledgements separately from screenshots, interval P95, input, decode, paint, commit and deadline tails. Reject a final-frame-only success.
4. Also require pause for 5 s with stable PTS and decode count, resume without a catch-up burst, same-file replay, malformed/truncated file recovery and clean close while playing and paused. Measure CPU during play and pause, require paused idle ≤10 polls/s after settling. Across ten open/stop cycles require zero live leases and source FDs after stop, no growing retained allocation count, no OOM or eager 16 MiB request. Verify Ctrl+Q and Alt+F4 detach and reap within 2 s, no residual SHM, and orderly desktop shutdown under the AUDIO-MEM-01 workload. Report unavailable runs as NOT_RUN.
5. **01C** — Files association, validated path arguments alongside launch tracing, define already-running instance behavior, cancellable seek if deferred, second clip and measured provisioning budget. Requalify before distribution. Later, measure 640×360/30 separately and add PCM demux, shared audio sink, consumed-frame synchronization and drift tests before enabling audio controls. True fullscreen, drag-and-drop and general MP4 support remain separate work.

## Reproduction and limits

Root AGENTS.md applies. Initial git status was clean, main ahead of origin/main by 13. Untracked masters appeared and were renamed during inspection. Snapshot hashes are in the ledger. No tracked production edits, guest changes, conversions, release builds, commits or pushes. Rust 1.98.0-nightly (8954863c8), ffprobe n9.1. Run from repository root.

```bash
git rev-parse HEAD
git status --short --branch
./tools/vm/dev.sh status
sha256sum assets/video/*
for f in assets/video/*; do ffprobe -v error -show_streams -show_format "$f"; done
ffprobe -v error -select_streams v -show_entries packet=size -of csv=p=0 assets/video/*.avi |
  awk '{s+=$1;if($1>m)m=$1}END{print NR,s,m}'
host=x86_64-unknown-linux-gnu
native=x86_64-unknown-none
cargo tree --locked --offline -p sunlight-scene -e features
cargo test --locked --offline --target "$host" -p sunlight-media -p sunlight-audio -p sunlight-audiod -p sun-img -p sunlight-scene --tests
cargo test --locked --offline --target "$host" -p sunlight-media -p sunlight-scene --tests --no-fail-fast
cargo test --locked --offline --target "$host" -p sunlight-media --test scratch_bound -- --nocapture
cargo test --locked --offline --target "$host" -p sunlight-libc --lib sun_open::tests
cargo check --locked --offline --target "$host" -p sunlight-scene
cargo check --locked --offline --target "$native" -p sunlight-scene
cargo check --locked --offline --target "$native" -p sunlight-media --example native_avi --example native_video_frame --example native_foundations --example native_timed
cargo build --locked --offline --target "$host" -p sunlight-scene
RUSTFLAGS='-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone' cargo build --locked --offline --target "$native" -p sunlight-scene
```

* PASS separate checks and dev links with warnings. Initial combined native check `cargo check --locked --offline --target x86_64-unknown-none -p sunlight-scene -p sunlight-media --examples --bins` FAIL included host-only decode_pcm requiring std and conflicting global allocators in native probes. Separate targets avoid feature unification across app and diagnostic allocators.
* PASS sun-img 31, sunlight-audio 36, audiod 25, resolver 4 (none covers AVI), media integration 26 (4 AVI, 11 foundations, 2 scratch, 5 clock, 4 frames), Scene 1. Scene's tests/sample_decode.rs uses memory, asserts metadata, count and nonzero aggregate pixel sum. Scratch peak 100,048 of 131,072 bytes, zero retained. Tiny synthetic AVI peak 4,349 bytes at both 1 and 1,000 packets, 9 vs 5,004 allocations. These exclude input fixture and UI.
* FAIL both media test commands (101). Media library 37 passed, one failed twice. decoder.rs:1021–1037 full_bundled_song_decodes_to_the_declared_frame_count returned 9,346,368 vs 9,345,828 expected on the buffered Ogg probe. Root cause unresolved. Keep separate from AVI qualification.
* NOT_RUN native runtime, Wayland interaction, physical output, release packaging and ISO measurement. dev.sh status found only the configured protected stopped 2 GiB installation, generation 60, dirty build 3dba64dec13aaf79500d1314825edc24bf210108. No running identity or matching payload, no authorized disposable VM. No deployment requested or performed.
