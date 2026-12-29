# SUNLIGHT-AUDIO-03A · Playback reliability and native mixer qualification

**PARTIAL. Sustained reliability failed.** The original MP3 producer bottleneck reproduced on the installed generation 14. A Melody-only change to use SSE2 reduced cumulative time in nanomp3 from 10,870 to 130 ms through 384,000 submitted frames. A repeat with both diagnostic producers completed their original workload without new shortages. A longer run still missed deadlines with PCM queued. Keep this release gate open.

See the [audit](SUNLIGHT-AUDIO-03A/audit.md), [root cause and competing explanations](SUNLIGHT-AUDIO-03A/root-cause.md), [runbook](SUNLIGHT-AUDIO-03A/reproduce.md) and [validation ledger](SUNLIGHT-AUDIO-03A-results.json). Relative evidence names below refer to [the evidence directory](SUNLIGHT-AUDIO-03A/). Preserve AUDIO-02, AUDIO-03 and HELIOS-PULSE-01A as historical measurements.

## Workload and scope

The installed Music copy of The Dawn We Made is a 5,815,926-byte stereo 48 kHz MP3. ffprobe reports 258.744 seconds. Melody emits 12,420,864 frames in 258.768 seconds of media time. See fixtures.txt for checksums including the 18 s WAV and the 2 s Pulse fixture. The WAV is a different recording. No matched predecoded or memory-backed MP3 control was qualified. Native S16LE output uses stereo 48 kHz, eight 64 KiB queues, 1,024 frames per hardware period, a 21.33 ms nominal budget and a 10 ms observation tick. The private 2-vCPU TCG guest has 1 GiB RAM, ordinary EEVDF, QEMU HD Audio and null host audio. Acoustic output and real input samples are unverified.

Generation 14 exercised solo playback and the original two additional producers. Short 1/3/7-child runs covered player, popup, Sound and combined desktop states. See ssh14.txt and trace14.txt. Some PTY output is incomplete and the track advanced, so this is partial matrix coverage. There is no guaranteed MP3 overlap for each cell. The historical 205 is a mid-track observation. In this repeat the counter reached 305 during the two-child test and later 1,296. Do not compare final totals as equal-duration trials.

## Performance and correctness

| Observation | Earlier | Corrected |
| --- | --- | --- |
| Codec elapsed at eight seconds of PCM | G15 10,870 ms | G17 130 ms |
| Outstanding source frames through that sample after startup | 1,024–5,330 | 6,144–9,216 |
| Pacing to that point | 0 ms | 6,740 ms |
| Audiod idle CPU and mapped KiB | G14 0.1–0.2%, 1,384 | G18 sampled 0.2%, 1,384 |
| Audiod sampled CPU with two diagnostics during popup activity | unavailable | G18 3.4–9.8% after initial sample |
| Sampled render maximum and late periods | G14 historical 10 ms, 0/11,213 | G17 original repeat 10 ms, 0/2,614 |
| Device counter after 100 short lifecycles | G16 101 | G18 0 |
| Tasks and descriptors around popup cycles | G14 47/138 both ends | G18 54/161 before, during and after |

These are separate windows. Top samples include the cost of observation. G18 used two SSH sessions and concurrent applications. Its absolute counts are not a leak comparison to G14. The G17 short window left 11.33 ms nominal headroom at the sampled maximum. Longer windows exceeded the period. There is no hard real-time claim. Codec wall time is not decoder CPU. Measurements do not separate runnable delay, VFS service time from IPC, or tracing overhead from workload variation. G15 and G17 enabled extra client counters. G18 disabled them. No additional synchronous render logging was introduced. Low/empty counts record committed running periods, not continuous occupancy. DMA is polled, with no IRQ cadence to report. Only deterministic periods qualify for the signal comparator.

## Desktop, permissions and compatibility

The historical sidebar assertion failed because the initial pending state was already marked unavailable. The first failed poll therefore skipped invalidation. The pre-existing defect was independent of audio. The first failure now invalidates and repeated missing samples do not repeatedly invalidate. See vortex-before.txt and hosted.txt.

On G18 the 200 alternating scene checks (popup-transitions18.txt, popup-samples18.txt) confirmed 100 full cycles. Serial resource samples at ticks 24048, 50089 and 74548 each show 54 tasks and 161 descriptors. A separate observer could read service counters without enumerating the other session's leases. The stress clients exercised independent mute and restore. This does not certify every UI operation or service restart.

On G16, two unprivileged audioctl capture attempts returned ServiceUnavailable. Serial IPC denials for PIDs 61 and 65 show the missing endpoint lookup authority (mask 0x40000). Audiod had registered capture. See trace16.txt, monitor16.png, micstop16.png and micclosed16.png. Control Panel used its explicit monitoring action. A concurrent playback probe consumed 307,200 frames with zero stream underruns. Monitoring could be stopped and the window closed. Signal fidelity, cross-session capture rejection and independent verification of hardware teardown remain open. No permissions changed. No input gain or mute was enabled.

Pulse 17.0 on G17 negotiated protocol 35, enumerated sunlight via sunlight-audiod and released all 96,000 accepted frames with zero outstanding. Serial elapsed 2,300 ms, first consumption 120 ms and tail 100 ms. See ssh17.txt and trace17.txt. Compatibility warnings include ftruncate, lock and SO_PASSCRED. No inference about acoustic output or full multi-stream support. Scene and Rapid Rabbit remain blocked pending the [shared A/V proposal](SUNMEDIA-AVSYNC-01.md).

## Long run and follow-up

G18 ssh18-long.txt shows genuine shortages. The stereo producer retired 43,212,800 frames in 919,260 ms with four underruns. Mono retired the same count in 1,002,140 ms with two. The device counter increased from zero to nine. The render counter went from 107 to 46,048 with three late and a maximum of 180 ms. The comparator went from 1 to 29,173 checked periods with no mismatch. Melody reached 13 underruns during that run. Repeated QMP readback, popup interaction and other foreground activity were present. Neither the clean 100 lifecycle test nor the comparator establishes gap-free playback.

The initial diagnostic lease samples already showed shortages at 83,280 and 83,290 ms, with two and four empty commits. G19 starts audioctl exercises of at least four pages paused on fresh leases, queues four pages and resumes. Only setup uses FLUSH_PAUSED. No live data or counters are reset. Four pages cover four output periods at 48 kHz, taking 16 KiB stereo or 8 KiB mono within the existing queue. This is a startup tradeoff. Startup latency was not isolated. A hosted regression renders another lease throughout priming. Melody and audiod binaries match G18. The two-child G19 repeat started with zero low or empty periods, retired 1,843,200 frames each in 38,480 and 41,850 ms, and had zero child underruns. No late render through 4,561 periods.

During G19's first MP3, three children retired 1,126,400 frames each and seven retired 1,843,200 each with no child shortages. Melody nevertheless recorded one at 176,896 ms position with a 160 ms maximum gap in the reporting interval. The device counter grew from two to four, including a 310 ms poll gap. The next WAV completed. Eight standalone children retired 3,072,000 frames each without stream underruns. The device remained at four. On a second MP3 start one child retired 1,331,200 frames cleanly but the device counter reached eight, including a 360 ms poll gap. The producer counter reached one before the longer repeat.

G19 Top snapshots during MP3 playback show audiod at 3.7–4.6%, 4.8–5.4%, 7.0–7.5% and 9.9–10.2% with 1, 2, 4 and 8 total streams respectively. See top-decoder19, top-two19, top-four19 and top-eight19 text files. The solo Melody worker sampled 5.6–6.9%, including work beyond decode. These are short, rounded guest samples. The other processes and foreground activity differ. No CPU improvement is established.

G19 Pulse release shows 96,000 accepted and retired, 2,350 ms elapsed, 160 ms first consumption and 140 ms tail. One empty-device observation occurred during Pulse. A second appeared by the first MP3 start. The service logs throttle consecutive reports. Stream-specific Pulse underruns remain unverified.

## Native screenshots

G18 [before shaping](SUNLIGHT-AUDIO-03A/dark-fa.png) showed question marks. Use the existing toolkit InputFonts for Persian text and buttons, retaining ordinary label rendering for ASCII. These are live mixer-local previews on the 1280×800 desktop. The surrounding shell and Settings navigation retain their session style and language.

| Surface | English dark | English light | Persian dark | Persian light |
| --- | --- | --- | --- | --- |
| Vortex | [one](SUNLIGHT-AUDIO-03A/en-dark19.png) | [one](SUNLIGHT-AUDIO-03A/en-light19.png) | [one](SUNLIGHT-AUDIO-03A/fa-dark19.png) | [one](SUNLIGHT-AUDIO-03A/fa-light19.png) |
| Sound | [one](SUNLIGHT-AUDIO-03A/panel-en-dark19.png) | [one](SUNLIGHT-AUDIO-03A/sound-en-light19.png) | [mixed](SUNLIGHT-AUDIO-03A/panel-fa-dark-eight19.png) | [full](SUNLIGHT-AUDIO-03A/fa-full19.png) |

[Both surfaces](SUNLIGHT-AUDIO-03A/both-full19.png) initially showed 65% master. Down, Left and Space in the RTL popup changed lease 16 to 95% and muted in [both views](SUNLIGHT-AUDIO-03A/mix-change19.png). Other gains stayed at 100%. The slider increases to the right in either layout. Escape dismissed the popup. [Retirement](SUNLIGHT-AUDIO-03A/settled19.png) left four mono rows. [Empty state](SUNLIGHT-AUDIO-03A/sound-fa-light-stable19.png) shows the idle view. The [transition frame](SUNLIGHT-AUDIO-03A/panel-transition19.png) during concurrent list changes contains partial rows. The last visible row also sits against the panel edge. Do not certify absence of clipping, narrow screens, full keyboard scrolling, long names, global live switching or full Persian localization. Hardware and application names remain in their original spelling. Device switching was unavailable with the single output.

## Second long run and release decision

On G19 the two primed children again retired 43,212,800 frames each. Stereo ran 902,130 ms and mono 981,920 ms. Both recorded zero stream underruns. Comparator growth was 3,304 to 35,042 periods with zero mismatches. **The workload failed** because Melody rose from one to six, the device rose from eight to nine and two of the additional 45,927 renders were late (30 ms maximum). The second track reached EOF without a sampled shortage. These two sustained tests each include an authentic player for part of the window. Neither demonstrates 15 minutes of continuous Melody output.

The subsequent Ctrl+C session probe exited externally with code 130 and the task group was reaped. The serial state had already returned to Ready, so interruption with queued data is unproven. Enumeration was empty and 122,880 frames retired in 2,620 ms with no stream underruns afterward. See interruption19.txt and ssh19.txt. The probe ran after the sustained measurement while a separate compatibility build was running.

Hosted tests passed 484/484 including Melody 27, audio 36, audiod 36, compat-linux 34, IPC 203, media 38, Control Panel 28, Vortex 77 and Pulse core 2 plus host 3. The first sandboxed socket attempt lacked permission. The local socket rerun succeeded. Counts include the shared mixer regression in each GUI suite. Hosted HDA logic and authorization checks are distinct from guest microphone signal qualification.

## Installation record

Only vm-helios-pulse-01 was managed. Installation 8be80a3d-5873-43d0-b1bd-2aee5cf96488 and machine e78f8867-b817-4d80-9a27-5eea8108590a are different identifiers. See version14.json (historical), pre15.json (live baseline with next build staged), version15–19 receipts, per-image hashes and checkpoints19.txt. The DEV-BUILD serial value is the ELF digest. The version receipt ID covers the build. Input changes invalidated earlier staging attempts. Only completed, verified deployments are included. G15 traced software float, G16 exposed the entry fault, G17 corrected entry, G18 added the silence guard and previews and G19 corrected shaping and diagnostic startup. See stopped19.json and the S5 marker in trace19.txt. The daily VM was not used.

The next stabilization work should isolate intermittent service and worker delays before declaring playback reliable. Push notifications remain deferred. The A/V proposal is planning only.

The separate AF_UNIX compatibility fixture passed all seven markers, including credential mismatch denial, UID isolation, refusal after close and successful rebind. See [af-unix.txt](SUNLIGHT-AUDIO-03A/af-unix.txt). Reproduce with `bash tools/test_native_unix_listener.sh`. This feature-specific test boots its own temporary ISO without attaching any installed disk.
