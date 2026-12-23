# SUNLIGHT-SERVICE-MANAGER-01 — Native service management

**PARTIAL · 23 December 2026.** Keep sunlightd. The missing link is reliable ownership and recovery across existing supervisors. A real process can be alive, registered, ready for only a subset of operations, or unable to serve at all. Both native boots exposed this distinction. **UAC-GUI-02 remains BLOCKED.**

[Machine-readable inventory, graph and four sample windows](sunlight-service-manager-01-results.json) · [Ownership boundaries](ownership-boundaries.md) · [Installation census](sunlight-runtime-services-inventory.md)

## What actually starts

Source: ecd7b1be7ca3759d8308957d81fe686878546e5e with pre-existing uncommitted UAC changes. Image: existing ordinary Alpha from the 01B build log, not the patched reviewer/test media. Results identify the exact binaries; no clean-HEAD or byte-reproducible rebuild claim.

1. [Kernel boot](../../kernel/src/main.rs#L1038) installs Ring 3 init, VFS and TTY directly. Kernel owns ELF mapping, task identity, address spaces, scheduling, IRQ and DMA mechanisms, IPC transport, capability checks, spawn and retirement. [Spawn](../../kernel/src/process/spawn.rs) binds executable provenance, credentials and privileged roles. A path, PID, public name or root UID alone does not transfer a role.
2. [Init](../../services/init/src/main.rs#L28) serves the nameserver during the VFS handshake, waits for storagectl on this path, then submits the 16 entries from timer through net in the table order, draining registrations between launches. Submission is not completion. The base grant is broad (spawn requests show all mask bits); unit masks do not control these entries. USB input probes once; swapd installs policy and exits. Only the manager has the special bootstrap recovery monitor.
3. [sunlightd](../../services/sunlightd/src/main.rs#L390) registers, constructs units, overlays enabled flags, validates the graph, obtains spawn authority and scans enabled resident entries. Launch overlaps init. **22 units loaded, 16 launched, four disabled, two pending.** Observed managed PPIDs are the manager PID, despite the stale init-parent comment near observe_managed_process. The system-wide session manager is distinct from its session children.
4. [TTY](../../services/tty_server/src/main.rs) and UAC handle login. [Session Manager](../../services/sunlight-sessiond/src/main.rs) owns bundle/profile selection, Account binding, shell launch, component-ready deadline, restart window, optional startup and Wayland lifetime. The sampled plan had one shell and no scheduled optional apps. Both userspace leaders ran as the authenticated 0:0 here; the spawn request's packed session fields are not a credential measurement. The wallpaper worker and dialog worker share their respective process address spaces.
5. [Powerd](../../services/sunlight-powerd/src/main.rs#L343) checks the session list, requests logout if needed and waits for settlement before ACPI power-off. [begin_stop](../../services/sunlight-sessiond/src/main.rs#L652) withdraws Account authority first, signals the generation-checked Wayland child and starts shell grace. Login power controls also exist. No whole-system reverse dependency drain, filesystem flush barrier or global sunlightd shutdown sequence was established. Native shutdown/restart tests here: NOT_RUN.

**Inventory PASS for the ordinary profile.** No independent server target in the inspected Alpha release, kernel bootstrap, init list or unit selection. Headless QEMU still boots the desktop. Server-only run NOT_RUN. Solar is manual; SSH development worker, document service/UI, block probes and D-series fixtures have separate build gates, not extra ordinary daemons. Compatibility packaging is not a server profile.

The JSON adds exact executable/source identity, trigger, declared masks, state, restart, readiness, shutdown, consumer and provider lists per entry. All non-session rows are system scope, even those carrying per-session data. Names below are interfaces from source, not proof of successful registration. “init” denotes the bootstrap registry and “spawn” the kernel endpoint it publishes. USB storage publication is conditional. PID pair = live/disk; absent is not zero. Classification is an operational assessment, not a policy edit. No row is qualified idle-stoppable.

| Service | Launch owner | PID | Class | Interface | Why not unload blindly |
|---|---|---|---|---|---|
| init | kernel | 1/1 | bootstrap-critical | init, spawn | persistent authority |
| vfs_server | kernel | 3/3 | bootstrap-critical | vfs | open files and dirty writes |
| tty_server | kernel | 4/4 | bootstrap-critical | tty | live sessions and held input |
| storagectl | init | 5/5 | bootstrap-critical | — | waited one-shot |
| timer_server | init | 6/6 | essential | time | timer clients |
| sunlight-kbd | init | 7/7 | essential | sunlight-kbd | held keys |
| sunlight-mouse | init | 8/8 | essential | mouse_driver | held buttons |
| sunlight-usb-mouse | init | 9/9 | automatic | usbblk | device ownership; probe exits without controller |
| sunlight-swapd | init | 10/10 | automatic | — | one-shot policy survives exit |
| deviced | init | 11/11 | essential | deviced | publisher continuity |
| sunlightd | init | 12/12 | bootstrap-critical | sunlightd | ownership ledger |
| networkd | init | 14/14 | automatic | networkd | lease renewal |
| resolved | init | 16/16 | automatic | resolved | pending DNS and config |
| powerd | init | 18/18 | essential | powerd | power button and settlement |
| thermald | init | 20/20 | essential | thermald | safety monitoring |
| audiod | init | 22/22 | automatic | audiod, audiod.capture | streams, capture grants and DMA |
| sunlight-display | init | 24/24 | essential | display_server | scanout and reviewer continuity |
| mezzo | init | 26/26 | essential | mezzo | lock transitions |
| pty_server | init | 27/27 | essential | pty | connected terminals |
| net_server | init | 28/28 | automatic | net | listeners, packets and sockets |
| solar | sunlightd | –/– | manual | solar | listener must outlive worker |
| timezone_service | sunlightd | 13/13 | automatic | tz | time configuration clients |
| timed | sunlightd | 35/35 | automatic | timed | synchronization deadlines |
| niced | sunlightd | 15/15 | automatic | niced | ongoing scheduling service |
| gcd | sunlightd | 17/17 | automatic | gcd, proc | pending cleanup |
| uac_service | sunlightd | 19/19 | essential | uac | authority retirement |
| sunlight-sessiond | sunlightd | 36/36 | essential | sunlight.session.v1 | child lifetime and revocation |
| sunlight-sm | sunlightd | 21/21 | automatic | sm | live leases |
| sunlight-kv | sunlightd | 23/23 | essential | sunlight-kv | pending writes and subscriptions |
| sunlight-clipd | sunlightd | 25/25 | automatic | clipd | clipboard ownership |
| wiseowl-memoryd | sunlightd | –/– | optional | wiseowl-memoryd | volatile context and promotion |
| wiseowl-memorydb | sunlightd | 37/37 | optional | wiseowl.memorydb.authority.v1, wiseowl.memorydb.v1, wiseowl-memorydb | authority and durability |
| wiseowl-indexd | sunlightd | –/– | optional | wiseowl.index.v1, wiseowl-indexd | prepared indexes and pending jobs |
| wiseowl-braind | sunlightd | 29/29 | optional | wiseowl.brain.v1, wiseowl.display-lifecycle.v1, wiseowl.control-lifecycle.v1 | delegated actions and lifecycle callbacks |
| sunlight-dialogd | sunlightd | 30/30 | automatic | dialogd | modal replies and worker teardown |
| vortex-lock-presenter | sunlightd | –/– | on-demand | — | Mezzo-controlled lifetime |
| rand_service | sunlightd | 32/32 | essential | rand | security clients |
| sunlight-account-broker | sunlightd | 38/38 | automatic | sunlight-account-broker | credential and network work |
| sunlight-tls | sunlightd | 33/33 | automatic | sunlight-tls | live sessions and key custody |
| secret_store_test | sunlightd | –/– | manual | — | explicit one-shot only |
| sunlight-gpu-comp | sunlightd | 34/34 | automatic | gpu.comp.v1 | surface leases |
| sunlight-thumbd | sunlightd | –/– | manual | thumbd | disabled; malformed image risk |
| sunlight-vortex-shell | sunlight-sessiond | 39/39 | session-dependent | vortex.desktop-config | desktop, notifications and reminders |
| wayland | sunlight-sessiond | 40/40 | session-dependent | /run/user/<uid>/wayland-<id>-<epoch> | connected clients |

[Display](../../services/sunlight-display/src/main.rs) owns notification popups via [SHM and display IPC](../../ipc/src/lib.rs#L5613); [Vortex](../../services/sunlight-vortex-shell/src/main.rs) consumes Calendar/Reminders data and KV settings. Their apps, media players, recording clients and Wise Owl console are interactive launches. There is no separate always-on notification, calendar, reminders or generic media daemon here. [Audio](../../services/sunlight-audiod/src/main.rs#L636) runs the playback/capture engine. [Dialog](../../services/sunlight-dialogd/src/main.rs) is already resident before login.

## Dependency graph

Launch edges are the owner column. The complete declarative adjacency list follows (consumer → provider, A=After, R=Requires, W=Wants; omitted units declare none). JSON runtime edges are selected direct service relationships, including optional and post-start interactions; the reverse index combines those, launch and declaration edges. Runtime cycles such as input ↔ TTY are not boot ordering constraints.

| Consumer | A | R | W |
|---|---|---|---|
| solar | net_server | — | — |
| timed | timezone_service | — | — |
| sunlight-sessiond | sunlight-display, uac_service | uac_service | — |
| sunlight-sm | uac_service | uac_service | — |
| wiseowl-memoryd | sunlight-kv, wiseowl-memorydb | — | sunlight-kv, wiseowl-memorydb |
| wiseowl-memorydb | vfs_server, rand_service | rand_service | — |
| wiseowl-indexd | vfs_server, wiseowl-memorydb | — | wiseowl-memorydb |
| wiseowl-braind | vfs_server | — | sunlight-kv, wiseowl-memorydb, wiseowl-indexd |
| sunlight-dialogd | sunlight-display | — | — |
| vortex-lock-presenter | uac_service | uac_service | — |
| sunlight-account-broker | sunlight-tls, rand_service | sunlight-tls, rand_service | — |
| sunlight-tls | sunlight-kv, rand_service, net_server, networkd, resolved | sunlight-kv, rand_service, net_server | — |
| secret_store_test | rand_service | rand_service | — |

[Graph validation](../../services/sunlightd/src/main.rs#L1033) adds managed A/R edges, ignores failed edge insertions (including external providers) and checks cycles. The sorted result isn't the launch loop. [deps_ready](../../services/sunlightd/src/main.rs#L1580) requires R registrations and non-disabled A registrations, skips duplicate checks, maps external aliases (display_server, vfs, net), and does not gate on W. A pending entry can wait indefinitely; an attempted spawn leaves the boot queue even on error. Manual starts and restart paths must not assume the boot scan ran again. Persistent KV drops the legacy SM edges and storage-admin bit; logging-only KV is confirmed in both logs.

**BLOCKED:** both guests report mkdir /state/wiseowl-memorydb: Access and identity storage unavailable, startup suspended until restart. No MemoryDB readiness; memoryd and indexd were not spawned. Brain only orders after VFS, starts with advisory sources and reports degraded trust ingress. Do not regenerate identity, interpret disk boot as trusted state, or declare the pending units crashed. USB probe also reports no usable xHCI mouse (exit 1); storagectl and swapd exit 0.

## Native resource evidence

**Matched pair PASS; attribution PARTIAL.** Q35 BIOS KVM, host CPU, one vCPU, 2048 MiB, VirtIO VGA 1280×800, no NIC, no audio output device. Fresh live CD and fresh VirtIO disk snapshot, no other boot media on disk run. [disposable_disk](../../tools/test_uac_gui.py#L97) extracts that same ISO; [assemble](../../tools/vm_install.py#L74) writes and verifies a private GPT/FAT image. ELF and SUNRES01 hashes match the extracted tree. Serial BOOT-SOURCE media=1 installation=none versus media=0 with the ledger UUID. Host-built installation, no persistent home/root inference. Both registered Display metrics, enumerated eligible bundles, logged in and reached Vortex ready and Wayland listener acknowledgement.

Sampler and raw pairs remain local in target/sm01.py and target/sm01-{a,b}/; b is the reported pair, a the preliminary check without PMM/FD attribution. Use PYTHONPATH=tools python3 target/sm01.py NEW_DIRECTORY only with this exact layout. The sampler reads paused disposable RAM via QMP gva2gpa and a shared host mapping. It uses alpha.sym SCHEDULER and FRAME_OWNER, matching kernel cargo rustc --release --bin sunlight-kernel with the seven alpha.log features and -C strip=none -Zprint-type-sizes (target/sm01-types.log). Process stride 4416; scheduler vector at 0xffffffff86250328. Validate names, PPIDs and credentials against serial, FD tags against [FdTable](../../kernel/src/process/fd_table.rs) and PMM ownership against [frame packing](../../kernel/src/memory/pmm.rs). Offsets are build-specific. No guest writes from the sampler.

Boot = first ten running seconds sampled after both Display metrics and eligible bundles, before login; settled = ten seconds beginning 30 s after Vortex ready. One window each, host monotonic interval excluding snapshot work, closed guest cpu_runtime_ns deltas / interval, summed over matching leader and worker TIDs. Boundary slices, sampling pauses, host load and PID-only joins limit precision. No aggregate QEMU CPU or claim of whole-guest utilization. CPU rounded to three decimals; zero may be below resolution.

| Window | Address spaces | Unique mapped frames | Shared once | PID-private frames | Sampled task CPU |
|---|---:|---:|---:|---:|---:|
| Live boot | 33 | 36,258 | 5 | 13,561 | 18.15% |
| Disk boot | 33 | 36,258 | 5 | 13,561 | 17.37% |
| Live settled | 35 | 46,417 | 1,005 | 22,720 | 19.10% |
| Disk settled | 35 | 46,417 | 1,005 | 22,720 | 20.59% |

Each cell below is **PID-private KiB / % of one CPU**. The ledger also contains end-of-window present virtual pages, cross-space shared and SHM pages, leader stack backing, open leader descriptors, local capability vector length, coarse telemetry start seconds and IPC generation deltas. These are not reserved VA, complete handle counts, ready times, message throughput or wakeup counters. Heap allocations cannot be distinguished reliably from other anonymous backing here. Timer wakes, full authority references, heap and ready latency NOT_RUN.

| Service | Live boot | Disk boot | Live settled | Disk settled |
|---|---:|---:|---:|---:|
| init | 64 / 0.572 | 64 / 0.562 | 64 / 0.600 | 64 / 0.681 |
| vfs_server | 1568 / 0.001 | 1568 / 0.000 | 1568 / 0.117 | 1568 / 0.270 |
| tty_server | 13724 / 0.130 | 13724 / 0.129 | 13724 / 0.961 | 13724 / 1.072 |
| timer_server | 24 / 0.422 | 24 / 0.416 | 24 / 0.417 | 24 / 0.484 |
| sunlight-kbd | 32 / 0.000 | 32 / 0.000 | 32 / 0.000 | 32 / 0.000 |
| sunlight-mouse | 32 / 0.016 | 32 / 0.012 | 32 / 0.014 | 32 / 0.013 |
| deviced | 504 / 0.000 | 504 / 0.000 | 504 / 0.000 | 504 / 0.000 |
| sunlightd | 824 / 0.788 | 824 / 0.772 | 824 / 0.733 | 824 / 0.823 |
| timezone_service | 372 / 0.001 | 372 / 0.001 | 372 / 0.012 | 372 / 0.018 |
| networkd | 64 / 0.005 | 64 / 0.005 | 64 / 0.004 | 64 / 0.004 |
| niced | 216 / 0.035 | 216 / 0.019 | 216 / 0.008 | 216 / 0.014 |
| resolved | 44 / 0.000 | 44 / 0.000 | 44 / 0.000 | 44 / 0.000 |
| gcd | 60 / 0.006 | 60 / 0.007 | 60 / 0.006 | 60 / 0.012 |
| powerd | 36 / 0.025 | 36 / 0.022 | 36 / 0.028 | 36 / 0.032 |
| uac_service | 2220 / 0.000 | 2220 / 0.000 | 2252 / 0.000 | 2252 / 0.000 |
| thermald | 44 / 0.012 | 44 / 0.015 | 44 / 0.013 | 44 / 0.019 |
| sunlight-sm | 72 / 0.000 | 72 / 0.000 | 72 / 0.000 | 72 / 0.000 |
| audiod | 788 / 15.530 | 788 / 14.821 | 788 / 14.409 | 788 / 14.850 |
| sunlight-kv | 1112 / 0.000 | 1112 / 0.000 | 1112 / 0.011 | 1112 / 0.015 |
| sunlight-display | 5308 / 0.024 | 5308 / 0.023 | 5312 / 0.366 | 5312 / 0.397 |
| sunlight-clipd | 376 / 0.000 | 376 / 0.000 | 376 / 0.000 | 376 / 0.000 |
| mezzo | 40 / 0.156 | 40 / 0.170 | 40 / 0.163 | 40 / 0.171 |
| pty_server | 340 / 0.000 | 340 / 0.000 | 340 / 0.000 | 340 / 0.000 |
| net_server | 1280 / 0.003 | 1280 / 0.002 | 1280 / 0.001 | 1280 / 0.002 |
| wiseowl-braind | 1316 / 0.000 | 1316 / 0.000 | 1316 / 0.000 | 1316 / 0.000 |
| sunlight-dialogd | 20396 / 0.000 | 20396 / 0.000 | 20396 / 0.000 | 20396 / 0.000 |
| rand_service | 32 / 0.001 | 32 / 0.001 | 32 / 0.000 | 32 / 0.000 |
| sunlight-tls | 1456 / 0.000 | 1456 / 0.000 | 1456 / 0.000 | 1456 / 0.000 |
| sunlight-gpu-comp | 40 / 0.036 | 40 / 0.027 | 40 / 0.022 | 40 / 0.032 |
| timed | 64 / 0.018 | 64 / 0.010 | 64 / 0.000 | 64 / 0.000 |
| sunlight-sessiond | 216 / 0.000 | 216 / 0.000 | 216 / 0.222 | 216 / 0.249 |
| wiseowl-memorydb | 428 / 0.000 | 428 / 0.000 | 428 / 0.000 | 428 / 0.000 |
| sunlight-account-broker | 1152 / 0.367 | 1152 / 0.357 | 1152 / 0.352 | 1152 / 0.390 |
| sunlight-vortex-shell | – | – | 28276 / 0.644 | 28276 / 1.037 |
| wayland | – | – | 8324 / 0.000 | 8324 / 0.000 |

Count distinct user-accessible present leaves by physical address across unique page-table roots; shared means visible in multiple roots, not all externally owned mappings. SHM class can overlap. Private requires a single space, PMM UserPrivate class 7 and matching owner PID. Main stack is a subset in the 2 MiB window ending at user_stack_top; do not add it, aliases or worker memory again. The settled 181.32 MiB of distinct mappings includes external backing; 88.75 MiB is PID-private. Neither is a savings estimate. [Teardown](../../kernel/src/process/address_space.rs#L1869) excludes external regions and requires completed retirement. Directly observed user-frame releases in each boot: storagectl 14, USB probe 24, swapd 7, plus eight table frames each. They are already gone. No resident stop/reap comparison, therefore **no measured incremental savings**.

Audio alone used 14.41% live and 14.85% disk settled despite no output device. Its timed receive and capture polling deserve separate attribution before changing anything. Compare [NET-PERF-01](sunlight-net-perf-01.md): listener waits changed service load in a different TCG workload. [INST-1A](sunlight-inst-1a.md) host CPU and [Wise Owl PERF-01](sunlight-wiseowl-perf-01.md) guest charges are distinct; the latter also exercised conversations with storage conditions not established here.

## Existing capability and compatibility matrix

| Mechanism | Actual path and boundary | Increment |
|---|---|---|
| Registry | [Init register/lookup](../../services/init/src/main.rs#L924) retains name key, public token, endpoint and owner. Same live binding is idempotent, conflicting live owner rejected, dead binding replaceable. [Kernel IPC](../../kernel/src/ipc/mod.rs#L1743) validates protected registrations and filters restricted lookups. | Preserve existing lookup miss semantics. Re-resolve and authenticate a new incarnation; never repoint a cached capability. |
| Grants | [Classes](../../ipc/src/lib.rs#L923) constrain lookup for structured service spawn. [Manager call checks](../../kernel/src/ipc/mod.rs#L1558) cover control labels 1–6, activation, lease acquire and selected diagnostics. Unrestricted profiles differ from an explicit zero mask; restricted callers need ServiceLifecycle or the narrow test exception. | Separate activation of one allowed provider from lifecycle administration. Preserve independent VFS, device, session, operation and endpoint checks. Never grant lifecycle wholesale to desktop clients. |
| Manager loss | [Supervision ledger](../../ipc/src/supervision.rs) holds 64 records, process/manager generations and reap receipts. Init probes at 100 ms; four launch attempts total, 250/1000/4000 ms backoff after exact reap, 5 s reap/registration deadlines. [Successor](../../services/sunlightd/src/main.rs#L2370) is diagnostic and blocked from adoption. | Preserve fencing. Reconcile surviving children, leases and queued operations before any future explicit authority handover. |
| Ordinary exit | [Poll](../../services/sunlightd/src/main.rs#L1541) uses try_waitpid then PID liveness on error. [Disposition](../../services/sunlightd/src/supervisor.rs#L302) treats unknown as zero for policy, so on-failure may miss death. Always can restart even then. Explicit stop suppresses restart. | Distinguish finished, peer closed, reaped, unknown status and endpoint withdrawal. No replacement on ambiguous ownership. |
| Restart | [Confirmed exit](../../services/sunlightd/src/main.rs#L1338) immediately calls spawn on Restart. Five automatic retries before limit, reset after a gap over 30 s from last restart, not a rolling window. Explicit restart follows a different branch. | Actual delay is not the declared RestartSec. Implement monotonic due times, rate accounting and dependency checks before enabling further recovery. |
| Stop | [stop_service](../../services/sunlightd/src/main.rs#L1386) requests termination, escalates after 3 s, waits 2 s more and retains uncertainty on timeout. Cooperative idle instances reject this legacy control path. | Avoid blocking unrelated requests in the control loop. Report stop accepted separately from resources reclaimed. |
| Health | Simple reaches Running after spawn/liveness. Legacy ready/failed use sender PID; demand uses incarnation-bound HELLO/READY. No general resident watchdog or deadline for missing After names. | Publish separate process, endpoint, application-ready and degraded states, reason and deadline. |
| Session | Session Manager restarts the shell within component policy; exhaustion begins stop. Wayland and session apps have separate lifetimes. | Keep session ownership there; expose references to sunlightd without duplicate launch rights. |

[Unit parser](../../services/sunlightd/src/unit.rs#L179): reuse [Unit] After/Requires/Wants, [Service] Type=simple/oneshot/notify, ExecStart, User, repeated Capability, Restart=no/on-failure/always, RestartSec and [Install] WantedBy. The 32-slot table is compiled, not a directory scan. The seeded timezone.service is not a live override. Enabled flags use /state/sunlightd/enabled-services and staged .tmp, subject to storage access; Reload returns success without changing definitions. Parsed environment, pre/post or log settings are not evidence of execution or redirection. Wise Owl StartLimitBurst/StartLimitIntervalSec do not configure the hardcoded limiter. No general enforceable per-unit resource budgets found.

Activation defaults to resident. On-demand requires notify, no restart and a simple absolute ASCII executable path up to 31 bytes. UnloadWhenIdle requires demand; IdleGraceMs, MinimumUptimeMs and ShutdownTimeoutMs already exist (shutdown maximum 1000 ms). Keep omissions compatible. Validate unsupported keys at packaging, especially limits. Add optional readiness endpoint aliases, startup deadline, effective restart limits and trigger references only when implemented; report unsupported resource limits explicitly.

## Activation and idle lifecycle

[Demand protocol](../../ipc/src/demand.rs) and [manager](../../services/sunlightd/src/demand_runtime.rs) are real. No ordinary unit selects this policy. demand-test, idle-test, dependency-test and recovery-test add fixtures. Native fixture replay NOT_RUN.

- IPC: DISCOVER and ACTIVATE are explicit. [Activation](../../services/sunlightd/src/activation.rs#L81) joins concurrent starts, reuses Ready, cancels idle candidacy and returns Busy while draining. Sixteen global deferred waiter slots, 5 s startup deadline, 1 s failure retry interval; stale, failed, dead, timeout, dependency and exhaustion outcomes are distinct. Cancellation removes dead waiters, not necessarily the shared start. A failed live instance still excludes replacement. Endpoint verification currently looks up the executable stem; dialogd and Brain need explicit authenticated aliases.
- Preserve the first operation in the calling library until activation resolves, then obtain a fresh permitted endpoint and lease and send once with the original caller and remaining deadline. Waiters hold activation replies, not application payloads. Do not queue credentials in init, replay submitted writes on PeerClosed or silently convert ordinary lookups into starts. Return uncertain outcome after possible admission; reconcile using an operation receipt. Keep providers resident until every client can participate.
- [Dependency holds](../../services/sunlightd/src/dependency.rs) have 128 slots. Plan the bounded closure before spawn, reject cycles, bind exact generations and retain holds through teardown. Wants does not pin. Provider loss invalidates consumers; replacement does not inherit bindings. This is not resident dependency healing.
- [Idle policy](../../services/sunlightd/src/idle.rs) and [runtime](../../services/sunlightd/src/idle_runtime.rs) combine idle reports, 32 lease slots (50–60000 ms), dependency pins, minimum uptime and grace. Recheck queued work, clients and dirty resources at QUIESCE, require DRAINED and COMMIT_EXIT, then exact reap. Quarantine timeout or stale identity. Neither acknowledgement nor a disconnected client proves reclamation.
- Socket: [ListenStream parser](../../services/sunlightd/src/unit.rs#L449) accepts TCP/Unix forms but load_units returns no listeners; [setup](../../services/sunlightd/src/socket_act.rs) returns success without binding and check_accept returns None. BLOCKED pending authenticated listener ownership and handoff. Prefer net_server keeping TCP backlog and first bytes, with bounded accept tokens, cancellation, expiry and generation checks. Unix FD ownership is a separate kernel transport contract.
- Device: deviced already receives inventory events; no generic event-to-unit route. Match a stable device incarnation in Ring 3, coalesce hotplug, cancel on removal and recheck exclusive claim. Timer: time/timed and manager deadlines exist, not general timer units. Add one bounded deadline queue with clock domain and missed-fire policy. Session: login, profile startup and Mezzo's presenter request already trigger work. Key future activation by session epoch and cancel on logout. None requires a private listener in each dormant provider.

## Recovery qualification

[GUI-01A](sunlight-uac-gui-01a.md), [GUI-01B](sunlight-uac-gui-01b.md) and [VFS-03](sunlight-uac-vfs-03.md) are prior evidence. Ordinary Alpha here does not enable graphical consent. No fault was injected in this baseline. **No blanket transparent restart PASS.** Prior evidence supports GPU process re-registration, UAC replacement with fresh login and shell-specific recovery mechanisms, not restoration of outstanding work.

| Boundary | Exact blocker and required acceptance |
|---|---|
| Display | Init launch, only an ordering alias to sunlightd. Fence old trusted owner and SHM, reacquire framebuffer/GPU and scanout, rebind TTY and session, rebuild windows or explicitly fail clients. Prove visible new frames and rejection of stale surfaces. |
| Renderer | [Protected card](../../services/sunlight-display/src/authorization.rs) lives inside Display. GPU-comp re-registration did not replace it. Retire old reviewer and pending prompts, require fresh reviewer enrollment, attention and authentication; verify capture and focus isolation. |
| Keyboard and pointer | Init owns PS/2 decoders and USB HID; kernel owns IRQ routing and TTY bootstrap. Reclaim controller/DMA, rebind authenticated snapshots, reset modifiers/buttons and quarantine held input through release. Prove no armed or queued event crosses generations at TTY or Display. |
| VFS | Kernel-launched root owner. Namespace, RAM files, mount incarnations, open handles, block leases, pending IPC and dirty state lack general handover. Fence stale descriptors and grants; prove journal/operation settlement or fail closed. [Consent](../../services/vfs_server/src/vfs_consent.rs) binds the original endpoint and target. No automatic remount or mutation replay. |
| UAC without logout | Issuer death invalidates [Account rows](../../kernel/src/capability/sessions.rs), grants and prompts. Activate cannot recreate a removed row. 01B restart4 required logout and new login. Require fresh authenticated enrollment through Session Manager, bind a fresh epoch/revision and reviewer, reject old approvals and prove unrelated sessions remain isolated. |

### Three opt-in pilots, in order

1. Document service in its gated image: isolate one read-only render, no open document, renderer child, SHM output or queued client at unload. Measure font/backend cold cost. No ordinary baseline or savings estimate.
2. Dialogd: synthetic dismissible requests only. Keep a lease through modal reply, cancellation, window removal and worker join. Measure cold first-paint and shared arena release. Its 5,099 private pages are residency, not a reclaim receipt.
3. Brain: restrict first experiment to stateless greetings with no active console, context updates, pending actions, observations, confirmations or delegated lifecycle callbacks. Require all three names to reconnect and verify durable context under a healthy storage fixture. Degraded trust and missing DB here preclude acceptance. Its blocking receive already minimizes idle CPU; 329 private pages alone do not justify churn.

Exclude thumbnail prewarming until the malformed-image issue documented in load_units is resolved. Keep MemoryDB, credentials, DNS configuration, TLS connections, audio, niced and power/thermal responsibilities resident pending explicit handover contracts. For every pilot compare stable before, exact reap and after-restart private/table/SHM and PMM counts, including retained caches; measure latency and repeated cycles before claiming savings.

## Management and dependency-ordered delivery

[Sunlightctl](../../services/sunlightctl/src/main.rs#L490) has list, status, start, stop, restart (reboot alias), enable/disable with --now, and separate USB diagnostics. [Protocol](../../services/sunlightd/src/ipc.rs) GetLog returns an error in the manager; [journal](../../services/sunlightd/src/journal.rs) pipe plumbing is incomplete. [Sessionctl](../../services/sunlight-sessionctl/src/main.rs#L500) owns list/status/inspect/components, health, restart-shell, logout and startup profile operations. [Tasks](../../services/sunlight-tasks/src/main.rs) is process-oriented; [Control Panel](../../services/sunlight-control-panel/src/sysinfo.rs) has subsystem information and settings, not an equivalent general service console.

Keep existing verbs. Add sunlightctl deps NAME [--reverse], resources NAME and events NAME [--since SEQ], plus machine-readable list/status. Return owner, scope, desired/effective state, PID and generation, readiness, failure, elapsed time and pending transition. Show external units read-only. Use the same versioned query in Tasks for attribution and Control Panel for policies and recent redacted events. Authorize every mutation at the existing boundary; never equate visibility with control.

| Order | Milestone | Acceptance before proceeding |
|---|---|---|
| 1 | Inventory and observability | Join init, manager and session identities; distinguish absent, suspended and ready; report missing measurements and event loss. |
| 2 | Reliable lifecycle | Extend existing ledger observation with sequence and reconciliation; test exit-before-reply, exact reap, stale PID, cancellation and manager death. |
| 3 | Supervised restart | Opt-in sacrificial unit, bounded backoff, truthful deadlines, no duplicate owner, no automatic adoption. |
| 4 | Dependency recovery | Withdraw stale authority, drain consumers, qualify trusted Display/input/renderer and UAC re-enrollment; VFS remains fenced until separately proven. |
| 5 | IPC activation | Use existing demand machinery, narrow caller rights, aliases, concurrent first request, overflow, timeout and cancellation tests. |
| 6 | Idle shutdown | Run pilots above; race last lease against new work and prove exact resource return. |
| 7 | Socket activation | Prove first-byte preservation, ownership transfer, bounded backlog and peer disappearance. |
| 8 | Memory pressure | Only after measured reclaim; apply hysteresis, cooldown and restart-cost budgets in Ring 3. |
| 9 | Graphical management | Share CLI query and authorization paths; qualify denied actions and stale refresh. |

**UAC-GUI-02 requires the relevant parts of 1–4**, not socket activation, idle eviction, a GUI console or general VFS hot restart. These are necessary, not sufficient: [launch prerequisites](sunlight-uac-gui-01.md#prerequisites-for-uac-gui-02) still require capture isolation, suspend and session races, immutable policy and image identity, typed Run requests, atomic single-use publication, denial/replay tests and separate RunAs semantics. No administrative elevation or new automatic restart policy is enabled.
