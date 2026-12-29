# HELIOS-PULSE-01 · Native PulseAudio compatibility foundation

## Pre-implementation architecture audit

The audio owner is the Ring 3 [sunlight-audiod service](../../services/sunlight-audiod/src/main.rs).
It publishes `audiod` and `audiod.capture` through the native nameserver.
[Audio v1](../../ipc/src/lib.rs) supplies discovery, master controls, single-owner PCM,
sender-scoped progress and separate capture commands. Semantic system sounds
have a separate version 1 request and bounded queue. Playback uses a 64 KiB
software FIFO and page-sized shared-memory submissions. The native format is
48 kHz interleaved stereo S16LE, left then right. ES1371 and HDA are driven
in user space with DMA rings, period polling, and device cursor accounting.
The service accounts PCM consumption by tagging DMA periods with submitted
application frames. Native system sounds are mixed separately under the
service's existing policy. [Playback and hardware notes](../audio/AUDIO_PLAYBACK_FOUNDATION_V1.md)

The first PCM submission acquires the playback queue for the IPC sender badge.
Emptying the FIFO does not release that owner. The legacy STOP command flushes
global output and clears ownership and system sound state. The API has no
atomic reservation at stream creation, isolated release, or sender-death
retirement. A gateway cannot safely use STOP on a conflict or use a status
snapshot as a reservation. Capture has a distinct single owner, an eight-period
FIFO, native open/start/read/stop/close, and hardware-dependent input and
monitor modes. The compatibility listener requires no capture capability.
[Capture lifecycle](../audio/AUDIO_CAPTURE_PHASE1.md)

Melody Mina, Scene and Rapid Rabbit use the media playback/output boundary.
That boundary submits native PCM, paces writes using sender progress and
performs teardown. Native control and regression surfaces include audioctl,
the audio boot gate, audiod's progress and queue unit tests, and the audio
memory and performance milestones.
[Media output](../../sunlight-media/src/output.rs)
[Audio performance](../architecture/sunlight-audio-perf-01.md)

Helios AF_UNIX stream connect passes kernel-owned UID and live Account session
membership to the socket registry. The production Wayland service uses a
nonblocking native listener with poll, an embedded service identity, sessiond
lifecycle and VFS-managed runtime directories. Registration under /run/user
is currently restricted to the Wayland identity and its exact session-specific
pathname. The ordinary Linux bind path does not install equivalent trusted
session admission. Reusing the unrestricted listener would violate this
milestone's admission requirements. The repository has authenticated musl
interpreter handoff, VFS-backed shared libraries and existing SunApp packaging
and runtime qualification patterns.
[Ownership](../architecture/ownership-boundaries.md)
[Wayland](helios-qt-production-wayland.md)
[Dynamic linking](helios-musl-handoff.md)
[SunApp policy](../packages/SUNAPP-FIRST-DISTRIBUTION.md)

DevVM tooling supports a separate private SUNLIGHT_VM_DIR, independently
generated UUID and loopback SSH port, installed disk, SSH state and payload
hash validation. Use its standard build, install, start and verify paths
with an explicit alternate root.
[DevVM](../architecture/sunlight-devvm-01.md)

The upstream protocol reference is PulseAudio 17.0, protocol 35. The release
archive SHA-256 is
`053794d6671a3e397d849e478a80b82a63cb9d8ca296bd35b73317bb5ceb87b5`.
The release sources define a 20-byte framed stream, tagged control messages,
a 256-byte cookie, optional shared-memory flags, and explicit playback credits
and drain replies. This milestone uses inline PCM only.
[Upstream release archive](https://www.freedesktop.org/software/pulseaudio/releases/pulseaudio-17.0.tar.xz)

## Result

**PARTIAL.** The protocol core and hosted transport interoperated with
unmodified upstream PulseAudio 17.0. The isolated SunlightOS installation
booted, authenticated SSH, and exercised native HDA. The native gateway
startup, session socket, client installation and execution, and PCM delivery
to audiod are **BLOCKED**. The protected daily-use VM was never selected.

### Protocol support

| Operation | Hosted protocol | SunlightOS |
| --- | --- | --- |
| Local stream, AUTH, cookie and protocol negotiation | PASS with protocol 35 and inline PCM | BLOCKED |
| Client identification, server identity, sink lookup and discovery | PASS | BLOCKED |
| Source list | PASS, returns an empty list because capture is unexposed | BLOCKED |
| Sink-input list | PASS, reflects the current hosted playback lease | BLOCKED |
| Create, initial credit, PCM, STARTED, replenished credits, drain and deletion | PASS with the paced PCM consumer | BLOCKED |
| Conflicting lease, unsupported format and command, invalid cookie | PASS | BLOCKED |
| Shared memory, capture, stream time queries, corking, subscriptions, non-relative seeks, volume changes and arbitrary stream formats | Outside the supported subset | NOT_RUN |

The [transport-independent Rust core](../../services/sunlight-pulse/src/lib.rs)
has an exclusive playback interface and no device access. It bounds advertised
credit by the negotiated window and measured consumption. A drain reply waits
for the backend's consumed offset to reach the submitted offset. Hosted
discovery names the actual test consumer and exposes its fixed stereo format.
The test consumer paces a bounded PCM FIFO and hashes the bytes it takes out.
It has no hardware output.

The hosted transport admits a peer only after Linux `SO_PEERCRED` confirms
the effective UID of the listener. It requires an owner-only runtime directory,
socket and 256-byte cookie, and compares the cookie in constant time. The
protocol ignores metadata as an identity source. The transport caps accepted
connections at 16, inbound frames at 64 KiB, outstanding responses at one per
connection and PCM credit at 32 KiB. Nonblocking I/O, finite partial-frame and
response deadlines, and a playback inactivity deadline protect against stalled
peers. The process opens only an AF_UNIX listener. Tests exercised an actual
peer credential lookup against a mismatched expected UID. Cross-UID connection
attempts from a second hosted account were **NOT_RUN**.

### Native blockers

1. The native listener accepts a live session under the Wayland service
   identity and exact Wayland pathname only. A generic binding through the
   current Linux bind syscall would omit the trusted session gate. Add a
   generic protected session listener registration tied to an authorized
   native service launch, and give sessiond ownership of gateway startup and
   retirement. Keep the cookie and socket in the owning session's runtime
   directory. [Kernel admission](../../kernel/src/arch/x86_64/syscall.rs)
   [Registry](../../kernel/src/process/unix_socket.rs)
2. PulseAudio's Linux AUTH path can attach `SCM_CREDENTIALS`. Helios
   `sendmsg` currently admits only the existing descriptor-transfer ancillary
   shape on its protected stream. The musl build includes the credential path.
   This source-level compatibility issue has no guest reproduction in this
   milestone. Keep credential authentication kernel-derived in any subsequent
   transport fix. [Upstream client](https://gitlab.freedesktop.org/pulseaudio/pulseaudio/-/blob/v17.0/src/pulse/context.c)
3. The native playback API needs a backward-compatible acquire/release lease
   in audiod. It must reserve before returning stream creation success,
   distinguish a competing owner from queue pressure, and retire only the
   old owner's PCM on death or disconnect. Keep DMA tags until their periods
   settle, preserve system sounds and capture, and let the next claimant
   acquire after settlement. The current native STOP call is global.
4. The musl SunApp is staged locally. Installation and executable launch
   through the existing authorized guest package workflow remain unverified.
   The bundle has one manifest entry for `pactl`. It includes `paplay` at
   its bundle-relative path. No production repository release was made.

No audiod IPC extension or kernel change is included in this result.

### Client builds and licensing

The [build recipe](../../tools/build_helios_pulse_clients.sh) verifies the
v17.0 upstream release archive and builds the client side with Meson 1.13.1
and GCC 16.2.1. Daemon, optional features, manuals and tests are disabled.
The hosted build uses system libsndfile 1.2.2. The musl build uses `musl-gcc`
and a PIC static libsndfile 1.2.2 built with CMake 4.5.2, external codecs
disabled. The pinned libsndfile archive SHA-256 is
`3799ca9924d3125038880367bf1468e53a1b7e3686a934f098b7e1d286cdb80e`.
The original upstream `pacat` entry dispatch selects `paplay` by executable
name. The musl package preserves the upstream build-tree relative library
paths, includes `libpulsecommon`, `libpulse` and `libpulse-simple`, and
uses the existing Helios ELF stamp and `/lib/ld-musl-x86_64.so.1`. No client
source patch was applied. [Upstream PulseAudio](https://gitlab.freedesktop.org/pulseaudio/pulseaudio)
[Upstream libsndfile](https://github.com/libsndfile/libsndfile/tree/1.2.2)

PulseAudio client files use LGPL-2.1-or-later with file-level exceptions
described in the upstream LICENSE. libsndfile uses LGPL-2.1-or-later.
The local candidate carries notices and license texts. Release requires
corresponding source and the applicable ability to replace or relink the LGPL
components, including the statically linked libsndfile, and preservation of
file-level notices. The bundle relies on the system musl interpreter.
Build identities and sizes are in [the results ledger](HELIOS-PULSE-01-results.json)
and `target/helios-pulse-01/{musl-identities.sha256,musl-elf.log}`.

### Reproduction and evidence

Run from the checkout. The hosted runner uses a private Unix socket, a fresh
cookie and FFmpeg 9.1's deterministic 997 Hz test signal.

```sh
tools/build_helios_pulse_clients.sh hosted
tools/build_helios_pulse_clients.sh musl
tools/test_helios_pulse_hosted.sh
cargo build --locked --offline --release -p sunlight-pulse --lib
```

The WAV is S16LE stereo with 96,000 frames at 48 kHz. WAV SHA-256 is
`991d815f586b9c4fa12d0bdc9fe7c20f3b86604979aea9b8cab0db2c879cc03b`.
PCM SHA-256 is
`423d614302f0a22a67bce2c8bd64c065779b71891f3639aa777afa65d7e88445`.
Across 50 hosted plays, all received and consumed counts matched, every
drain completed, and every consumed PCM digest matched. Each complete play
left zero queued bytes. Peak occupancy was 32,768 bytes. A separate musl
package run repeated the interoperability and PCM checks under Linux.
No signal was measured at a speaker, loopback or capture endpoint.

Use a fresh private root for an independent installed baseline. The example
uses the qualification root and SSH port. Reuse an existing qualification
installation with `start` instead of running the create and install steps.

```sh
export SUNLIGHT_VM_DIR="$PWD/vm-helios-pulse-01"
./tools/vm.sh create dev --network user --ssh-port 2229 --size 8
SUNLIGHT_SSH_DEV_DIR="$SUNLIGHT_VM_DIR/ssh" \
SUNLIGHT_SSH_DEV_ISO="$SUNLIGHT_VM_DIR/staging.iso" \
  bash tools/runs.sh --ssh --ssh-port 2229 \
    --ssh-config "$SUNLIGHT_VM_DIR/ssh/config" --build-only --no-version-update
./tools/vm.sh install dev
./tools/vm/dev.sh start --headless
./tools/vm/dev.sh info
./tools/vm/dev.sh ssh
```

The isolated VM identity was `e78f8867-b817-4d80-9a27-5eea8108590a`.
The guest confirmed installed media `8be80a3d-5873-43d0-b1bd-2aee5cf96488`
and authenticated UID 1000. Boot hashes came from the verified installer and
QMP/guest boot source identified the installed disk. The first bootstrap
used the ISO-producing path after an artifacts-only build omitted staging.iso.
The bootstrap `dev.sh verify` reported a build mismatch because that
installation had no matching generation receipt. After a managed build and
deploy, the verifier matched staged, installed and running generation 1 and
authenticated the user shell. Its build ID is in the results ledger. The
first bootstrap tone command lost its SSH session,
although audiod logged completion. A repeat exited 0 and HDA reported DMA
progress and tone completion. Native volume read, mute, unmute and device
discovery passed. Capture open returned `ServiceUnavailable`, so permission
behavior remains **NOT_RUN**. Melody Mina, Scene and Rapid Rabbit playback were
**NOT_RUN**. The isolated VM shut down through the managed ACPI path.

Evidence is under `target/helios-pulse-01/` and the private
`vm-helios-pulse-01/dev/` directory. See `host-matrix.log`,
`host-matrix-gateway.log`, `musl-replay/host-matrix.log`,
`native-core-build.log`, `vm-info.json`, `vm-audio-regression.log`,
`vm-bootstrap-serial.log`, `vm-managed-verify.log`,
`vm-managed-version.json` and `vm-helios-pulse-01/dev/serial.log`.
All 25 existing audiod library regression tests passed. See
`target/helios-pulse-01/audiod-regression.log`.

### Measurements

The final 50-cycle hosted run used 0.67 CPU seconds over 100.43 seconds of repeated
playback and process turnarounds, about 0.67% of one core. The two-second idle
sample had zero process ticks. Private memory was 412 KiB idle, 476 KiB
during one active play and 480 to 512 KiB before and after the stress window.
Shared memory was 1,932 KiB in those samples. The event loop used one task
and returned to five descriptors. The hosted executable was 367,408 bytes. Acquire-to-first-PCM ranged from 54 to
387 microseconds including the interrupted stream. Complete hosted playback
took 2.000054 to 2.000387 seconds from acquire to the last consumed frame.
Connected-idle memory and native gateway CPU, memory, start and IPC latency
remain unmeasured. The hosted memory samples are below 8 MiB. The native
gateway budget remains unqualified. The musl SunApp tar is 1,955,840 bytes,
of which 1,717,272 bytes are the three shared libraries. No PulseAudio
components were added to the ISO.

### HELIOS-PULSE-02

Complete the native prerequisites and qualify the HELIOS-PULSE-01 gates first.
For HELIOS-PULSE-02, move from a single lease to per-stream queues and
hardware-consumption accounting, and add mixing, resampling, per-stream gains,
and lifecycle and failure handling inside `sunlight-audiod`. Keep discovery
and wire translation at the gateway and keep device selection and policy at
the native service.

### Follow-up qualification

The original support matrix and measurements above describe the 01 build.
[HELIOS-PULSE-01A](HELIOS-PULSE-01A.md) tracks the new native executable,
session transport and audio lease separately. Overall support remains
**PARTIAL**. Authentic guest playback and discovery now work. Native negative tests and application regressions remain incomplete. See the [01A validation
ledger](HELIOS-PULSE-01A-results.json) for each native gate.
