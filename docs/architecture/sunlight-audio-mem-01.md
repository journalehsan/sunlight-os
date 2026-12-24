# SUNLIGHT-AUDIO-MEM-01 — Melody Mina low-memory playback

Melody Mina failed **before shutdown or audio playback** on the original
512 MiB full desktop. A 24-byte, 8-byte-aligned request for the playback
worker's shared close state caused its allocator to initialize a 16 MiB
arena all at once. With the application changes below, the original workload
completed ten consecutive shutdowns on fresh 512 MiB guests. Sampled Mina
resident memory fell by 18.0–18.5 MiB across WAV, MP3 and Ogg Vorbis.

## Reproduction and first failure

The comparison uses one immutable Alpha release ISO per side, fresh
disposable QEMU/Q35 guests with KVM, four vCPUs, the same fixture volumes,
screen size, virtual HDA, and the same WAV file. Each row uses the same
launch order at all four RAM sizes. The full workload opens Files,
Calendar, Wise Owl, and Terminal, authenticates to the authorized development
SSH fixture, starts Melody Mina, checks the live SSH session again, then
requests shutdown.

| Workload | 512 MiB | 768 MiB | 1 GiB | 2 GiB |
| --- | --- | --- | --- | --- |
| Settled desktop | Pass → pass | Pass → pass | Pass → pass | Pass → pass |
| Melody Mina alone | Pass → pass | Pass → pass | Pass → pass | Pass → pass |
| Files and Mina | Pass → pass | Pass → pass | Pass → pass | Pass → pass |
| Terminal, SSH and Mina | Pass → pass | Pass → pass | Pass → pass | Pass → pass |
| Full SHUTDOWN-01 workload | **Allocation failure → 10/10 pass** | Pass → pass | Pass → pass | Pass → pass |

The original executable and serial receipt tie the first request to
`Shared::new` in `sunlight-media/src/player.rs`, inside
`PlaybackWorker::spawn_native`. Its instructions at `0x4122d4` set
`edi=0x18` and `esi=8` before the allocator call at `0x4122de`. The
Sunlight libc allocator's first operation then asked `mmap` for
`0x1000000` bytes (4,096 pages, 4,096-byte page alignment), eagerly
backed with individually allocated physical frames. The matched reproduction
installed 658 pages before the physical allocator reported zero free frames.
After rollback it reported 661 free frames (2,707,456 bytes), six VM regions
out of 512, and 10,967,000 bytes free in the separate kernel heap. The
original failure installed 678 pages and left 681 free after rollback.
The 16 MiB libc heap cap was the size of the attempted mapping, not a
cap rejection. Neither a contiguous physical run nor a new VFS/audio
resource was needed. This was physical frame exhaustion during eager backing.

Removing that initial mapping exposed a second problem in two intermediate
full workload runs: library discovery allocated an entire track to read its
tags. A 680-page request failed with 595 and 649 free frames after rollback.
Both failures happened before the display connection; the final build uses
the same bounded reader for discovery and playback.

## Allocation ownership and lifetimes

```mermaid
flowchart LR
    File["VFS file description"] --> Read["4 KiB reads; headers and selected tags"]
    Read --> Codec["WAV samples / MP3 frames / Ogg packets"]
    Codec --> Convert["Decode scratch + streaming resampler"]
    Convert --> Packet["PCM packet + visualization window"]
    Packet --> Queue["Transfer page → audiod FIFO"]
    Queue --> Mix["audiod mix scratch"]
    Mix --> DMA["HDA period ring and control page"]
    Read --> Tags["Selected tags and optional cover"]
    Tags --> UI["Mina artwork + shared window surface"]
    Stop["Close / stop / failure"] --> Flush["Stop submission and flush pending audio"]
    Flush --> Drop["Drop decoder, VFS file and audio session"]
    Drop --> Session["Reap app → logout → settle storage → S5"]
```

Mina uses the existing adaptive libc heap. It starts with a 256 KiB extent,
can return empty secondary extents, and retains the old 16 MiB cap.
Its audio worker uses a 256 KiB stack instead of 2 MiB. Its initial
shared window surface is 864 × 560; the window remains resizable and
uses the existing layout. Startup allocation for that surface fell from
approximately 2.86 MiB to 1.85 MiB.

| Stage | Allocation and lifetime |
| --- | --- |
| File open and VFS | One description for the native seekable playback reader. Read requests carry at most 4 KiB. Open, seek, parse and error paths use the same reader owner; it closes the description on drop. |
| WAV | Validates RIFF chunks and seeks past unwanted chunks. Uses 4 KiB PCM input scratch; no complete input copy in ordinary playback. |
| MP3 | Uses the existing nanomp3 decoder and reservoir. Reuses a 4 KiB read cache, a frame up to 1,441 bytes and codec PCM scratch. Duration probing scans frame headers with bounded space; seeks restart and decode/discard. |
| Ogg Vorbis | Uses the existing Lewton header and packet decoder. Reuses a 4 KiB read cache, a page body up to 65,025 bytes, and a capped 2 MiB packet buffer that grows on demand. Codec setup remains available for seeks. Format validation and seeks can take time proportional to the portion traversed. |
| Metadata/artwork | Reads only WAV metadata chunks, declared MP3 tags and optional ID3v1 tail, or Ogg comment packets. Bounded metadata and cover copies use fallible reservation; optional display data can be omitted. Decoded artwork and UI state follow the window lifetime; surface mappings are counted separately. The qualification assets do not establish a maximum artwork decode footprint. |
| PCM conversion and IPC | Resampler retains the previous sample pair; worker reuses PCM scratch, the visualization window and a 4 KiB transfer page. Backpressure still follows the audio-service queue. PCM copies across decoding, submission and mixing live only within their respective working windows. |
| Mixer and DMA | audiod owns a 64 KiB stream FIFO, 4 KiB mixer scratch and the HDA rings. The emulator census sees 102,400 bytes of internal DMA mappings: one control page and twelve periods each for playback and capture. Player close retires its stream; the running service keeps its DMA ownership. |

An explicit diagnostic WAV preload mode still exists. Ordinary playback
keeps no second full-duration input or PCM representation. Allocation
errors on covered paths return to the application as playback errors,
drop acquired file and sink resources, and leave the event loop able
to report the failure. This does not make every allocation inside third-party
codec and image libraries fallible, and a genuine post-fix machine-wide
allocation failure was not induced in the guest.

## Measured memory at 512 MiB

The runner paused each guest briefly for a read-only sample of the live
task, region and page-table state. It counts resident user pages by mapping
kind; virtual regions and guards are counted separately. Shared mappings
are charged to Mina once and must not be added to the same shared pages
in another process. These are start and steady samples; their maximum is
a sampled peak, not a high-frequency RSS bound.

| Format | Original sampled peak resident | Revised start / steady resident | Saved at sampled peak |
| --- | ---: | ---: | ---: |
| WAV | 22.13 MiB | 3.66 / 3.66 MiB | 18.47 MiB |
| MP3 | 22.13 MiB | 3.66 / 3.66 MiB | 18.47 MiB |
| Ogg Vorbis | 22.13 MiB | 3.91 / 4.16 MiB | 17.97 MiB |

The original virtual footprint was 24.10 MiB; revised WAV and MP3
used about 5.57 MiB, and Ogg reached about 6.07 MiB. Original anonymous
resident mappings totaled 18,882,560 bytes. Revised WAV and MP3 used
532,480 bytes; Ogg used 794,624 at start and 1,056,768 steady as it
acquired working memory. The trace records heap live and high-water
bytes separately from mapped space. It does not enumerate every individual
VFS, artwork or third-party allocation.

Free physical memory in the original audio-only comparison was
63.28 MiB settled, 37.14 MiB playing, and 59.37 MiB after close.
Revised guests had 63.32 MiB settled, 55.20–55.69 MiB playing, and
59.41 MiB after close. After close Mina had no remaining address space
and the VFS service reference total returned from one to zero (the original
compressed player had already closed its file because it preloaded it).
The remaining 3.91 MiB desktop-wide difference from the initial settled
sample was not attributed to a specific owner.

## Native playback and shutdown

WAV, MP3 and Ogg all started and delivered consumed frames to the emulated
HDA device at 512 MiB. All passed pause, resume, close during playback,
reopen and play after 60 seconds idle, close while paused, and a forward
seek while paused followed by resume. A sampled WAV seek to 7.38 s reported
0 ms at guest clock resolution. MP3 to 88.15 s took 7.84–10.32 s and Ogg to
79.83 s took 3.68–6.52 s in the concurrent probes. Bounded compressed
seeking still replays the prefix; low long-distance seek latency is
unqualified.

The capture and underrun counters are independent. Emulator PCM matched
the WAV and MP3 references in three windows per run, with zero offset
spread. Ogg's reference comparison stayed below the 0.99 correlation
threshold on both builds, with equal scores to numerical precision and
zero offset spread. The two Ogg captures matched bit for bit across
81,000 aligned frames; this does not establish agreement with FFmpeg.
An extended MP3 capture comparison did not establish full-range bit
identity. WAV and MP3 reported zero underruns on the revised close trace;
Ogg reported one on one close trace, although its steady traces reported
zero. The test made no physical speaker observation.

All ten exact 512 MiB cycles observed WAV playback before shutdown, live SSH
round trips, graphical app settlement before logout, VFS references at zero
before S5, storage leases synchronized and released, and natural QEMU exit.
Files and Calendar opened registered windows; Wise Owl reached its ready
state; Terminal acquired its PTY. In a separate 512 MiB run with the same
launch order, Files navigated to Documents and rendered its files, Calendar
selected December 23, 2026, Wise Owl displayed a reply, and Terminal
displayed the output of a local shell command. The authorized SSH session
and WAV playback were still active before that run completed shutdown.
An additional 512 MiB run booted from a disposable installed image. A
separate pending-backoff run observed
timezone restart admission stay closed during shutdown. On 2 GiB, the
full workload with the persistence probe preserved KV bytes and the
MemoryDB identity/root/head/lineage through a cold reboot, and completed
five configured timezone restart triggers before shutdown.

The change leaves audiod, kernel DMA ownership, storage durability, shutdown
order and scheduler policy unchanged. The producer continues to wait on
existing queue backpressure. In matched 30-second 512 MiB desktop idle
samples audiod used 0.43% of one core before and 0.34% after. After the
seek-test players closed, the revised service used 0.35–0.44% over three
more 30-second samples. These spot checks are not a repeat of the
AUDIO-PERF-01 matrix.

See [machine-readable results](sunlight-audio-mem-01-results.json),
[SHUTDOWN-01](sunlight-shutdown-01.md), and
[AUDIO-PERF-01](sunlight-audio-perf-01.md). Original and intermediate
failure evidence is retained under `target/shutdown01/` and
`target/audio-mem-01/`, including the recovered original Mina executable.
Run `python3 tools/test_sunlight_shutdown_01.py --help` for the matched
runner, capture and memory census options. Use only disposable image
fixtures.
