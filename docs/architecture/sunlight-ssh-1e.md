# SUNLIGHT-SSH-1E — native Tokio TCP

December 22, 2026. [Results ledger](sunlight-ssh-1e-results.json) ·
[Evidence](sunlight-ssh-1e-evidence/) ·
[Pinned patch](../../tools/vendor/tokio-1.55.0/SUNLIGHT.md) ·
[Portable demo](../../tools/tokio-tcp/src/main.rs).

The locked Tokio 1.55.0 networking graph compiles and links against
native Mio 1.2.6, socket2 0.6.7, and the pinned SunlightOS std. The
release demo runs inside SunlightOS and uses standard Tokio TCP, task,
time, and I/O APIs. It also runs from the same source on hosted Linux.
This is an isolated release fixture. Ordinary boot packaging and the
network service's protocol and scheduler ownership are unchanged.

The initial check reproduced seven failures: six imports of
`std::os::fd` (four in TcpSocket, two in UDP), and the Unix
`libc::EINPROGRESS` check. After fixing those, the compiler reached
the inverse std conversions, unsupported IP TOS options, and
raw descriptor based linger interface. Native TcpSocket now moves
the owning object through socket2, std and Mio, uses the existing
SunlightOS error, and leaves connect completion to writable readiness
and `take_error`. Inverse conversions deregister the source before
moving the socket. Native listeners register readable interest only,
including std wrapping. Mio clears/rearms directions through the
existing WouldBlock path. The native target has no Unix raw FD
surface and does not export Tokio `UdpSocket`.

| Surface | SunlightOS contract |
| --- | --- |
| TcpListener and TcpStream | IPv4 numeric address bind, accept and connect. Nonblocking std conversions. Owned split halves, readiness, partial I/O, backpressure, and write shutdown. |
| TcpSocket | IPv4 socket construction, bind/listen, unbound connect and std wrapping. Bind before active connect, IPv6, linger, TOS and other unsupported options remain limited by native socket2 and the service. |
| Current-thread runtime | Build, drive and destroy on the native task that owns the sockets. `tokio::spawn` stays on that executor. Other tasks may wake it. Socket operations and final close must stay on the owning task. |
| Multi-thread runtime | I/O-enabled construction returns `Unsupported`. Two-worker compute/timer mode executes in the native fixture. Hosted TCP passes with the two-worker runtime. |
| DNS and UDP | Numeric addresses for Tokio; std hostname resolution is unavailable. Native DNS regression tests the existing Ring 3 resolver, which uses one-shot UDP transactions. No persistent UDP endpoint or Tokio UDP is qualified. |

The demo's networking and task code is shared. Native-only fixture code
reads the existing startup argv because the guest invocation did not
deliver `--soak` through `std::env::args`, and reads the service's
diagnostics. The hosted listener restart sets address reuse; native
address reuse options are unsupported, and the probe waits for native
settlement before restarting. The hosted multi-thread attribute is
intentionally separate from the native I/O mode.

## Functional evidence

The localhost suite checks 100 sequential exchanges and simultaneous
groups of 1, 4, 8, 16, and 32 pairs with tagged, checked traffic. Two
FINs deliver EOF independently; reverse traffic remains live after the
first FIN. The sustained sample starts with a full send buffer and
requires WouldBlock, then verifies a byte pattern over 2 MiB plus the
prefill and reads the reverse acknowledgement. The conversion case
samples readable before removing and re-registering the stream, and
checks that the queued byte survives. Accept cancellation, pending read
abort, timer expiry, subsequent I/O, cross-thread wake and refusal
recovery are separate checks. Runtime drop cancels an outstanding accept
and the socket/waiter diagnostics return to zero.

The restricted-network fixture timed out an attempted TCP connection at
the public Tokio deadline and recovered on loopback. The capture
contained DHCP traffic only: this qualifies pending-connect
cancellation and recovery in the guest, with no claim of a SYN observed
on the wire. A separate sample used a parked read, no Tokio timer, and
an observing thread that woke Tokio after 12 seconds. It recorded one
live waiter at both ends and zero additional waits and service requests
between the samples. The 900-second established idle soak passed on
TCG with 4 vCPUs and 2 GiB, and verified duplex traffic immediately
afterward. The timed soak recorded 8 additional wait submissions and
16 service requests; it does not establish zero requests while a Tokio
deadline is armed. After runtime drop, 339 allocations matched 339
releases and the fixture reported zero sockets and live waiters.

| Accelerator | CPUs | Memory | TCP / runtime / regression cases |
| --- | ---: | ---: | --- |
| KVM | 1 | 512 MiB | PASS on same-ISO replay |
| KVM | 1 | 2 GiB | PASS |
| KVM | 4 | 512 MiB | PASS |
| KVM | 4 | 2 GiB | PASS |
| TCG | 4 | 2 GiB | PASS |

In the first 1-vCPU, 512 MiB run the legacy adapter hit a
`RECV_SHM` IPC timeout; Tokio and Mio passed in that run.
The retry passed all cases using the same ISO. The raw replay verdicts
for two other cells are retained as false because that revision of the
wrapper did not decode captured stdout. The audit checked the decoded
Tokio markers, all five clean case exits, the completion marker, and
the regressions in serial output. The wrapper now decodes stdout.

The hosted suites passed 359 tests. Native resolver DNS,
native Mio, socket2 and the direct async adapter passed as separate
regression cases. The desktop TLS handshake remains the independent
[SSH-1D issue](sunlight-ssh-1d.md#qualification-and-comparison); no
desktop TLS verdict is inferred from DNS or TCP.

The kernel runner records descriptors and owned frames before/after the
process gets reaped. Its native INET placeholder inventory remains
zero. The demo records service socket allocations, releases, reserved
buffers and live waiters, with 65 live endpoints at the 32-pair peak.
Repeated cycles reuse low socket slots; the hosted network unit test
checks that a reused slot has a new generation. Rewrapping an already
readable socket and dropping a runtime with a pending accept exercise
reactor lifecycle, but the fixture does not independently enumerate all
internal Tokio registration slots or retained timer objects. The
benchmark records mapped user pages and native tasks in the probe group.

## Matched baseline

`--matched=adapter|socket2|mio|tokio` exercises one established
loopback pair through 1024 round trips: 4096-byte writes each way,
reads up to 1024 bytes, and 8 MiB total. Setup and teardown are outside
the timed transfer. Timing uses guest monotonic time; values below the
10 ms clock resolution stay unresolved. Every mode validates each
payload. This is a stop-and-wait workload; the separate backpressure
case measures what happens when the sender gets ahead.

Counters report network service requests, not all system IPC. Poll
counts and delivered events come from the optional native Mio
diagnostics, so they apply to Mio and Tokio, and can include Waker
events. Socket2 and the adapter use different wait interfaces.
The idle figures describe these concrete samples: socket2 and Mio
include the initial wait submission, while the timed Tokio mode can
repark at timer wheel boundaries. CPU rates use current mapped native
task identities and the published telemetry interval. Context
switches are whole guest; telemetry and IPC readings are adjacent.
Mapped KiB includes runtime, collector and touched pages; it is not
private heap or per-registration overhead.

| Guest | Backend | MiB/s | Idle CPU, probe / net (%) | Service requests/MiB | Polls/s | Events/MiB | Active switches | Idle ΔKiB / tasks |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| KVM | Adapter | 9.20 | 0.130 / 1.677 | 1280.00 | — | — | — | 2056 / 2 |
| KVM | socket2 | 9.20 | 0.016 / 1.433 | 1280.00 | — | — | 12876 | 4 / 1 |
| KVM | Mio | 6.84 | 0.055 / 1.433 | 1280.00 | 0 | 0 | 8529 | 2056 / 2 |
| KVM | Tokio | 5.67 | 0.108 / 1.491 | 1290.12 | 57.45 | 0.25 | 19721 | 2056 / 2 |
| TCG | Adapter | 4.17 | 0.496 / 2.604 | 1280.00 | — | — | 19148 | 2056 / 2 |
| TCG | socket2 | 1.95 | 0.108 / 2.814 | 1280.00 | — | — | 23914 | 4 / 1 |
| TCG | Mio | 1.59 | 0.452 / 3.194 | 1280.00 | 0 | 0 | 28150 | 2056 / 2 |
| TCG | Tokio | 2.48 | 0.329 / 4.500 | 1290.25 | 25.08 | 0.25 | 27139 | 2056 / 2 |

The ISO, release binary, 4 vCPU and 2 GiB configuration were identical.
The p50 was below resolution and p95 was 10 ms in all eight rows.
Successful operations averaged 1024 bytes/read and 4096 bytes/write.
The KVM adapter transfer fit between telemetry publications;
its active context-switch count is unavailable. Mio's direct reads
succeeded during this specific workload without calling Poll during
the transfer. Timed idle wait deltas were 0 / 1 / 2 / 6 in both guests,
in backend order, with 3 completed idle driver polls for Tokio.
The 12-second timer-free control measures steady network idle separately.

This comparison supplies a baseline for NET-PERF-02. It does not
close the throughput regression reported in NET-PERF-01 / SSH-1D.
Use multiple runs in rotated order, paired parked controls, and a
separate saturated TCP workload before attributing throughput
differences to dispatch, payload copies, or the readiness backend.

## SSH-1F prerequisites

The native TCP link and execution pass is independent of the
compile-only russh 0.66.2 probes. No provider is qualified.

1. Give `russh-cryptovec` a defined native locked-memory contract.
   Its Unix fallback imports `nix::sys::mman`, which is not present
   for this target. Require the library's memory lifecycle contract
   and qualify allocation, error handling and cleanup on SunlightOS.
2. Qualify native secure entropy separately for locked getrandom
   0.2.17 and 0.4.4. The stock build rejects SunlightOS for both;
   the existing opt-in 0.4 custom backend bypasses that compile error,
   but does not satisfy ring's 0.2 dependency. Check link, provider
   initialization and failure when entropy is unavailable.
3. Select and qualify a supported provider. The ring path stops at
   entropy and cryptovec in this graph. AWS-LC's C build requires
   the missing `pthread_rwlock_t` type; audit the complete pthread
   and C ABI after this first blocker. Tokio no longer needs native
   Unix libc descriptors; the broader libc requirements beyond the
   observed errors are still unverified.
4. Rebuild the fully locked graph with a qualified provider, link and
   execute a protocol fixture, and keep TCP operations on their
   owner task. Treat provider initialization, protocol handshake and
   session behavior as separate acceptance gates. No daemon or port
   forwarding is part of SSH-1E.

## Reproduction

Use new output directories and run guest builds serially when
collecting repeatable performance samples. No disk image is attached.
The replay helper checks the release ISO SHA-256 against the build
file before boot.

```sh
bash tools/build_native_std.sh build --release --locked --offline \
  --manifest-path tools/tokio-tcp/Cargo.toml --target-dir target/ssh1e/demo
bash tools/build_native_std.sh build --release --locked --offline \
  --manifest-path tools/ssh-runtime/Cargo.toml --features matched-transfer \
  --target-dir target/ssh1e/bench
python3 tools/native-c/guest.py --isolated-release --cpus 4 --net \
  --timeout 1080 --expect-exit 0 --arg=--soak --out target/ssh1e/new-soak \
  target/ssh1e/demo/x86_64-sunlightos/release/tokio-tcp
python3 tools/native-c/guest.py --isolated-release --cpus 2 --net --restrict-net \
  --timeout 110 --expect-exit 0 --arg=--connect-timeout --out target/ssh1e/new-timeout \
  target/ssh1e/demo/x86_64-sunlightos/release/tokio-tcp
cargo run --release --locked --offline --target x86_64-unknown-linux-gnu \
  --manifest-path tools/tokio-tcp/Cargo.toml -- --multi
cargo test --offline --target x86_64-unknown-linux-gnu \
  -p sunlight-net -p sunlight-ipc -p sunlight-libc --lib
for provider in ring aws; do
  bash tools/build_native_std.sh check --keep-going --locked --offline \
    --manifest-path tools/ssh-runtime/Cargo.toml --features "tokio-net-probe,$provider" \
    --target-dir target/ssh1e/new-russh
done
```

For matrix and baseline runs, use the JSON case lists in the evidence
directory. Substitute the local paths to the two release ELFs as needed.
Build with `guest.py --isolated-release --net --cases CASES --out BUILD`.
Replay with `mio_matrix.py BUILD OUT --cpus 1 --memory 512 --marker
'[SSH1E] PASS' --expect-exits 0 0 0 0 0`; repeat with 4 CPUs and
2048 MiB. The matched sample has four cases and uses
`--marker '[SSH1E-PERF] backend=tokio PASS' --expect-exits 0 0 0 0`.
