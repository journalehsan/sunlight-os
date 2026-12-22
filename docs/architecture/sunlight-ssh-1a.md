# SUNLIGHT-SSH-1A — native networking dependencies

**PARTIAL**, based on `a7091807a` and the existing SSH-1 working tree.
The [SSH-1 report](sunlight-ssh-1.md) is historical evidence. The
[results ledger](sunlight-ssh-1a-results.json) distinguishes build, execution
and protocol gates. No daemon, remote shell or provider changes.

## Native compatibility matrix

The target is `x86_64-sunlightos`, x86-64 System V, static ELF, panic abort,
with the pinned Rust std overlay and the userspace linker script. The target
does not declare Unix or Windows. Independent dependency checks start from
the SSH-1 lock, verify registry pins, and save each effective target feature
tree and compiler log under `target/ssh-1a/dependencies`. Cargo scheduling
can interleave diagnostics; the entries below identify the first relevant
failure within each dependency.

| Package and requested features | Native compile | Actionable diagnostic and edge |
| --- | --- | --- |
| Mio 1.2.6: net, os-poll, os-ext | BLOCKED | E0432 `crate::sys::IoSourceState` in `src/io_source.rs`; also missing TCP/UDP, selector, event and waker platform definitions. Tokio net activates these features. |
| socket2 0.6.7: all | BLOCKED | E0583 missing `sys`; explicit `Socket2 doesn't support the compile target`. Activated by Tokio net. |
| getrandom 0.2.17: no features | BLOCKED | `target is not supported` in the backend dispatcher. ring depends on this version; its dev_urandom_fallback feature does not select a SunlightOS backend. |
| getrandom 0.4.4: std, sys_rng, wasm_js | BLOCKED upstream; PASS with custom hook in probe | `target is not supported. You may need to define a custom backend`. rand 0.10.5 and SSH dependencies select this version; wasm_js does not apply to this target. |
| russh-cryptovec 0.66.2: ssh-encoding | BLOCKED | E0433 unresolved `nix` in `platform/unix.rs` for memory locking. The source platform selection and Cargo's dependency selection disagree on this target. |
| ring 0.17.14: alloc, dev_urandom_fallback (effective features from lock) | BLOCKED | Cascades from getrandom 0.2.17. Does not establish ring's own native build, link, provider initialization or interoperability. |
| aws-lc-rs 1.20.0: alloc, aws-lc-sys | BLOCKED | aws-lc-sys 0.48.0 C build: `internal.h:552:3: error: unknown type name 'pthread_rwlock_t'`. No supported native C provider ABI established. |
| Tokio 1.55.0: rt, net, io-util, sync, time | BLOCKED | Mio and socket2 fail before Tokio networking can compile. Listener/stream APIs and execution NOT_RUN. The SSH-1 adapter uses Tokio without net. |
| russh 0.66.2: defaults off + ring | BLOCKED | Direct and transitive blockers: cryptovec, Tokio's Mio/socket2, getrandom 0.4 plus ring's 0.2. No russh source compilation verdict. |
| russh 0.66.2: default | BLOCKED | Same common blockers plus AWS-LC C build; this profile does not use ring's getrandom 0.2 edge. |

## Platform boundary

The native std overlay has no socket backend. The libc bridge has IPv4
stream descriptor creation, address conversion, bind/listen, blocking
connect/accept, nonblocking data transfer and close. FDs carry kernel
endpoint generations; bridge entries pair those with service socket
identities. Verify descriptor replacement, duplicate ownership and cleanup
before exposing this as safe std/socket2 ownership. Remaining gaps include
nonblocking accept, connect completion with a real pending error, supported
socket options, bidirectional shutdown semantics, IPv6 and UDP. CLOSE is
not a half-close. A Unix cfg override or fake option success would mask
incompatible semantics.

Use the existing ring-3 net_server as the readiness owner. Its WAIT accepts
generation-qualified per-socket interests, returns ready masks, and already
has deadlines and deferred-reply liveness. Native thread parking can wake
the parked thread but cannot interrupt that thread's in-flight WAIT. The
socket's task badge also prevents an unrelated helper from simply waiting
on it. Before wiring Mio, qualify an interruptible wait through an
authenticated notification or cancellation path that allows registered
socket events, selector wake, and deadline to race safely. Keep registration
and token mapping in userspace. Verify rearm after WouldBlock, fairness,
read/write and close/error flags, deregistration versus completion,
cross-thread wake, bounded wait sets, and stale events after descriptor reuse.
No new selector or socket2 backend is installed by this milestone.

The probe's getrandom 0.4 custom hook calls the existing conditioned kernel
entropy bridge before Tokio initialization. Failure returns a getrandom
custom error without providing fallback entropy. A boot with entropy not
ready is not covered by the normal guest runner. This hook is opt-in and
only defined by the probe binary; TLS's existing backend is untouched.
Provider builds still need one tested entropy path for every active
generation. Prefer the minimal ring configuration for the next attempt.
The ring profile retry with the 0.4 custom backend selected still diagnosed
Mio, socket2, and getrandom 0.2.17. It also hit an independent disk-write
error, so it does not supersede the clean isolated failure matrix
(`target/ssh-1a/russh-ring-custom.log`).
Cryptovec needs a real protected allocator/locking contract, with page
ownership, residency and cleanup semantics and failure propagation; no
matching native mlock contract was found. Zeroization alone does not
establish that contract.

## CPU and resource limits

SSH-1 measured 59.65 ms of probe CPU over 1.999 s of guest time (~2.98%
of one vCPU). This was a probe-process sample, excluding net_server.
The adapter resubmits a synchronous WAIT after each 20 ms timeout while
interests remain; net_server separately drives frame progress with a 10 ms
timed receive. These are avoidable wake candidates, not measured per-source
CPU attribution. The <1% incremental idle goal requires matched baseline,
runtime-only, listener, established, active and settled windows, with
service CPU, timer and IPC counters. The extended probe checks loopback
cycles and process settlement separately from that performance gate.
The extended guest attempt stopped before QEMU: the host linker for the
runner's libm build script exited with SIGBUS. The 100 cycles, concurrent
connections and cleanup from this build are NOT_RUN. See
`target/ssh-1a/guest/runner-build.log`.

## Hosted libc stall

The isolated hosted default-options test timed out after 8 s (124).
GDB stopped in `validate_options -> sunlight_libc::getuid -> syscall0(35)`.
Linux x86-64 interpreted syscall 35 as `nanosleep`. The identity check is
present in the baseline and was introduced with SecretStore in `4d8ab728b`;
it predates this milestone. The hosted test calls native ABI, so it cannot
serve as native policy evidence. Preserve both owner checks and use explicit
fixture identities for hosted validation, plus a native test for actual
UID/GID. No assertion is disabled here. Evidence:
`target/ssh-1a/secret-existing.log` and `target/ssh-1a/secret-gdb.log`.

## SSH-2 prerequisites

1. Qualify an interruptible readiness path and FD handoff on native TCP.
   Compare real Tokio net against the adapter, including cancellation,
   concurrent accepts, partial writes, sustained backpressure, EOF and reuse.
2. Resolve both entropy generations for ring; link one upstream provider,
   qualify initialization/error handling and secure buffers, then compile
   russh and verify protocol interoperability separately.
3. Keep protected host-key state independent of persistent root. Require
   root ownership, mode 0600, bounded validation, create-if-absent,
   durable file and directory publication, reboot fingerprint stability,
   and distinct fingerprints across installs. Fail startup on missing
   provisioned, unreadable or corrupt keys. SecretStore RequireDurability
   currently rejects; the [protected VFS path](../filesystems/vfs-protected-ssh-file-ownership.md)
   and [SunFS roadmap](../filesystems/sunfs/sunfs-implementation-roadmap.md)
   define independent ownership and durability gates.
4. Before service activation, qualify Account's scoped authenticated spawn,
   PTY binding and disconnect/reap through the SSH-1 service boundary.

## Reproduce

```sh
python3 tools/ssh-runtime/check-native-deps.py
SUNLIGHT_NATIVE_GETRANDOM_BACKEND=custom bash tools/build_native_std.sh build \
  --release --locked --offline --manifest-path tools/ssh-runtime/Cargo.toml \
  --features native-entropy-probe
python3 tools/native-c/guest.py --cpus 2 --net --timeout 90 --expect-exit 0 \
  --arg=--extended --out target/ssh-1a/guest \
  tools/ssh-runtime/target/x86_64-sunlightos/release/ssh-runtime
```
