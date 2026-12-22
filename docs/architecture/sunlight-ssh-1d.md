# SUNLIGHT-SSH-1D — native Mio

December 22, 2026. [Results ledger](sunlight-ssh-1d-results.json) ·
[Retained evidence](sunlight-ssh-1d-evidence/) ·
[Mio source and patch provenance](../../tools/vendor/mio-1.2.6/SUNLIGHT.md).
Prerequisites: [SSH-1B](sunlight-ssh-1b.md),
[NET-PERF-01](sunlight-net-perf-01.md), [SSH-1C](sunlight-ssh-1c.md).

The isolated SSH graph locks Mio **1.2.6**, Tokio **1.55.0** and
socket2 **0.6.7**. Tokio `net` selects Mio `os-poll, os-ext, net`,
plus socket2 and a platform libc edge. The native Mio probe selects
the same Mio features without turning on Tokio networking. It also
selects Mio's default logging feature; Tokio's own compile probe leaves
it disabled. The ordinary workspace's Mio 0.8.11 is outside this patch.
The Mio selector,
event helpers, source state, waker and socket constructors follow
Mio's existing platform module split.

## Lifecycle

Poll owns a registry in the client process; registry clones mutate the
same records. A record has a generation-tagged network identity, a
user token, interests, armed bits and delivered terminal state. Tokens
are data, not record keys. Registration, reregistration, deregistration,
source drop and WouldBlock rearming invalidate an in-flight snapshot.
Source state unregisters before its standard socket drops. Dropping the
Poll closes its registry, clears pending wake state and joins its
collector after normal settlement.

1. The owner snapshots armed entries under the registry mutex. The
   service validates identities against the authenticated badge, checks
   current readiness, and replies with a batch or arms a one-shot wait.
   Data already queued at either registration or collection is visible.
2. A private one-shot ticket authorizes one collector to receive the
   reply. Only the owner can cancel. There is at most one lazy collector
   thread per polling instance, plus one service waiter while blocked.
   The collector receives observations and does not operate sockets.
3. IPC reply, local waker, registry mutation and timeout meet at one
   condition variable. Explicit wake requests coalesce under the same
   lock. If interruption wins, the owner cancels and drains the collector
   completion before reusing its slot. A reply is published only against
   its original registry version. Out-of-band errors are returned as I/O
   errors; an uncertain cancel poisons that selector and leaves only the
   bounded service/collector lease. The maximum observation lease is
   30 minutes; expiry before the caller's deadline returns Interrupted.
   There is no background reprobe or automatic lease renewal.
4. A single ready reply carries up to 12 indexed events in the four
   register IPC words. The input SHM page supports 128 records and is
   freed after each submission. If Events fills up, undispatched records
   stay armed and the next snapshot rotates beyond the last event.
   Invalid or reaped descriptors report terminal readiness individually.
5. Read and write delivery disarms those directions independently.
   Applications drain I/O until WouldBlock; a directional WouldBlock rearms
   the direction. The custom I/O callback can rearm both, so spurious
   readiness remains possible. EOF includes read-closed readiness;
   reset, terminal close and error map to error/closure. Reregistration
   samples requested directions anew. Events already returned to callers
   cannot be recalled; distinct user tokens are recommended while handling
   a previously returned batch.

The old WAIT/WAIT_ARM ABI is unchanged. The service still advances smoltcp
and enforces TCP state and socket authority in Ring 3. No kernel socket
or scheduler policy is added. The service's existing NIC receive ceiling
is independent of Mio's zero periodic idle submissions.

## API compatibility

| API | SunlightOS behavior |
| --- | --- |
| Poll, Events | Network batches, zero-duration snapshot, finite timeout, indefinite poll interruptible by Waker. Existing network lease limits apply. |
| Registry | Register, reregister, deregister and try_clone. Up to 128 sources subject to the lower available service resources. One source belongs to one selector. |
| Waker | One active waker per Poll. Cross-thread calls coalesce; explicit token, no descriptor. |
| TcpListener | IPv4 bind and nonblocking accept, local address, consuming std conversion. Readable interest. |
| TcpStream | IPv4 nonblocking connect, read/write, half-close, NODELAY, peer/local address, take_error and consuming std conversion. Readable and writable interests may be combined. |
| UdpSocket | Persistent UDP bind, registration and IPv6-only query return Unsupported; the one-shot DNS UDP exchange does not provide an endpoint. |
| Other sources | No raw FD API, Unix sockets, IPv6 transport, priority/AIO/LIO notification or descriptor duplication. Options outside native std/socket2 return Unsupported. A socket wrapped with from_std must be nonblocking. |

Creating, polling, operating and finally closing TCP sockets requires the
owning native task. Native thread `Send` is not network delegation.
Threaded callers can wake a Poll and mutate its registry without gaining
socket operation authority. A source moved off owner must return there
for normal final close; the service reaps sockets on owner exit. A service
restart is an error boundary; no transparent recovery of existing
sockets is supported.

## Qualification and comparison

The public API probe registers two listeners and both sides of each
connection, verifies combined events and tagged reads, and exercises
events before registration, WouldBlock, changing tokens/interests, zero
timeout, blocking timeout, concurrent Waker calls, FIN, refusal,
deregistration, listener restart and final service settlement. The first
TCG attempt ran successive capacity groups without waiting for closed
sockets to retire. Its 32-pair group hit ENOMEM after smaller groups had
passed. The next run asserts settlement between groups and reached 32
simultaneous pairs (64 streams plus two listeners).

The guest loopback benchmark reads and validates payloads. Mio waits for
readable readiness between writes and drains to WouldBlock; it submits
one batch snapshot per poll and copies only identity/mask metadata
through SHM. Payload movement uses native std's existing transfer-page
cache and copy path. The compared socket2 and adapter loops use the
same intended 5.5-second window and read/write chunk sizes, but their
blocking and readiness strategies differ. Probe CPU sums threads;
service CPU includes the existing receive ceiling. A 10 ms native
clock quantum means 0 µs latency is unresolved. Exact incremental
idle CPU requires a paired parked baseline. The earlier SSH-1C
throughput regression stays open.

The ledger distinguishes normal process/SHM cleanup evidence from
independent registry, event and timer inventories, which were not
sampled. The additional lifecycle run changed a registered token after a
wait was armed and received only the replacement token. The separate
forced exit case exited 23 with a live socket and armed wait. The next
actor observed zero sockets and waiters; the kernel reaped zero remaining
owned frames, descriptors and stack in both cases. The 65-source
registration sample measured 5,492 → 5,492 KiB in the probe task and no
change in service TCP reservations. This is page-resolution accounting;
it does not establish zero per-record heap cost or include active batch
and collector overhead.

The same supplemental release ISO ran each path with 4 vCPUs and
2 GiB. Each row is one measurement. Idle probe and service figures are
percentages of one vCPU. Wake counts are whole guest; requests count
non-diagnostic calls received by the network service.

| Guest | Path | Idle probe / service % | Idle wakes/s | Periodic idle waits | MB/s | Requests/MiB | Connect p50/p95 ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| KVM | Mio | 0.683 / 1.812 | 196.4 | 0 | 2.215 | 2,311 | 10 / 30 |
| KVM | socket2 | 0.008 / 1.418 | 198.3 | 0 | 4.430 | 1,610 | 10 / 10 |
| KVM | adapter | 0.007 / 1.246 | 198.8 | 0 | 4.750 | 1,615 | 10 / 10 |
| TCG | Mio | 0.190 / 2.082 | 200.8 | 0 | 1.417 | 2,270 | 10 / 10 |
| TCG | socket2 | 0.071 / 2.197 | 194.9 | 0 | 1.386 | 1,579 | 0 / 10 |
| TCG | adapter | 0.023 / 2.884 | 191.1 | 0 | 1.440 | 1,588 | 10 / 20 |

Mio's KVM write-to-event p50/p95 were both below the guest's 10 ms
clock resolution; TCG measured below resolution / 10 ms. This latency
starts after the write returns, and includes the poll call. There is no
comparable independent event latency sample for the prior paths.
The KVM active loop issued 26,856 service requests for 4,184 writes,
18,464 read attempts and 4,196 readiness batches. The probe structure
adds a readiness IPC and a drain-to-WouldBlock read to most chunks. A
blocking poll also uses a collector IPC when the initial snapshot is
empty. These counts cannot isolate individual scheduler transitions or
prove a payload-copy increase.

Relative to the preceding parked phase, Mio's KVM idle probe added
0.60 percentage points and the service added 0.31; whole guest busy
rose 2.28 points. The TCG whole-guest delta was −6.80 points. Fixed
order and overlapping host work limit interpretation. The target of
less than 1% incremental idle CPU is unqualified; periodic wait
submissions remained zero. KVM's lower Mio throughput and the earlier
SSH-1C throughput regression remain open.

The hosted suites passed 359 tests. Native socket2 and adapter release
regressions passed. The 4-vCPU, 2 GiB TCG soak held a listener poll
for 900 seconds, with zero WAIT submissions and zero other service
requests in the sampled interval. A peer then connected, the poll
reported the listener, and both sides verified the payload exchange.
The case finished with no live sockets or waiters.

The separate desktop smoke booted an existing
ordinary ISO and observed upstream DNS, NTP and TLS service startup.
It timed out before the built-in shell marker, so the desktop application
transfer and TLS handshake are unqualified.

## SSH-1E entry criteria

The compile-only Tokio `net` probe links the locked dependency graph
through Mio compilation, then fails in Tokio 1.55.0. `net/tcp/socket.rs`
imports Unix FD traits, moves std/socket2/Mio ownership via raw FDs at
connect/listen/from_std, and compares `libc::EINPROGRESS`.
`net/udp.rs` assumes raw FDs in from_std and its descriptor traits.
SSH-1E must route these through native ownership conversions and native
connect-in-progress handling, and decide the native UDP surface
(explicit Unsupported or real persistent endpoints). Recheck all
compiled Tokio methods after those target branches exist.

Before native Tokio qualification, resolve the actor ownership contract
for task scheduling and final close, test readiness clear/rearm
under Tokio's current-thread reactor, and explicitly gate unsupported
cross-thread I/O and executor modes. Qualify stalled, refused and
completed connects; poll destruction with active sources; service loss;
and the timed/cancelled paths. Provider/TLS gates and daemon policy are
outside this milestone.

## Reproduction

Run from the checkout root with fresh output directories. The guest
helper builds a release probe and service fixture in isolated directories.
The matrix replayer checks the ISO hash before boot. No developer disk,
SSH daemon or host forwarding is used.

```sh
bash tools/build_native_std.sh build --release --locked --offline --manifest-path tools/ssh-runtime/Cargo.toml --features mio-probe --target-dir target/ssh1d/probe
python3 tools/native-c/guest.py --isolated-release --cpus 1 --net --timeout 180 --expect-exit 0 --arg=--mio --out target/ssh1d/replay target/ssh1d/probe/x86_64-sunlightos/release/ssh-runtime
python3 tools/ssh-runtime/mio_matrix.py target/ssh1d/replay target/ssh1d/replay-kvm --cpus 4 --memory 512
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-net -p sunlight-ipc -p sunlight-libc --lib
bash tools/build_native_std.sh check --release --locked --offline --manifest-path tools/ssh-runtime/Cargo.toml --features tokio-net-probe --target-dir target/ssh1d/probe
```

Use `--mio-soak` instead of `--mio` and a timeout above 1,000 seconds
for the 15-minute idle and network delivery case. For a same-image
comparison include cases with `--socket2`, `--extended`, and
`--mio-soak` in the release guest manifest.
The retained supplemental manifest also runs the registry race, forced
termination, settlement check and a short parked/active profile. The
`--mio-overhead` mode compares live TCP sockets before and after
registration in a separate case.
