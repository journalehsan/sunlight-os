# SUNLIGHT-NET-PERF-01 — event-driven network idle

**PARTIAL** · December 22, 2026. See the [ledger](sunlight-net-perf-01-results.json)
and [native evidence](sunlight-net-perf-01-evidence/). The workload is TCP
loopback inside a disposable native release guest. No daemon or forwarding.

## Diagnosis

Three paired release replays (two TCG CPUs, 2 GiB) used the same two
hashed images throughout, before transfer-page reuse. Each cell is the
median before → after. Delta is computed within each boot before taking
the median. Guest and host percentages are separate.

| Phase | Guest % | Delta points | Probe % | Service % | QEMU host % |
|---|---:|---:|---:|---:|---:|
| Parked | 7.58 → 6.58 | 0 → 0 | .014 → .016 | 2.08 → 1.84 | 9.86 → 9.01 |
| Runtime | 7.01 → 7.40 | −.47 → .82 | .005 → .007 | 2.00 → 2.01 | 9.60 → 9.81 |
| Listener | 13.63 → 7.39 | 6.15 → .81 | 2.70 → .006 | 4.70 → 2.27 | 16.21 → 9.78 |
| Established | 12.30 → 8.12 | 4.31 → 1.59 | 2.52 → .006 | 4.24 → 2.62 | 14.91 → 11.24 |
| Active | 133.76 → 136.53 | 126.19 → 130.17 | 54.18 → 56.86 | 61.91 → 63.96 | 147.30 → 149.14 |
| Disconnected | 7.35 → 7.55 | −.22 → 1.19 | .006 → .004 | 2.02 → 2.05 | 9.81 → 10.79 |

Idle WAIT submissions fell from 49.02/s and 49.14/s to zero. Guest
wakes fell from 289/292 to 195/196 per second. The listener median
met the target but one replay added 16.55 points during overlapping
builds. Runtime and established medians missed. Other isolated guests
ran concurrently during parts of the series. Ten-second active throughput
fell from 1.91 to 1.50 MB/s median; host load varied substantially and
throughput non-regression is unproven. The final reuse build has one
expanded run only. Do not extrapolate these results to KVM or desktop.

The [SSH-1B serial trace](sunlight-ssh-1b-evidence/final-serial.log)
records 3,075 and 3,087 WAIT calls during 62 s without application traffic,
versus zero with just Tokio and zero again after close. Runtime alone used
0.01% probe CPU. The listener and stream used 2.93% and 2.78%, with service
CPU rising from 2.21% (runtime) to 4.77% and 4.83%. Wakeups increased from
197.5/s to 296.0 and 297.2/s. The extra ~99 wakes/s match a request and
completion for each of ~50 waits/s. Service receive timeouts remained near
99/s. This identifies the dominant *incremental* source; the entire 7.64
and 7.19 point differences cannot be assigned to that path.

The previous LocalSet task submitted a synchronous 20 ms wait, built a
fresh SHM page and vectors, then yielded and resubmitted even on timeout.
Increasing that timeout would also stall unrelated futures and cancellation
on the sole executor. The scheduler and timer policy have not changed.

## One-shot wait sets

The socket owner still issues every I/O operation and validates readiness
through the Ring 3 network service. IPC badges identify tasks. Passing
socket numbers directly to another thread would change the authenticated
caller. Kernel notify-send is a stub; native futex keys are VM-local.

* WAIT_ARM uses the existing WAIT SHM layout with per-identity masks,
  count in word 0, relative lease in word 1 and a fresh private 128-bit
  ticket in words 2–3. The caller obtains the ticket from native secure
  entropy. The service copies identities and masks, releases the page and
  checks current levels under the caller badge. All three operations reply
  with the WAIT label and status, identity and bits in words 0–2.
* Immediate readiness bypasses the collector. WOULD_BLOCK means the set
  is armed. WAIT_COLLECT presents that bearer ticket in words 0–1 and
  attaches one deferred reply. The ticket conveys observation of this
  set only, never authority to operate a socket. A single worker per
  reactor blocks in IPC; the executor waits on its oneshot, new interests
  and closure of pending receivers. The service rechecks levels after
  attachment, including data queued before collection. This is level
  readiness; a competing consumer can drain it. Wrappers retry real I/O.
* WAIT_CANCEL takes the same two words and requires the original badge.
  Removal precedes completion. If cancellation wins before attachment,
  late collection sees a missing ticket. If completion wins, its private
  oneshot cannot satisfy a new registration. On changes the adapter
  rebuilds the set and checks levels again. The table retains storage
  between passes. Legacy WAIT stays synchronous.
* ACCEPT is listener backlog, WRITE covers connect completion and send
  space, READ includes EOF, and reset/closed/error are terminal. The
  executor owns operation timeouts; the 30 minute maximum lease bounds
  abandoned registrations. Deferred reply liveness and dead-owner removal
  cover normal teardown. Transport failure is an error; no transparent
  reconnection to a replacement service is assumed.

## Service deadlines and future Mio

The live path is net_server → TcpManager::progress → smoltcp Interface::poll
→ ProxyNetDevice → local queue or kernel NetRx. Local packets, including
ARP, bypass NIC counters. Incoming IPC interrupts timed receive. No NIC
arrival event is multiplexed with that receive. smoltcp poll_at alone
cannot forecast ingress, newly queued loopback packets or owner exit.
Retain the 10 ms receive ceiling until a latched RX event can participate
in the same wait. Then drain RX, recheck after arming and use the earliest
smoltcp retransmission/ARP/lease, TCP connect/close/reap and application
deadline. Keep DHCP acquisition and resolver exchanges in their existing
owners. No service timer savings are claimed.

A future Mio registry could map descriptor generations and user tokens
to these one-shot sets, cancel and rebuild on reregister/deregister, and
merge a local wake channel with completions and the nearest timer.
It still needs FD duplication/last-close tracking, fairness beyond 32
interests, independent invalidation of one stale member in a mixed set,
explicit service-generation handling and tests of concurrent deregistration,
shutdown and error delivery. This is not an edge-triggered backend.

## Reproduction

Build the original SSH-1B tree and this tree separately using the
[SSH-1B release command](sunlight-ssh-1b.md#reproduce), with private targets.
Use tools/native-c/guest.py --isolated-release --cpus 2 --net --timeout 750
--expect-exit 0 --arg=--measure-cpu --out ROOT/VARIANT ELF for variants
before and after. Use --arg=--extended for functional and --arg=--soak
with --timeout 1600 for prolonged idle. Run
`python3 tools/ssh-runtime/net_perf.py ROOT` on retained images. On a KVM
host repeat with --accel kvm, --cpus 1 or 4 and --memory 512 or 2048.
Replay checks the ISO hash and alternates ordering. Host CPU uses QEMU
process ticks over host monotonic time, sampled at serial boundaries;
guest busy sums cores over guest elapsed time. One core is 100% in each
domain. The two clocks and the telemetry and diagnostic reads are not
atomic. A parked probe is not an absent process or a desktop.

## Functional and sustained-load evidence

The [extended case](sunlight-net-perf-01-evidence/reuse-serial.log) passed
100 sequential cycles, three concurrent pairs, partial I/O, timer and read
cancellation, EOF and listener restart. Allocations/releases balanced at
216 sockets, two listeners and 214 streams. Both cases exited cleanly
with zero remaining descriptors, stack and owned frames. DHCP acquired
10.0.2.15/24. The host network suite passed 31 tests.

The [soak](sunlight-net-perf-01-evidence/soak-serial.log) held a read pending
for 902.006 seconds with zero new WAIT requests and 4.102 ms probe CPU.
Data then completed the pending read, eight reverse-direction idle/read
transitions succeeded, and the checked transfer and final duplex exchange
completed. This was the readiness build before transfer-page reuse.

The expanded --full-cpu case adds created and bound sockets, then a
62-second bidirectional transfer. Both [legacy adapter](sunlight-net-perf-01-evidence/legacy-serial.log)
and [new adapter](sunlight-net-perf-01-evidence/full-serial.log) failed
allocating a fresh SHM page during sustained reads (exit 101). Both used
the updated service. The exhausted allocator resource is unproven. The
final adapter retains at most one page per socket after successful
synchronous transfer. The service copies and unmaps before replying.
The local task removes the page from its cache before IPC; an uncertain
or failed operation discards it. The rerun transferred 159,831,040 bytes
in 62.003 s (~2.58 MB/s) and settled. No comparable completed legacy
62-second throughput exists.

For 100 cycles the legacy and readiness builds both reported p95 10 ms
connect-through-accept and 30 ms exchange-through-close. The reuse build
reported 0 and 20 ms. The guest clock quantizes these samples in 10 ms
steps; zero means unresolved. These are aggregate operation times, not
wire latency or proof of a latency improvement.

The desktop, absent-probe baseline, post-exit CPU window, DNS, TLS,
service restart and forced send-buffer saturation were not run. No
separate attribution exists for runnable versus blocked time, Tokio
poll outcomes, spurious wakeups, protocol versus driver execution,
per-operation IPC reply counts or loopback packet counts. Timer IRQs
are not Tokio expirations. The activity selector counts WAIT and ARM,
not COLLECT and CANCEL. Idle windows start after registration. No KVM
device was present, blocking all four requested KVM cells.
