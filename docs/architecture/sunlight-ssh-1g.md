# SUNLIGHT-SSH-1G — native SSH protocol interoperability

December 22, 2026. [Results ledger](sunlight-ssh-1g-results.json) ·
[Sanitized evidence](sunlight-ssh-1g-evidence/) ·
[Qualification application](../../tools/ssh-russh/src/bin/ssh-1g.rs).

The fixture uses the locked [SSH-1F](sunlight-ssh-1f.md) ring profile and
the [SSH-1E](sunlight-ssh-1e.md) native Tokio TCP path. It shares SSH-1F's
startup guard and both getrandom adapters. The positive cases ask the
existing rand service for entropy; the missing-service ISO does not seed
the guard, generate a host key, or open a socket. The fixture enables no
new russh algorithms or provider features. The server uses a disposable
Ed25519 host key; the client pins the exact public key data and rejects
certificates and unexpected keys. All TCP and Tokio I/O stays on one
native owner task. The binary is built separately and is loaded only by
the isolated guest runner.

The native client and server complete identification and key exchange.
The client callback records the selected algorithms and strict KEX; it
does not inspect or retain the shared secret. Each positive round waits
for a rejected `none` request and checks that the server received it,
proving encrypted SSH traffic in both directions after the handshake.
No authentication succeeds, no channel opens, and no interactive shell
is attempted. The failure group covers early transport close, wrong host
identity, and an identification deadline on a TCP connection that has
already been accepted. Runtime cancellation is armed only after the
silent peer has read the client identification prefix; the runtime is
dropped while the SSH task still waits for the remote identification.
Peer shutdown is checked in both directions.

## Interoperability

| Peers | Transport | Authentication | Termination |
| --- | --- | --- | --- |
| Native russh client and server over guest loopback | PASS: identification, verified host key, strict KEX, encrypted request and response | Expected rejection of a disposable `none` request | PASS: 19 client closes, one peer initiated disconnect explicitly observed by the client |
| OpenSSH client to one-shot native russh server | PASS: SSH 2.0 identification, pinned ED25519 host key, NEWKEYS, encrypted service request | Expected denial; no session granted | PASS: guest returned normally and OpenSSH exited 255 with permission denied. OpenSSH did not log receipt of a disconnect packet. |
| Native russh client to OpenSSH server | NOT_RUN | NOT_RUN | NOT_RUN |

Both measured pairings selected `curve25519-sha256`, `ssh-ed25519`,
and `chacha20-poly1305@openssh.com` in both directions using the
available defaults. The AEAD tag is implicit; the russh negotiation
callback also reports the MAC list selection, which is unused by this
cipher. The peer warned that the selected KEX is not post-quantum.
The OpenSSH run adds one temporary host loopback mapping into an
otherwise restricted QEMU guest. Its one-shot guest listener closes
after accepting the peer. The harness seeds a temporary `known_hosts`
from the guest's serial control channel before connecting, enforces
strict key checks, and supplies no account credentials or client keys.

## Resource evidence

The first TCG attempt completed 20 encrypted exchanges, but the 1 MiB
protected quota probe failed after runtime shutdown. Russh's client,
server and key-derivation paths keep CryptoVec scratch buffers in
thread-local storage. Dropping a Tokio runtime leaves the owner thread
and those scratch buffers alive. The fixture gives the protocol a
dedicated native thread and checks protected quota reuse after join.
The original attempt is retained. Process reap also independently
accounts for descriptor release and owned frames.

The samples report timestamped per-process mapped bytes from native
telemetry, live socket service rows and network waiters, cumulative
allocations/releases, and reserved TCP buffers. Tokio's runtime reports
alive tasks after each group. The guest runner reports filesystem
description rows/references, name registrations, frame and descriptor
settlement at case boundaries. These checks do not enumerate Mio
registration slots or all transient IPC resources. The protected quota
probe tests reuse at owner-thread exit. It does not measure concurrent
CryptoVec high water or qualify locked pages under eviction or pressure.
Source inspection found the existing `swap1_test` kernel pressure gate
and separate locked-region refusal in the swap-out path. The milestone
did not exercise that gate against live CryptoVec pages alongside an
ordinary-page control.

## Matched baseline

All rows passed SSH-1G, SSH-1F with native entropy, Tokio TCP, and Mio
readiness from the same release ISO. Each row records 20 loopback
handshakes, timed from TCP pair establishment to the client receiving
the KEX completion signal. The initialization sample covers secure
provider guard setup, ephemeral key generation, and server config;
it excludes worker/runtime and socket creation. Zero means below the
10 ms guest clock resolution. Idle CPU is per one logical CPU over a
roughly four-second timed wait and can include the first handshake at
the telemetry publication boundary. These are single-run baselines.

| Accelerator | vCPUs | Memory | Init | Median / p95 | Idle CPU, fixture / net |
| --- | ---: | ---: | ---: | ---: | ---: |
| KVM | 1 | 512 MiB | <10 ms | 20 / 80 ms | 0.97% / 1.75% |
| KVM | 1 | 2 GiB | <10 ms | 10 / 30 ms | 0.42% / 1.03% |
| KVM | 4 | 512 MiB | <10 ms | 30 / 50 ms | 1.64% / 3.62% |
| KVM | 4 | 2 GiB | <10 ms | 30 / 40 ms | 1.29% / 3.28% |
| TCG | 4 | 2 GiB | 10 ms | 40 / 60 ms | 4.13% / 5.41% |

Across these samples the fixture mapped 6,496,256 bytes before
the transport group, reached a sampled maximum of 8,638,464 bytes
while established, and settled at 6,520,832 bytes after disconnect
and runtime drop. Reap returned the runner's frame counts to baseline.
The sampled maximum is not a resident memory high-water measurement.

## SSH-2 gates

1. **Protected memory:** measure peak concurrent CryptoVec occupancy;
   prove targeted and pressure-driven swap refuse locked pages while an
   ordinary-page control is evicted and restored. Verify teardown and quota
   recovery under pressure. Independently measure Mio registration and
   IPC resource settlement under realistic concurrency.
2. **Host identity:** provision root-owned mode 0600 keys in a protected
   system-state mount independent of persistent root and home. Bound and
   validate records, use atomic create-if-absent with durable file and
   directory publication, and prove stable fingerprints through reboot and
   different fingerprints across installations. Fail startup on missing
   provisioned state or key corruption.
3. **Account and public-key proof:** verify the requested principal's
   authorized keys through protected VFS and Account policy. Bind verified
   proof to a non-root Account identity. Issue a short-lived single-use
   spawn grant scoped to the authenticated connection and intended session.
4. **Sessions and capability isolation:** consume the grant exactly
   once and revoke it on cancellation or disconnect. Keep listening and
   host-key capabilities in the SSH service. Isolate child filesystem and
   service capabilities. Qualify denial, cancellation, reuse, and exit
   settlement before opt-in startup.
5. **PTY and Sunshell:** bind shell PID, PTY identity and generation
   with the PTY broker before execution. Validate master/slave readiness,
   resize, EOF, hangup, signal and reap paths. Qualify ordinary terminal
   input and output without relying on graphical OSC or a desktop login.

AWS-LC still has the independent native C ABI blocker recorded in
SSH-1F. The complete upstream ring suite remains independently unqualified.
The [network performance baseline](sunlight-net-perf-01.md) is unchanged.

## Reproduce

Use fresh output directories. First build the regression binaries
as in [SSH-1F](sunlight-ssh-1f.md#reproduction). Then run:

```sh
bash tools/ssh-russh/prepare.sh
SUNLIGHT_NATIVE_GETRANDOM_BACKEND=custom bash tools/build_native_std.sh \
  build --release --locked --offline --manifest-path tools/ssh-russh/Cargo.toml \
  --target-dir target/ssh1g/app --bin ssh-1g
python3 tools/native-c/guest.py --isolated-release --net --restrict-net \
  --cpus 4 --timeout 240 --cases tools/ssh-russh/ssh-1g-cases.json \
  --out target/ssh1g/new-tcg
python3 tools/ssh-runtime/mio_matrix.py target/ssh1g/new-tcg target/ssh1g/new-kvm \
  --restrict-net --cpus 4 --memory 2048 --timeout 240 --expect-exits 0 0 0 0 \
  --marker '[SSH1G] protocol lifecycle PASS'
python3 tools/native-c/guest.py --isolated-release --without-rand-service \
  --cpus 4 --timeout 90 --cases tools/ssh-russh/ssh-1g-denied.json \
  --out target/ssh1g/new-denied
python3 tools/native-c/guest.py --isolated-release --build-only --net \
  --restrict-net --cpus 4 --arg=--disposable-qemu-openssh-peer \
  --out target/ssh1g/new-openssh-iso target/ssh1g/app/x86_64-sunlightos/release/ssh-1g
python3 tools/ssh-russh/openssh_peer.py target/ssh1g/new-openssh-iso target/ssh1g/new-openssh
```

Replay the same ISO on KVM with CPU counts 1 and 4 and memory 512 and
2048 MiB. The SSH-1F case includes positive native entropy tests for both
getrandom generations and ring, including concurrent requests. Hosted
checks use `cargo run --release --locked --offline
--target x86_64-unknown-linux-gnu --manifest-path tools/ssh-russh/Cargo.toml
--bin ssh-1g` and `cargo test --offline --target x86_64-unknown-linux-gnu
-p sunlight-net -p sunlight-ipc -p sunlight-libc --lib -- --skip
secret_store::tests` (four libc tests excluded).
