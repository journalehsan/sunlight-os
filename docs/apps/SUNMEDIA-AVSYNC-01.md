# SUNMEDIA-AVSYNC-01 — Shared synchronized playback proposal

**BLOCKED** pending an authorized A/V qualification file. The three AVI
files under assets/video contain only one MJPEG stream each. Reproduce
with `ffprobe -v error -show_entries stream=codec_type,codec_name,duration -of compact`
on each file. No substitute audio should accompany these videos.

1. Extend sunlight-media's bounded AVI index to validate interleaved audio
   chunks, stream time bases, lengths, alignment, seek points and truncation.
   Start with signed PCM16 mono/stereo at 44.1 or 48 kHz. Reject unsupported
   tracks explicitly. Retain the silent VideoClock path for video-only files.
2. Own the demuxer and an explicit AudioClient lease inside VideoSession in
   each application's process. Use existing output credits and fenced offsets.
   Use DMA-consumed source frames for presentation time, skipping late video
   frames. Bound pre-roll and distinguish starvation from end of file.
   Pause the owner stream, flush before seeks and reset both timelines and
   the source offset. Retire on EOF, error, close and tab replacement.
3. Keep VideoSessionLink as the shared UI adapter. Preserve Rabbit's document
   and resource authorization, deny stale document controls and forbid cross-
   origin retries. Add a negative navigation regression before browser changes.
4. Qualify against a rights-cleared fixture with visible and audible sync
   markers. Measure skew before/after seeks, under stalls and at natural EOF.
   Test two tabs, normal and abnormal exits and all three applications
   together with per-handle controls and a second session denied. Record
   native video cadence and output underruns alongside mixer screenshots.

## AUDIO-03A handoff

The isolated TCG guest exposed a decoder throughput limit that a small
render time could hide. Before enabling sound for either application,
measure demux, decode, packetization and submission on its actual installed
target. Check the user ABI and stack entry on every worker. Scene and
Rabbit may use different build targets. Do not copy Melody's process
entry or change a browser's target without an independent qualification.

- Use a single bounded playback implementation in sunlight-media. Scene
  and each admitted playing Rabbit tab own distinct producer tasks and
  explicit leases within the existing per-process and global limits.
  Fail admission explicitly at capacity. Verify independent attribution,
  gain, mute and queue isolation in both desktop views.
- Drive presentation from retired source frames mapped through the track
  time base. Record audio starvation separately from drift, video drops,
  intentional silence and device guard transitions. Measure first-frame
  latency and skew distributions with a declared timer resolution.
- At EOF signal DRAIN before waiting for retirement. Fence seeks and
  document changes with a new generation. Cancel stale reads, retire
  the lease and reject delayed writes and controls. Exercise pause,
  backgrounding, navigation, process failure and service restart.
- Require one authentic file with both tracks, reference synchronization
  markers, a silent-file control and malformed input regressions. Run
  Scene, Rabbit and Melody simultaneously and inspect all three rows.
  A null sink can establish delivery and retirement only. Keep AUDIO-02's
  three-application gate blocked until these observations exist.
