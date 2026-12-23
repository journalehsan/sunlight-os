# SUNLIGHT-AUDIO-PERF-01 — Low-power idle audio

**Partial qualification, 2026-12-24.** Idle cost fell substantially. The 0.2%
goal did not hold across the matrix. Playback CPU, first capture, real devices
and exact output continuity remain open. [Measurements](sunlight-audio-perf-01-results.json).

## Attribution and change

[SERVICE-MANAGER-01](sunlight-service-manager-01.md) measured 14.409% live
and 14.850% disk **without an audio controller**. A separate one-vCPU live
repeat averaged 14.54%. The same symptom with and without hardware does not
imply the same cause.

* No device: in one five-second diagnostic interval (57540–62540 guest ms),
  356 loop entries, 350 playback receive expirations, six messages, 14 full
  retries and **zero** DMA polls, mixes, silence writes or capture polls.
  [Device queries](../../kernel/src/arch/x86_64/syscall.rs#L16610) cache
  successful grants only. Each miss walks eight buses × 32 slots, up to
  eight functions per slot. The old 250 ms retry ran ES1371, HDA and then
  HDA again inside open. Changing only idle wait and HDA idling while keeping
  those retries cost 17.571% without hardware (tnone). This isolated the
  repeated discovery cost; lowering the wake rate alone did not solve it.
* HDA: 62230–67230 ms saw 504 iterations, 498 timeouts, 756 polls, 252
  completed periods, 252 silence fills and no mixes or microphone reads.
  These counts include extra polls after successful refills. No format
  conversion or resampling runs in the idle service: PCM is native 48 kHz
  S16 stereo; decode/conversion is upstream. No IRQ wait is exposed by these
  drivers. Hardware IRQ frequency and client conversion CPU were not measured.
* [audiod](../../services/sunlight-audiod/src/main.rs) skips the redundant
  negative HDA lookup and doubles background retry spacing from 250 ms to
  120 s. Tone, PCM, system sound and capture open can bring discovery forward
  after the original 250 ms minimum. A passive status reader may see late
  hardware only on the next retry. A scan may still exceed an IPC deadline.
  Initialization failures with a known controller retain the old retry policy.
* Idle absolute receive parks on playback IPC. Its 40 ms bound reserves half
  the 80 ms request budget for the distinct capability-protected capture
  endpoint. No wait-any primitive is assumed. Active streams and capture
  owners keep the 8 ms engine wait, including microphone lease expiry. This
  is bounded polling for capture, not a zero-wakeup implementation.
* HDA retains its initialization gate and DMA allocation. A successful
  audio submission resets a conservative one-ring drain counter. Only
  observed completed periods retire it. With no queued work, stop output
  RUN and skip further ring work; restart before accepting input. STOP still
  obtains the pre-flush cursor and resets ownership. Capture runs independently.
  ES1371 retains its existing polling and output behavior; stopping DAC2
  during ADC use requires separate qualification. No kernel, scheduler,
  global clock, endpoint authority or service-manager changes.

## Matched release measurements

Q35 BIOS, KVM host CPU, VirtIO VGA 1280×800, no NIC or audio device, ordinary
Alpha. Each row uses three consecutive 10 s windows starting 30 s after
Vortex ready, one boot per side. Disk is a disposable host-assembled GPT/FAT
VirtIO snapshot of its matching ISO, not a persistent-root test. No developer
VM. Values are means; JSON keys concatenate medium, vCPUs and MiB.
Host QEMU is whole-process user + system ticks divided by host monotonic
time. Guest is the closed audiod cpu_runtime_ns delta divided by elapsed
host ns × 100; neither divides by vCPU count. The SM01-style sampler pauses
QEMU outside each window, translates the scheduler vector from matching
symbols and reads task name, pid, runtime and IPC generations in shared RAM.
Open slices, concurrent guests (up to three matrix workers plus other probes),
host contention and occasional discovery bursts limit precision. The paired
matrix is not a repeat of the historical host load.

| Source | CPUs | MiB | Guest before → after % | Host before → after % |
|---|---:|---:|---:|---:|
| Live | 1 | 512 | 21.661 → 0.180 | 24.233 → 7.400 |
| Live | 1 | 2048 | 20.226 → 0.187 | 24.533 → 7.533 |
| Live | 4 | 512 | 25.658 → 1.125 | 44.833 → 18.767 |
| Live | 4 | 2048 | 22.932 → 1.141 | 35.300 → 17.200 |
| Disk | 1 | 512 | 24.006 → 0.352 | 29.000 → 6.567 |
| Disk | 1 | 2048 | 24.522 → 0.559 | 28.933 → 6.600 |
| Disk | 4 | 512 | 22.580 → 0.929 | 34.766 → 17.533 |
| Disk | 4 | 2048 | 21.584 → 0.856 | 35.733 → 19.100 |

No active streams does not mean no status traffic. These are absolute
process costs; no disabled-service subtraction. Only two row means met
0.2%. State tests below use separate one-vCPU 2048 MiB live HDA guests,
not every matrix cell.

## Playback and recording

Three rounds per state, guest % before → after: HDA initialized 13.118 →
0.280, post-tone 17.608 → 0.209 (hb/ha); Mina active 28.197 → 31.296,
paused 2.206 → 0.131, open after EOF 3.988 → 0.162, after reaping Mina
4.605 → 0.159 (minab/minaa). All three paused windows met 0.5%. Idle
returned near its initialized level. Active samples are only one second;
the increase needs investigation. The desktop and other status readers
remain resident. Pause used Space, five seconds without progress, resume,
renewed playback counters, EOF, Ctrl+Q and reap. One app PCM owner and one
capture owner remain the supported model. Concurrent independent producers
and physical release/rebind were not qualified.

The existing test_media_apps harness launched WAV, MP3 and OGG through
Mina. Baseline mb reached two EOFs and an OGG media error; ma reached
three EOFs. Repeated WAV runs exercised three more pause/resume cycles.
No Sunlight Scene executable was found in this checkout: the
[design](sunlight-media-audit.md#sunlight-scene) and prior
[video timing probes](sunlight-media-04b.md) do not qualify a Scene A/V
player. Preserve the [02B](sunlight-media-02b.md) and
[03B](sunlight-media-03b.md) limits.

QEMU WAV capture uses actual bytes after the validated 44-byte PCM header
(the length fields were zero). Regions use 10 ms left-channel peak ≥40,
splitting after 150 ms quiet. Stopping HDA removes idle time from the file,
so regions can join across tracks. Three tones had peak 21298 on both sides;
quiet blocks in the combined after span include restarts. No sample-perfect
continuity or physical first sound claim. In separate latb2/lata2 boots,
time from observing the serial tone marker to newly readable PCM above
100 was 75.47/83.35/56.26 ms before and 37.23/64.77/62.43 ms after.
Serial polling (25 ms), file buffering and residual samples limit this proxy.
Steady 250–800 ms peaks: muted zero, volume 25 at 8191, restored 65 at
21297–21298. Two muted starts showed early nonzero bytes after restart;
transient mute correctness remains open. TCG emitted a completed tone with
nonzero output; a subsequent command missed its marker. No TCG CPU claim.

WAV sinks reject ADC; their record windows are failed attempts. With
temporary Pulse null sinks and a synthetic 733 Hz monitor, both basemic2
and aftermic2 failed the first diagnostic and succeeded on the next two.
Successful after runs each captured 144384 stereo frames at peak 2896,
141 completions and zero reported drops. No physical mic claim. The first
failure and an earlier missed command are retained. The capture windows
include failed attempts; use the serial outcomes, not CPU alone.

## Long idle

The trial HDA guest (same output policy, before missing-device backoff)
ran idle for 901.000 s: guest 0.40445%, whole QEMU 6.80688%.
Status calls continued, with zero output polls or mixes before the tone.
The next 440 Hz tone completed, with 47 mixed periods, 49 DMA completions,
zero reported underruns and nonzero host PCM. The separate final release
smoke completed three tones. The soak missed the 0.2% goal.

## Reproduction and activation

Local evidence is in target/ap01/ (sample.py, matrix.py, results.py,
per-guest serial, logs, snapshots and WAVs). Rebuild audiod explicitly with
the service flags from tools/build.sh before tools/build.sh --release
target/ap01/NAME. Set SUNLIGHT_AUDIO_PERF=1 at service build time for
five-second cumulative counters. Earlier diagnostic builds counted empty
as no observed completion outside capture; final diagnostics also exclude
message, mixing, refill and probe work. Timeouts are receive misses, not
hardware IRQ counts. The ordinary matrix uses base/after, diagnostic
attribution uses diag/trial. The final formatting and diagnostic accounting
revision was rebuilt separately. Hosted library tests: 142 passed across
audio, audiod, media, Mina and Recorder.

Keep audiod resident. Stream-driven HDA activation is viable. Process
activation requires atomic publication of both names with their existing
rights, bounded lookup/first-call handling, coalesced startup and status
semantics that avoid desktop polling starting the service. Shutdown requires
quiescing requests, draining DMA, closing capture leases, settling SHM and
replies, persisting settings and revoking stale endpoints. Recovery must
prove controller stop/reset, grant and DMA reclamation, authenticated new
ownership and client reconnection after failure before enabling idle exit.
