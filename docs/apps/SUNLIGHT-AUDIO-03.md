# SUNLIGHT-AUDIO-03 — Native mixer and desktop integration

**PARTIAL**. [Validation ledger](SUNLIGHT-AUDIO-03-results.json) ·
[Historical AUDIO-02 record](SUNLIGHT-AUDIO-02.md) ·
[AV sync proposal](SUNMEDIA-AVSYNC-01.md) ·
[Pulse follow-up](HELIOS-PULSE-02.md)

## Audit and implementation

Both desktop clients already linked AudioClient. Vortex had a master slider,
mute icon, media visibility control and Sound deep link. Control Panel had
a Sound page in its searchable rail, an output test, a microphone monitor
and five semantic previews. The missing parts were shared per-stream
presentation and invalidation on session or service changes.

- Use the existing top-panel speaker. Open the popup to show the current
  device and application list. It sizes to content and clips to whole rows
  with wheel scrolling and a visible range on short desktops. The speaker
  icon toggles mute. The footer opens Control Panel at Sound.
- Choose **Sound → Application mixer** or search for mixer or میکسر.
  M switches panes. Master controls stay visible. Use Up/Down to select a
  stream, Left/Right for five-point steps and Space for mute. Escape follows
  each surface's existing dismissal path. Each row has its own sequence.
- The Devices & sounds view uses the single backend. There is no output
  selector, per-event gain or synthetic system stream. System sounds share
  audiod's persistent enable and gain. Preview notification, success,
  warning, error and critical sounds. The test tone uses the existing
  exclusive backend operation. HDA has no exposed input gain or mute.
  ES1371 controls require an active monitor. Switching to the mixer drops
  capture. No new settings store or permission grant was added.
- Both clients compile [the same view](../../services/audio_mixer.rs).
  It uses toolkit sliders, buttons, theme colors and shared first-party
  icon bytes. Only verified embedded image names select identities.
  Unknown images get generic audio artwork. The Pulse gateway is labeled
  as itself. The row layout mirrors in Persian from LC_MESSAGES/LANG.
  Some inherited chrome, device names, previews and errors remain English.

## Native control API

AudioClient snapshot, set_volume and set_mute retain global master semantics.
See [AUDIO-02](SUNLIGHT-AUDIO-02.md#lifecycle-and-control) for the packet
layout. The zero-word MIX_REVISION remains unchanged. The new one-word
selector 1 returns revision, service generation, Account session ID and
epoch for an active authenticated controller. Other callers receive a
request error. The revision is global, so unrelated activity can invalidate
a view. No new kernel authority, endpoint, render allocation or queue.

On attach or stamp change enumerate at most eight MIX_NEXT handles. Read
MIX_INFO pages 0 and 2, then require an unchanged stamp. Clear on error
and retry at the next visible refresh. Every write goes through MIX_CONTROL
with both lease words and the original service authorization. No mutation
is retried on a replacement row. The thumb tracks locally during capture,
coalescing motion at 50 ms intervals and confirming on release. The service
owns the actual gain and mute. The master hardware tail still applies.

The revision is sampled on existing ticks, without push notifications.
Vortex requests 250 ms while open and retains its prior 2 s tray status
refresh when closed. Sound checks after 750 ms on 400 ms ticks with error
backoff. No stream polling in other panes, retained subscriptions or mixer
threads. A changed eight-row view costs two stamps, eight enumerations and
sixteen info calls, excluding name lookup and master state. These are code
bounds, not measured latencies. Short streams can disappear between samples.

## Defect investigation

**Hosted media — PASS.** Commit 3dba64dec introduced album tagging.
The WAV now has a real title. Exercise filename fallback with an untagged
PCM frame and separately assert title precedence on the bundled WAV.
The former audio-only map removed both MP3 APIC frames. Include the existing
JPEGs as attached pictures. Remuxing the Ogg changed the final granule from
9,345,828 to 9,346,368. Restore the original trimmed stream from the parent
of that commit, then write comments through TagLib 2's C API on a copy
(Python 3.10+ and libtag_c.so for the tagging tool). The original frame count,
cover byte comparisons, image dimensions and filename assertions all pass.
The concatenated encoded audio SHA-256 values before and after match.

| File | Encoded audio SHA-256 |
| --- | --- |
| Leave a Little Sunlight On | 67e63425fe7c65872252c6e0b7a56630adb0d1045997251a50f16fe746b985a8 |
| The Dawn We Made | a8e70e0a44f98ea74307485c87992a5bed82a48b181658d78c2a2b803a25f538 |
| Catch the Sunlight | ec356e2733e54394ed228b5ea58c3a0af0d25a95d724301c747e7992b7e536a2 |

Use `ffmpeg -v error -i FILE -map 0:a -c copy -f hash -` on each revision.
Existing installed Home files are independent of these source fixtures.

**Scene and Rapid Rabbit — BLOCKED.** Both use VideoSessionLink with
silent MJPEG and a video-only clock. The AVI parser detects an audio stream
flag but supplies no synchronized decoder. All three bundled AVIs have only
MJPEG. See video.log and SUNMEDIA-AVSYNC-01. No browser admission change.

**Microphone.** Generation 12 registered audiod.capture and the managed
VM supplies intel-hda and hda-micro with a null host audio backend. The
SSH PTY ran as uid 1000. Kernel spawn_service_capability deliberately
gives user audioctl no microphone capability. CaptureClient translates
a missing lookup into ServiceUnavailable before CAPTURE_OPEN. The IPC
capability filter protects this endpoint. Use Control Panel's explicit
Monitor input action or Voice Recorder for positive testing. No physical
signal can be inferred from this VM.

**Timing.** Earlier ambiguous submission timeouts and overflow churn are
covered by the existing offset fence and bounded SHM reuse. No increase to
queue depths or timeouts. Generation 12's 20 ms observed maximum versus
21.333 ms period used a 10 ms clock and excluded wakeup, composition and
backend costs. It cannot demonstrate a reliable 1.333 ms margin.

## Generation 13

Installed VM e78f8867-b817-4d80-9a27-5eea8108590a, installation
8be80a3d-5873-43d0-b1bd-2aee5cf96488. Generation 12 was stopped with
dev-home-previous-g11 available. The managed deploy verified the old ESP
and made dev-home-previous-g12 before writing. No reinstall, disk clone,
daily VM or Home reseed. The initial warm build was discarded by the input
guard. Version 0.3.12438-alpha.3, dirty 692508d82bebb3f66e7fa484a067c336ff0ea360,
alpha-ssh, build 9df7e9ba2e4571155369f7c494e89deaf7cc5ac9ae067770603531b50b8f303b.
Expected, installed and running hashes matched. Managed verification reached
the user PTY before and after graphical login. See the ledger for both hashes.

### Reproduce

Use the repository root and check identity before any deployment. To inspect
the installed generation skip build and deploy. New builds create new identities.

```sh
export SUNLIGHT_VM_DIR="$PWD/vm-helios-pulse-01" SUNLIGHT_DEV_SESSION_AUDIO=1
tools/vm/dev.sh status
tools/vm/dev.sh version
tools/vm/dev.sh build
tools/vm/dev.sh deploy
tools/vm/dev.sh start --headless
tools/vm/dev.sh verify
tools/vm/dev.sh version
tools/vm/dev.sh ssh
```

Select Guest on the scene head, authenticate as the test user and use
the speaker footer. Use Super+R in that desktop for `audioctl stress 8 6000`.
Use the independent SSH PTY for `audioctl streams`, `audioctl volume 43`,
`audioctl capture`, `melody-mina --session-test`, `audioctl exercise 48000 2 1 100`,
`memoryctl accounting --tasks` and the existing Pulse17.sunapp paplay with
/home/user/Downloads/fixture.wav. Only the matching desktop Account session
may adjust its streams. Use tools/voice_recorder_qmp.py with the isolated
dev/qmp.sock and `shot ABSOLUTE_PATH scene`. Exit the PTY, then use managed
stop. Recovery requires the stopped VM and matching previous receipt.

### Native evidence

| Scenario | Result |
| --- | --- |
| [Devices](SUNLIGHT-AUDIO-03/devices.png) and [monitor](SUNLIGHT-AUDIO-03/capture.png) | Authorized HDA discovery and monitor start succeeded. Stopped through the same button. The kernel logged denied audioctl lookup with mask 0x40000. SSH capture returned ServiceUnavailable as expected. |
| [Panel](SUNLIGHT-AUDIO-03/eight.png) and [Vortex](SUNLIGHT-AUDIO-03/max.png) | Eight same-name producers with distinct IDs 60/4–11. All eight visible in the popup. Panel scroll needed at this window size. |
| [Both surfaces](SUNLIGHT-AUDIO-03/mute.png) and [panel readback](SUNLIGHT-AUDIO-03/panel-active2.png) | Speaker keyboard adjustments took master 65 to 55. SSH set 43. Both showed 43 and row 4 at 85 muted with the other seven at 100. SSH could neither list these streams nor change 60/4. |
| Melody probe | First resume failed at open snapshot with AudioOutput detail 1 during overlapping Test Sound activity. Timing overlap does not establish cause. Two retries advanced after pause and seek from 3,000 to 3,362 and 3,391 ms respectively, then stopped at zero. |
| Pulse regression | Existing 17.0 client exited 0 with ftruncate, lock and SO_PASSCRED warnings. 96,000 accepted and consumed, 2,510 ms elapsed, first consumption 360 ms, 120 ms tail. Slower than generation 12. No protocol expansion. |

### Timing and resources

- **FAIL** under desktop load. Eight children exited 0, each submitting and
  consuming 6,144,000 frames. Elapsed 126,810–126,900 ms at 48 kHz and
  137,390–137,610 ms at 44.1 kHz. Five reported zero stream underruns,
  three reported one each. Audiod logged starvation at 346,070 ms with
  34,178 queued frames and a 260 ms maximum poll gap. Across 6,618 renders
  through this run, two exceeded budget and the maximum was 40 ms. Recent
  p50/p95 were below resolution. Sparse diagnostic checks covered 6,533
  periods with zero mismatches. CLI revision requests sampled 0, 20 and
  30 ms, including initial lookup. The 10 ms clock cannot resolve shorter
  intervals. TCG, input, QMP captures and desktop activity overlap.
- **PASS** for 100 separate one-page SSH stream cycles in 6,670 ms. The
  final cycle consumed 1,024 frames. Empty-queue device starvation was
  logged during these short cycles. Do not equate it with sustained mixing.
- [Top samples](SUNLIGHT-AUDIO-03/top.txt) during popup cycling with no
  playback show 0.1–0.2% audiod at 15:07:41–58. Memory accounting reports
  1,384 KiB mapped for audiod, 32,840 KiB for the shared Vortex address
  space and 22,556 KiB for Control Panel. Do not sum worker aliases.
- Local release text versus loose prebuild binaries changed by +336 bytes
  for audiod, +25,440 Control Panel, +13,808 Vortex and −16 Melody.
  Audioctl text was 61,842 bytes versus 61,858 in AUDIO-02. Audiod BSS
  stayed 524,416 bytes. These include checkout changes since generation 12.
  No ISO comparison. Installed deployment uses ELF and resource staging.

### Hosted reproduction

```sh
cargo test --target x86_64-unknown-linux-gnu -p sunlight-audiod -p sunlight-audio -p melody-mina -p sunlight-media -p sunlight-ipc --lib --no-fail-fast
cargo test --target x86_64-unknown-linux-gnu -p sunlight-control-panel -p sunlight-vortex-shell --features native-svg --no-fail-fast
```

Final counts were 33/33 audiod, 36/36 audio, 27/27 Melody, 38/38 media,
203/203 IPC, 27/27 Control Panel and 75/76 Vortex. The failed sidebar
telemetry_missing_before_first_sample_is_unavailable assertion was outside
the mixer. Both copies of the shared view passed theme rendering, mirrored
geometry, eight-row scrolling, unknown identity and stale drag checks.

### Popup stress and native Melody failure

[Framebuffer samples](SUNLIGHT-AUDIO-03/cycles.txt) record 281 observations
at 1280×800. Use the existing QMP helper to toggle the top speaker using
mouse_button 1 and 0, capture scene after release and compare the panel's
output label area. ImageMagick `-crop 180x30+625+144 +repage -format '%# %[fx:mean]'`
produces the recorded signatures. At this position the obscured Control
Panel header area has mean 0.134601 and open popup exceeds 0.17. Count
one cycle only after seeing an open sample followed by a closed sample.
There were 100 pairs, excluding repeated frames. Earlier clicks without
pixel evidence are omitted. [Settled view](SUNLIGHT-AUDIO-03/settled.png).

| Guest tick | Tasks | Descriptors | Private bytes | Shared bytes | Heap bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| 13559 | 47 | 138 | 130330624 | 6385664 | 5365584 |
| 33076 | 56 | 165 | 131112960 | 6418432 | 5794056 |
| 36900 | 47 | 138 | 130338816 | 6385664 | 5490088 |
| 61398 | 47 | 138 | 130338816 | 6389760 | 5518808 |

Counts recovered. Private memory rose 8 KiB and shared memory 4 KiB
across the combined workload. No isolated heap or kernel handle proof.
[Top](SUNLIGHT-AUDIO-03/vortex.txt) showed Vortex main PID 46 at
0.5–1.3% closed (15:16:21–27), 21.6% during opening (32–33) and
0.6–2.4% with an empty popup (34–43). Worker 48 measured 0.9–2.3%
closed and 1.4–2.0% open in the latter window. TCG, Top refresh and host
compilation perturb these readings. The Control Panel row measured
0.9% at 15:07:24 while cycling. No causal overhead estimate.

[Melody timeout](SUNLIGHT-AUDIO-03/melody2.png) occurred while playing
Catch the Sunlight from installed Home with the speaker popup opening.
The last progress line showed 192,512 submitted, 185,314 consumed and
zero stream underruns. The implicit sender could not distinguish a lost
reply from lost work and stopped at 0:04. The graphical process exited
normally and was reaped. This failure is retained independently of retests.

## Media transport follow-up

The shared sink now opens a 48 kHz stereo explicit lease lazily at the first
startup submission. It supplies the accepted source-frame offset on each
submit_at. Keep the existing five-period startup, eight-period pacing target
and 64 KiB FIFO. Wait 4 ms between credit checks above the target. Retry
an initial read-only snapshot once on timeout. No speculative retry of an
open or a gain/mute change. No session delegation.

Pause retains the lease, resampler phase and incomplete packet. Resume
continues the same queue. Seeking clears decoded and queued samples,
resets the offset and retains the stream's gain and mute. MIX_CONTROL
operation 8 (FLUSH_PAUSED, value 0) is restricted to the explicit owner.
It resets queue and progress like FLUSH and leaves the stream paused.
STOP with two words takes service and sequence and returns the final
stream status atomically with release. Zero-word implicit STOP and
RELEASE_PCM remain compatible. The sink attempts keyed cleanup on drop.
Already mixed DMA audio still has a tail. Stale handles remain invalid.

The new paused-seek unit test covers controller denial, old-offset rejection,
retained mixer state, resume and cleanup. The revised service passes 34/34
hosted tests. Control Panel remains 27/27 and Vortex 75/76 with the same
sidebar failure. Vortex also handles raw Escape in addition to the prior
character event.

## Generation 14 — PARTIAL

Same isolated installation and dirty source revision as generation 13.
The first rebuild was interrupted (143). After managed shutdown and rebuild,
deployment created dev-home-previous-g13. Build
`b632796cc6929e2ef3aa96abd71412912f4ac6b04d04d77266b1fb41719471d5`
matched expected, installed and running identities including both payload
digests. SSH verification passed before and after desktop login. Managed
shutdown reached ACPI S5. Status confirmed stopped, generation 14, with
g11, g12 and g13 checkpoints present. The daily VM was excluded.

### Native retest

- **PASS** for the session probe. Playing at 408 ms, paused at 460 ms,
  sought while paused to 3,000 ms, resumed to 3,384 ms and stopped at zero.
  See [serial evidence](SUNLIGHT-AUDIO-03/serial14-excerpt.txt) and
  [earlier run](SUNLIGHT-AUDIO-03/serial13-excerpt.txt).
- **PASS** for graphical attribution and control. Launch Melody Myna in Run,
  tab to the collection and select The Light We Leave. Play Catch the
  Sunlight. [Vortex](SUNLIGHT-AUDIO-03/playing14.png) showed Melody Myna
  stream 2. Down, Left twice and Space produced [90% muted](SUNLIGHT-AUDIO-03/muted14.png).
  [Escape dismissed the popup](SUNLIGHT-AUDIO-03/esc14.png). Playback
  reached 33,838 ms with zero stream underruns at that sample.
- Restarting playback and changing tracks produced new IDs. The Dawn We
  Made [paused](SUNLIGHT-AUDIO-03/paused-real.png) and
  [resumed](SUNLIGHT-AUDIO-03/resumed14.png) on stream 5 with the changed
  95% gain visible in [Control Panel](SUNLIGHT-AUDIO-03/panel-melody.png).
  [Master mute](SUNLIGHT-AUDIO-03/panel-mute.png) changed the tray icon
  and SSH status to muted at 65%. Use `audioctl unmute` to restore.
  [Pointer drag](SUNLIGHT-AUDIO-03/drag14b.png) changed the stream gain.
- **FAIL** for sustained MP3 delivery under TCG. The timing log reached
  185,020 ms including a pause, with playback position 109,950 ms.
  A device starvation sample at guest time 341,110 ms showed 2,542 cumulative
  underruns and an empty queue. Melody reported 205 stream underruns during
  overlap with two diagnostic producers. Device counters are service-wide.
  Short mixer renders alone cannot rule out decoder or scheduling stalls.
  No full-track or uninterrupted playback claim.
- **PASS** for orderly exit. Alt+F4 [removed Melody](SUNLIGHT-AUDIO-03/cleanup14.png)
  while the device continued playing. Both SSH producers from
  `audioctl stress 2 1800` consumed 1,843,200 frames each with zero stream
  underruns. Melody PID 59 and Control Panel PID 61 exited 0 and were reaped,
  releasing 477 and 5,084 user frames and 10 and 19 page tables respectively.
- **PASS** for two short desktop runs of `audioctl stress 8 420` and
  `audioctl stress 8 680`. Each child drained 430,080 then 696,320 frames
  in its respective run, with zero stream underruns. Page Down reached
  [the last of eight rows](SUNLIGHT-AUDIO-03/bottom-eight14.png), IDs 17–24.
  Cumulative render count 11,213, total 700 ms, maximum 10 ms, zero late.
  Diagnostic checks found zero mismatches in 2,442 periods. Revision requests
  sampled 0–10 ms. These short runs do not repeat generation 13's failure
  workload or generation 12's sustained qualification.
- **PASS** for authentic PulseAudio 17 paplay. Exit 0, 96,000 accepted
  and consumed, first consumption 90 ms, elapsed 2,090 ms and tail 150 ms.
  See [SSH commands](SUNLIGHT-AUDIO-03/ssh14-excerpt.txt). Existing compatibility warnings remain. No additional Helios integration.

After closure audiod mapped 1,384 KiB and Vortex mapped 32,840 KiB.
Compared with the same loose prebuild files, release text grew 400 bytes
for audiod, 8,192 for Melody, 25,440 for Control Panel and 13,936 for Vortex.
These are whole binary section differences. No live ISO was built.

### Remaining qualification

| Gate | Status | Scope |
| --- | --- | --- |
| Native HIG and interaction | PARTIAL | Dark English at 1280×800, keyboard, mouse, empty and full lists. Hosted mirrored layout and theme checks passed. |
| Light theme, Persian RTL, narrow desktop, scaling and long labels on guest | NOT_RUN | Translation coverage remains incomplete. |
| Lifecycle and isolation | PARTIAL | Normal exits, popup cycles and cross-session denial observed. No hot restart, forced exit, session revocation or repeated navigation soak. |
| System sounds | NOT_RUN | Existing controls retained. Persistence and previews need native replay. |
| Capture | PARTIAL | Authorized monitor and denied CLI established. Physical signal and ES1371 controls untested. |
| Latency and recovery | PARTIAL | No isolated end-to-end gesture latency, traffic trace or long-run heap bound. |
| Real-time playback | FAIL | Generation 13 desktop stress and generation 14 MP3 starvation remain open. |
| Three native media applications | BLOCKED | Shared audio/video work required. Diagnostic producers cannot qualify it. |

AUDIO-02 remains **PARTIAL**. The three hosted assertions now pass. Its
historical measurements remain unchanged. Repeat the longer desktop stress,
profile decoder production gaps against backend servicing, and complete
native lifecycle and visual checks before HELIOS-PULSE-02.
