# Pre-change audit

Generation 14 on e78f8867-b817-4d80-9a27-5eea8108590a matched both staged hashes and the installed build at boot. SSH verified uid 1000. Internal snapshots g11–13 present. The source checkout includes uncommitted AUDIO-03 work. Preserve those inputs.

AUDIO-02 and AUDIO-03 reports, ledgers and target/audio03/gen{13,14}.serial.log distinguish three stressed producers and a 260 ms service poll gap in g13 from the g14 Melody counter. At 103957 ms media position g14 records 100 underruns, 2048 outstanding frames and 20/80 ms maximum submission/producer gap. At 105925 ms these are 140, 3824 and 790/190 ms. At 109950 ms they are 205, 3160 and 20/90 ms. Elapsed is 197400 ms at the last sample. The 185020 figure in the report corresponds to the earlier 100 sample. This is mid-track. An isolated stall cannot explain continuing losses.

Melody uses the shared MediaPlayer worker. FileSource seeks and reads through libc and VFS, ReadAhead caches one transport block, MP3 decodes floating-point frames with pending samples into 1024-frame chunks. The worker also resamples and analyzes peaks. SunlightAudioSink collects five startup packets then sends each separately via offset-fenced SHM, yields on overflow and checks status with 4 ms sleeps above eight outstanding periods. Producer gap includes pacing. Check decoder cost, reads, IPC retries and scheduling separately. IPC and timer wakes feed scheduler record_wakeup. EEVDF policy alone cannot establish runnable delay. Use guest monotonic ms, historically 10 ms quantization.

Audiod commits partial Running spans once per starved episode, clears on submission, and defers short queues with three pending periods. Check drain signaling and active transitions. HDA polls LPIB with INTCTL disabled. Service starvation, stream deficits and hardware errors differ. PERF-01 idle measurements cannot bound active service gaps.

Shared audio_mixer uses locale.conf, theme tokens and stamped session enumeration. Vortex 250 ms and Sound 750 ms checks may add work on revision churn. No causal evidence yet. Sound explicitly starts CaptureClient monitor and drops it on close. HDA input gain unavailable. User audioctl lacks lookup authority. Null host input limits signal evidence.

SidebarState already initializes unavailable in HEAD, so first None reports unchanged. Reproduced at sidebar.rs:1076 with the original test. Distinguish pending from first failure while retaining valid samples.
