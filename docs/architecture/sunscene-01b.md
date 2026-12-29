# SUNSCENE-01B — Silent MJPEG playback

2026-12-29 · [Machine ledger](sunscene-01b-results.json) · [Baseline and conversion recipe](sunscene-01a.md)

**Native playback PARTIAL · Distribution BLOCKED.** Both samples played to completion in native Scene windows at 512 MiB and 2 GiB. All 14 uninterrupted runs met duration tolerance. Three exceeded the drop limit. Files opened both originals from Home. The picker opened verified copies in /tmp but could not browse the signed-in user's Home. [Native evidence](sunscene-01b-native/README.md)

## Baseline and gates

HEAD was `c4cf26ede792fc942338486cddd737aae22dc719` on main, ahead 13. The initial tree contained modified `sunlight-fs/src/ramfs.rs` and `tools/vm.py`, untracked 01A reports, three MP4 masters and existing Aslan and Blue World AVIs. Those edits include independent RAMFS and Home provisioning changes. They remain untouched. No SUNINPUT or SUNEDIT changes were made. 01B.1 deployed only to a fresh disposable installation. No release packaging, commit or push.

| Gate | Status | Evidence or gap |
|---|---|---|
| Baseline and reproduction | PASS | Original Scene sample test decoded 120 pictures. New resolver regression failed before repair, four unrelated tests passed. |
| AVI recognition and picker filter | PASS | Hosted resolver and actual Scene request values, mixed case, short and wrong signatures |
| Scene Linux and native dev links | PASS | Linux and x86_64-unknown-none, with warnings |
| Files and dialogd build integration | PASS | Both native-svg binaries checked with pinned SunlightOS std |
| Shared session and deadlines | PASS | Hosted rational timing, late frames, pause rebase, observed EOF and full sample decode |
| Controls and aspect fit | PASS | Hosted application events and light/dark canvas geometry |
| Unsupported seeking disabled | PASS | No seek bar, thumb or arrow handlers. Wide controls explain the limitation. |
| Cancellation and errors | PARTIAL | Truncated input rejected and next open successful. Worst-case blocking time remains unmeasured. |
| Adaptive memory and cleanup | PASS | Stable post-stop heap and FD census, process reaping and desktop resource settlement at both sizes. |
| Convert and verify both clips | PASS | Exact q4 outputs in ignored target directory |
| Native picker and Files launch | PARTIAL | Files PASS. Picker selection PASS in /tmp, Home navigation FAIL. |
| 512 MiB and 2 GiB acceptance | PARTIAL | Duration PASS, drop limit exceeded in 3 of 14 runs. |
| Combined sample budget | FAIL | 7,346,542 bytes versus 2,097,152 |
| Distribution | BLOCKED | Native acceptance and size review outstanding. ISO delta NOT_RUN. |
| Separate Ogg regression | FAIL | 9,346,368 frames versus 9,345,828 expected, +540 |

### First broken edge and dispatch

Before the change, Scene's dialog requested avi and either video/avi or video/x-msvideo. In `services/sunlight-dialogd/src/main.rs`, `is_entry_selectable` intersects a case-insensitive extension match with exact MIME membership. The fixture matched the first check. The second failed because `sunlight-libc/src/sun_open.rs` returned application/octet-stream. The original host sample test entered the demuxer directly. The red test reproduced the lookup failure on the host. The original pre-repair native failure was not rerun.

The resolver now maps avi to video/x-msvideo, accepts video/avi as a dispatch alias, and exposes the bounded RIFF/AVI signature predicate used by the existing demuxer. Listing remains extension-only, with no reads per row. An AVI name identifies a candidate container. After opening a regular file, the demuxer still checks RIFF extent, stream, compression and dimensions, and the JPEG path validates every packet. A renamed WAV, truncated file, H264-only AVI or malformed JPEG cannot qualify by suffix.

Files uses `open_file_with_resolver → sun_open::open_path → sun_exec`. Ordinary non-executable AVI documents now select `/bin/sunlight-scene`. Existing executable precedence stays intact. The native entry consumes a single bounded absolute UTF-8 document argument alongside launch metadata. No shell parsing or new activation protocol. Forwarding to an already-running instance remains unverified. Open requests the current account's Home-relative Videos folder. Dialogd checks readability and falls back to Home. Cancelling a modal picker restores prior playback. Selecting a replacement retires the previous session before opening, including on failure.

## Playback and ownership

Following [MEDIA-03B](sunlight-media-03b.md), [04A](sunlight-media-04a.md) and [04B](sunlight-media-04b.md), `sunlight-media/src/video_session.rs` coordinates one Ring-3 owner. NativeFile → BufferedSource → AviDemuxer → borrowed MJPG packet → VideoFramePool → generation-checked publication → Scene Canvas → existing Window commit. VFS and Display keep file and window authority. No worker, new service, syscall, audio sink or codec. AVI audio, if present, is skipped.

```text
Empty / Error ── Open or Files document ──► Playing ◄── Resume ── Paused
                                              │                    ▲
                                              ├────── Pause ───────┘
                                              └── final interval ─► Ended
Playing / Paused / Ended ── Stop ─► Stopped (path only)
Stopped / Ended ── Play or Replay ─► fresh session at first picture
Any state ── Open selection ─► Playing or Error
Any session ── read, clock or JPEG failure ─► Error (released)
Any state ── window close or Quit ─► released and detached on normal exit
```

Open validates the first frame before anchoring VideoClock. One later frame can be prepared per event turn. Decisions use the original rational time base and first PTS. Expired nonfinal pictures count as drops, with a demuxer peek protecting the final picture. At input EOF the source and packet buffer drop. The clock holds the last interval and corrects duration from observed frames. Ended keeps the last image. Replay reopens the selected path with a fresh generation, so replaced files are revalidated. Pause shifts the clock anchor on resume.

Scene samples one monotonic epoch per platform. Native uses monotonic milliseconds converted to nanoseconds, consistent with the production gate in [TIME-HR-03](sunlight-time-hr-03.md), [04](sunlight-time-hr-04.md) and [06B](sunlight-time-hr-06b.md). Absolute VideoClock deadlines feed remaining time rounded up into Window's existing bounded poll, 1–100 ms during playback and 200 ms when idle or paused. Input also advances playback. The diagnostic Display relay and high-resolution kernel waits remain gated. There is no unconditional sleep in Scene or busy loop. Deadline precision does not guarantee wake precision.

Stop drops the session. PlaybackGenerations invalidates tokens on drop. Window close and Ctrl+Q use the App close path, and the native entry explicitly drops app and window before ProcessExit. Cancellation is cooperative between operations. The existing decoder checks generation around JPEG work. A synchronous read, packet scan, decode, modal dialog or commit can delay event handling. No claim of preemption inside these calls.

### Controls and HIG

Display-managed normal decorations replace the custom title bar. An 800×520 initial client reduces surface cost. Theme buttons expose Open (O), Play/Pause/Resume/Replay (Space) and Stop (S). F requests maximize toggle. Escape requests close. Time is read-only. Prefix decoding for seek would monopolize input, so it is disabled. Hosted Open retains the bundled sample shortcut and Linux accepts a file argument. The native picker remains the primary workflow.

Hosted interaction, two theme palettes and 320×316 letterboxing PASS within test scope. Native interaction and detachment are covered below. Picker Home access remains unresolved. No true fullscreen, audio controls or drag/drop. No Wayland session was exercised.

## Hosted evidence

- Six resolver tests, 31 media integration tests and seven Scene tests passed across runs including opt-in samples. These cover nonzero stream start, a simulated five-second pause, expired frames, EOF, stop, replay, replacement, active and paused close, unsupported streams, allocation error propagation and late decode failure. The separate media library run passed 37 and failed one. The combined command exits 101 on the unchanged Ogg assertion in `decoder.rs`. No audio repair or suppressed failure.
- Initial Linux native-svg check FAIL with E0601 because dialogd's main requires target_os=sunlightos. Bare none without native-svg omits those GUI binaries. The pinned native std check with both binaries explicitly selected passed. Scene itself linked separately for both targets.
- Two timed Linux tests streamed First Light through the hosted file cursor and rendered an 800×520 offscreen canvas, then opened Blue World and stopped. Each decoded, published and painted 360 frames, with zero drops. Elapsed from immediately after first decode to EOF was 15,000.226874 and 15,000.116448 ms. Errors were +0.226874 and +0.116448 ms. These are endpoint errors. No interval percentile, Display acknowledgement, scanout or native presentation count was measured.
- Bash time around the first isolated test binary measured 15.006 s real, 1.817 s user and 0.020 s system, about 12.24% of one Linux core. Across 57 approximately quarter-second /proc observations, peak sampled RSS was 5,608 KiB, private clean plus dirty 3,608 KiB, two threads including test harness, and system MemAvailable 17,833,220–18,023,764 KiB. These process numbers include the harness and canvas. System availability varies with unrelated workloads.
- Following [AUDIO-MEM-01](sunlight-audio-mem-01.md), Scene enables adaptive growth with a 16 MiB ceiling. Input is 4 KiB, compressed packet ≤1 MiB, two 230,400-byte BGRA leases at sample size and ≤128 KiB JPEG scratch. The session passes references to the canvas without another decoded-frame copy. Buffers can still allocate per frame. Fallible source, packet and frame errors retire playback. General allocator exhaustion in infallible UI or runtime allocations has no proven recovery.
- Thread-local allocation tracking excludes fixture input, stack, UI and SHM. Twenty complete virtual-clock fixture sessions peaked at 518,450 bytes and retained zero after each drop. First Light peaked at 525,076 and Blue World at 529,812 bytes, both zero retained. A separate 20-cycle streamed Linux fixture test checked /proc/self/fd for the exact file, one while active, zero after EOF, Stop and close, with successful reopens. These cycles exercise session teardown inside one process.

## Samples and distribution

FFmpeg n9.1 used the [01A offline procedure](sunscene-01a.md#offline-profiles-and-sample-policy) with a fresh output directory and no overwrite. ffprobe counted one video stream per file, classic AVI, baseline MJPG, 320×180, 24/1, yuvj420p, no audio. The shared decoder checked every frame. Full source and derivative SHA-256 values are in the ledger.

| File | Frames | Seconds | Bytes |
|---|---:|---:|---:|
| sunlight-scene-sample.avi | 120 | 5 | 291,122 |
| First Light.avi | 360 | 15 | 2,770,370 |
| Blue World.avi | 360 | 15 | 4,576,172 |

The two derivatives exceed the cap by 5,249,390 bytes. Even First Light alone exceeds it. These are derivative file sizes. Defer release inclusion. Prefer an optional pack imported once into the signed-in user's `$HOME/Videos`, preserving existing files and independent Home storage. Keep masters outside the image. Review shorter excerpts or higher quantization visually and remeasure before changing the budget.

## SUNSCENE-01B.1 native qualification

### Installation and scope

The private, standalone 16 GiB qcow2 used VM UUID `3bd89385-f957-47a8-a70b-2789e3150797` and installation `43f97e64-9d2e-47a7-8893-ba17cd7ff052`. QEMU 11.2.0, UEFI, KVM, two vCPUs, VirtIO 1280×720, Alpha SSH 0.3.11776-alpha.3, user 1000. Independent State, firmware, keys and Home. Scene is outside the independent loader. The installer used a local boot image for initial installation only. Generation 1 added Home and temporary observations. Both test boots matched build `9cacf84142b744e4c9e98ff4a1cbac5a8b7f9cc3fd646aabcc80f761c07267b1`. See [512 MiB hashes](sunscene-01b-native/version512.json), [2 GiB hashes](sunscene-01b-native/version2048.json), [ELFs](sunscene-01b-native/elf.sha256), [source hashes](sunscene-01b-native/sources.sha256) and [observation patch](sunscene-01b-native/probe.patch). The patch was removed after building. Results apply to that instrumented native payload. No shared interface changed.

The requested lowercase asset names were absent. The existing 01B derivatives in target/sunscene-01b matched both ledger hashes before and after transfer to the isolated Home as first-light.avi and blue-world.avi. Files launched both from /home/user/Videos. The smaller pre-provisioned Blue World.avi is a different file. An incidental Aslan activation was closed and excluded from sample measurements.

**Picker PARTIAL.** Despite login as user, [Open started in /root](sunscene-01b-native/picker-2048.png). Entering /home then attempting to list user produced [Unable to read directory](sunscene-01b-native/home512.png). This reproduced at both sizes. The exact failing permission or traversal check is undetermined. I copied the clips through the user's guest shell to /tmp for picker testing. Both cmp exits were zero on each boot. [Picker selection](sunscene-01b-native/select-512.png) opened the selected AVI, including replacement during playback. No access policy was changed.

### Presentation and timing

[512 MiB serial evidence](sunscene-01b-native/native-512.log) · [2 GiB serial evidence](sunscene-01b-native/native-2048.log) · [Trace fields and reproduction](sunscene-01b-native/README.md)

Each row covers an uninterrupted run with 360 decoded frames. Open time identifies the trace. Match each Scene view to the next same-PID Display record after composition and successful damage submission. Count each Playing publication once. Exclude redraws and the Ended repaint from picture counts. Duration runs from first picture submission to the Ended submission. The 10 ms guest clock limits precision. Display submission measures the native compositor boundary. Physical refresh timestamps and per-frame pixel identity are unavailable. Screenshots independently confirm changing output. Logging and screendumps can affect tails.

| MiB | Clip | Entry | Open ms | Duration ms | Display pictures | Drops | Interval p50/p95/p99/max ms | Scene CPU | ≤3 drops |
|---:|---|---|---:|---:|---:|---:|---|---:|---|
| 512 | Blue World | Files | 31250 | 14990 | 359 | 1 | 40/60/60/130 | 6.30% | PASS |
| 512 | First Light | Files | 51500 | 14990 | 359 | 1 | 40/60/60/110 | 5.92% | PASS |
| 512 | First Light | picker | 110010 | 15000 | 352 | 8 | 40/50/60/190 | 8.88% | FAIL |
| 512 | First Light | picker | 130420 | 14990 | 357 | 3 | 40/50/60/160 | 7.96% | PASS |
| 512 | First Light | picker | 150740 | 15000 | 356 | 4 | 40/50/60/160 | 8.32% | FAIL |
| 512 | Blue World | picker | 191700 | 15000 | 358 | 2 | 40/50/50/160 | 8.40% | PASS |
| 512 | First Light | replay | 249970 | 15000 | 357 | 3 | 40/50/60/190 | 7.35% | PASS |
| 2048 | Blue World | Files | 112330 | 15010 | 358 | 2 | 40/60/60/130 | 6.20% | PASS |
| 2048 | First Light | picker | 170330 | 15020 | 355 | 5 | 40/50/70/180 | 6.17% | FAIL |
| 2048 | First Light | picker | 292820 | 15000 | 358 | 2 | 40/50/60/110 | 7.27% | PASS |
| 2048 | First Light | picker | 313010 | 15010 | 360 | 0 | 40/50/60/100 | 7.40% | PASS |
| 2048 | First Light | picker | 333200 | 15010 | 359 | 1 | 40/60/60/100 | 7.42% | PASS |
| 2048 | Blue World | picker | 362000 | 14990 | 359 | 1 | 40/50/60/110 | 7.24% | PASS |
| 2048 | First Light | Files | 386500 | 15000 | 360 | 0 | 40/50/60/110 | 5.93% | PASS |

5,040 decoded, 5,007 published and 5,007 successful distinct picture submissions, 33 counted drops. No unmatched views, observed failed submissions or repeated publication numbers in these runs. The 01A duration gate of 15,000 ± 42 ms passed throughout. The three consecutive First Light picker trials at 2 GiB passed the drop limit, though the earlier five-drop run failed. At 512 MiB two of three failed. The 512 MiB replay used the resized client. Files remained open behind Scene for the 2 GiB picker trials and was closed before the 512 MiB picker trials. These results do not isolate the effect of RAM or attribute stalls to a particular stage. The ledger includes view-to-Display intervals. Decode-only and input latency were not independently timed.

| Native screenshots | 512 MiB | 2 GiB |
|---|---|---|
| First Light | [Start](sunscene-01b-native/start-512-1.png) · [Middle](sunscene-01b-native/middle-512-1.png) · [EOF](sunscene-01b-native/end-512-1.png) | [Start](sunscene-01b-native/start-2048-1.png) · [Middle](sunscene-01b-native/middle-2048-1.png) · [EOF](sunscene-01b-native/end-2048-1.png) |
| Blue World | [Files](sunscene-01b-native/files-512.png) · [Playing](sunscene-01b-native/blue-mid-512.png) · [EOF](sunscene-01b-native/blue-end-512.png) | [Files](sunscene-01b-native/files-2048.png) · [Playing](sunscene-01b-native/blue-mid-2048.png) · [EOF](sunscene-01b-native/blue-end-2048.png) |
| Interaction | [Pause](sunscene-01b-native/paused-512.png) · [Resize](sunscene-01b-native/resize-512.png) · [Error](sunscene-01b-native/reject-512.png) | [Pause](sunscene-01b-native/paused-2048.png) · [Resize](sunscene-01b-native/resize-2048.png) · [Error](sunscene-01b-native/reject-2048.png) |

### Interaction and settlement

- **PASS** for play, pause, resume, stop, replay from stop and EOF, source replacement and recovery after a 1,024-byte truncated AVI. Seeking stayed disabled. At 512 MiB pause held decoded count 26 and PTS 1,000 ms for 8.84 s. At 2 GiB it held 29 and 1,125 ms for 10.24 s. The next picture arrived 50 and 30 ms after resume respectively. Settled paused updates averaged 4.84 and 5.09/s. These are app updates, not direct IPC poll counts.
- **PASS** for desktop interaction and drag resize. Both clients changed from 800×520 to 800×400 during play. Pixel bounds measured 789×443 then 576×324 with 112 px side bars after resize, consistent with integer 16:9 fit. The F shortcut produced no visible maximize at 2 GiB. Keyboard maximize remains unqualified. The desktop accepted launches, dialog input, resizing and close actions. No independent input-latency target was measured.
- **PASS** for the measured lifecycle. Twenty short Play → Stop cycles per size after an initial stop, each presenting 8–13 pictures at 2 GiB or 12–13 at 512 MiB. Every stop returned to three FDs and one 20-byte path allocation with 262,144 bytes backed and zero reported allocation failures. Subsequent playback succeeded. Native frame leases were not counted directly.
- Scene averaged 5.92–8.88% of machine capacity across individual 512 MiB runs and 5.93–7.42% at 2 GiB. Settled pause averaged 0.73% and 0.17%. Peak sampled private memory was 1,609,728 bytes and one thread at both sizes. Minimum sampled free physical memory during uninterrupted playback was 5,664,768 and 1,602,318,336 bytes respectively. Telemetry samples are irregular and include surrounding activity.
- Alt+F4 during playback and Ctrl+Q during pause detached the windows and all Scene PIDs exited normally and were reaped. Close and detach logged in the same guest clock tick. Reap records lack separate timestamps. Before launch and after closing Files and Scene, kernel counters matched at 42 tasks, 121 FDs and 3,694,592 shared bytes. Total used memory increased by 1,634,304 and 7,372,800 bytes respectively, with temporary clip copies still present. No claim of identical whole-system memory or testing under the separate AUDIO-MEM-01 workload.
- **PASS** for both clean shutdowns. VFS reported zero descriptions and refs, confirmed settlement before ACPI S5, and the manager reported stopped. The disposable VM remains stopped.

**Next work.** Investigate picker access to the mounted Home and interval outliers before native approval. Keep the 2 MiB decision separate. No distribution image delta, new codecs, synchronization, seeking implementation or Ogg repair in this qualification.

## Reproduction

Run from the root with a fresh ignored sample directory. The opt-in media test loads fixture bytes outside allocation tracking. The timed Scene test uses a streaming file.

```bash
export SUNSCENE_SAMPLES="$PWD/target/sunscene-01b"
mkdir -p "$SUNSCENE_SAMPLES"
for title in 'First Light' 'Blue World'; do
  ffmpeg -nostdin -n -i "assets/video/$title.mp4" -map 0:v:0 -an -sn -dn \
    -map_metadata -1 -vf 'fps=24,scale=320:180:out_range=full,setsar=1,format=yuvj420p' \
    -frames:v 360 -c:v mjpeg -threads:v 1 -q:v 4 -vtag MJPG -f avi "$SUNSCENE_SAMPLES/$title.avi"
  ffprobe -v error -count_frames -show_streams -show_format "$SUNSCENE_SAMPLES/$title.avi"
  sha256sum "$SUNSCENE_SAMPLES/$title.avi"
done
host=x86_64-unknown-linux-gnu
cargo test --locked --offline --target "$host" -p sunlight-libc --lib sun_open::tests
cargo test --locked --offline --target "$host" -p sunlight-scene -p sunlight-media --tests --no-fail-fast -- --include-ignored --nocapture
cargo build --locked --offline --target "$host" -p sunlight-scene
RUSTFLAGS='-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone' \
  cargo build --locked --offline --target x86_64-unknown-none -p sunlight-scene
bash tools/build_native_std.sh check --offline --locked -p sunlight-files -p sunlight-dialogd \
  --features native-svg --bin sunlight-files --bin sunlight-dialogd
```
