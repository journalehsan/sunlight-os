# SUNLIGHT-SSH-1C — native socket2

December 22, 2026. [Results](sunlight-ssh-1c-results.json) · [Guest evidence](sunlight-ssh-1c-evidence/) · [Patch provenance](../../tools/vendor/socket2-0.6.7/SUNLIGHT.md)

The isolated SSH graph locks only **socket2 0.6.7**, including Tokio's
`all` edge. The workspace root does not need a global patch. Upstream
uses Unix/WASI and Windows raw handles. The native selection retains
upstream public type constants, address conversions and buffer types and
provides a target-specific Socket and SockRef. No Unix cfg is added.

The native std overlay moves a single NativeSocket between std and socket2.
It owns a generation-tagged Ring 3 descriptor, not a Unix integer or a
kernel AF_INET placeholder. SockRef borrows the transparent wrapper.
Drop sends CLOSE once and releases the cached transfer page. The libc
bridge uses the net capability and checked status replies. Only successful
synchronous transfers retain a page; failed transfers discard it. The
network service still checks caller badge and generation and owns TCP.
SHUT_WRITE sends FIN without full close; NODELAY controls smoltcp Nagle;
READINESS samples connection completion on explicit take_error. No
scheduler, daemon or installation changes.

| API | Native scope |
| --- | --- |
| Domain, Type, Protocol, SockAddr | IPv4 TCP, explicit or default protocol; IPv6 address representation only. IPv6 and datagram creation return Unsupported. UDP_EXCHANGE is a transaction, not a persistent UDP endpoint. |
| new/new_raw, bind, listen, accept/accept_raw, connect, connect_timeout | IPv4; bind is for listening. The service cannot actively connect an already bound socket. Positive backlog capped by service. Accepted sockets start blocking. |
| local_addr, peer_addr, type, domain, protocol | Service endpoint lookup and fixed transport; unconnected peer returns NotConnected. |
| send/recv, Read/Write | At most 4096 bytes/call, checked partial transfers. Vectored helpers select first nonempty buffer. Nonzero flags and peek unsupported. |
| Shutdown | Read suppresses further local reads; Write sends FIN and preserves reads; Both combines. No receive-buffer purge or independent read-side service notification. |
| Nonblocking, errors | WouldBlock, EINPROGRESS (115), connect completion via readiness and consumable take_error; no general asynchronous error queue. Terminal connect failure is classified as refusal; service cannot distinguish all timeout/reset causes. |
| Options | TCP_NODELAY, read/write deadlines and nonblocking mode. Unsupported: cloning, reuse address, linger, keepalive, TTL, broadcast, buffer resizing and IPv6 options. Other platform-only methods are absent. |
| std conversions | TcpStream/TcpListener in both directions and borrowed SockRef, no duplicate descriptor. Numeric addresses only; std hostname lookup remains unsupported. |

Blocking would-block paths use a single per-interest WAIT with remaining
deadline (u32::MAX ms for no explicit deadline). The async probe passes
the borrowed identity to the existing NET-PERF-01 reactor. It uses
WAIT_ARM/COLLECT/CANCEL, retains the owner task for socket operations and
cancels when the pending future drops. Idle samples start after registration.
The activity counter excludes guest diagnostic reads and counts other
service requests including collection and cancellation. WAIT counts WAIT
and ARM. No periodic idle requests are needed.

**SSH-1D prerequisites.** Supply Mio selector/events, token registration,
reregistration, deregistration and waker; define level-to-edge rearming,
stale generation removal, concurrent cancellation, lease expiry, readiness
after shutdown, service restart and wake ordering. Socket authority follows
the task badge. Do not transfer raw identities to workers or assume Rust
Send implies service authorization; cross-task use and final close need an
owner dispatch or explicit delegation contract. Qualify Tokio's native
connect-in-progress handling, UDP requirements and target-specific method
surface before enabling net. No Mio, russh provider or SSH protocol verdict.

## Qualification

The probe uses one release executable for both paths, two CPUs, 2048 MiB,
UID 1000 and guest loopback. Each path measures 100 creation-through-accept
cycles; 10 ms guest clock granularity makes zero unresolved. Three extra
pairs are live together and exchange tagged data. Backpressure requires
WouldBlock before draining and checking every byte. The std test moves
both types, accepts and transfers through std, borrows to change NODELAY,
and moves back. Refusal is consumed once. Tests check EOF, reverse I/O
after FIN, timeout, cancellation, listener restart and inventories.

Each idle phase settles for 2 s then holds a pending operation for 12 s.
CPU percentages use published task time / guest telemetry interval, one
vCPU = 100%. The checked transfer runs for 5.5 s with 4096-byte writes
and 1024-byte reads. Rates use elapsed guest monotonic time; telemetry
snapshots are adjacent, not atomic. One fixed-order run per accelerator
cannot establish throughput non-regression. Both paths reserve 24,576 RX
and 12,288 TX bytes for one listener and two streams. See serial logs for
allocation/release totals, native FD and frame settlement.

| Guest | Path | Listener CPU % (probe/service) | Stream CPU % (probe/service) | MB/s | Active requests/s | Connect p50/p95 ms |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| KVM | socket2 | 0.0039/1.6551 | 0.0064/2.1103 | 6.919 | 10695.27 | 0/10 |
| KVM | adapter | 0.0072/1.7537 | 0.0135/2.0437 | 8.108 | 12534.73 | 0/10 |
| TCG | socket2 | 0.02/1.7616 | 0.0175/2.0637 | 3.104 | 4750.55 | 0/10 |
| TCG | adapter | 0.019/2.4041 | 0.019/2.5773 | 5.085 | 7824.18 | 0/10 |

**Functional PASS, performance partial.** All four idle windows per
accelerator recorded zero additional WAIT/ARM and zero non-diagnostic
network service requests. Both accelerators observed backpressure at
11,112 bytes. Allocation/release balanced at 214 sockets after socket2
and 417 after both paths. Native INET placeholders stayed 0 → 0 and
both processes exited 0 with zero remaining FDs, stack and owned frames.
Throughput was lower for socket2 in both samples; the two paths use
different blocking and reactor strategies. No causal attribution.

The first attempt exited 101 before the first net_server telemetry row;
the probe now waits for publication. The pilot passed but included address
checks in latency and used coarse telemetry boundaries. Only the final
same-image runs above use matched timing. KVM became accessible after the
initial TCG runs. Debug exit 33 corresponds to successful guest completion.

359 hosted tests passed, including DNS. The separate ordinary desktop
smoke used the existing ISO, not this build. DNS and NTP worked and TLS
entered its service loop. The gate did not observe the built-in shell
marker, so no TLS handshake or desktop application transfer is claimed.
See desktop.log for selected markers; the full local trace is under
target/ssh1c/desktop. No production/profile-wide regression verdict.

## Reproduce from the repository root

Use a new output directory in place of third. Run serially. Validate the
ISO digest in build-identities.json before replay. Only the disposable
guest uses the new service and probe.

```sh
bash tools/build_native_std.sh build --release --locked --offline --manifest-path tools/ssh-runtime/Cargo.toml --target-dir target/ssh1c/probe
python3 tools/native-c/guest.py --isolated-release --cpus 2 --net --timeout 230 --expect-exit 0 --arg=--socket2 --out target/ssh1c/third target/ssh1c/probe/x86_64-sunlightos/release/ssh-runtime
timeout 230 qemu-system-x86_64 -accel kvm -cpu host -m 2048M -smp 2 -cdrom target/ssh1c/third/guest.iso -boot d -display none -monitor none -serial file:target/ssh1c/third/kvm-serial.log -device isa-debug-exit,iobase=0xf4,iosize=0x04 -no-reboot -device virtio-rng-pci,disable-modern=on -netdev user,id=net0 -device virtio-net-pci,netdev=net0,disable-modern=on
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-net -p sunlight-ipc -p sunlight-libc --lib
python3 tools/network_tls_gate.py --tcg --cpus 2 --ram 4096 --timeout 90 --evidence target/ssh1c/desktop
```
