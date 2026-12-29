# SUNMEDIA-BUS-01

**Partial qualification.** [Measurements and limitations](SUNMEDIA-BUS-01-results.json) •
[Original contract](SUNMEDIA-SESSION-01.md) • [MPRIS mapping](MPRIS-COMPATIBILITY.md)

## Ownership and behavior

Each provider is attached to one existing playback controller. SunBus
authenticates the IPC caller, stores a bounded directory and admits one
command per registration. The application resolves the command against its
live track and capabilities. Only observed engine state and confirmed seek
epochs become published changes. No PCM, compressed audio, covers, video
frames or browser resources cross this interface.

| Owner | Published state and control surface |
| --- | --- |
| Melody Mina | Source generation, title, artist, album, local cover presence, duration, position, playback, stream volume, queue navigation, shuffle and repeat. Relative seek and absolute position use millisecond precision. |
| Scene | One link per loaded video. Basename, state, duration and position. Play, pause, toggle, stop and replay through the existing MJPEG worker. |
| Rabbit | One link per user-started video element, scoped to the owning document and tab. Same video transport. Switching tabs requests pause and disables background play. |

Melody uses the existing queue and button actions. The volume range is
0–100 percent, independent of system volume. Remote seeking shares the
controller's pending command and seek acknowledgement logic. The adapter
samples the actual player position, excluding the slider's drag preview.
An ended track maps to stopped. Replacement changes the track token.
SetPosition must match the current nonzero token. The optional bus stays
outside the audio worker.

Scene and Rabbit use the same VideoSessionLink adapter over
sunlight-ui-media. Neither MJPEG engine exposes a writable gain or rate,
a playlist or seeking. The contract defaults of 1 for rate and volume
are not measurements of an audio stream. Replacing a Scene file drops
its old registration. Rabbit never passes the page, title, URL, source,
credentials, element ID or poster into the adapter. The title is always
`Browser video`. A document or source change, controls removal or tab
destruction drops the link. Existing preload and same-origin rules still
govern loading. Preload alone creates no session. No DOM API was added.

## Identity and artwork

The trusted path starts at embedded executable selection. The kernel
records a bounded basename for immutable images and clears it on image
replacement. The broker reads it for the authenticated PID and address-space
generation after a visibility and revision check. The CLI asks the libc
Application Catalog resolver for an exact executable match. The system
Scene manifest supplies its canonical ID, display name and bundle-relative
icon. The existing native application registry supplies the other two
names and Horizon keys. The CLI reports references, without opening files.
An unknown image falls back to the PID and generation and a generic icon.
An arbitrary SunApp cannot claim a built-in identity through state metadata.
There is no general installed third-party bundle binding.

An EmbeddedCover reference is scoped to the session and track. It means
Melody has a decoded cover in its existing view. Remote retrieval is
unavailable. The fallback Music and Film values are placeholders. Never
resolve publisher labels as paths, markup or remote resources.

## Independent controller

Run `sunlightctl media` in a Terminal belonging to the same Account login
as the player. A second SSH login has its own Account scope. Each invocation
runs in a separate native process. The embedded utility has only the media
controller role on this interface. The normal service management restrictions
still apply. Use decimal IDs printed by list. Values below are examples.

```sh
sunlightctl media list
sunlightctl media watch
sunlightctl media status ID
sunlightctl media play ID
sunlightctl media pause ID
sunlightctl media play-pause ID
sunlightctl media stop ID
sunlightctl media next ID
sunlightctl media previous ID
sunlightctl media seek ID -1000000
sunlightctl media position ID TRACK 3000000
sunlightctl media volume ID 0.65
sunlightctl media shuffle ID true
sunlightctl media repeat ID one
```

Seek is a signed offset in microseconds. Position takes a track token and
absolute microseconds. Repeat accepts off, one and all. Shuffle accepts
true and false. List and status report extrapolated monotonic position
and the revision. Watch prints invalidations and reconciles the authorized
set, including coalesced events. Unknown and inaccessible IDs both return
Missing. A lost reply never causes automatic command replay.

## Delivery and recovery

A short-lived sender could exit after SEND and before TAKE. Live-peer
validation would then discard its command. The CLI now remains alive until
its mailbox slot clears. A cleared slot alone does not confirm
decoder success. Check status or watch for the result.
An unresponsive live provider can leave the sender waiting.

The original NotifySend stub provides no usable delivery guarantee. The
new broker-specific sequence and wait operations compare and park atomically
under the scheduler lock. A subscriber samples the sequence before JOIN.
An edge arriving before WAIT makes the comparison fail immediately.
Commands, event payloads and masks remain in Ring 3. Other operations,
process generations and Account epoch checks are unchanged.

Players compare the sequence during their existing UI updates. A signal
does not interrupt a Display call. Command latency therefore includes the
existing UI tick and any modal interaction. The broker never receives a
position ticker. State uploads remain synchronous and can delay UI work
during slow IPC. A changed seek epoch publishes a discontinuity. A watch
rescan retries conflicted reads and never combines blocks from two revisions.
Provider death wakes listeners for revalidation. A new broker announces
readiness. Providers rediscover, reconcile an ambiguous commit against
their own live registrations and replace missing handles. A sustained
outage suppresses further discovery after a failed retry until a new edge.
The table still holds 16 sessions with a four-session limit per owner,
eight uploads and 16 subscriptions. Further elements retain local playback.

## Hosted evidence

* The release registry and broker tests exercised codec, role checks,
  cross-session denial, coalescing, queue limits and retirement. A separate
  provider test counted no IPC across 999 position-only changes and checked
  seek acknowledgement, replacement and broker restart.
* The isolated Scene test used the pinned First Light derivative. It
  painted 360 frames in 15.00017 seconds with zero reported drops. The
  resource test returned to two tasks and four descriptors after 20
  cycles. These Linux tests bypass native IPC.
* All 69 Rabbit binary tests passed with loopback available, including
  active and paused pictures, removal, reload, replacement, cancellation
  and invalid HTTP responses. The initial sandbox run denied six loopback
  listeners. The media gallery used the repository's checksum-pinned
  fixture server. The shared link test checks private labels, distinct
  tokens, background play denial and unsupported commands.
* Melody had 25 passes and two failures both before and after the integration.
  The recursive scan expects filename fallback despite the WAV's embedded
  Sunlight Audio Sample title. Both bundled MP3s have only audio streams
  according to ffprobe. The JPEGs exist separately, while the test expects
  embedded cover bytes. The synthetic ID3 cover test passes. The assets,
  parser and library assertions remain unchanged.

## Measurements

The release broker suite passed five tests. The hosted media registry
grew from 11,016 to 11,040 bytes, the three callback pointers. A release
run drained 1,000 committed invalidations in 47,424 ns total. A separate
debug run passed all eight media tests, including the provider test.
Golden Fish release 0.3.12303-alpha.3 measured each gallery video at
320×180 and passed 17 supported fixtures. This change touches controller
integration only. It does not change rendering references.

The same First Light canvas test ran in two cached Linux debug binaries.
The earlier binary predates this work but has no verified source revision.
The host also had compiler load. CPU samples use 100 ticks per second and
private memory samples use smaps_rollup at approximately 100 ms intervals.

| Scene measurement | Earlier | Integrated |
| --- | ---: | ---: |
| Elapsed seconds | 14.99949 | 15.00142 |
| Decoded / painted / dropped | 360 / 360 / 0 | 360 / 360 / 0 |
| CPU ticks, user + system | 90 | 82 |
| Peak sampled private KiB | 4104 | 4132 |

These observations do not measure native IPC overhead. No statistically
significant performance change can be inferred from this pair.

## Disposable DevVM

The fresh installation used its own disk, firmware and SSH state under
a temporary SUNLIGHT_VM_DIR. The baseline image booted from the installed
disk. Its Melody session probe played the six-second sample, reached
405 ms, paused at 427 ms, sought to 3,000 ms and stopped at zero. The
scheduler released 531 user frames and ten page tables. This probe uses
its own controller, so it only establishes the baseline.

Generation 1 ran the integrated players with four TCG CPUs, 2 GiB and HDA
with a null sink. DevVM verified the running payload and SSH. The build
receipt records a dirty tree because qualification documentation was in
progress. The terminal and players shared a graphical root login. A
separate UID 1000 PTY received Missing when requesting Scene status or
sending Play to Rabbit. One attempt to send multiple commands together
lost the SSH connection. Individual interactive commands succeeded.

| Launch request to first visible window | Guest milliseconds |
| --- | ---: |
| Melody | 2400 |
| Scene | 1280 |
| Rabbit | 1960 |

* Scene played the installed five-second sample via the Run dialog. Local
  replay and pause produced revision 5 at 708,000 µs. External play
  advanced the UI. A separate pause during replay stopped the picture at
  2,583,000 µs. Next returned Unsupported.
* The repository's loopback media gallery played First Light in two
  Rabbit tabs. Switching paused the first at 10,500 ms. A controller
  listed both tabs and Scene together. The second tab finished in
  15,200 ms with 360 frames decoded, 359 published, one dropped and
  81 painted. Closing that tab left the first paused with Play enabled
  again. External Play resumed at an observed 10,750 ms. That pass
  finished with five dropped frames and 44 paints. Published and painted
  counts differ under TCG. Scene stayed paused.
* Melody played from All Tracks and advanced to Catch the Sunlight.
  A PCM submission timed out under load. The null sink cannot establish
  audible continuity. The first generation revealed an intermittent
  stalled watch and sender after an applied command. The original wait
  requested a timer reschedule and a subsequent sequence read could
  disarm the wait. Generation 2 requests immediate parking after SYSRET
  and preserves the armed bit until wake or interruption.
* After closing the two terminals and three players, guest telemetry
  returned to 43 tasks, 124 descriptors, one pending request and one
  deferred reply, matching the desktop sample before launching them.
  Private bytes were 106,618,880 before and 106,622,976 after. These are
  whole-guest totals. All three player processes were reaped and the guest
  completed ACPI S5.

[Scene play](SUNMEDIA-BUS-01/scene-remote-play.png) ·
[Scene pause](SUNMEDIA-BUS-01/scene-remote-pause.png) ·
[Three sessions](SUNMEDIA-BUS-01/concurrent.png) ·
[Tab removal and unsupported command](SUNMEDIA-BUS-01/rabbit-close.png) ·
[Rabbit resume](SUNMEDIA-BUS-01/rabbit-resume.png)

### 512 MiB

Generation 2 verified the boot, hashes and user PTY. Twenty consecutive
`sunlightctl media-test` processes completed successfully and were reaped.
The probes include Unicode labels and deliberately abandoned slots. They
are protocol lifecycle tests, separate from graphical playback. Combined
registration time was 110 ms, 80 admissions totaled 40 ms and all drains
fell below the 10 ms clock resolution. The controller Terminal failed a
16 MiB mapping after 3,871 of 4,096 requested pages. Melody still opened,
played and advanced locally. Its process released 468 frames and ten page
tables. The guest shut down via S5. Independent desktop control at 512 MiB
remains unqualified.

[Melody playing](SUNMEDIA-BUS-01/melody512.png) ·
[Automatic advance](SUNMEDIA-BUS-01/melody512after.png)

### Generation 2 at 2 GiB

The same installation booted the verified second payload again. A watch
in Terminal (controller PID 52) was waiting before Melody launched.
It reported registration and then the transition from Sunlight Audio
Sample to Catch the Sunlight. A PCM submission timeout also occurred on
this build. After local playback restarted, two independent commands
(PIDs 63 and 64) exited with zero. Pause produced revision 7 at 58,478,000 µs.
A relative seek of +10,000,000 µs produced revision 8 at 68,478,000 µs.
The paused player displayed 1:08. The later capture shows that revision
behind the player. Some earlier injected keystrokes were lost under TCG
load, leaving usage or error text visible in Terminal. Spaces sent with
Melody focused also triggered local playback changes.

During playback, `sunlightctl restart sunbus` replaced PID 28 with PID 66
(ready in 50 guest ms). The watch remained open. It replaced session
120259084296 with 283467841538 at revision 1, reporting the same track
token 8 at 42,459,000 µs. It subsequently observed revisions 2 and 3,
then a removal mask of 2 at revision 4 after Alt+F4. Querying the old ID
after closure returned Missing. The scheduler reaped Melody, the watcher,
both Terminal processes and the short-lived controllers. VFS reported zero
descriptions and references before ACPI S5. DevVM confirmed stopped.

[Track change](SUNMEDIA-BUS-01/watch-changes.png) ·
[Pause](SUNMEDIA-BUS-01/paused.png) ·
[Seek UI](SUNMEDIA-BUS-01/melody-seek.png) ·
[Seek revision and local playback](SUNMEDIA-BUS-01/resume.png) ·
[Broker restart](SUNMEDIA-BUS-01/restart.png) ·
[Watch recovery](SUNMEDIA-BUS-01/rejoined.png) ·
[Player removal](SUNMEDIA-BUS-01/removed.png) ·
[Old ID](SUNMEDIA-BUS-01/stale.png)

### Remaining qualification

The guest runs cover different subsets. Scene and Rabbit need a repeat on
the final wait implementation. There was no simultaneous three-application
run, full per-player transport matrix, forced browser death or native
navigation and replacement matrix. The protocol probes cover stale tracks
and Unicode separately from real library playback. There were no 20-cycle
graphical runs. A terminal closing after Ctrl+C does not measure live
subscription occupancy. Broker recovery was observed once with Melody.
The PCM timeout, delayed watch output and 512 MiB allocation failure need
further investigation. Native matched startup, control and wake latency,
idle and active CPU, private memory, audible continuity and video timing
comparisons remain open. No controllable gain, rate, poster retrieval or
background playback was added to the video engines.
