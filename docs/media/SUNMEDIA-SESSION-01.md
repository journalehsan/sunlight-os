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

## Qualification on 2026-12-29

**Partial qualification.** The [ledger](SUNMEDIA-SESSION-01-results.json)
includes raw measurements, guest identity, negative results and limits.
The implementation under test was 013f39c73. Generation 5 of the isolated
SUNBUS-01 guest matched expected, installed and running hashes. The guest
used 4 vCPUs, KVM, 2 GiB and HDA with a null sink. It shut down via ACPI S5.
The canonical VM and incident disks were left untouched.

```sh
cargo check --offline -p sunlight-media-session --no-default-features --target x86_64-unknown-linux-gnu
cargo test --offline --release -p sunlight-media-session -p sunbus --features sunlight-media-session/native --lib --target x86_64-unknown-linux-gnu -- --nocapture --include-ignored
cargo test --offline --target x86_64-unknown-linux-gnu -p melody-mina --lib controller::tests
```

All six media tests, five SunBus tests and seven controller tests passed.
Hosted tests use synthetic peers with the real codec and dispatcher.
The full Melody library suite had 25 passes and two failures. Both
reproduced with the original fca1d3677 manifest and library source.
The WAV title was Sunlight Audio Sample instead of alpha and an expected
embedded MP3 cover was absent. The library and assets were unchanged.

For native testing use an isolated installed guest with SUNLIGHT_VM_DIR
set and run tools/vm/dev.sh update --headless, verify and version. Keep
the user PTY and desktop login separate.

1. Run `sunlightctl media-test` in the user PTY. It exercises two sessions,
   Persian text and emoji, rejection, transport changes, seek, stale reads
   and deregistration. Each process leaves a session and subscription behind.
   Seventeen consecutive runs succeeded against 16 slots. PIDs 61 through
   77 were reaped with 28 user frames and eight page tables each.
2. Run `melody-mina --session-test`. The built-in six-second WAV reached
   405 ms, paused at 448 ms, acknowledged the midpoint at 3,000 ms and
   returned to Ready at zero. The scheduler reaped the worker group and
   released 531 user frames and ten page tables for PID 50.
3. Start `sunlightctl media-test hold` as UID 1000. From the root desktop
   Terminal run `sunlightctl media-test inspect ID` with that live ID.
   Enumeration omitted the session and Play returned Missing. This checks an
   ordinary application across logins. Hosted tests also exercise SHELL and
   PANEL authorization. Run `sunlightctl restart sunbus` in Terminal, then
   press Enter in the waiting PTY. The same provider saw Joined, rejected
   the old ID and registered a new snapshot after PID 39 became PID 59.
4. With `sunlightctl stop sunbus` confirmed in Terminal, the Melody probe
   reported Offline and deliberately returned failure for remote control.
   Local playback advanced from 384 to 835 ms and stopped at zero.
   `sunlightctl start sunbus` restored service as PID 86. A fresh user
   probe passed. The SSH connection had closed after the cleanup series
   and was reopened for this outage check.
5. Run `sunlightctl media-test idle` to compare stable telemetry samples.
   Both intervals (3.05 and 3.26 seconds) recorded zero broker CPU time
   and a constant 13 pages. This measures the whole process while idle.
   The hosted registry occupies 11,016 bytes, including staging and queues.

### Latency

Generation 4 reported Offline for both logins with a 20 ms deadline even
though the supervisor reported ready. Its first automatic SSH verification
timed out and the subsequent verification matched staging. Generation 5
allows 500 ms per IPC call and distinguishes discovery and request failures.
The earlier failure stage is unknown. Applications should run this bounded
multi-call transport outside the audio worker and rendering hot path.

Across 20 native probes, 20 registrations totaled 370 ms, 80 command
admissions totaled 140 ms and 20 registration drains totaled 100 ms.
The clock advanced in observed 10 ms steps. Most individual drains were
below resolution and one measured 90 ms. Avoid inferring precise individual
latencies from those totals. These are pull measurements after commit.
The hosted release run measured 1,000 property drains in 156,677 ns total
and 1,000 registrations in 4,125,922 ns total, excluding kernel and wake
costs. Neither run measures time to an unsolicited consumer wake.

The native positive path uses a provider and controller in the same process.
Independent controller processes with desktop roles, browser integration,
audible output and delivery to a sleeping player remain unqualified.

## SUNMEDIA-BUS-01 follow-up

The original measurements and qualification limits above describe the
original build. See [the integration report](SUNMEDIA-BUS-01.md) and its
[separate ledger](SUNMEDIA-BUS-01-results.json) for the application links,
native controller, delivery changes and current limits.

Two compatible operations extend the register protocol. IMAGE (14) takes
id, revision, 0, 0 and returns the verified embedded basename padded to 24
bytes in three little-endian words, then zero. An unverified image returns
zero bytes. PENDING (15) takes id, 0, 0, 0 and reports whether the caller
itself still owns the queued command. It grants no access to another
sender's request. Both operations check session visibility. Artwork value
3 denotes an existing provider-local cover for the current session and
track. It carries no path or right to fetch bytes. Old decoders may reject
this new enum variant. Deploy clients and broker together.
