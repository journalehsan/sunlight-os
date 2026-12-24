# SUNLIGHT-SERVICE-MANAGER-03B — Supervised timezone recovery

December 24, 2026 · [Qualification ledger](sunlight-service-manager-03b-results.json)

[03A](sunlight-service-manager-03a.md) established exact retirement and an
authorized manual timezone restart. [03A.1](sunlight-service-manager-03a-1.md)
kept the one-shell-per-worker rule. [03A.2](sunlight-service-manager-03a-2.md)
granted GO for ordinary non-storage work. [STORAGE-DMA-01A](sunlight-storage-dma-01a.md)
does not authorize storage-owner replacement.

## Ownership and settlement

Init still supervises bootstrap and owns sunlightd. Sunlightd still owns the
same compiled units and management endpoint. The kernel binds a receive-only
subscription to the active sunlightd incarnation. A coalescing IPC notification
wakes it after a watched child is reaped. The notification carries no exit
authority. The existing exact-instance query and receipt release verify the
unit's current PID, generation and manager identity. A queued notification from
an earlier manual stop cannot retire a live successor. A failed query or
receipt release blocks replacement. Unrelated services keep their existing
observation paths.

The exact receipt follows process cleanup, including endpoint revocation,
pending IPC and capability retirement, and private address space reclamation.
Init discards stale registry bindings; a lookup and endpoint identity check
must resolve the replacement. The timezone service owns no DMA queue, storage
lease or long-lived client session. Its replacement loads the timezone
configuration and must answer a read-only IPC request through its own fresh
binding before sunlightd reports Ready. Clients retain their ordinary errors
during absence; the manager never replays a client operation.

## Policy and transitions

The development release switch is `SUNLIGHT_TIMEZONE_RECOVERY=1`. Timezone is
the only admitted binary. `SUNLIGHT_TIMEZONE_RESTART` selects `on-failure`
(default in the development profile), `always`, or `no`. Ordinary Alpha
retains its existing unit policies and supervision. Test-only startup and
clean-exit controls require `SUNLIGHT_TIMEZONE_FIXTURES=1` as well; they consume
one-shot files under `/root` in a disposable guest.

The unit parser accepts `RecoveryLimits=250 8000 5 60000 60000`, meaning initial
delay, maximum delay, attempt limit, rolling window and stable-ready threshold,
in milliseconds except for the attempt count. The validated limits admit
1–16 attempts. The stable interval must be at least the window. A retry consumes
budget when launch is attempted, including an unsuccessful launch. Delays double
up to the maximum. While a required or ordering dependency is unavailable,
the unit waits and rechecks through existing readiness logic without consuming
budget. A full stable Ready interval resets the failure streak before the next
failure is assessed. Inspection reports failures in the rolling window
independently of the lifetime restart count.

| Observation or command | Transition |
| --- | --- |
| Exact reap after a Ready instance exits with status zero | Exited under `no` or `on-failure`; RestartPending under `always`. |
| Exact reap with a nonzero exit, failed spawn, or death before readiness | Failed under `no`; eligible policies enter RestartPending. |
| Readiness deadline expires | Stop the exact generation; wait for its receipt, then classify as readiness timeout. Unconfirmed termination blocks replacement. |
| Backoff expires | Check shutdown, enablement, dependencies, and budget; attempt launch, then wait for Ready. |
| Budget exhausted | RecoveryBlocked remains latched after attempts age out. Authorized Start or Restart can clear it if no ownership uncertainty remains. |
| Authorized Stop or Restart | Stop suppresses automatic recovery and cancels pending backoff. Restart uses the existing exact stop/start path. |
| Graceful power request | Kernel closes pilot launch admission under the same lock used by tracked spawn. Sunlightd cancels pending recovery. The latch lasts until the next boot, including if shutdown settlement refuses poweroff. |

`sunlightctl status timezone_service` reports owner, PID, generation,
readiness, policy, total restarts, recent failures, last exit reason, remaining
budget and the pending boot-relative deadline or blocking reason. Inspection
uses the existing read-only capability scope, including on authenticated
development SSH. Start, Stop and Restart retain their existing authorization.

## Qualification and 03C

**PARTIAL overall.** The opt-in recovery pilot passes its lifecycle and
release-matrix gates. Each of the ten cells completed five independent
recoveries with the restart limit enabled: live ISO and disposable SATA
install, KVM 1/4 vCPU × 512 MiB/2 GiB, plus 1-vCPU/2-GiB TCG on both media.
Separate guests passed the five-attempt exhaustion gate, manual recovery,
stable interval, startup failure, readiness timeout, normal-exit and
never-restart policies, and guest and host shutdown during pending backoff.
The earlier direct-IPC probe correctly hit the manager capability boundary;
the successful probe uses the native CLI for management.

The timing set includes 107 successful recoveries with complete per-cycle
evidence. Guest timing uses the 10 ms monotonic clock. A zero reap time means
the kill request and reap landed in the same tick. Backoff samples combine attempt
numbers, so their median includes deliberate exponential delay.

| Interval | Median | p95 |
| --- | ---: | ---: |
| Kill request to manager detection | 20 ms | 60 ms |
| Kill request to exact kernel reap | 0 ms | 10 ms |
| Exact reap to manager detection | 20 ms | 50 ms |
| Scheduled backoff elapsed | 1,000 ms | 4,010 ms |
| Launch attempt to published instance | 40 ms | 90 ms |
| Published instance to functional Ready | 70 ms | 170 ms |
| Kill request to functional client reply | 1,290 ms | 4,300 ms |

In a separate three-cohort census, a single guest completed 15 recoveries
with authorized resets between cohorts. Private physical memory was stable
at 736 KiB for sunlightd and 368 KiB for timezone, with 38 endpoints, 76
capabilities and four shared regions at each settled checkpoint. This measures
the sampled guest inventories and cannot establish transient peak usage.
Sunlightd used 0.769% of one core at idle and a median 3.342% (p95 4.184%)
over the three workload intervals, which include CLI inspection and
between-cohort transitions. The increase from that pilot's quiet baseline was
2.573 percentage points at median and 3.415 at p95. The pilot and ordinary
Alpha quiet samples showed 18.95 and 18.64 receive deadline expirations per
second, respectively, including the existing maintenance loop. Ordinary
Alpha used 2.246% of one core in its quiet sample. One sample per image does
not establish a general CPU difference.

The development SSH fixture passed alongside graphical Terminal on KVM and
TCG. Both rejected the duplicate shell on the same worker, recovered
timezone, verified authenticated read-only inspection, and independently
settled PTY and TCP state. The TCG recheck saw one local allocation and zero
after close; it did not reproduce the historical extra allocations.

The desktop recovery run passed MemoryDB identity and registration at boot,
rendered a Wise Owl reply during the probe, and showed the Files root listing
before the fifth replacement. Separate runs confirmed Files close and reap,
and Calendar and Clock displayed the date and UTC after recovery. Both apps
closed and reaped. The packaged notification preview advanced 19,700 virtual HDA frames
with one underrun before recovery began. The run did not measure audible
output, quantify desktop responsiveness, or establish all-app overlap.

See the ledger for results from fresh QEMU fixtures. A host unit test, a prior
manual restart, and an ISO build do not count as a supervised recovery cycle.
Timing is correlated by generation on the same boot-relative monotonic clock.
The guest probe checks a stale capability during absence and a native timezone
reply from the replacement. Shutdown scenarios require VFS settlement and S5
separately from the absence of a recovery launch.

**03C: NO-GO.** A sunlightd replacement would require
reconciliation of surviving children, in-flight spawns, registrations and
tombstones with duplicate exclusion. Display and input need device and session
handoff across live windows, frames and held input. VFS, storage drivers, and
DMA owners need closure and re-admission of leases, pins and transports, with a
durable disposition for unresolved operations. MemoryDB and other stateful
services require validated identity, durable reopen and dependent rebinds.
Timezone evidence does not satisfy any of those prerequisites.

## Reproduction

```sh
mkdir -p target/sm03b
cc -Wall -Wextra -Werror -Os -ffreestanding -nostdlib -static -no-pie \
  -fno-stack-protector -Wl,--build-id=none tools/tests/service-manager-03b.c \
  -o target/sm03b/SM03B.ELF
SUNLIGHT_TRUST_LEGACY_STATE=1 SUNLIGHT_TIMEZONE_RECOVERY=1 \
  SUNLIGHT_TIMEZONE_FIXTURES=1 ./tools/build.sh --release target/sm03b/pilot
python3 tools/test_service_manager_03b.py target/sm03b/pilot.iso target/sm03b/new-run \
  --probe target/sm03b/SM03B.ELF --scenario b
```

Use a fresh output directory per attempt. Select `--source disk` for a fresh
disposable installation and `--accelerator tcg` for smoke. The scoped SSH
regression uses `SUNLIGHT_SSH_DEV=1` and the existing staged development
worker, then `tools/test_service_manager_03a2.py --automatic-recovery`.
