# SUNMEDIA-SESSION-01 and MPRIS 2

The normative references are the freedesktop.org [entry point](https://specifications.freedesktop.org/mpris/latest/), [root interface](https://specifications.freedesktop.org/mpris/latest/Media_Player.html) and [Player interface](https://specifications.freedesktop.org/mpris/latest/Player_Interface.html). Version 1 implements a native semantic subset. There is no D-Bus service, marshaller, name ownership or interoperability claim.

## org.mpris.MediaPlayer2

| Standard member | v1 projection |
| --- | --- |
| Identity s | Verified embedded application display name where available, otherwise Snapshot::identity() |
| DesktopEntry s | Native catalog ID and icon reference are available for known images. Omit DesktopEntry without a matching desktop file |
| CanQuit, CanRaise, HasTrackList b | false |
| Quit(), Raise() | Unsupported. Leave window and process lifecycle to Display and Session Manager |
| Fullscreen, CanSetFullscreen b | Omit optional properties |
| SupportedUriSchemes, SupportedMimeTypes as | Empty arrays. No remote open operation |

## org.mpris.MediaPlayer2.Player

| Standard member | Native meaning |
| --- | --- |
| PlaybackStatus s | Playing, Paused, Stopped |
| LoopStatus s, Shuffle b | None, Track, Playlist and boolean. Expose optional writes only with looping and shuffle support |
| Rate, MinimumRate, MaximumRate d | Finite f64 multiples of real time. Bounds include 1. Negative rates require reverse support. A zero write requests Pause and never persists zero |
| Volume d | Finite linear player volume, unity at 1. Negative writes become zero. Values above unity allowed. Independent of system gain |
| Position x | Read-only i64 microseconds. Extrapolate while playing. Re-anchor after transitions, rate changes and seeks |
| CanControl b | Immutable during registration. When false all other controls must be false |
| CanPlay, CanPause, CanGoNext, CanGoPrevious, CanSeek b | can.play, pause, next, previous, seek. Describe availability independently of the current pause state |
| Metadata a{sv} | Empty for track zero. Otherwise map the fields below |
| Play(), Pause(), Stop() | Same named commands. Provider resumes or starts, holds current position, or stops and resets respectively. Already satisfied requests have no effect |
| PlayPause() | Requires pause support. Resolve against live status and require play support when starting |
| Next(), Previous() | Provider advances or goes back using its queue, shuffle and repeat policy, retaining paused or stopped state |
| Seek(x) | Signed relative microseconds. Clamp before start. Beyond known end request Next or stop at terminal track. Provider handles repeat and unknown duration |
| SetPosition(o,x) | SetPosition(track, absolute_us). Check current track at admission, delivery and application. Reject negative or past-end values |
| OpenUri(s) | Unsupported. No URI admission or delegation |
| Properties.Set | SetVolume, SetRate, SetShuffle and SetLoopStatus. Other properties read-only |

A nonzero native track token maps to a session-local object path such as
`/org/sunlight/Media/s42/t7` for mpris:trackid (o). Never reuse a token for
a different queue entry. Imported paths require a per-owner lookup table.
Map duration to mpris:length (x, microseconds), title to xesam:title (s),
artist to a singleton xesam:artist (as) and album to xesam:album (s).
Omit absent keys. Multi-artist round trips are lossy in v1. Omit mpris:artUrl
and xesam:url. Native artwork is a public placeholder or a local cover reference scoped to the session and track. Neither conveys a URI.

## Signals and errors for a future adapter

Subscribe before enumeration. For a properties invalidation fetch the
revision, diff the previous snapshot and emit org.freedesktop.DBus.Properties.PropertiesChanged
with the Player interface, changed variant map and invalidated names.
Exclude Position and CanControl. For discontinuity emit Seeked(x) with the
new anchor. An ordinary tick never generates either signal. Native
coalescing can lose a seek anchor. A bridge needing exact signals must
retain provider acknowledgements and ordered seek records before export.

| Native outcome | Proposed D-Bus treatment |
| --- | --- |
| StaleTrack or out-of-range absolute seek | Successful no-op |
| Unsupported | No-op for methods specifying no effect, NotSupported where errors are allowed including unavailable PlayPause, PropertyReadOnly for immutable properties |
| Invalid | InvalidArgs |
| Denied | AccessDenied |
| Missing | UnknownObject or NameHasNoOwner after instance loss |
| Conflict | Re-read properties. Never replay a relative operation automatically |
| Busy, Full | LimitsExceeded |
| Offline | NoReply |

Errors use the org.freedesktop.DBus.Error namespace. Native send acknowledges
queue admission only. A bridge must correlate completion with provider
acceptance before treating a property write as committed.

## Native application coverage

[SUNMEDIA-BUS-01](SUNMEDIA-BUS-01.md) connects Melody transport, queue,
per-stream gain, repeat, shuffle and seek to the controller used by its UI.
The native MJPEG sessions expose transport and a fixed rate of one. They
have no gain, playlist or seek controls. Browser sessions publish no URL,
origin, tab title or page metadata. Background tabs retain the existing
pause policy. The CLI waits for mailbox consumption. A subsequent snapshot
or event is needed to confirm the resulting engine state.

## Roadmap

1. Implement Sessions over a Linux session bus. Follow unique name owners,
   invalidate cached paths on owner replacement, scope subscriptions to the
   authenticated login and convert variants with length and type checks.
2. For Helios, authenticate each Linux peer through its actual guest
   credentials and Account membership. Allocate a separate scoped proxy per
   player. Bind names to verified application IDs, never a supplied Identity
   string. Use `org.mpris.MediaPlayer2.<application>` with a suffix such as
   `.instance42` for additional players. Export both interfaces at
   `/org/mpris/MediaPlayer2`. Withdraw on disconnect or session revocation.
3. Qualify signal ordering, command completion, service loss and isolation
   against Linux clients before advertising compatibility. Keep TrackList,
   Playlists, private artwork transfer and remote URI opening separate.
