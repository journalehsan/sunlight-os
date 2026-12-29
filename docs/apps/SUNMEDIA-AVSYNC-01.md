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
