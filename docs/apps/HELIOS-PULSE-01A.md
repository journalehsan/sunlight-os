# HELIOS-PULSE-01A

**PARTIAL** · Authentic PulseAudio 17.0 clients authenticated, discovered
the native sink and drained the reference PCM through audiod and HDA in
the isolated installation. Real-time delivery, SSH stability and the full
native regression matrix remain open. See the [support matrix](#updated-support-matrix)
and [machine-readable results](HELIOS-PULSE-01A-results.json).

## Read-only audit before implementation

Source b9c89c4bd65b4c6388db3b05d25e714db0164f25. Reviewed the [report](HELIOS-PULSE-01.md),
[ledger](HELIOS-PULSE-01-results.json), hosted logs, managed receipt and
staged files in target/helios-pulse-01. All six musl-identities.sha256 entries
and fixture.wav match. The manifest selects pactl only. Cargo provides a
no_std protocol library and Linux-only host executable. No native executable,
cookie provisioning or session launch exists.

* A. sunlightd supervises sessiond. Its desktop startup creates the runtime
  directory and tracks the optional Wayland PID and generation. SSH is a
  separate session. spawn.rs stamps the embedded service role. Syscall 183
  checks that role and live Account membership. unix_socket::register_native
  further requires the exact Wayland id/epoch path. connect compares UID
  and session before allocating a pipe pair. Ordinary bind lacks that policy.
* B. v17 context.c sends credentials with AUTH. iochannel.c uses one iovec,
  MSG_NOSIGNAL and a 28-byte SOL_SOCKET SCM_CREDENTIALS record in 32 bytes.
  sys_linux_sendmsg rejects lengths over 24 before parsing SCM_RIGHTS.
  This is source evidence. Receiver options, libc behavior and fragmentation
  still require guest qualification. Cookie authentication is independent.
* C. AudioClient submits a page and polls sender progress. audiod sets
  queue_owner on first submission and STOP resets global state. DMA tags
  survive FIFO exhaustion. IPC badges contain PIDs. Generation-aware liveness
  is restricted to PTY and GPU services. A pending-call provenance check
  and generation-aware retirement are needed before reusing the queue.
* VM. Matched e78f8867-b817-4d80-9a27-5eea8108590a, installation
  8be80a3d-5873-43d0-b1bd-2aee5cf96488, generation 1, build
  b2e6345bba4d5b041bb72e379d9550a5fd75d84ac20446e38da02ea11b9027fd
  and pinned SSH configuration on port 2229. vm_install.py deploy retains
  a recovery snapshot. The existing previous-snapshot receipt predates generation 1.

## Implementation boundary

The native executable is an internal session helper built from the same
no_std protocol library. It is embedded alongside Wayland so sessiond can
launch a known system image with a kernel-stamped role. It has no public
command entry, device grant or microphone capability. Client programs remain
outside the image. Kernel build inputs now include audiod and audioctl,
which were previously included from existing release files without a
corresponding embedded build step.

Sessiond supervises the optional desktop helper every five seconds while
Running and checks the process generation on teardown. Only an authenticated
sessiond launch of the embedded service receives the role. The kernel checks
live membership before registration, reserves the exact endpoint for that
role, rejects duplicate names, and excludes the reserved basename from
ordinary bind. The last listener close drains pending pairs and frees the
name. Accepted streams are nonblocking. Connect binds the UID and Account
reference to the pair and accept rechecks both and session liveness. The
session runtime directory must be owned by the UID with mode 0700. The
session manager requests 256 secure random bytes and passes an optional
page on SESSION_RUNTIME_CREATE. VFS creates the file exclusively under the
owner UID. The gateway checks file ownership, size and mode 0600 before
reading. This preserves the write policy protecting /run. VFS removes the generation-specific cookie during
authenticated directory retirement. SSH and desktop sessions are distinct.

Helios accepts one 28-byte x86-64 credential record with optional final
alignment padding. It checks level, type, length, process group leader PID
(the getpid value), UID and GID against the calling task, and the live
session against the connected peer before entering the stream write path.
No user control buffer becomes a trusted identity. The receiver relies on
the kernel's connection admission and independent protocol cookie. This is
not general SO_PASSCRED or SO_PEERCRED support. Descriptor transfers are
excluded from credential streams. Wayland retains its descriptor protocol.
The gateway polls up to 16 clients, stores a partial 20-byte header and
bounded body, and allows one pending response per client. Idle connections
without pending work use an indefinite poll.

## Audio v1 extension

| State | Operation | Effect |
| --- | --- | --- |
| Free | ACQUIRE_PCM (0xE024) | Verify pending IPC origin, reserve before create succeeds, return service generation and sequence |
| Free | Legacy SUBMIT_PCM | First successful write binds the native producer |
| Owned | SUBMIT_PCM (0xE021) | One length word for legacy, three words for leased PCM including the two returned values, one page per call |
| Owned | GET_STREAM_STATUS | Sender-scoped submitted, DMA-consumed and outstanding frames |
| Owned | RELEASE_PCM (0xE025) or producer death | Drop unscheduled PCM, prevent further writes, preserve system sounds and capture |
| Retiring | Last tagged period completes | Clear progress and return to Free |

Audiod uses the pending IPC reply target and its caller's process incarnation
for ownership. A PID alone cannot acquire, submit or release. The service
generation distinguishes leases across service restart. Legacy STOP is
denied against a lease or another owner. Explicit release cancels pending
software data. Protocol drain waits for consumed and submitted byte offsets
to match before the normal deletion and release. A failed IPC release
terminates the gateway if disconnect cannot settle it. Audiod polls owner
liveness and sessiond can launch a replacement. No resampling is performed.
The gateway only advertises a usable 48 kHz stereo 16-bit device from
AudioClient. It exposes no sources and opens no network socket.

## Client identity and launch prerequisite

The baseline described the PT_INTERP spelling as a system loader. In the
authenticated release spawn path, syscall_executable.rs uses
elf_loader::musl_interpreter_path to read a **sibling** file and checks the
Alpine interpreter digest. Neither original client had that sibling. The
host interpreter digest differs. The separate 01A candidate adds only the
pinned loader to Program/utils. No client or shared library was rebuilt.
The bundle still registers pactl as its sole manifest entry. No repository
release or signing was performed. Preserve upstream license and source
obligations before release.

```sh
set -eu
base=target/helios-pulse-01
out=target/helios-pulse-01a
mkdir -p "$out"
(cd "$base" && sha256sum -c musl-identities.sha256)
cp -a "$base/PulseAudioClients.sunapp" "$out/"
(
  cd "$out"
  curl -fsSL -o musl.apk https://dl-cdn.alpinelinux.org/alpine/v3.24/main/x86_64/musl-1.2.6-r3.apk
  echo 'e142255d0fa397f14318996bc10378093dcc069dc3dd1b6818c8f28a789c21da  musl.apk' | sha256sum -c
  tar -ixOzf musl.apk lib/ld-musl-x86_64.so.1 > ld-musl-x86_64.so.1
  echo '095b047c631447e4fa50401fa7ffce01f678587040d65ba18c574981dc630de5  ld-musl-x86_64.so.1' | sha256sum -c
  install -m755 ld-musl-x86_64.so.1 PulseAudioClients.sunapp/Program/utils/
  tail -n +2 ../helios-pulse-01/musl-identities.sha256 | sha256sum -c
  tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner \
    -cf pulseaudio-clients-17.0-01a.tar PulseAudioClients.sunapp
)
```

## Reproduction

Use the repository root. Inspect the installation and staging identities
against the ledger before deployment. Managed deploy verifies the existing
ESP, creates the previous-generation QCOW2 checkpoint and publishes its
recovery receipt before writing the ESP. Use managed recover only while
stopped and only for the matching receipt.

```sh
export SUNLIGHT_VM_DIR="$PWD/vm-helios-pulse-01"
export SUNLIGHT_DEV_SESSION_AUDIO=1
./tools/vm/dev.sh status
./tools/vm/dev.sh version
./tools/vm/dev.sh build
./tools/vm/dev.sh stop
./tools/vm/dev.sh deploy
./tools/vm/dev.sh start --headless
./tools/vm/dev.sh verify
./tools/vm/dev.sh version
./tools/vm/dev.sh ssh
```

The audioctl lease-test diagnostic uses 1,024 silent frames and requires DMA
consumption, conflicting acquire rejection and rejection of the first token
after reacquisition. For the client gate, stage the verified directory
in the guest, inspect with `sunpkg inspect Downloads/Pulse17.sunapp`, install through `sunpkg install Downloads/Pulse17.sunapp --user`
and run within the owning session. Resolve the actual installed Program
directory and use the owning session's PULSE_SERVER and PULSE_COOKIE values.
Check `pactl info` and `pactl list short` for sinks, sources and sink-inputs.
Require explicit authorization for paplay and use the original fixture.wav.
Match each release line against client exit and DMA evidence.

## Regression commands

```sh
cargo test --locked --offline --target x86_64-unknown-linux-gnu -p sunlight-audiod -p sunlight-compat-linux --lib
cargo test --locked --offline --target x86_64-unknown-linux-gnu -p sunlight-pulse --features hosted
```

The sandbox returned EPERM on the first socket-pair attempt. The permitted
rerun passed the three transport tests and two protocol tests. The 34
compatibility tests include credential field corruption, lengths and truncation.
All 26 audiod tests passed, including a new lease replay, conflict and
retirement test. These tests exercise Rust logic. They do not qualify guest
syscall routing, native credentials or hardware playback.

## Execution diary

Evidence paths below are relative to target/helios-pulse-01a. Original
generation 1 serial logs and installation receipt were saved before boot.
The first sandbox start returned EPERM. The authorized managed start and
verify matched generation 1 and authenticated UID 1000 (verify.log). The
first compilation was discarded by the source-change check (build.log).
The second produced a managed receipt (build-final.log). The checkpoint
dev-previous-g1 preceded deployment (previous-snapshot.json, deploy.log).

Generation 2 matched staging (verify2.log, version2.json). In ssh2.log one
early shell closed during pipelined input. Subsequent individual commands
worked. Two audioctl lease-test runs each reported 1,024 accepted and
consumed, zero outstanding and 50 ms elapsed. This interval includes startup
and release. Master mute and unmute worked, volume was 65%, PCI 8086:2668,
and the 440 Hz test reported completion. Status reported two underruns.
Capture open returned ServiceUnavailable. The desktop launched Wayland and
Pulse. The latter accepted listener registration but failed to create the
cookie repeatedly. Generic writes to /run are restricted by
sunlight-fs/src/policy.rs. No guest permission exception was added.

Generation 3 used session-managed provisioning (build3.log, deploy3.log,
previous3.json, verify3.log, version3.json). The same SSH user ran the
diagnostic twice, with 50 and 60 ms durations (ssh3.log). Serial showed a
starvation report. The desktop session was distinct from SSH. Its Wayland
listener was /run/user/0/wayland-2-1. Sessiond launched the 41,520-byte
gateway and it reached ready. In that desktop, Run sent SIGTERM to PID 48,
then SIGKILL to its replacement PID 57 after checking the new process list.
Both were reaped and the gateway registered again. The third instance was
reaped during managed shutdown. See gen3.serial.log for three ready markers
and LOGOUT PASS. The SSH session could not list /run/user/0. Directory denial
does not establish cross-session socket rejection.

Memoryctl accounting --tasks showed 8,248 KiB mapped for both instances
and 916 KiB for audiod. Each retired instance released 2,062 user frames
and 13 page tables. The allocator committed its full 8 MiB region. The next
build selects the existing adaptive allocator with the same ceiling.

Generation 4 retained the isolated QCOW2, VM and SSH identities and added
a dedicated 256 MiB FAT Home using dev.sh init-home. PARTUUID
44d9730d-e92d-410d-a35d-7767d87e8ffd was mounted at /home/user. The first
generation with Home saved dev-pre-home (generation 3). The gateway mapped
316 KiB at idle and audiod 916 KiB. Mapped includes shared pages and bounds
resident private pages from above. This is not a private/shared breakdown.
The hosted baseline was 412 KiB private idle and 476 KiB private active.
Generation 4 passed the lease diagnostic in 50 ms.

With the guest stopped, mcopy copied only the candidate and original WAV
into Downloads on the new Home volume. mtype and cmp verified all ELF files
and the WAV. Native sunpkg rejected the original nested entry. The Helios
parser requires a strict single identifier under Program. The second
candidate moves Program/utils to Program and the dependent files up one
directory to preserve both original relative RUNPATHs. The manifest now
selects Program/pactl. No executable bytes changed.

```sh
cd target/helios-pulse-01a
src=PulseAudioClients.sunapp
mkdir Pulse17.sunapp
cp -a "$src/Program/utils" Pulse17.sunapp/Program
cp -a "$src/Licenses" "$src/Program/pulse" "$src/Program/libpulsecommon-17.0.so" Pulse17.sunapp/
sed 's@Program/utils/pactl@Program/pactl@' "$src/Manifest.toml" >Pulse17.sunapp/Manifest.toml
tar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner -cf pulse17.tar Pulse17.sunapp
```

The first ACPI shutdown timed out on desktop drain. Guest shutdown completed
logout but storage refused settlement with errno 16. After closing SSH,
managed shutdown succeeded. Only then was Pulse17.sunapp copied into
Downloads and compared byte for byte. The second boot matched generation 4.
See gen4a.serial.log, gen4b.serial.log, ssh4-first.log, ssh4b.log,
verify4.log and verify4b.log. User-scoped inspection and installation passed.
Automatic approval review rejected a system installation because of the
protected /Applications mutation. No system installation was performed.

Both installed binaries used authenticated sibling musl and exited 134.
They reported ftruncate EFBIG followed by the priority inheritance assertion
at mutex-posix.c:57. Disassembly of pthread_mutexattr_setprotocol in the
pinned loader shows syscall 202 with command 6 and direct errno propagation.
Helios previously returned ENOSYS for every command except WAIT and WAKE.
The new unsupported LOCK_PI result is EOPNOTSUPP (Linux ENOTSUP). No lock
is taken and no successful scheduling operation is simulated.

For the next managed build export SUNLIGHT_DEV_SESSION_AUDIO=1 before
dev.sh build. Only the development SSH shell fixture enables a separate
session-bound helper per authenticated PTY. Its lifetime follows the managed
shell. VFS tracks runtime ownership per Account reference, sharing only the
parent directory between simultaneous sessions of one UID. Final retirement
removes the empty directory. The SSH profile records numeric socket syscall
results without logging cookie or PCM contents. The desktop uses its own
role, cookie and listener as before.

## Native execution

Generation 5 passed the mutex probe. Both clients then failed the
post-connect SO_ERROR query with ENOSYS. Generation 6 implemented that
query for live synchronous pairs, including truncation to caller capacity.
It reached the first AUTH header, but ordinary send rejected MSG_NOSIGNAL
on the following body. Generation 7 accepts this flag on the existing
EPIPE-returning path. These fixes did not require a change to libpulse.

Inside the verified UID 1000 PTY, sessiond supplies PULSE_SERVER and
PULSE_COOKIE. Do not copy those values between sessions. For the existing
installation run these commands individually after the prompt returns.

```sh
/home/user/Applications/Pulse17.sunapp/Program/pactl info
/home/user/Applications/Pulse17.sunapp/Program/pactl list short sinks
/home/user/Applications/Pulse17.sunapp/Program/pactl list short sources
/home/user/Applications/Pulse17.sunapp/Program/pactl list short sink-inputs
/home/user/Applications/Pulse17.sunapp/Program/paplay /home/user/Downloads/fixture.wav
audioctl status
audioctl lease-test
```

The first generation 7 client reported unix:/run/user/1000/pulse-2-1,
protocol 35, user 1000 and default sink sunlight. Discovery listed one
sunlight-audiod S16LE 48 kHz stereo sink. Idle inputs and sources were
empty. Serial PID 48 sent the 20-byte header using syscall 46 and the
276-byte body using 44. Syscall 47 returned 20 and 15 bytes. Optional
ftruncate, lock and SO_PASSCRED diagnostics persist. No shared-memory PCM
transport, general credential delivery or peer PID query was added.
An accepted session and cookie authorize the protocol. Credential records
are checked when supplied. Plain stream writes do not assert an identity.
The client and DSO hashes are package measurements. Loader checks,
file-backed mappings, protocol negotiation and process exits establish
execution without a separate digest of each live mapping.

A simultaneous login as the same user received ECONNREFUSED when targeting
session 2 explicitly. A missing/invalid cookie path produced Access denied.
That is separate from the hosted wrong-byte test. Automatic approval review
declined a guest environment dump due to potential secret disclosure.
Evidence uses numeric syscall results and public server metadata only.

## Measurements and interpretation

The local evidence root is `target/helios-pulse-01a/`. The [ledger](HELIOS-PULSE-01A-results.json)
preserves hashes, generation receipts, per-cycle counters and test scope.
Generation 7 used two virtual CPUs and TCG with QEMU HD Audio 8086:2668.
QEMU had audio output disabled. Device progress comes from retiring tagged
DMA periods. Counts exclude unrelated system sounds and hardware silence.
The WAV represents 2.000 seconds, 384,000 PCM bytes. No native PCM payload
digest or independent acoustic capture was made. Elapsed time spans
acquisition through release on the guest monotonic clock.

Native Top samples (top.log, filtered PTY redraws, approximate observations)
showed the following. CPU percentages are individual displayed samples,
not means. The traced guest and Top both add load.

| Task | CPU between clients | CPU with paplay PID 88 | Private KiB | Shared KiB |
| --- | ---: | ---: | ---: | ---: |
| Idle second gateway | 0.0% | — | 316 | 0 |
| Playback gateway | 0.0% | 4.1% | 316 | 4 |
| audiod | 0.1–0.2% | 3.7% | 900 | 16 |

The gateway fits the provisional 8 MiB private idle budget. The generation 7
ELF is 45,616 bytes versus 367,408 hosted. The user bundle grew from
1,955,840 to 2,631,680 bytes with the pinned interpreter and repackaging.
No ISO delta was measured for the installed payload. No sustained
connected-idle sample or isolated IPC transfer latency was obtained.

## Stress, ownership and recovery

Generation 7, build `9339a0af840f07fbd917475d4c8e6d16caa28624476d41d62ac6c505f23b031b`,
produced 51 consecutive complete lease records. The initial playback took
3,130 ms. Repeat leases 2–51 averaged 3,208.4 ms (3,070–3,300).
Every gateway count, accepted count and hardware-consumed count was
96,000, outstanding was zero, and each paplay exited 0. The total including
the initial run was 4,896,000 frames. Counts measure successful page writes
checked against the service. They do not measure independently tapped wire
bytes. Audioctl reported Ready and **54 cumulative underruns** directly
after the run. Neither real-time delivery nor gapless output is qualified.

The SSH development worker reported a Tokio native readiness timeout after
repeat 44, while no playback was outstanding. Sessiond reaped both gateways.
The worker restarted, and a fresh authenticated PTY ran repeats 45–50 on
the same boot and audiod incarnation. A host command approval also timed
out on the old PTY. Evidence is in matrix.log, resume.log and
stress.serial.log. System samples at ticks 4921 and 76183 both had 44 tasks,
128 descriptors and two sessions. These are aggregate counts across a
worker restart, not per-task leak proofs.

* In ssh7-control.log a native acquire conflicted with lease 11. The owner
  completed. In ssh7-transfer.log paplay PID 143 reported busy and exited
  1 while the native test tone completed. Leases and tones both worked
  after transfers. Volume changed from 65 to 63 and back. Mute/unmute and
  the first diagnostic are in ssh2.log.
* In ssh7-recovery.log the first kill request arrived after PID 130 had
  finished. Foreground interrupt during submission then terminated PID 132
  with code 130. At disconnect lease 58 had 43,412 accepted, 36,011
  consumed and 7,401 outstanding. A following native lease consumed 1,024
  frames with zero outstanding. SIGKILL of the live gateway PID 114 during
  PID 137 playback caused the client to exit 1 and audiod to return Ready.
  PID 139 passed the native diagnostic and PID 140 then drained 96,000
  frames. A new SSH login launched a fresh gateway. Automatic replacement
  in an existing session was tested on desktop only.
* Overlapping client launches exposed a service-file mmap refusal and
  an 80 ms GET_STREAM_STATUS timeout. Generation 7 lease 55 ended early
  with 69,461 accepted. This failed run follows the 50-cycle series.
  No failed attempt is included in the successful totals.

Generation 8 added close after an AUTH error reply, one retry of the
read-only progress query, and timing samples. A build spanning an edit
was rejected by the managed input check and rebuilt. A stop attempt while
the build held the VM lock was retried after it completed. The matching
generation 7 checkpoint was published before deployment. No rollback was
used. Generation 8 passed invalid-cookie denial, discovery and the three
isolated plays in samples8.log. Acquisition to first observed DMA retirement
was 90, 100 and 70 ms. Last submission to release took 240, 240 and 270 ms,
including drain, protocol and teardown. Maximum sampled outstanding depth
was 8,192 frames. The 49,712-byte gateway and unchanged audiod hashes are
in images8.sha256. These timings are bounds on observations, not pure IPC
or drain request latencies. In a separate concurrent launch PID 56 failed
DSO mapping, and repeated progress timeouts interrupted PID 55 after
52,509 frames. The native diagnostic and later plays recovered. See
ssh8.log and gen8.serial.log.

## Compatibility fixtures

The diskless tests are independent regressions. All Pulse results above
use the installed private VM. The standard native Unix listener gate
(`bash tools/test_native_unix_listener.sh`) passed nonroot denial,
wrong-UID refusal, empty pending queue, exchange, close and rebind. See
unix.log and unix.serial.log. Hosted results in regression.log, compat6.log
and hosted.log cover 26 audiod, 34 Helios, two core and three transport
tests. The 01 hosted 50-cycle series was preserved without replay.

The standard Wayland fixture compiled for x86-64-v2. After retrying the
sandbox-denied QMP bind, TCG qemu64 completed both frame exchanges then
faulted at 0x409cd0 (POPCNT) after peer EOF. The gate now selects Nehalem
for TCG. The first compatible-CPU run failed setting the SGP input region.
See wayland/tcg-retry and wayland/tcg-v2. No expected pixels, protocol
messages or timeout criteria were changed.

Repeating with both PTYs closed passed the original two frame hashes,
capture acknowledgments and disconnect criteria. See wayland-repeat.log
and wayland/tcg-v2-repeat. Keep the earlier SGP failure as an unresolved
intermittent result. This check covered the compatibility fixture, not a
full desktop Wayland application suite.

## Generation 9

The service-backed private mapping path held one staging transaction and
returned Unsupported to a second loader, which musl reported as ENODEV.
The new branch leaves the slot, retained file, capability checks and
staging bound intact. While the current transaction is less than two
seconds old, a different caller takes the existing syscall replay and
reschedule path. It must still pass normal preflight on its own turn.
Older transactions retain the previous refusal. The bound is per occupied
transaction. No fairness guarantee under sustained loader contention was
tested. No scheduler or VFS protocol change was needed for this retry.

Generation 9 runs build
`6379a4bd3c00714f5730cceadf98f5e7a76d0e7c2b72ed30306f46a82431abb0`.
The managed source digest is
`e2294f1724c00eb73478ea3e041c617433fcde47319997c9638d1cb59525e972`.
Expected, installed and running records match in version9.json. Deployment
retained dev-home-previous-g8. The gateway and audiod binaries match
generation 8. The standalone listener test source and results ledger
were updated after this build. The managed source digest of a future
rebuild can therefore change even with identical runtime code.

In two authenticated PTYs, overlapping paplay invocations both mapped
the libraries. PID 51 received Device or resource busy and exited 1
during PID 50's lease. PID 50 consumed 96,000 frames in 3,250 ms and
exited 0. Another pair acquired in sequence and each drained completely.
A native diagnostic acquired next, rejected duplicate acquisition and
stale release, then drained 1,024 frames in 60 ms. See ssh9-contention.log,
ssh9-sink.log and gen9.serial.log. These clients used separate gateways.
A single gateway's conflict response is covered by the hosted baseline.

### Reproducing the contention and recovery checks

Use two separate authenticated PTYs on port 2229. Run the installed
paplay command from both, then repeat with audioctl test in one PTY
during DSO loading in the other. Reverse the order by waiting for the
acquisition marker before requesting audioctl lease-test. Correlate each
PID and process exit with the serial timeline. Both clients may succeed
when their lease requests do not overlap. For cancellation, interrupt
the foreground command after acquisition. For a service crash, map the
test session to its gateway with memoryctl accounting --tasks and verify
its current PID and incarnation before terminating that instance. Check
Ready and run audioctl lease-test, then reopen the affected SSH login
and play again. Never reuse PIDs or endpoint strings from this report.

The extended native Unix fixture (unix9.log, unix9.serial.log) attempted
ordinary bind of a reserved session path and sent wrong UID, PID and GID
records, an inconsistent cmsg length, truncated and oversized control
lengths, and matching credentials without a session. All were refused
before the first expected stream byte. This exercises the real guest
syscall on a generic fixture pair. It does not inject arbitrary bytes at
the installed gateway or attempt a takeover of a live Pulse registration.
The earlier generic check also rejects a duplicate live listener. Hosted
parser tests independently vary each credential byte and lengths 0–64.

## Updated support matrix

| Capability | Status | Scope |
| --- | --- | --- |
| Session endpoint and retirement | PASS | Real Desktop and opt-in SSH sessions, role checks and epoch isolation |
| Replacement prevention | PARTIAL | Reserved bind and generic duplicate rejected, no direct live Pulse replacement test |
| Pulse 17 AUTH and discovery | PASS | Authentic protocol 35 with session and cookie validation |
| AF_UNIX credentials | PASS | Self-assertion validation and negative native fixture, no general ancillary forwarding |
| Playback, drain and release | PASS | One 48 kHz stereo S16LE stream, tagged HDA periods |
| Native and Helios contention | PASS | Tone and lease diagnostic in both directions, competing session gateways on generation 9 |
| Client and gateway interruption | PARTIAL | Mid-submit interrupt and active gateway death recovered, no separately timed drain-only kill |
| Native transport robustness | PARTIAL | Negative ancillary tests passed, oversized protocol input only tested hosted |
| Real-time playback | FAIL | Guest elapsed times exceed the nominal duration, device underruns observed |
| Wayland | PARTIAL | Full fixture passed on retry, intermittent input region failure unresolved |
| Native players | NOT_RUN | Melody Myna, Scene and Rapid Rabbit application playback |
| Capture permissions | BLOCKED | No Pulse sources or capture grant, native capture probe returned ServiceUnavailable |
| Multiple idle controllers | NOT_RUN | Repeated short-lived controls only |
| Acoustic or loopback verification | NOT_RUN | No capture device in the measurement path |
| SSH development worker stability | FAIL | Readiness polling timed out between completed plays on two generations |

No client was patched. No new TCP listener, FastLane path, software mixer
or resampler was enabled. The native gateway reports its own running state
and does not enumerate other sessions. Its reported latency field is zero
and should not be used as a measured device latency. Playback attribution
stops at the trusted gateway. The [next milestone proposal](SUNLIGHT-AUDIO-02.md)
describes the additional provenance and stream management needed for a
unified mixer. It is design only.

## Final installed run and shutdown

All **50 serial repeats on generation 9** passed. Each client exited 0
and each lease reported 96,000 accepted, 96,000 consumed and zero
outstanding. Total consumed was 4,800,000 frames. Acquisition through
release averaged 3,267.6 ms (3,140–3,610). First observed DMA consumption
averaged 89.6 ms (60–150). Last submission to release averaged 253.2 ms
(110–330). The peak sampled outstanding count was 8,192 on every play.
Audioctl reported Ready, 103 cumulative device underruns on this boot,
65% volume and unmuted output. This counter includes activity outside
the repeat series and does not attribute underruns to individual leases.

Use stress9.serial.log for the authoritative sequence 6–55. `matrix9.log`
ends with an incomplete prompt for repeat 15 and
a stale copy of the preceding release. The SSH worker had exited on a
readiness timeout between plays. `resume9.log` records the
new authenticated login's completed repeats 15–50. The ledger uses each
serial lease and scheduler exit once. There was no intervening reboot.
This series does not establish 50 plays on an uninterrupted SSH connection.

The system returned to 42 tasks and 121 descriptors with one session
(ticks 8186 and 65561). Memoryctl showed 324 KiB mapped for the gateway
and 916 KiB for audiod after stress. The final native lease diagnostic
completed in 50 ms. Managed ACPI shutdown reached S5 and stopped9.json
confirms stopped. The isolated Home retains the user installation and
test files. The daily installation was never selected.
