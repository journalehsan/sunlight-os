# VORTEX-MEDIA-01

[Results and build identity](VORTEX-MEDIA-01-results.json) · [SunBus contract](../media/SUNMEDIA-BUS-01.md)

## Smart Bar and input

Vortex owns the indicator, overlay, interaction state and one selected thumbnail.
The existing right-to-left allocator places media after reserving the clock,
keyboard, metrics, volume, network and notifications. It uses the remaining
space between the cluster and the brand, with a 150 px ceiling, a measured
Inter label and an icon-only fallback. An empty directory removes the hit
target. The popup uses the same clipped overlay list and popup material as
Calendar, Sound, Notifications and Keyboard. It leaves calendar Tasks,
notification history, device volume and layout selection with their owners.

Click the indicator to open or dismiss. Use Sound to hide or restore the indicator. The sun toggles the popup between the official light palette and the inherited shell theme for this login. The desktop currently starts dark. Escape and outside clicks dismiss.
Choose **Icon only** or **Show title** to persist the mode. The per-user
file `~/.config/vortex-shell/media` accepts `title` (default), `compact` or
`hidden` at shell startup. Hidden suppresses the visual surface. Media key
selection remains active.

The header activates an existing Display window after checking the selected
owner PID and generation. It cannot navigate to a particular browser tab.
The icon and name come from the authenticated executable via Application
Catalog. Only bundled identity assets are mapped. Unknown sources use the
session identity and generic icon. Numbered rows distinguish private tabs.
The selector pages three at a time. Tab and vertical arrows move focus,
Enter activates buttons, horizontal arrows adjust focused sliders and Space
toggles playback. Set 1 extended 10, 19, 22 and 24 hex are routed once on
make by Display after SUNINPUT, authorization and lock handling. Unextended
letters stay with normal layout processing.

## State and control

On the ordinary shell tick, sample the existing peer sequence before joining
SunBus. Initial discovery and edges enumerate the authorized directory.
Read changed handles using revision-checked snapshots. Reuse unchanged
state, resolve the executable at the same revision and swap the complete
list only after success. This also handles a quiet JOIN after a player exits.
A racing revision schedules a fresh scan. A failed endpoint receives one
delayed recovery attempt, then waits for a new edge. A new broker assigns
new IDs. Commands are never replayed.

An explicit session ID wins while present. Otherwise playing sessions rank
first, then latest provider sample and ID. A change of session or track
cancels the press and drag. Position uses the authoritative monotonic sample,
rate and duration. Visible changes in elapsed seconds or progress pixels
request a redraw while playing. An idle tick makes no position RPC. Command
admission does not update the displayed player state. Dragging previews
locally and release sends one track-bound SetPosition or SetVolume.
The player may reject an admitted request later. The protocol provides
no decoder error reply for that case.

| Provider | Advertised controls | Artwork |
| --- | --- | --- |
| Melody Mina | Play, pause, stop via key, previous and next when available, seek when enabled, stream volume, shuffle, repeat | Embedded cover or official companion JPEG for two tagged album tracks |
| Sunlight Scene | Play, pause, stop via key | First available decoded video picture |
| Rapid Rabbit | Foreground play, pause, stop via key | Neutral video symbol. Document pixels, URLs and posters remain private |
| Future compatible session | Same capability checks and authenticated interface | Shared sample if provided, otherwise placeholder |

No D-Bus adapter, Helios translator, additional media engine or playback
service is involved. No gain, seeking or playlist operations were added to
the MJPEG players.

## Artwork

Two optional SunBus operations transfer a single immutable 24×24 RGB565
sample. The provider downsamples an already decoded picture with letterbox
padding. Melody uses Sunlight UI's dimension check and decoder in its player
process. Scene samples its existing BGRA copy. No image codec, arbitrary
file lookup or network client runs in Vortex for media artwork.

The owner writes at most eight ordered two-word chunks per sync, scoped
to handle revision. Each of 16 broker entries reserves 1,152 bytes for
pixels. Readers must pass the same visibility and revision checks as for
metadata. Completion emits a metadata invalidation. Partial samples are
invisible. Track or reference replacement clears the published length.
The open shell expands one sample into a 2,304-byte ARGB buffer and draws
it with Canvas. Switching or closing releases that buffer. Readback uses
36 synchronous four-word RPCs on a cache miss. An interrupted upload can
leave the placeholder until a new track or registration. The low resolution
limits fine detail.

## Qualification


**Partial.** All captures below are native QMP screendumps from the
`scene` VirtIO scanout. The previously disposable SUNMEDIA-BUS-01 install
ran four TCG CPUs, UEFI, HDA and a null sink. DevVM verified installed boot,
staging and running payload identity and the independent SSH user PTY on
each generation. No production disk or protected workspace VM was deployed.
The graphical login and all controllers shared one Account session.
The runs used `SUNLIGHT_UI_AUDIO_DIAGNOSTICS=1`. Build IDs and test counts
are in the JSON. Results belong to the indicated builds.

### Generation 3 at 2 GiB and 1280×800

* Melody registered after selecting All Tracks. Playback of Leave a Little
  Sunlight On showed the supplied companion image, title, artist and album.
  Space paused it at 3 s. SetVolume changed 68% to 44% in both views.
  A drag submitted 102,324,000 µs. The player preview led the authoritative
  position during the long MP3 seek. Later both showed 1:43 during playback.
  Multiple PCM submission timeouts removed the session. Audible continuity
  is unqualified.
* Scene replayed the installed five-second sample and paused at 2.042 s.
  Its thumbnail used a real decoded frame. The selector showed Scene and
  Melody together.
* The checksum-verified local gallery served First Light to two Rabbit tabs.
  Tab switching paused the first at 2.708 s. The second completed 360 decoded
  frames with 356 published and four dropped. A popup replay then pause
  reached 4.458 s with 108 decoded, 104 published and nine painted. The
  background tab rejected play. Selecting Scene left both tab positions
  unchanged. Numbered entries and distinct playback symbols preserve the
  browser's generic title.
* A graphical Terminal restarted SunBus from PID 38 to 73. The list showed
  three new handles with the three prior positions. Vortex dropped the
  obsolete selection and resumed the foreground browser session. Closing a
  tab and the applications removed the indicator. The scheduler reaped all
  three players.

[Indicator](VORTEX-MEDIA-01/indicator.png) ·
[Melody artwork](VORTEX-MEDIA-01/melody-check.png) ·
[Pause](VORTEX-MEDIA-01/melody-paused.png) ·
[Volume and resumed position](VORTEX-MEDIA-01/melody-resumed.png) ·
[Scene playing](VORTEX-MEDIA-01/scene-run.png) ·
[Scene paused](VORTEX-MEDIA-01/scene-pause.png) ·
[Rabbit playing](VORTEX-MEDIA-01/rabbit-playing.png) ·
[Two tabs](VORTEX-MEDIA-01/rabbit-paused.png) ·
[Manual selection](VORTEX-MEDIA-01/manual2.png) ·
[New directory](VORTEX-MEDIA-01/restart.png) ·
[After restart](VORTEX-MEDIA-01/post4.png) ·
[After exit](VORTEX-MEDIA-01/remove.png)

### 512 MiB and 800×600

Generation 4 added the popup palette switch, Sound visibility action and
text Enter handling. Next advanced from the sample through Catch the
Sunlight to Leave a Little Sunlight On. Play/Pause, Stop, Previous and Next
were submitted via QEMU Set 1 extended keyboard input. This includes
delivery with the popup closed. No physical multimedia keyboard or USB
consumer-control report was tested. Shuffle and playlist repeat produced
new revisions. Both indicator modes, hiding and restoring from Sound,
Calendar, Notifications and Keyboard opened at this size. Melody's own
window extended below the screen. The popup fit.

Generation 5 retained Display's window inventory and widened the repeat
label. A WAV drag from near halfway to 4.026315 s made one SetPosition
call on release. Revision 3 showed 4 s in both views. Play produced PCM
submissions, crossed the track boundary and advanced to Catch the Sunlight.
Display raised Melody, although the popup remained after a late reply.

[Dark](VORTEX-MEDIA-01/small-pop.png) ·
[Light and compact](VORTEX-MEDIA-01/light-art.png) ·
[Hidden](VORTEX-MEDIA-01/hidden.png) ·
[Restored](VORTEX-MEDIA-01/visible.png) ·
[Next](VORTEX-MEDIA-01/next.png) ·
[Previous](VORTEX-MEDIA-01/keyprev.png) ·
[Drag](VORTEX-MEDIA-01/preview.png) ·
[Acknowledged seek](VORTEX-MEDIA-01/final-ack.png) ·
[Playing](VORTEX-MEDIA-01/final-wav.png) ·
[Advance in light mode](VORTEX-MEDIA-01/final-play.png)

Generation 6 dismissed the overlay when dispatching a validated source
activation. Display logged the raise, the shell reported the popup closed
and the selected Melody window became active. Reopening and playing the
WAV produced a PCM submission and revision 2. Pause reached revision 3
with both surfaces showing 2 s. After closing Melody the scheduler reaped
both tasks. The guest completed ACPI S5 and its previous hardware settings
were restored.

[Source action](VORTEX-MEDIA-01/last-header.png) ·
[Activated](VORTEX-MEDIA-01/last-activated.png) ·
[Playback](VORTEX-MEDIA-01/last-play.png) ·
[Paused](VORTEX-MEDIA-01/last-light.png)

## Timing and resource evidence

Measurements use the guest monotonic clock with 10 ms observed granularity.
Opening ends at popup draw completion, before scanout. Edge times begin at
sequence observation, excluding time waiting for the next shell tick.
Command samples end at a matching later revision drawn while open.
Unrelated revisions can confound that proxy. The numbers below use the
player transitions checked in the guest. The full sequence and scope are
recorded in JSON.

| Observation | Result |
| --- | --- |
| Generation 3 opening, seven samples | 10–190 ms, median 20 ms |
| Generation 3 observed edge to draw, 16 samples | 10–940 ms |
| Generation 3 Scene play / pause | 530 / 350 ms |
| Generation 3 Rabbit replay / pause | 2,290 / 1,340 ms |
| Generation 3 Melody volume | 610 ms |
| Generation 5 Melody WAV seek / play | 380 / 490 ms |
| Generation 3 Melody JPEG inspect and decode | 10–20 ms |
| Generation 3 thumbnail read and expansion | 10–110 ms |
| Generation 4 five consecutive popup draws after opening | 20, 10, 10, 10, 10 ms |

Whole Vortex averaged 0.442% of machine CPU across ten one-second
telemetry observations with Melody paused and the popup closed on generation
4. These include repeated telemetry samples. The observed shell heap returned
from 427,457 to 425,153 requested bytes after the five cycles. The difference
matches one 24×24 ARGB allocation. Whole-guest private memory stayed at
102,662,144 bytes, 45 tasks and 131 descriptors in the sampled window.
Generation 3 before launch and after all players exited recorded 106,713,088
private bytes, 43 tasks and 124 descriptors at both endpoints. Shell heap
requests rose from 411,462 to 448,721 bytes across the full run including
application icon caches. The Vortex process private counter returned zero
and is unusable. There is no isolated widget CPU measurement, matched idle
baseline, sustained idle threshold verdict or hardware latency claim.

## Regression scope

The focused controller, thumbnail, overlay and keyboard tests passed.
A broader Vortex run passed 72 of 73 tests. The unchanged sidebar starts
with telemetry unavailable and its missing-first-sample test expects a
change on the first empty observation. Melody's library suite passed 25 of
27 with the same two known SUNMEDIA-BUS-01 failures around WAV title
fallback and missing embedded MP3 covers. Companion images are resolved
in the player. The library parser still reports no embedded cover.
The native Melody binary is not a Linux test harness. The Display tests
need the Sunlight UI app feature for damage publication.

The tests cover different subsets on each build. No complete matrix was
rerun after the last focus correction. There was no simultaneous session
from all three player applications, physical key test, forced subscriber
eviction, exhaustive Tasks interaction, playlist-order validation or
real Helios application run. Reconnection was exercised by broker
replacement. The system-wide shell theme remains dark. The popup light
switch is local to the media surface.
