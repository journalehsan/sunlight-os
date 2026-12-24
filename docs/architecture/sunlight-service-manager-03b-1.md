# SUNLIGHT-SERVICE-MANAGER-03B.1

December 24, 2026 · [Results ledger](sunlight-service-manager-03b-1-results.json)

This qualification extends [03B](sunlight-service-manager-03b.md), whose
107 recoveries remain separate evidence. Timezone is still the only real
service admitted to automatic recovery, and only in the development pilot.
The dependency image includes two stateless fixtures under an additional
explicit release switch. Neither owns storage, hardware, a session, or DMA.

## Recovery timing

The probe reads native monotonic clock syscall 194. Kernel markers read the
same timeline. Every run records the clock's advertised mode and resolution;
a fallback at 10 ms can report zero for intervals shorter than one tick.
Nothing changes the clock admission criteria, recovery deadlines, or backoff.

| Measurement | Interval |
| --- | --- |
| Failure detection | Injected SIGKILL request → manager accepts and releases the exact reap receipt |
| Resource settlement | Reap cleanup begins → process resources released and receipt data assembled |
| Authoritative reap | Receipt data assembled → record published and process safe to reuse, including exit completion hook |
| Notification delivery | Kernel posts and services the coalesced wake → manager receives it; receipt verification is separately timed |
| Configured backoff | The delay chosen by the unchanged 250 ms exponential policy; actual wait and signed difference are also recorded |
| Process creation | Manager starts its recovery launch → kernel publishes the exact child |
| Executable initialization | Native entry → configuration and database initialization complete; dispatch to entry is separate |
| IPC registration | Initialization complete → endpoint creation and nameserver registration return |
| Functional readiness | Registration returns → manager verifies an identity-checked IPC reply and marks Ready |
| Client confirmation | Manager Ready → separate client checks a functional response, including the probe's status queries |

The JSON contains median, nearest-rank p95 and maximum, split by medium,
accelerator, CPU/RAM cell, and first versus later recovery. Processing
excludes the entire observed wait. The separately reported backoff difference
includes wake lateness, clock quantization and work surrounding the markers.
The measurements include diagnostics overhead and are not a performance SLA.

The eight KVM cells each ran five recoveries: 1 and 4 vCPUs crossed
with 512 MiB and 2 GiB, from either the live ISO or a disposable installed
disk. TCG at 1 vCPU and 2 GiB completed a five-recovery functional smoke
on each medium. The first KVM 4-vCPU/512 MiB disk attempt is retained; the
probe observed a transient Pending status, and a fresh matched retry passed.

The matched configurations advertised the 10 ms fallback. A separate
1-vCPU KVM live run with exposed invariant TSC passed the existing clock
checks and advertised 1 ns resolution. A 4-vCPU run with that CPU option
recovered successfully but fell back at clock qualification. The 1-vCPU
sample illustrates stage costs below one tick without extrapolating them
to other configurations:

| Stage (ms) | First, n=1 | Later median / p95 / max, n=4 |
| --- | ---: | ---: |
| Failure detection | 19.670 | 17.240 / 48.344 / 48.344 |
| Exit notification delivery | 12.695 | 8.566 / 24.442 / 24.442 |
| Resource settlement | 0.352 | 0.446 / 0.547 / 0.547 |
| Authoritative reaping | 0.001 | 0.002 / 0.004 / 0.004 |
| Configured backoff | 250 | 1,500 / 4,000 / 4,000 |
| Observed backoff | 248.692 | 1,499.737 / 4,007.101 / 4,007.101 |
| Process creation | 30.920 | 39.755 / 83.401 / 83.401 |
| Executable initialization | 20.457 | 51.436 / 60.906 / 60.906 |
| IPC registration | 0.826 | 11.403 / 31.867 / 31.867 |
| Functional readiness | 27.842 | 23.334 / 36.181 / 36.181 |
| Processing to manager Ready, excluding wait | 139.467 | 182.708 / 233.282 / 233.282 |
| Failure to client confirmation | 484.865 | 1,743.731 / 4,288.016 / 4,288.016 |

Failure detection includes the notification and cleanup intervals; don't
add it to those rows. The retained 03B p95 of 4.30 s aligns with the fifth
attempt's intentional 4 s delay. A new 4.30 s observation split into
4.00 s of backoff, 0.15 s to manager Ready excluding the wait, and 0.15 s
to client confirmation. The slowest new matched observation was 4.32 s
(4.00 s, 0.20 s, and 0.12 s respectively). Shorter first recoveries and
high resolution timing show why the tail is not a four-second reap or launch.

## Dependency contract

The two synthetic resident units use `Requires` and `After`. The dependency
must be Ready and its nameserver endpoint must resolve the manager's exact
live instance. An existing dependent is not automatically stopped on loss of
its provider. Calls can fail while the provider is missing; the fixture
explicitly resolves and verifies the replacement. If the dependent itself
exits while the provider is unavailable, it waits without committing an
attempt until the dependency becomes Ready. Reusing the two D2 test endpoint
names uses the existing fixture capability without widening nameserver or
lifecycle authorization. The resident fixtures do not use the D2 activation
profile or load its binaries.

Native evidence in `target/sm03b-1/dependency-run5` covers missing and
starting provider denials; provider publication; live dependent behavior
during outage and reconnection; dependent exit and wait without an attempt;
exact replacement; four rejected stale endpoint capabilities after
replacement; provider budget exhaustion; and graceful shutdown with an
unavailable dependency. The run observed six provider instances and two
dependent instances, counted by exact generations. It checked absence
before replacement and no extra launch after exhaustion. Earlier fixture
attempts, including the registration failure, remain in the evidence
directory. Host tests passed (32 and 20).

## Resource settlement and shutdown

Fifty matched matrix recoveries plus one independent five-recovery KVM run
yielded eleven paired inventories. The snapshots each returned to 37
processes, 36 address spaces, 37,656 distinct user frames, 38 IPC endpoints,
76 broker capability entries, four shared regions, and zero VFS service
description references. The manager and timezone service returned to 740 and
368 KiB of private physical memory respectively; the ledger includes the
full per-process inventory and exact timezone generations. Ready had no
pending recovery timer in the manager state machine. This bounds growth over
five attempts per boot and extends the retained single-guest 15-recovery
test. PTY/TCP were not sampled in those quiet snapshots; the desktop probe
records those independently during and after the authorized SSH session.

The guest shutdown command and host ACPI power button both closed recovery
admission during a pending backoff. Neither launched another instance.
Both confirmed VFS settlement and reached S5. A fresh ordinary Alpha release
booted to login and MemDB readiness, reported the legacy on-failure status,
emitted no pilot markers, and shut down cleanly. Only disposable ISO and file
backed test disks were used.

## Desktop and responsiveness

The desktop probe pairs fresh KVM 4-vCPU/2-GiB live boots with the same ISO,
assets and authorized public-key SSH path. One run recovers timezone five
times; the control polls the same service without terminating it. It uses
Terminal tab A for visible input and command echoes, and tab B for the
probe. Its display measurements time QMP input to the first captured frame
in which OCR sees a marker. These are host-observed latencies and include
capture sampling. They are not compositor presentation timestamps.

An early retained recovery run has all seven workloads resident and shows
an interactive terminal with audio playing at the first recovery
(`target/sm03b-1/desktop-r3/terminal-0-02.png`). The playback buffer
progressed across that recovery, with the cumulative underrun counter
increasing from 0 to 2. Another run completed five recovery cycles with
an authenticated session and successful visible Terminal commands, but the
old sampler expected a sequence index instead of the retired PID and did
not finish the session postchecks. These attempts are partial evidence.
Audio DMA progress, media buffer accounting and audible output are separate
gates; the HDA backend used no audio sink.

The matched runs (`desktop-final-recovery-4` and
`desktop-final-control-3`) completed five probe iterations per guest.
The same authorized SSH instance responded before, during and after the
workload, then retired at status 0. Both inventories went from three PTYs
to two with zero closing or pending, and TCP returned to zero established,
closing and queued connections. Only timezone respawned in the recovery
window. Screenshots show Terminal moving in both runs.

| Host-observed latency (ms) | Samples per run | Recovery median / p95 | Control median / p95 |
| --- | ---: | ---: | ---: |
| Input to screenshot | 3 | 302 / 545 | 351 / 632 |
| Terminal command to screenshot | 3 | 414 / 416 | 322 / 363 |
| SSH interactive echo | 5 | 96 / 146 | 97 / 135 |

The whole QEMU process averaged 12.9 percentage points more CPU (one host
core is 100%), with 20.0 MiB more resident growth in the recovery run.
These are single paired host observations, not guest CPU or private-memory
deltas or a latency distribution. The matched streams advanced to decoder
EOF with zero observed underruns in both runs. The separate early run's
two underruns rule out a general claim of uninterrupted audio.

Full desktop qualification is open. The matched runs established initial
Files, Calendar and Clock visuals and kept the apps resident, but focus
and capture failures prevented matched Wise Owl replies, Files navigation,
window resize and post-recovery Clock/Calendar verification. Continuous
clock updates and compositor frame latency were not measured. Both
matched runs also exposed a shutdown failure: VFS held one description
reference at poweroff and timed out before S5, with and without timezone
recovery. The isolated two shutdown-path passes above do not cover this
desktop condition. A further recovery run (`desktop-ui-retry`) completed
all five replacements and retired SSH cleanly, but reproduced the VFS
timeout and did not close the visual gaps. The retained 03B Wise Owl and
post-recovery Clock/Calendar checks remain independent evidence.

## 03C design assessment

| Prerequisite | Current behavior and missing primitive |
| --- | --- |
| Observe manager death | Init polls kernel `STATUS` about every 100 ms and separately validates the registered endpoint. An exiting manager is reported as stopping; exact reap leads ordinary init to report blocked. Only the historical `recovery-test` configuration attempts a diagnostic bootstrap. |
| Authoritative ownership | The kernel supervisor owns bootstrap identity, current manager epoch, child identities, and retained lifecycle records. Init owns the registry, bootstrap and launch authorization. The live sunlightd owns the unit table, readiness, dependencies, timers and recovery policy. |
| Surviving children | Manager reap invalidates its subscription and removes obsolete reap watchers. It doesn't terminate all of its managed processes. Kernel records can outlive the manager and process slots; ordinary service execution and some registrations can survive. |
| Enumerate on replacement | A diagnostic successor can read retained child and reap records. It enters a blocked loop and cannot adopt, spawn or release original receipts. The records need a consistent snapshot plus a way to reconcile unit identity, endpoint ownership, in-flight launches and unavailable members without confusing absence with incomplete observation. |
| Generation and duplicates | Child PID/VM generation and owner epoch survive in retained records. The in-memory service state and logical unit history do not. Add a unit identity and generation ledger with one atomic reservation per unit and explicit disposition for committed, in-flight and reaped instances. |
| Pending timers and budgets | Sunlightd's pending timestamps, stop/readiness phase, stable-ready interval, recent attempts and latched exhaustion are manager-local. Init's diagnostic manager launch count is a different budget. The replacement needs recoverable absolute deadlines and attempt reservations, with uncertain attempts charged once. |
| Stale authority | Current kernel checks fix management authority to the first accepted epoch. A future handoff must fence the old epoch on every mutable call and scoped token, validate the replacement endpoint, and positively revoke or drain old deferred requests before granting authority to a new epoch. |
| Shutdown | The pilot has a boot-scoped kernel admission latch. Replacement must inherit it and the outstanding settlement disposition. A failed graceful shutdown must leave admission closed. |

Proposed protocol, for review only:

1. After exact manager reap, init closes mutation admission and obtains an
   epoch-tagged snapshot of the retained ownership ledger and shutdown state.
2. Start a replacement with inspection authority. Reconcile the compiled unit
   revision, immutable executable identity, live PID/generation, registered
   endpoint owner, and each launch reservation or terminal receipt. Treat
   ambiguity, overflow and incomplete snapshots as blocked.
3. Adopt verified survivors without spawning. Advance unit generations only
   for committed replacement launches. Restore timers and rolling budgets
   from authoritative records; classify overdue attempts without duplicating
   a launch. Preserve explicit stop and shutdown intent.
4. Under one handoff transaction, publish the successor endpoint and activate
   a new epoch if all reservations, deferred operations and generations still
   match. Otherwise remain blocked. New spawns require an exact prior
   disposition and atomic unit reservation.

The new ledger and adoption primitives are prerequisites even for stateless
services. Display, input, sessions, VFS, hardware, and storage or DMA owners
need their own service-specific closure and handoff contracts. This milestone
does not implement the protocol or enable automatic manager recovery.

## Readiness decisions

| Track | Decision |
| --- | --- |
| A. Ordinary stateless supervision | **GO** for the scoped timezone pilot and further stateless qualification. No expansion of the Alpha default. |
| B. Dependency-aware supervision | **GO** for the development-only resident fixture profile. Real service dependencies still need their own qualification. |
| C. Sunlightd recovery development | **NO-GO** for replacement and automatic handoff. Proceed with design of the ledger and fencing primitives. |
| D. IPC on-demand activation development | **NO-GO** for widening activation until ownership and generation handoff are qualified. Keep existing isolated development evidence separate. |
| E. Critical and storage-owning recovery | **NO-GO.** Service-specific quiesce, closure and handoff are unqualified. |

## Reproduction

The ledger points to raw results and serial traces under `target/sm03b-1`.
Build separate release artifacts serially with `tools/build.sh --release`.
For timing, set `SUNLIGHT_TIMEZONE_RECOVERY=1` and
`SUNLIGHT_RECOVERY_CENSUS=1`. Enable the two synthetic services only with
`SUNLIGHT_RECOVERY_DEPENDENCY_FIXTURES=1`. The desktop run also uses
`SUNLIGHT_SSH_DEV=1`; its credentials and writable state are local to each
disposable test directory. Keep these switches disabled for the ordinary
Alpha control.

Compile `tools/tests/service-manager-03b.c` as a static freestanding
ELF (`-Os -ffreestanding -nostdlib -static -no-pie -fno-stack-protector
-Wl,--build-id=none`). Run `tools/test_service_manager_03b.py` with that ELF,
`--scenario 5 --stages`, and the release symbol and type layout outputs.
Choose medium, accelerator, vCPUs and RAM per matrix cell. Use scenario
`g` for dependencies, `p` and `h` for shutdown, and `control` for ordinary
Alpha. Run `tools/test_service_manager_03b_1_desktop.py` once with
`--recovery` and once without against the same desktop image and probe.
Regenerate the JSON with `tools/report_service_manager_03b_1.py target/sm03b-1`.
