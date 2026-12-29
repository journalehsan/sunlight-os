# SUNMEDIA-SESSION-01

[Qualification ledger](SUNMEDIA-SESSION-01-results.json) · [MPRIS mapping](MPRIS-COMPATIBILITY.md)

## Architecture audit

```mermaid
flowchart LR
    SM[Session Manager] --> A[Account session]
    A --> K[Kernel IPC provenance]
    K -->|badge and live membership| B[SunBus in Ring 3]
    D[sunlightd] -->|supervises| B
    C[Controller] <-->|query, enqueue, drain| B
    P[Application] <-->|register, publish snapshot, take| B
    P --> M[Sunlight Media]
    M --> AU[audio.v1]
    M --> V[Video surfaces]
    CAT[Application Catalog] -. future verified icon lookup .-> C
```

* [SUNBUS-01](../architecture/sunbus/SUNBUS-01.md) has authenticated pull
  invalidations but no directory or callback wake. Add a bounded directory
  alongside the keyboard broker in the same receive loop. The service is
  optional for playback. No new daemon, timer, service name or syscall.
* Melody Mina's controller owns playback intent and seek acknowledgements.
  sunlight-media/src/player.rs owns its worker, source generation and clock.
  The explicit sample uses the same open, play/pause, seek and stop methods.
  audiod owns PCM output, master gain and HDA. A directory can describe
  multiple players even on a single-output system.
* Scene uses sunlight-ui-media Controller and MediaPlayer. Rabbit uses
  document-owned elements in rappid-rabbit/src/media.rs. Future adapters
  should unregister on source/document teardown and never export an origin,
  tab URL or script authority. Neither application changes here.
* Session Manager creates the login scope. The kernel checks the live
  pending reply, process generation and Account allocation in
  ValidateSessionCaller. Only SunBus gains the ordinary APPLICATION result.
  Nameserver lookup now allows account members to request a SunBus send
  capability. Endpoint registration remains tied to the embedded service.
  Existing keyboard publish, subscribe and manager checks still require
  their original roles. No client can supply the media peer record over IPC.
* The Application Catalog contract in ipc/src/sunapp_catalog.rs supports
  lookup by ID hash. That does not prove which package owns an IPC call.
  v1 uses PID and address-space generation, an instance label and a generic
  icon. A verified package-to-process binding is future work. Helios handles
  Linux ABI translation in compat-linux and the kernel. The future bridge
  belongs above that layer in user space.

## Contract

The no_std crate sunlight-media-session builds without IPC by default.
Enable its native feature for the register transport. Sessions is the
portable API. Command, State and Snapshot contain no endpoints.
The caller supplies monotonic microseconds at the sample instant.
Nonzero track tokens are unique within a registration and must change on
replacement. Use State::position_at for saturating extrapolation. Submit
an update on semantic changes or after a confirmed seek. A position-only
sample without a discontinuity leaves both the stored anchor and revision
unchanged.

```rust
use sunlight_media_session::{native::Client, *};

fn provider(bus: &mut Client, state: &State) -> Result<Handle> {
    bus.register(state)
}

fn on_wake(bus: &mut Client, h: Handle, live: &State, now: u64)
    -> Result<Option<Command>>
{
    bus.take(h.id)?.map(|cmd| live.resolve(cmd, now)).transpose()
}

fn controller(bus: &mut Client) -> Result<()> {
    let _change = bus.subscribe()?;
    let mut after = 0;
    while let Some(h) = bus.enumerate(after)? {
        let s = bus.snapshot(h)?;
        after = h.id;
        if s.state.can.control && s.state.can.pause
            && s.state.status == PlaybackStatus::Playing {
            bus.send(h.id, Command::Pause)?;
        }
    }
    bus.unsubscribe()
}
```

After the engine acknowledges a command, replace the handle with
`bus.update(h, &state, seeked)?`. Call `bus.unregister(h.id)?` on close.
The application serializes track changes with final command validation.
The single command slot returns Busy on contention. Admission and delivery
both check capabilities and SetPosition. Delivery consumes the command.
Timeout can lose a reply. Never automatically retry a mutation.

```mermaid
sequenceDiagram
    participant P as Player
    participant B as SunBus
    participant C as Controller
    C->>B: Join, enumerate and read
    P->>B: Commit revision 1
    C->>B: Drain on activity, read revision 1
    C->>B: Send SetPosition
    P->>B: Take on application wake
    P->>P: Validate live track, apply, observe seek completion
    P->>B: Commit revision 2 with discontinuity
    C->>B: Drain and fetch new anchor
```

## Authorization and recovery

Ordinary processes see only their own registrations. Control Panel and
Vortex roles have read and command access within the identical Account
session ID and epoch. No controller role can modify another owner's
snapshot, consume its queue or unregister it. Unknown and invisible IDs
both return Missing. The broker revalidates owners, queued senders,
uploads and subscriptions on authenticated traffic. Dead slots can remain
while idle and hold no resources outside the table. Explicit unregister
emits a removal at the next revision.

IDs combine the boot-local broker PID (32 bits) and a non-wrapping serial
(32 bits). They are stable for the registration. On failure discard the
endpoint, rediscover on the next activity, resubscribe and enumerate again.
On Missing after broker replacement, republish current player state with a
fresh registration. On Conflict repeat enumeration and snapshot reads.
Check for an existing registration after an ambiguous commit timeout.
Do not persist IDs across boots. On broker loss, the playback worker and
local controls have no dependency on the directory. Remote control waits
for recovery. There is no unsolicited wake of a sleeping player in v1.
Drain on existing application events, never on a position timer.

Treat all labels as untrusted plain text. Each field holds 64 UTF-8 bytes.
The decoder rejects invalid UTF-8, noncanonical padding, control characters,
bidi overrides and isolates, slash and backslash paths and common URL forms.
Use public metadata only. Filtering cannot detect every secret. Never derive
a file open, executable, URI or markup from a label. Artwork is limited to
None, Music and Film placeholders and carries no resource authority.

## Native protocol and events

Each request/reply uses four u64 words, zero transferred capabilities and
the existing sunbus endpoint. Add the operation number to 0x534d0100.
Unused words are zero. Responses use 12 for success and 13 for Error in
word zero. Only IPC requests carry state. Notifications contain no text,
artwork, frames, PCM, commands or timestamps.

| Operation | Request words | Success |
| --- | --- | --- |
| 1 BEGIN | id, expected revision, seeked, 0 | owner-bound upload token. Zero id and revision register |
| 2 PUT | token, sequential index, two data words | empty |
| 3 COMMIT | token | id, revision after atomic validation |
| 4 LIST | exclusive lower ID bound | next visible id, revision or zero |
| 5 READ | id, revision, block | four state words |
| 6 OWNER | id, revision | PID, generation, session, epoch |
| 7 SEND | id, opcode, arguments 1 and 2 | accepted |
| 8 TAKE | id | opcode and two arguments or zero |
| 9 JOIN | empty | code, id, revision, topic mask |
| 10 LEAVE | empty | empty |
| 11 REMOVE | id | empty |

One staged upload per peer. The directory holds 16 sessions, at most
four per peer, eight uploads and 16 subscriptions. See native.rs for
the canonical 36-word encoding, 18 PUTs and nine READs. Revision checks
prevent mixed reads. Command tags 1–12 follow Command declaration order.
Signed values and f64 travel as raw bits. SetPosition carries track first.

| Bit value | Topic | Trigger |
| --- | --- | --- |
| 1 | media.session.registered | new visible session |
| 2 | media.session.removed | unregister or owner retirement |
| 4 | media.properties.changed | changed exposed properties excluding Position |
| 8 | media.playback.changed | status transition |
| 16 | media.metadata.changed | any metadata change |
| 32 | media.position.discontinuity | acknowledged non-linear position change |

JOIN codes are 0 quiet, 1 joined, 2 resync and 3 event. A single pending
event merges masks for the same ID at its newest revision. Multiple IDs
produce resync. On join, loss, gaps or resync fetch the authorized set.
Read the latest snapshot on change. This is a lossy invalidation protocol.
