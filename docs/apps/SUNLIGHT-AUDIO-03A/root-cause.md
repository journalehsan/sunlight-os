# Melody MP3 starvation

## Reproduction and isolation

Run The Dawn We Made from the installed Music collection, then use an independent managed SSH PTY for `audioctl stress 2 1800`. Use the graphical app in its own Account session. Each child generates 1,843,200 source frames. Child 0 is stereo 48 kHz, child 1 mono 44.1 kHz, both S16LE. Observe the shared guest monotonic clock. LAPIC periodic at 100 Hz means individual deltas resolve only to 10 ms. Durations include descheduling. They do not measure thread CPU time.

Generation 14 reproduced the failure. Before adding diagnostics, 336,896 frames took 10,450 ms from the first request. The device had already run short while the stream count still said zero. With two children Melody accumulated 305 underruns and both children finished with zero. Further trials on the same track reached 1,296 by 257,984 ms position after 461,940 ms elapsed. The next 18 s WAV reached 864,000 submitted with zero at the last progress sample. Different content prevents a paired codec comparison.

## Correlation

Generation 15 retained software floating point. Its audiod and audioctl binaries match the generation 14 loose hashes. Use the attached traces and subtract cumulative counters within one uninterrupted track. File read counters include the opening MP3 header scan. Avoid charging that scan to steady playback. In particular the 6,970 ms through the first second includes scanning the file. The codec counter surrounds only nanomp3 decode. The broader decode timer includes input and conversion. Do not sum those nested durations.

| G15 accepted | Guest ms at reply | Codec ms | File read ms | Submit ms | Overflows | Pacing ms | Underruns |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 48,128 | 104,760 | 1,220 | 6,970 | 160 | 0 | 0 | 0 |
| 384,000 | 116,140 | 10,870 | 7,140 | 1,240 | 0 | 0 | 1 |
| 1,488,896 | 153,850 | 43,180 | 8,050 | 3,980 | 0 | 0 | 292 |
| 1,776,640 | 165,360 | 53,190 | 8,320 | 4,830 | 0 | 0 | 322 |

From 384,000 to 1,488,896 frames the client produced 23.019 s of audio in 37.71 s. Codec calls occupied 32.31 s, file operations 0.91 s and offset-fenced submissions 2.74 s. No pacing wait or overflow. Submitted and acknowledged offsets agree. Even eliminating all other work would leave the decoder behind. A wider queue could only postpone depletion. At 48 kHz there is no stream rate conversion on this path. One late render and three child underruns also occurred. They need separate treatment. The desktop and scheduler could influence the wall times, but these observations identify no specific wakeup or polling defect.

The mixer counts short Running spans once until new data arrives. With only one empty producer audiod primes writable silence and may never commit another span. Hence zero stream underruns alone cannot prove continuity. HDA's counter reports reaching an unrefilled descriptor including primed silence, not a physical FIFO fault. The controller polls LPIB with interrupts disabled. No acoustic inference is possible. Keep the two counters separate. During overlap other producers keep the mixer committing periods, exposing the deficit.

## Intervention

The ordinary x86_64-unknown-none kernel target selects softfloat and disables SSE. The old Melody ELF has zero mulss/mulps instructions. Use an isolated freestanding user target for the entire Melody ELF, rebuilding core, alloc and compiler builtins for a consistent SSE2 ABI. The kernel already preserves these registers via FXSAVE64/FXRSTOR64. No AVX, kernel execution change, priority change, extra FIFO or FastLane. The standalone Cargo default remains the workspace kernel target. Use the embedded build to test the installed application.

Separately, send the existing owned DRAIN before waiting for retirement to prevent counting a running shortfall while another producer continues. A short packet can still race the control request. Keep prior counts. MIX_INFO page 4 uses the same visibility check and reports last deficient render start in ms, low and empty Running periods before consumption, and cumulative mixed source frames. Low means under two periods in source time. This samples commits only. The render path reuses its clock sample without logging or allocation.

## Native counterfactual

Generation 16 failed to launch Melody. The loader entered with RSP
0x7fffffffee10. The compiled C function assumed a call frame, so the
aligned store at 0x415b1e addressed 0x7fffffffd868, misaligned by eight.
See fault16.txt and trace16.txt. A process-local trampoline now creates
the call frame as the existing thread trampoline does. No kernel changes
to entry registers or stack layout.

Generation 17 used the same fixture, worker, software queues and codec.
At 384,000 submitted frames, nanomp3 calls totalled 130 ms, compared with
10,870 ms on generation 15. The producer spent 6,740 ms pacing, with
6,144–9,216 outstanding frames after startup through this sample. The
comparable earlier range was 1,024–5,330 with zero pacing. The first
generation 17 mixed run drained both 1,843,200-frame children, with zero
Melody and child underruns. Device counter 2 before and 2 after, including
earlier Pulse playback. Render maximum 10 ms and zero late in 2,614 total
samples. A zero fixture count here is expected when Melody contributes.
These measurements and the controlled build change support software
floating-point decode as the dominant production bottleneck on TCG.
They cannot isolate instruction cost from scheduling or establish an
upper latency bound. Opening still scans the entire file.

An independent issue surfaced during 100 one-page cycles on generation
16. The device counter reached 101 despite successful stream retirement.
With no active queued data, the pump used lease occupancy to leave free
silence writable even during explicit drain. The HDA cursor then
encountered an uncommitted descriptor. Retain the writable path for any
Running producer. Otherwise use the existing two-period silence guard.
This changes which descriptors are submitted. It leaves the hardware
and stream counter increments untouched.

## Residual failure

The subsequent 3 × 5,100-page trial on generation 17 overlapped a host build. Between 295,330 and 296,590 ms, the stream counter changed from zero to four. Decode time increased 460 ms (250 ms inside nanomp3 and 120 ms in reads), submission time 430 ms and pacing 230 ms. The longest gap and submission measured 120 and 70 ms. These are separate maxima. They need not be consecutive. The queue reached 1,024 outstanding frames at a reply. All 12,420,864 MP3 frames eventually retired with four underruns. The following WAV failed at 412,672 frames with four underruns and all three children timed out. Device starvation at 362,030 ms showed a 230 ms polling gap with 9,690 queued frames. The cumulative render maximum later reached 380 ms (one late in 12,746). The kernel clock measures elapsed guest time across descheduling. Attribution to an individual host or guest thread would require more evidence. The later session probe succeeded.

Do not infer that the corrected decoder eliminates simultaneous service and producer delays. An offset-query timeout can still terminate a fenced submit. No replay guarantees were relaxed. The before/after clocks, raw samples, concurrent host activity and window lengths differ. No exact profiler cost or hard deadline guarantee follows.

## Independent repeat with no concurrent build

Generation 18 used the corrected Melody target without extra media
profiling. Its 100 single-page cycles completed in 6,740 ms with the
device counter still zero. The guard correction addresses that transition.
A separate long run had 48 kHz stereo and 44.1 kHz mono children, the
desktop player and then repeated speaker popup interaction. Both children
already reported an initial shortage before Melody. Later, Melody first
showed one at 6,288,384 submitted. At that reply 8,365 frames were
outstanding. Reply-time occupancy does not exclude an earlier empty queue.
It reached 13 by the last MP3 progress report. EOF retired 12,420,864
frames and then 864,000 WAV frames. The backend recorded a 430 ms poll
gap at 439,000 ms with 9,274 frames queued. Other gaps occurred after
Melody finished. The session probe paused at 437 ms, sought to 3,000 ms,
resumed and returned to Ready while the long run continued.

A single 21.33 ms render deadline cannot absorb hundreds of milliseconds
without servicing DMA. The service gap can exceed both the producer's
normal lead and the entire stereo queue. These failures persist with
the detailed media trace disabled. The run includes repeated QMP frame
readback, so it cannot isolate the cost of repainting, host capture,
guest scheduling, or revision IPC. Keep the 250/750 ms bounded checks.
A follow-up should correlate runnable timestamps for the worker and
service with LPIB observations and host vCPU stalls, separating input
alone from readback. There is no basis here for scheduler changes.

## Repeat with primed diagnostics

Generation 19 moved only the audioctl exercise startup behind the existing paused state for inputs of four or more pages. Its long stereo and mono probes showed no initial low or empty periods and no shortages at completion. The change addresses a specific race where another active stream can render during sequential startup submits. Previous failures remain in the ledger. The two runs also differed in desktop activity, so this cannot establish the fraction of total improvement attributable to priming.

During the repeat no repeated popup input or screen readback was needed to see the residual defect. The second MP3 already had one underrun before the long children opened. Its counter reached two at position 166,865 ms, three at 167,825, four at 180,939 and six at 181,830. At 180,939 ms only 3,524 frames remained outstanding after submission (73 ms). The reporting interval had 50 ms maximum submission and 70 ms maximum producer gap. The next interval reported 20 and 40 ms maxima. They cannot reconstruct the order of earlier low-queue events. The last sampled MP3 position was 257,827 ms. Both tracks again reached EOF. The device counter advanced from eight to nine at 604,550 ms with 7,252 frames queued and a 50 ms maximum poll gap. These times are on different axes. Do not equate that device observation with a specific MP3 shortage. Render telemetry grew from 18,911 to 64,838 with two late and a maximum of 30 ms. The guest tick cannot reliably classify durations close to the hardware period.

The evidence separates the original steady throughput failure from residual intermittent deadlines. It does not resolve every late producer or device poll. Further work needs a common event sequence for submit start, ready-to-run, dispatch, successful commit and DMA retirement, with a bounded export after the run. Neither a larger queue nor a high priority class is justified by these samples.
