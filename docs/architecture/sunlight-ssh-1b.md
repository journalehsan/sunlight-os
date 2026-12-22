# SUNLIGHT-SSH-1B — native qualification recovery

December 22, 2026. Source base 9394b8a4ed3a6c019d98aa15a2de30f1412f2a03
plus the uncommitted qualification changes. See the [ledger](sunlight-ssh-1b-results.json)
and [evidence](sunlight-ssh-1b-evidence/). SSH-1 and SSH-1A remain historical.
The qualification covers the native adapter, not an SSH server.

## Host linker — recovery PASS

The [original Cargo command](sunlight-ssh-1b-evidence/runner-build.log)
failed before QEMU. The [full linker invocation](sunlight-ssh-1b-evidence/original-linker.log)
from systemd matches the output, hash and temporary object path. PID 2340669,
TID 2341011, signal 7 BUS_ADRERR, 05:15:58 +0330. GCC 16.2.1 drove
rust-lld (LLD 22.1.6), not system BFD. Rustc 1.98.0-nightly 8954863c8,
Cargo 1.98.0-nightly 0b1123a48. The other simultaneous linker, PID
2341964, was building proc-macro2 under tools/ssh-runtime/target.
The journal [records ENOSPC](sunlight-ssh-1b-evidence/historical-capacity.log)
storing both cores. The original instruction and historical memory,
swap and exact space counters are unavailable.

The same failure recurred in [support build](sunlight-ssh-1b-evidence/support-build.log)
alongside three archive rename failures with ENOSPC. In the
[retained recurrence](sunlight-ssh-1b-evidence/lld-gdb.log), PID 2165921
faulted at 0x7f65f257695d on a vector store to 0x7f65f0d9c000, inside
the rustversion build-script output mapping 0x7f65f0d92000–0x7f65f0e00000.
This was an output write. The two original libm ELF relocatables (2,568
and 159,752 bytes) match the controlled failing build byte for byte.
No evidence implicates truncated inputs or a competing writer to that path.

Changing only the libm output directory capacity in private mount namespaces
reproduced [SIGBUS and exit 101](sunlight-ssh-1b-evidence/limited.log)
at 320 KiB. At 8 MiB, [control 1](sunlight-ssh-1b-evidence/control1.log)
and [control 2](sunlight-ssh-1b-evidence/control2.log) produced identical
runner hashes. The build script alone is 540,872 bytes. These replays use
the SSH-1A case manifest only to test linking. Run from checkout root with
`unshare -Urnm bash docs/architecture/sunlight-ssh-1b-evidence/repro.sh 320k`
or replace 320k with 8m. Requires the retained paths. Mounts are private
and disappear on exit. The [recovery snapshot](sunlight-ssh-1b-evidence/recovery-environment.log)
shows 19,444,170,752 bytes available RAM, 21,818,523,648 free swap,
80,335,921,152 available on Btrfs and 14,390,390,784 on /tmp with
4,061,822 free inodes. Btrfs reports no fixed inode count. It had
only 1 MiB unallocated and DUP metadata 93.93% used. Free data bytes alone
did not predict successful writes. The evidence strongly supports unavailable
backing space for mapped output; the original Btrfs allocation class is
unproven. Private tmpfs build roots recovered operation without changing
the filesystem, clearing shared targets or stopping VMs.

## ABI isolation — PASS

The Linux-hosted SecretStore test entered syscall 35 as nanosleep.
Libc now compiles the six assembly entry points only for the SunlightOS
and freestanding targets. Hosted Unix uses real process identity via libc;
unsupported raw operations return the native unsupported error. The Linux
errno cell belongs to the host thread. A parallel dirent assertion saw 5
instead of 123 with the old shared fallback. Hosted TLS no longer interprets
the host thread pointer as a SunlightOS TCB. Signal return and native std
startup were already target gated; the thread trampoline delegates to the
same raw boundary. IPC register, message, triple-return and input diagnostic
paths exclude hosted builds. The two Helios document clients opt into the
existing tagged musl guest bridge. Experimental authority calls fail disabled
on hosts. Native syscall numbers, dispatch and capability checks are unchanged.

SecretStore policy tests explicitly exercise root and independent UID/GID
mismatches. A Linux test checks the actual process against /proc/self/status.
The native actor compares PID with IPC and verifies UID/GID 1000 and denial
of system ownership. No key material is created. Bounded hosted order:
`timeout 90 cargo test --locked -p sunlight-libc --target x86_64-unknown-linux-gnu --lib secret_store`
(4), then the same command without the filter and with 120 seconds (133),
then sunlight-ipc (195). Logs: secret-b, libc-b and ipc-b in the evidence
directory. All passed.

## Native randomness and TCP — PASS

The old opt-in hook used sl_std_entropy directly. It could not establish
ring-3 service use. The probe now calls sunlight_libc::getrandom with flags
zero through the pinned getrandom 0.4 custom backend. The native std
bootstrap bridge stays separate. The positive boot qualified virtio-rng.
Each case observed a ready rand_service and exactly 513 GETs / 8,480 bytes:
one 32-byte initialization before Tokio, then four barrier-synchronized
threads with 64 requests each of 33 bytes (two IPC chunks). All threads
joined; buffers were wiped. A second release image omitted rand_service
with kernel entropy still ready. The same probe received the custom error
and verified the destination was zeroed. A separate boot without virtio-rng,
RDSEED or RDRAND stopped at capability bootstrap before userspace.
No weaker entropy path or provider was added.

The first recovered guest failed because native std process::id panics.
A subsequent batch exited zero twice but ran smoke mode twice. The probe
now reads the native startup argv and the verifier requires the actual
extended markers and six measurements. Those failed attempts are retained
under target/ssh-1b/{functional,qualification}. The established adapter is
unchanged. On loopback port 42222, 100 sequential sessions, three pairs
of concurrent sessions and one session after rebinding the same listener
completed. Each checked 8,193 tagged bytes with writes bounded to 4,096,
reads bounded to 1,023, a one-byte response and zero read after peer close.
Timer abort, idle accept cancellation and cancellation of a pending read
before successful reuse passed. This covers orderly peer closure, not RST.

Live sockets/listeners/streams, RX/TX buffers and reserved bytes started
and finished at zero. Allocated/released: 216/216 sockets, 2/2 listeners,
214/214 streams. The case exited normally; waitpid, zero owned frames,
zero FDs and stack after reap, zero INET references, zero service rows
and references, and five temporary names before and after were observed.
The adapter uses service identities rather than kernel TCP FDs.

## Measurement

The ordinary installed image validates its packaged payload and does not
inject this runner, seed or private services. The established headless ISO
path used fresh per-run targets, two TCG vCPUs, 2 GiB, release kernel with
cpu_accounting_diag, and release support binaries. All phases use one boot,
one probe and one net_server. Baseline parks the actor before Tokio with
the service already running. Runtime parks Tokio without network interests.
The listener and stream hold a pending accept and read respectively.
Active counts checked payload bytes. Settled follows both closes and zero
live objects. Each idle interval follows three seconds settling and requests
62 seconds; the verifier enforces at least 60 seconds of published guest time.

| Phase | Seconds | Busy % | Δ points | Probe % | net_server % | Timer IRQ/s | Wakes/s | Receive timeouts/s | WAIT/s |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| baseline | 62.02 | 6.50 | 0.00 | 0.02 | 1.84 | 197.80 | 197.79 | 98.80 | 0.00 |
| runtime | 62.01 | 7.84 | 1.34 | 0.01 | 2.21 | 197.74 | 197.50 | 98.68 | 0.00 |
| listener | 62.01 | 14.14 | 7.64 | 2.93 | 4.77 | 197.72 | 295.96 | 98.47 | 49.59 |
| established | 62.00 | 13.69 | 7.19 | 2.78 | 4.83 | 197.80 | 297.24 | 98.87 | 49.79 |
| active | 10.00 | 136.52 | 130.02 | 57.92 | 63.53 | 197.80 | 8189.34 | 52.70 | 3.10 |
| settled | 61.99 | 8.00 | 1.49 | 0.01 | 2.26 | 197.80 | 197.46 | 98.66 | 0.00 |

**PARTIAL overall.** Measurements PASS; the <1% incremental idle goal remains BLOCKED. The listener added 7.64 points and the established connection 7.19. Active traffic delivered 32,787,668 bytes. The [positive serial log](sunlight-ssh-1b-evidence/final-serial.log) and [denial log](sunlight-ssh-1b-evidence/denied-serial.log) include final process settlement.

Percentages divide runtime by guest wall time, with one vCPU equal to
100%. Busy sums both cores; concurrent work can exceed 100%. Delta subtracts
guest baseline. Timer IRQs, scheduler wakeups and IPC wakeups are distinct
global counters. Service receive timeouts and WAIT requests are direct
guest-only counts; three diagnostic reads per boundary contribute to
progress. CPU telemetry and service snapshots are adjacent, not atomic.
The 10 ms frame receive deadline remains active without clients. Pending
interests add the adapter's synchronous 20 ms WAIT resubmissions. The
post-close disappearance of WAITs distinguishes that activity from the
service cadence. No delay or scheduling workaround was introduced.
TCG load varies: the earlier [pilot](sunlight-ssh-1b-evidence/first-cpu.json)
overlapped other builds. Treat deltas as observations, not causal precision.

## Reproduce

Use a fresh, adequately sized tmpfs directory in place of RUN. Build with
`SUNLIGHT_NATIVE_GETRANDOM_BACKEND=custom bash tools/build_native_std.sh build --release --locked --offline --manifest-path tools/ssh-runtime/Cargo.toml --features native-entropy-probe --target-dir RUN/probe`.
Use the [case list](sunlight-ssh-1b-evidence/final.json) with both ELF paths
set to RUN/probe/x86_64-sunlightos/release/ssh-runtime.

```sh
python3 tools/native-c/guest.py --isolated-release --cpus 2 --net --timeout 700 --cases RUN/final.json --out RUN/final
python3 tools/native-c/guest.py --isolated-release --cpus 2 --without-rand-service --timeout 60 --expect-exit 0 --arg=--rand-unavailable --out RUN/denied RUN/probe/x86_64-sunlightos/release/ssh-runtime
python3 tools/ssh-runtime/verify.py RUN/final RUN/denied
```

Verify before removing build trees: the verifier rehashes the live artifacts.
Historical build paths in the ledger are provenance. SSH daemon, forwarding,
provider builds, protocol sessions, physical hardware and production
enablement were NOT_RUN. Prior dependency blockers remain BLOCKED.
