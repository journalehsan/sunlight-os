# SUNLIGHT-SSH-1 — native runtime compatibility

Baseline a7091807a, December 22, 2026. See the [machine ledger](sunlight-ssh-1-results.json)
for verdicts, serial excerpts and the feature lists, and the [isolated Cargo.lock](../../tools/ssh-runtime/Cargo.lock)
for dependency edges and checksums. The audit extends [installer alpha](../installer-alpha-audit.md).
No installed command, service registration, host forwarding, production key or remote login.

## Verdict: PARTIAL

PASS in a disposable two-vCPU TCG guest: UID 1000, 100 ms timer observed
at 100 ms, aborted timer and cancelled idle accept, three cycles of two
live loopback connections, 8193-byte tagged requests with bounded partial
writes and reads, one-byte replies and EOF. Socket/listener/stream counts
settled to zero; runner exit 0, clean reap. Idle accept consumed 59.65 ms
of probe CPU in a 1.999 s telemetry interval (~3% of one vCPU), excluding
net_server. This is one sample, not a production CPU budget. Larger ELF
acquisition failed with Capacity before size optimization; unresolved.
Sustained write backpressure and arbitrary network load remain NOT_RUN.

Hosted network (31), memory (15) and SSH config (6) tests passed.
Native TLS compiled; TLS sessions were NOT_RUN. The broader libc suite
stalled at secret_store default options, also in isolation. Validation uses
native UID/GID syscalls. RequireDurability explicitly returns unsupported.
No durable host key was qualified. Both russh builds are BLOCKED, so
initialization, handshake and authenticated shell are NOT_RUN.

## Dependency matrix

The table below records the original audit. The
[SSH-1F dependency matrix](sunlight-ssh-1f.md#dependency-matrix) supersedes it
for the locked native ring profile.

Cargo resolves three profiles for x86_64-sunlightos. The lock also contains
conditional packages for other platforms; use the target trees to distinguish
active dependencies. The native std build uses the repository overlay and
panic abort. The target is neither Unix nor Windows nor Wasm.

| Component | Evidence and decision |
| --- | --- |
| Tokio 1.55.0 | Current-thread rt, sync, time and io-util can link independently. Rabbit's existing rt/sync/time selection is untouched. Server code uses TcpListener, ToSocketAddrs, accept, spawned tasks, async I/O and timeout. russh adds net and macros on this target even for a caller-supplied stream. |
| Mio 1.2.6 / socket2 0.6.7 | BLOCKED. net/os-poll/os-ext need selector, events, waker, source registration, TCP and UDP sys implementations. socket2 all rejects the target. Native std has no functional socket backend. Rust std thread parking and timers do not provide a network reactor. |
| russh 0.66.2 default | BLOCKED. aws-lc-rs 1.20.0 / aws-lc-sys 0.48.0 C compilation encountered missing pthread_rwlock_t. Require a supported target toolchain, ABI, threading and entropy before provider qualification. |
| russh 0.66.2 defaults off + ring | BLOCKED. ring 0.17.14 pulls getrandom 0.2.17. No supported target selected. Its Cargo fallback feature name is not evidence of an available or approved random device. |
| rand 0.10.5 / getrandom 0.4.4 | BLOCKED on both paths. wasm_js does not select a SunlightOS backend. Audit both getrandom generations separately; the TLS daemon's 0.2 custom registration does not cover another binary or 0.4. |
| russh-cryptovec 0.66.2 | Ring build reaches Unix memory locking code without a target nix dependency. Require supported secure-buffer semantics; do not pretend mlock succeeds. |

The [std random overlay](../../tools/native-std/overlay/random/sunlightos.rs)
calls sl_std_entropy, checking SYS_SECURE_ENTROPY_READY before obtaining
kernel-conditioned words. The probe requests and wipes 32 bytes without
printing them. That checks availability only. Provider-specific CSPRNG,
failure propagation, key generation and signing remain separate gates.

## Native TCP boundary

[Adapter](../../tools/ssh-runtime/src/lib.rs) uses native std and the existing
ring-3 net_server protocol, not Linux descriptors. Socket ownership and
generation checks stay in the service. Its CONNECT initiates establishment;
wait for WRITE. ACCEPT and single-page transfers retry only after WOULD_BLOCK
and a relevant wake. Each SHM page is released before suspension. Full CLOSE
is distinct from a half-close. Native libc's descriptor bridge rejects
nonblocking connect/accept and shutdown; changing that ABI is unnecessary here.

A Tokio LocalSet owns the sockets and reactor. IPC badges identify individual
tasks: moving WAIT to a blocking worker loses the creating task's identity.
Rc prevents migration. A bounded channel parks the driver when empty. With
pending requests the driver submits up to 32 interests per WAIT, yields
between 20 ms service waits and discards cancelled oneshots. No accept or
transfer runs in the driver. A timeout can therefore cancel interest without
consuming bytes. A full wait set can delay queued requests; bound admission
below that limit. The 20 ms wait plus IPC grace can delay unrelated timers;
control and single-page calls also have synchronous one-second IPC deadlines.
This is not Tokio AsyncRead/AsyncWrite or Mio. SSH-2 needs an interruptible
selector wakeup, fairness under saturation, stale-event and half-close tests.

The size-optimized LTO probe exposed a nonzero memset loop during TLS area
initialization. QEMU sampled RIP 0x40e73c repeatedly; disassembly showed
test rdx,rdx followed by jne back to that test. The exported x86_64 memset
now uses rep stosb so LLVM cannot lower the fill back into itself. Hosted
memory tests cover the portable helpers; the native boot exercises the export.

## SSH-2 service boundary

* Start opt-in sunlight-sshd under sunlightd only after strict ssh_config
  validation and Account, session, network and key-store readiness. Keep
  listener and host-key authority out of session children. Disable password,
  forwarding, shell and subsystem requests until individually qualified.
* Use a separately mounted protected system-state directory under
  /etc/sunlight, independent of a persistent root or user home. Use
  secret_store create_if_absent/load with root ownership, 0600, bounded
  format validation (default 4096 bytes), private staging and wipe. Require
  atomic durable publication, stable fingerprint across reboot and different
  fingerprints per install. Missing provisioned state, corruption or
  unreadable keys must stop startup. Never regenerate on ordinary boot.
* Verify public-key proof against VFS-protected authorized keys and Account
  policy. Account must issue a scoped single-use grant for the verified
  non-root principal. Session manager consumes it for authenticated spawn;
  no caller-supplied UID, token reuse or inherited daemon capabilities.
* Extend authenticated spawn to bind shell PID, PTY ID and generation before
  execution. CREATE returns master and control; libc openpty is insufficient.
  Use ATTACH_SLAVE, preserve broker owner checks, qualify master readiness,
  resize, hangup, disconnect and reaping alongside existing slave waits.
  Sunshell needs conventional terminal input independent of graphical OSC.
* A future SFTP worker needs its own session-scoped VFS namespace, handle
  limits, path and symlink confinement, quotas and revocation. No daemon
  filesystem authority or shell command translation.

## Reproduction

From the checkout root, fetch once, then build each profile separately:

```sh
cargo fetch --locked --manifest-path tools/ssh-runtime/Cargo.toml
bash tools/build_native_std.sh build --release --locked --offline --manifest-path tools/ssh-runtime/Cargo.toml
python3 tools/native-c/guest.py --cpus 2 --net --timeout 90 --expect-exit 0 tools/ssh-runtime/target/x86_64-sunlightos/release/ssh-runtime
```

Append `--features ring --keep-going` or `--features aws --keep-going`
to the build for the two upstream attempts. Inspect each with
`cargo tree --locked --manifest-path tools/ssh-runtime/Cargo.toml -Zjson-target-spec --target tools/targets/x86_64-sunlightos.json -f '{p} {f}'`
and the corresponding feature flag. The native C harness accepts a native
Rust ELF; the guest-only kernel build omits storagectl like other excluded
desktop payloads because its build script skips ordinary staging.
