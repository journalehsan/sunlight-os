# SUNLIGHT-AUDIO-02 · Native playback

**PARTIAL** · Generation 12 passed sustained native mixing. The silent video paths block authentic multi-application acceptance. Capture qualification and three hosted regressions remain open. See [final evidence](#generation-12) and the [results ledger](SUNLIGHT-AUDIO-02-results.json).
## Pre-implementation audit

Dirty b9c89c4bd65b4c6388db3b05d25e714db0164f25 includes the in-progress
[01A](HELIOS-PULSE-01A.md) work. [01](HELIOS-PULSE-01.md) hosted protocol
coverage and 01A generation 9 paplay drains do not qualify real-time delivery,
capture, desktop applications or uninterrupted SSH. 01A remains PARTIAL.
target/helios-pulse-01a/{stress9.serial.log,version9.json,stopped9.json,images9.sha256}
and target/audio02/{before.json,size-before} establish the stopped isolated
baseline. Installed and expected match the previous running receipt. Loose
audiod and audioctl match, loose sunlight-pulse differs. Prior audiod mapped
916 KiB after stress, including shared pages. Idle CPU target was missed
in [PERF-01](../architecture/sunlight-audio-perf-01.md).

The service main loop owns one 64 KiB FIFO, pending-call authenticated
incarnation lease, descriptor tracker, exclusive tone, semantic sound queue
and software master. STOP resets the whole device. HDA polls LPIB over
12 x 1024 stereo S16LE frames at 48 kHz (21.333 ms period, 256 ms ring,
8 ms active receive timeout). ES1371 shares the period interface and
continuous polling. Cursor wraps and delayed producer scheduling limit precision.
Capture has separate registration, ownership and timeout. Leave it separate.
Melody Mina, Scene and Rappid Rabbit use media sessions (browser VideoSessionLink)
and sunlight-media/output.rs packetizes native pages with five-period startup.
Preserve sender-based status, partial cursor retirement, final short pages,
legacy STOP, explicit service/sequence leases and timeout-safe SHM recycling.
Reject lengths beyond a page before mapping. Never flush unrelated hardware.
Account SessionRef and address-space generation are kernel state, inherited
by workers. Extend only the existing audiod-only pending-call query for these
facts. No client names, PID assertions or gateway delegation are trusted.

## Playback implementation

The single audiod receive thread serializes mutations, reaps dead producer
incarnations and renders without locks or heap allocation. No dependency was
added. The kernel only extends the authenticated CALLER query with address
space generation, Account session ID and epoch, active flag and verified
embedded image name. Workers use the address-space owner for the image.
An empty name means unknown. The gateway remains the producer. No application
can supply another PID, icon, name or session. Future delegated attribution
requires trusted socket peer provenance.

Each producer task can own one stream. Two tasks per address space and
eight slots overall bound memory. Each FIFO reserves 65,536 bytes plus two
indices in a static BSS arena, 524,416 bytes total. Per-stream metadata
includes twelve DMA tags. The render accumulator takes 8 KiB, output 4 KiB
and the backend has its existing scratch. The engine copies one 1–4096 byte
aligned SHM submission at a time, acknowledges only whole writes and returns
overflow on insufficient space. Credit tracks software FIFO space. Buffered
frames include DMA. Reuse never exposes discarded bytes.

### Lifecycle and control

- OPEN_PCM (0xE040) takes rate, channel count and 16 for signed little
  endian PCM. ACQUIRE_PCM retains its zero-word native default. Both
  return the audiod generation and a non-wrapping sequence.
- First successful SUBMIT_PCM starts Ready or Drained. One-word legacy
  submission creates an implicit 48 kHz stereo stream. Explicit producers
  append both handle words. V1 status retains the caller badge and source
  counters. DMA tags remember starting phase, output length and consumed
  input. Partial progress uses the hardware cursor and completed descriptors
  retire once. Failed backend writes leave queues and phases unchanged.
- Running can pause and resume. Paused queues accept data without advancing.
  Drain rejects further submissions until the completion fence reaches the
  submitted count. Flush discards pending accounting and returns to Ready.
  STOP destroys the caller's implicit stream. RELEASE_PCM requires both
  explicit words plus authenticated owner. Exit clears the slot on the next
  pump. Already mixed periods cannot be retracted. Controls, pause and stop
  have a hardware tail. Descriptor tags never transfer to a replacement.
- MIX_NEXT (0xE041) takes the last sequence, starting at zero. Empty reply
  ends enumeration. Otherwise it returns the handle, PID and application
  instance generation. MIX_INFO takes the handle and page. Page 0 gives
  rate, channels, packed gain/mute/state (bits 0, 8, 16 respectively) and
  queued bytes. State codes 0–4 are Ready, Running, Paused, Draining and
  Drained. Page 1 gives v1 progress, page 2 gives the 24-byte verified name
  and producer incarnation, page 3 gives session ID, epoch and FIFO capacity.
- MIX_CONTROL takes the handle, operation and value. Operations 1–6 select
  gain, mute, pause, resume, drain and flush. Transport operations take zero
  and require the owning explicit producer. Only the owner or an active
  matching-session embedded mixer (audioctl, Control Panel or Vortex Shell)
  can inspect or adjust gain and mute. Unbound producers have self access.
  Existing global master and semantic sound policy and separate microphone
  endpoint are unchanged. This does not isolate global master settings.
- MIX_REVISION is a coalesced change counter. Compare and resnapshot on
  change, disappearance or restart. No retained subscriber resources.
  audioctl watch samples at 4 Hz. Short-lived changes may collapse, and
  the global counter can reveal activity. Push delivery, lock policy for
  existing producers and per-session event filtering remain open.
  MIX_TIMING returns count, total and maximum ns and render budget overruns.
  Selector 1 returns recent median and p95 (128 samples), controlled mixed
  periods and mismatches. No PCM or private checksums are exported.
  GET_DEVICE, GET_STATUS, SET_VOLUME and SET_MUTE remain authoritative.

### Arithmetic and scheduling

Stereo passes left then right. Mono duplicates to both lanes. Neither
backend requires mono output or 44.1 kHz output. Native rate bypasses
conversion. For 44.1 kHz, advance phase by 44100 per output and consume
one source frame per 48000 crossed. Linear interpolation runs from previous
to current with first-frame extension and one source frame causal delay.
It preserves fractional phase and history across pages, including mute.
There is no appended filter tail. This pull implementation avoids the
media crate's reverse dependency and its push decoder interface. A future
band-limited converter should precede any downsampling support.

Sum S16 times integer gain (0–100) in i32, multiply by effective master
(0–100) in i64, divide by 10000 toward zero, clamp to S16. Mute contributes
zero. System sounds retain their separate master-aware saturating mix.
Backend gain is unity. Changes take effect at period boundaries without a
ramp. Short running inputs contribute silence for the missing tail. One
underrun is counted per starvation episode during renders. All-empty waits
are reflected separately in device statistics. Normal music rendering
defers at four pending periods or three with an incomplete input, leaving
headroom for another producer. This does not guarantee real-time service.

Hosted tests compare against independently indexed floating-point references
within one S16 unit, including 960,000 output frames per channel-layout run.
The native diagnostic checks both lanes every 61 frames against the
generated 440 Hz square wave using absolute source coordinates. It checks
only accepted periods with at least two explicit embedded audioctl producers
that opted in before submission using MIX_CONTROL operation 7
and no system sound. This checks mixer output before device conversion.
DMA progress is separate evidence. The managed VM uses a null audio sink.

## Reproduction

Use only the existing installation 8be80a3d-5873-43d0-b1bd-2aee5cf96488
on VM e78f8867-b817-4d80-9a27-5eea8108590a, SSH port 2229, TCG, two vCPUs
and 1024 MiB. Check the version and recovery receipt before replacing
any generation. The deploy tool verifies the old ESP and snapshots the
stopped QCOW2 before modifying it. Home and SSH state are independent.

```sh
export SUNLIGHT_VM_DIR="$PWD/vm-helios-pulse-01"
export SUNLIGHT_DEV_SESSION_AUDIO=1
./tools/vm/dev.sh status
./tools/vm/dev.sh version
./tools/vm/dev.sh build
./tools/vm/dev.sh deploy
./tools/vm/dev.sh start --headless
./tools/vm/dev.sh verify
./tools/vm/dev.sh version
./tools/vm/dev.sh ssh
```

Inside the authenticated PTY use the commands below. The stress utility
spawns ordinary audioctl processes alternating 48 kHz stereo and 44.1 kHz
mono, enumerates once after 200 ms and attempts controls only on its own
children. Check actual identities and counters as well as child exit codes.
For sustained qualification use at least 42,188 pages at 48 kHz and verify
the actual overlap. Use another session for resource measurement, keeping
in mind that a different Account session cannot control these streams.

```sh
audioctl status
audioctl streams
audioctl lease-test
audioctl pressure
melody-mina --session-test
audioctl exercise 48000 2 1 100
audioctl stress 2 120
audioctl stress 4 120
audioctl stress 8 120
memoryctl accounting --tasks
```

Use audioctl gain SERVICE ID PERCENT and audioctl stream-mute SERVICE ID 0
or 1, replacing both handle words from enumeration. Exit the shell and use
the same exported VM directory for managed stop. Use managed recover only
while stopped with the corresponding previous-snapshot receipt.

## Application prerequisites

Melody Mina's built-in session probe exercises the real controller and WAV.
[Scene 02A](../architecture/sunscene-02a.md) documents silent MJPEG fixtures.
Both Scene and Rappid Rabbit attach VideoSessionLink to the video controller.
[sunlight-media/src/video_session.rs](../../sunlight-media/src/video_session.rs)
implements silent video. The AVI parser detects an audio flag but this path
has no audio decoder or sink. The browser has no separate PCM producer.
Scenarios A and B therefore require prior audio-capable media integration
and qualified A/V content. Browser admission and origin policy remain
unchanged. No diagnostic is counted as a replacement application.

[Desktop integration proposal](SUNLIGHT-AUDIO-03.md)

## Qualification record

All paths below are under target/audio02 unless stated otherwise.
[Machine-readable ledger](SUNLIGHT-AUDIO-02-results.json).

### Generation 10

The first interim build was discarded by the managed input guard (warm.log).
build.log, predeploy.json, checkpoint.json, deploy.log, verify.log and
version.json document the accepted rebuild, previous generation 9 checkpoint,
verified installation and authenticated user PTY. images.sha256 contains
the exact embedded ELF identities. source.sha256 covers the changed playback
path. Rappid Rabbit was absent from the embedded release binaries.
The earlier top.log under target/helios-pulse-01a shows 900 KiB private
and 16 KiB shared in a playback sample. It cannot establish an idle baseline.

- ssh.log records HDA Ready at 65%, a 50 ms one-page lease diagnostic
  with duplicate acquisition and stale release rejected, followed by
  two independent audioctl processes. Each consumed 122,880 frames,
  taking 2,600 and 2,900 ms respectively, with zero stream underruns.
  Both read back gain 37 muted (293) and gain 100 unmuted. 116 accepted
  mixed periods had zero sampled mismatches.
- observer.log records denied enumeration and gain mutation from another
  SSH session, master mute during Playing, unmute, volume 45 then restoration
  to 65, and Melody's real controller while the original pair continued.
  Playback advanced from 342 to 362 ms, paused at 384 ms, sought to 3,000 ms,
  stopped and returned Ok. No natural EOF or controller resume proof.
  Capture open returned ServiceUnavailable. A 100-cycle 1,024-frame test
  completed in 10,750 ms. Six additional producers each drained 972,800
  frames with zero stream underruns. With two already running, requesting
  eight more returned two Overflow errors. Both rejected children exited
  1, the other six drained. A subsequent pair succeeded.
- A separate 4,000-page mono run was interrupted through its PTY.
  gen10.serial.log records PID 98 exit 130 and reaping. Revision changed
  from 680 to 681, enumeration became empty in that session and the
  other pair continued. An earlier cross-session kill attempt failed.
- top.log and cpu10.log show approximately 6.0–6.8% with two producers
  and 10.7–12.0% with four, as displayed by guest Top on two virtual CPUs.
  A 14.2% sample during scale-up is insufficient for a steady eight-stream
  estimate. Serial memoryctl reported 1,384 KiB mapped for audiod. Eight
  concurrent streams plus three SSH sessions and Top used 57 total tasks
  and 168 descriptors at tick 17348. After six children and their parent
  exited, tick 19548 had 50 tasks and 147 descriptors.
- The sustained pair failed around 230 seconds into playback. Both
  returned Transport, followed by SSH OS error 12 on all sessions and
  failed reauthentication. One-session counts recovered to 42 tasks and
  121 descriptors, matching tick 3047. Tick 28052 private system memory
  was 4 KiB higher. This is a failure even though descriptors recovered.
  Before failure 10,410 mixed periods had zero mismatches. Of 10,456
  renders one took 90 ms. Two starvation reports with queued input
  coincided with 50 and 90 ms poll gaps. The clock advanced in 10 ms
  steps, so recent p50 and p95 of zero are unresolved. Scheduling delay
  and computation cannot be separated from these observations.

### Transport correction

A full queue generated repeated negative acknowledgements. ReplyBuffer
retired the page on every error and the diagnostic immediately retried.
A new SHM allocation requires a new token. The kernel's non-reassignment
history has a 65,536 issuance limit per boot. This is consistent with the
failure, though no direct history counter was captured. The client now
caches the page on an exact synchronous single-word ERR_OVERFLOW reply
after service unmap. Malformed replies, transport queue errors and timeouts
still discard it. The diagnostic uses buffered-frame credit to pace writes.
No token ceiling or kernel security rule was changed.

### Hosted regressions

tests11.log and mix11.log cover audiod 32/32, audio 36/36, IPC 203/203,
compat-linux 34/34, Pulse core 2/2 and Rappid Rabbit 187/187. Scene's
sample_decode passed (scene.log). Melody Mina passed 25/27 and sunlight-media
37/38. fixtures.log independently shows the WAV title Sunlight Audio Sample
where the recursive scan test expects alpha, no attached picture stream
for the MP3 cover assertion, and 9,346,368 source frames in the Ogg file
where the decoder test expects 9,345,828. These failures precede output in
the code path. Fixture files and their assertions were left unchanged.

### Generation 11

The generation 10 checkpoint is in checkpoint11.json. The corrected build
was verified in version11.json and verify11.log. Native evidence is in
run11.log, observer11.log, measure11.log, cpu11.log and gen11.serial.log.
The pressure command filled the paused stream, received 100 overflow replies
and flushed to zero. A second PTY could neither list nor set gain on stream
58/4. The built-in Melody session test passed again. An installed Pulse 17
paplay emitted the existing unsupported-operation warnings, exited 0 and
drained 96,000 source frames in 2,130 ms with 130 ms to first observed
consumption. This single regression cannot qualify HELIOS-PULSE-01A.
Capture still returned ServiceUnavailable.

One hundred single-page cycles took 10,700 ms. Two additional clients
drained 552,960 frames each and six drained 634,880 each with no reported
stream underruns. Guest Top displayed the following ranges from the selected
audiod row with three SSH sessions open. Sampling perturbs the guest.

| Producers | Top CPU % | Guest UTC window |
| --- | --- | --- |
| 2 | 4.7–5.6 | 13:52:22–26 |
| 4 | 5.9–6.8 | 13:52:31–37 |
| 8 | 8.3–9.2 | 13:52:51–55 |

Two watch sessions were interrupted and reaped. The counter advanced
716–720 during master volume and mute changes, then 723–724 when the
foreground test producer was interrupted. The long pair continued.
Two extra opens were refused at eight slots. A subsequent lease completed.
The sustained test still failed. After 190,200 ms of reported progress
the mono producer timed out near guest tick 22499. Audiod reported a 120 ms
poll gap with 5,120 queued frames, longer than the 80 ms request timeout.
The other client passed 12,582,912 submitted frames and was interrupted
before redeployment. The service reported 9,075 verified periods without
mismatch and two over-budget renders (40 ms maximum). The first shutdown
was refused with storage busy. No forced reset or disk overwrite was used.

### Timeout recovery

AudioClient::submit_at adds a fourth SUBMIT_PCM word for explicit streams,
the expected source frame offset. Check it in the serialized owner dispatch
before mapping. On timeout, drop the uncertain transfer page and request a
snapshot using both handle words. If the submitted count advanced by exactly
the expected frame count, return the snapshot. If unchanged, retry with
the same offset. Reject other movement. Bound attempts to three and never
extend the original 80 ms per-call timeout. Producers use one writer and
must reset offsets after flush. Older one- and three-word writes keep their
existing timeout behavior. The diagnostic uses the new API. This addresses
ambiguous acceptance without promising scheduler deadlines.

### Generation 12

Managed shutdown of 11 succeeded after closing the sessions. The generation
11 recovery checkpoint is checkpoint12.json. build12.log, embedded12.log,
images12.sha256, source12.sha256, rlibs12.sha256 and version12.json identify
the final build. verify12.log confirms the expected installation and user
shell. stopped12.json and gen12.serial.log confirm S5 and generation 12.
No daily VM was selected. tests12.log and mix12.log repeat the hosted
matrix with 33/33 audiod tests, including offset fencing. The same three
media failures remain.

The final run used **audioctl stress 2 42300** and **audioctl stress 6 260**
in separate sessions. run12.log and observer12.log record the controls,
queue snapshots and drains. The pressure test rejected a real 4,097-byte
request, a replay and 100 full-queue writes before successful flush.
The lease diagnostic consumed 1,024 frames in 50 ms. Same-session controllers
read back 37 muted and 100 unmuted. Cross-session access to 58/4 failed.
Six additional streams each drained 266,240 frames. A hundred stream cycles
took 10,710 ms. Melody's real WAV probe advanced, paused, sought and stopped.
Master mute and unmute kept playback running. Capture remained unavailable.

| Source | Submitted | DMA-consumed | Stream underruns | Elapsed ms |
| --- | ---: | ---: | ---: | ---: |
| 48 kHz stereo | 43,315,200 | 43,315,200 | 0 | 904,720 |
| 44.1 kHz mono | 43,315,200 | 43,315,200 | 0 | 984,830 |

Both were active by the first 200 ms snapshot. The shorter run exceeds
15 minutes even allowing for startup skew. Nominal durations are 902.4 and
982.20 s. The measured intervals include submission and drain. The paced
producer changes, fenced API and guest scheduling all differ from earlier
runs. There is no counter proving that the timeout branch fired in this run.

**Output evidence.** The independent sparse reference checked 42,273
accepted mixed periods with zero mismatches, including auxiliary clients
and master changes. DMA attribution comes from both owners' cursor counters
and serial controller progress. No loopback or audible claim. There were
46,047 measured mixer renders before the final Pulse regression. Zero
observed over-budget renders, maximum 20 ms, recent median and p95 below
clock resolution. These measurements exclude system-sound composition,
fixture checking, backend copying and wakeup delay. The nominal period is
21.333 ms. No physical period or end-to-end output latency was measured.
Device underruns were one before and after the long pair, then two after
the separate paplay regression (96,000 accepted and consumed, 2,090 ms,
first consumption 90 ms, exit 0). Both starvation reports had empty queues.
Earlier queued-input misses remain unexplained beyond measured poll gaps.

**Resources.** In gen12.serial.log all 778 samples from ticks 12506–90073
had 45 tasks, 130 descriptors, 70,328,320 private bytes and 24,576 shared
bytes system-wide. Before and after (3405 and 105799), the single-session
guest had 42 tasks, 121 descriptors and 16,384 shared bytes. Private bytes
rose 4 KiB and heap use rose 128,264 bytes across all tests. These figures
do not establish full reclamation of every kernel resource. Audiod remained
at 1,384 KiB mapped, up 468 KiB from the earlier sample. Guest Top reported
1.3 MiB private (rounded) and 16 KiB shared. cpu12.log from measure12.log
shows 2.2–2.5% for the remaining resampled producer at 14:15:52–58 UTC and
0.1–0.2% idle at 14:17:21–27. See generation 11 for the multi-producer
windows. These are short samples, not controlled CPU comparisons.
Each slot reserves 65,552 FIFO bytes plus 280 metadata bytes. No render
allocator calls were found in source. No allocator trace was taken.
size-before and size12 show +10,944 audiod text bytes, +524,416 BSS bytes
and +27,280 audioctl text bytes. Native library variants are hashed separately.
No comparable prior rlib size or new ISO was produced.

**Remaining gates.** Scenarios A and B are BLOCKED. C passed the diagnostic
mixed-rate run. D is PARTIAL across generations, including actual owner
interruption, pressure and reaping, without a dedicated native slow-producer
and drain-only kill matrix. E passed the diagnostic master checks. Per-app
identity for external images, session revocation while already playing,
event push, gain smoothing, verified natural Melody completion, ES1371
runtime, microphone regression and independent downstream output capture
remain open. No UI, browser admission, FastLane or Helios mixer was added.
