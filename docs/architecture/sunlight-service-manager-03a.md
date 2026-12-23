# SUNLIGHT-SERVICE-MANAGER-03A — Lifecycle foundation

24 December 2026 · [Machine-readable ownership and qualification](sunlight-service-manager-03a-results.json)

This increment keeps init as the bootstrap supervisor and sunlightd as the general service manager. Kernel spawn implements process creation; it does not give every spawn caller supervision authority. The process table, capabilities, exact reaping, and resource retirement remain kernel mechanisms. There is no storage ownership transfer, scheduler policy change, or new automatic service restart policy.

## Ownership inventory

Reconciled against [SERVICE-MANAGER-01](sunlight-service-manager-01.md) and [SERVICE-MANAGER-02](sunlight-service-manager-02.md): 44 entries, of which 22 are ordinary Alpha sunlightd units. SSH development, document and fault-test units are separate feature profiles. “Existing unit policy” refers to the existing exit disposition (including the configured per-unit crash policy and its current limitations); it does not qualify a restart. The new ordinary manual Restart admission is timezone-only. The H4 and SSH development profiles retain their explicitly scoped restart operations. Status and dependencies report the sunlightd unit table. They do not pretend that sunlightd supervises init, kernel bootstrap services, or session children.

Notation: K = kernel, I = init, D = sunlightd, S = sunlight-sessiond. “Reg” means the owner publishes the named binding via init; it is narrower than verified service health. “—” in the device column means no direct device owner. Dependencies include bootstrap prerequisites and selected actual runtime dependencies; A/R/W mark declarative After/Requires/Wants. A common baseline for non-bootstrap entries is live process creation, scheduler/IPC and init registry. Boot policy remains in the existing manifests and fixtures.

| Service | Spawn | Lifecycle | Restart authority | Readiness authority | Proposed | Bootstrap and service dependencies | Endpoint owned | Persistent state | Device ownership | Recovery |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| init | K | K boot lifetime | None | K bootstrap identity; init registry | K boot root | Immutable ELF, memory, entropy-backed spawn cap, scheduler, IPC, debug log | init; publishes kernel spawn | None before VFS | — | Bootstrap critical; replacement unqualified |
| vfs_server | K | K boot lifetime | None | VFS publication and root metadata receipt | I after bootstrap handoff | Immutable ELF, init registry, typed backend ownership, namespace and lease transfer | vfs | Mounts, dirty data, namespace, descriptions | Filesystem/backend leases; kernel-mediated DMA | Storage recovery blocked |
| tty_server | K | K boot lifetime | None | TTY registration plus functional login | I | Embedded ELF, init; keyboard/display, UAC and sessiond for login | tty | Accounts and configured shell through VFS | Terminal input routing; no direct display hardware | Session/authority critical |
| storagectl | I | I | Boot one-shot | Init consumes wait status | I | VFS root receipt, fstab and StorageAdmin authority | — | fstab, mount changes | Mount control; no DMA ownership | Storage bootstrap only |
| timer_server | I | I | None | Timer reg | I | Kernel clocks and IPC | time | None | Kernel timer mechanism | Essential; restart unqualified |
| sunlight-kbd | I | I | None | Keyboard reg and input events | I | IRQ/port grants, TTY | sunlight-kbd | None | PS/2 keyboard and input | Held input; restart unqualified |
| sunlight-mouse | I | I | None | Mouse reg and input events | I | IRQ/port grants, Display | mouse_driver | None | PS/2 mouse and input | Held buttons; restart unqualified |
| sunlight-usb-mouse | I | I | None | Probe outcome, USB provider reg if enabled | I pending split | PCI/xHCI and DMA grants, Display, VFS for direct storage | usbblk conditional | Attached media when storage enabled | xHCI rings, input, optional block transport | Storage recovery blocked |
| sunlight-swapd | I | I | Boot one-shot | Policy installation and exit | I | Boot swap policy and kernel swap interface | — | Swap policy; backing depends on boot | Kernel-owned swap mechanism | One-shot; storage policy critical |
| deviced | I | I | None | Device publication | I | Kernel device inventory | deviced | No write contract | Registry, not driver ownership | Essential; publisher continuity |
| sunlightd | I | I | Ordinary recovery blocked; diagnostic fixture only | Kernel bootstrap grant plus authenticated reg; graph and queue markers separate | I | Spawn, init registry, VFS/account lookup and optional enabled-state file | sunlightd | Enabled-state file; live ownership ledger in kernel | — | No automatic successor; adoption blocked |
| networkd | I | I | None | Networkd reg; lease status separate | D after net qualification | Kernel network interface/net provider and timer | networkd | Configuration, volatile leases | Network policy; driver elsewhere | Lease continuity unqualified |
| resolved | I | I | None | Resolver reg; valid DNS separately | D after dependency qualification | Network config and net provider | resolved | Resolver configuration | — | Pending DNS unqualified |
| powerd | I | I | None | Powerd reg and settlement path | I | Kernel power events, Session Manager, VFS shutdown | powerd | None; must settle storage | ACPI power policy, kernel performs S5 | Shutdown critical |
| thermald | I | I | None | Thermald reg; sensor presence separately | I | Kernel sensor interface and clocks | thermald | Safety policy defaults | Sensor monitoring via kernel | Essential safety policy |
| audiod | I | I | None | Playback and capture reg; streams separately | D after DMA and session qualification | Audio hardware/backend, SHM and clients | audiod, audiod.capture | Configuration if present | Audio streams, capture and device DMA | Device/session recovery unqualified |
| sunlight-display | I | I | None | Display reg and published metrics | I | Boot framebuffer, input, SHM; GPU worker optional | display_server | Desktop policy inputs | Scanout and compositor resources | Essential desktop; live windows |
| mezzo | I | I | None | Mezzo reg and lock state | I | Display, UAC and lock presenter | mezzo | Lock policy | — | Session/authority critical |
| pty_server | I | I | None | PTY reg and functional openpty | I | Kernel PTY/IPC primitives, session clients | pty | No durable stream state | PTY endpoints | Existing terminals; restart unqualified |
| net_server | I | I | None | Net reg; link and usable route separate | I | Kernel NIC/backend, networkd policy | net | Network configuration | NIC service/control; ring mechanism in kernel | Live sockets/listeners unqualified |
| solar | D | D | Existing unit policy | Solar listener | D | A net_server | solar | Server configuration/content via VFS | — | Manual activation; restart unqualified |
| timezone_service | D | D | Qualified pilot manual; existing unit crash policy unchanged | Exact generation owning post-init tz registration | D | No declared edges; registry, VFS timezone input, embedded zone data and kernel UTC | tz | Reads /etc/localtime; native zone tooling can persist configuration | — | Ordinary pilot; exact reap and fresh lookup |
| timed | D | D | Existing unit policy | timed reg; actual synchronization separate | D | A timezone_service; time, net and resolved for NTP | timed | Time configuration if present | Wall/RTC mechanisms in kernel | Repeated failover unqualified |
| niced | D | D | Existing unit policy | Niced reg | D | Kernel scheduling control | niced | No durable policy obligation identified | — | Existing resident only |
| gcd | D | D | Existing unit policy | GCD reg | D | Kernel process services | gcd, proc | None identified | — | Pending cleanup; restart unqualified |
| uac_service | D | D | Existing unit policy; H4 fixture manual only | Kernel-authenticated reg and account/session checks | D | Authenticated spawn, account databases, consumers | uac | Account configuration; live grants are volatile | — | Authority recovery separate |
| sunlight-sessiond | D | D | Existing unit policy; H4 fixture manual only | Session reg; owns child readiness receipts | D | A Display, UAC; R UAC | sunlight.session.v1 | Profiles, bundle config; live session ledger | — | Session/authority critical |
| sunlight-sm | D | D | Existing unit policy | SM reg; active lease ledger separately | D | A/R UAC; kernel storage mechanisms | sm | Live leases, persistent backing on clients | Storage lease administration | Storage recovery blocked |
| sunlight-kv | D | D | Existing unit policy | KV reg after configured store initialization | D | VFS and state mount for persistent profile; SM only legacy | sunlight-kv | kv.store, dirty writes and watchers | No transport; storage client | Durable restart and dependency recovery blocked |
| sunlight-clipd | D | D | Existing unit policy | Clipboard reg | D | Session/display clients | clipd | No durable clipboard contract | — | Volatile ownership/SHM unqualified |
| wiseowl-memoryd | D | D | Existing unit policy | Memoryd reg and downstream operations | D | A/W KV and MemoryDB | wiseowl-memoryd | Volatile context; promotion via dependencies | — | Cold readiness only |
| wiseowl-memorydb | D | D | Existing unit policy; manual recovery blocked | DB identity Ready and authority/data registration | D | A VFS and rand; R rand; protected state | wiseowl.memorydb.authority.v1, wiseowl.memorydb.v1, wiseowl-memorydb | Identity ROOT/HEAD/LINEAGE/LOCAL and durable records | No transport; storage client | Storage recovery blocked |
| wiseowl-indexd | D | D | Existing unit policy | Index reg; DB attachment and work separately | D | A VFS and MemoryDB; W MemoryDB | wiseowl.index.v1, wiseowl-indexd | Prepared indexes and DB-derived state | — | Cold readiness only |
| wiseowl-braind | D | D | Existing unit policy | Brain reg; durable trust sources separate | D | A VFS; W KV, MemoryDB and index | wiseowl.brain.v1, wiseowl.display-lifecycle.v1, wiseowl.control-lifecycle.v1 | Conversation context and durable trust integration | — | Can operate degraded; dependency recovery open |
| sunlight-dialogd | D | D | Existing unit policy | Dialog reg | D | A Display; modal clients and worker | dialogd | None identified | — | Live modal replies and worker retirement |
| vortex-lock-presenter | D | D | Demand contract; Mezzo requests activation | Demand handshake validated by D | D | R/A UAC; Mezzo and Display | Scoped demand endpoint; no public registry entry | None | — | Demand and session qualifications separate |
| rand_service | D | D | Existing unit policy | Rand reg; secure source availability separate | D | Kernel entropy capability | rand | No durable state required | Kernel entropy mechanism | Essential security provider |
| sunlight-account-broker | D | D | Existing unit policy | Broker reg and underlying providers | D | A/R TLS and rand | sunlight-account-broker | Account settings; credential and network operations | — | Credential/authority recovery open |
| sunlight-tls | D | D | Existing unit policy | TLS reg; connection health separate | D | A KV, rand, net_server, networkd, resolved; R KV, rand, net_server | sunlight-tls | Keys/certificates, trust data and live sessions | — | Live sessions and key custody |
| secret_store_test | D | D | Explicit one-shot only | Fixture outcome | D | A/R rand | — | Fixture only | — | Disabled; no ordinary recovery |
| sunlight-gpu-comp | D | D | Existing unit policy | GPU reg, actual surface operations separately | D | Display clients, SHM and virtio GPU | gpu.comp.v1 | None identified | GPU surface/worker leases | Device/SHM settlement unqualified |
| sunlight-thumbd | D | D | Manual activation | Thumbd reg | D | VFS inputs and thumbnail clients | thumbd | Thumbnail inputs/cache if configured | — | Disabled; restart unqualified |
| sunlight-vortex-shell | S | S | Session lifecycle window | Authenticated component-ready handoff | S | Session authority, Display, VFS and desktop providers | vortex.desktop-config | Desktop preferences/app state; live session | — | Session supervisor only |
| wayland | S | S | Session lifecycle window | Generation-bound listener acknowledgement | S | Authenticated session, Display, socket and SHM mechanisms | /run/user/<uid>/wayland-<id>-<epoch> | No durable socket state | — | Session supervisor only |

Init and sunlightd now share the bootstrap-owned set. Sunlightd refuses overlapping or duplicate unit identities as it loads the compiled table. The kernel binds init and sunlightd to process incarnations and admits one manager grant at a time. Init owns the manager lifecycle; it does not adopt its children. Session Manager owns its session children. These rules protect the trusted launch tables and manager grant; they do not prevent an administrator from executing arbitrary programs outside a manager.

## Lifecycle and operator interface

The existing `sunlight-ipc` crate supplies the state and readiness vocabulary without an allocator. It already provides kernel-issued process identity and generation-qualified endpoint, signal and reap operations. Sunlightd keeps its existing fixed unit table, unit format, and demand runtime. The unit basename is the stable key; PID and kernel process generation are the current incarnation. The last process exit, last readiness result, and lifetime restart counter are separate from the legacy rolling restart limit. Generation reported for an exited unit is the last known generation.

Inactive, Starting, WaitingForDependencies, Ready, Stopping, Exited, Failed, RestartPending and RecoveryBlocked are exposed by the lifecycle query. Existing simple units can report RunningUnverified: creating a process establishes liveness, and cannot attest health. A failed readiness claim retains its live PID. An unconfirmed stop retains the instance and blocks another spawn. The exact timezone reap receipt is released only after the kernel has finished process cleanup; a missing or unreleasable receipt blocks replacement. Timezone is only marked ready after resolving a binding that matches both its PID and generation. A previous service capability is never retargeted. Ordinary clients re-resolve the registry; cached sessions are not migrated. The boot dependency on timezone for `timed` uses the exact readiness contract. This does not restart or recover a live `timed` instance.

`sunlightctl list`, `sunlightctl status timezone_service`, and `sunlightctl dependencies timed` use the existing manager endpoint and new read-only operations (12–14). Existing status/list and control reply formats are retained. Dependency output distinguishes required, ordering-only, and advisory edges and their sampled availability. Startup says resident, on demand, or manual/disabled. The existing authorized `sunlightctl restart timezone_service` returns the replacement PID after successful spawn, with readiness confirmed separately via status. No lifecycle authority is granted to read status. Explicit stop/start remain legacy administrative operations; do not use them as a surrogate for storage recovery.

Timezone startup loads /etc/localtime with a UTC fallback, loads embedded zone data, and reads but does not own kernel UTC. It does not own a persistent mount, DMA, or a device. The test checks live request/reply, stale capability rejection, a fresh lookup and successful request, increasing generation, prior exit, restart counts, dependency status, and MemoryDB restart refusal. No second pilot was added; timed owns synchronization work and supplies dependency coverage without restarting it.

## Bootstrap dependency graph

```mermaid
flowchart TD
    L[Limine and kernel image] --> K[PMM, VMM, scheduler, clocks, IPC broker and debug log]
    L --> M[Pinned SUNRES01 in Alpha]
    K --> I[Immutable init ELF and authenticated spawn token]
    K --> V[Kernel-started VFS and typed boot grants]
    M --> R[Immutable RAMFS resource view]
    R --> V
    K --> T[Kernel-started TTY]
    I --> N[Nameserver and kernel spawn publication]
    V --> H[VFS namespace and root receipt]
    N --> H
    H --> F[storagectl fstab and resource deployment]
    F --> B[Remaining init bootstrap children]
    B --> D[sunlightd endpoint, unit graph and spawn authority]
    D --> U[General services and session supervisor]
    N --> T
```

Init enters Ring 3 from bytes compiled into the kernel, with initial stack and address space from the kernel allocator and an entropy-backed spawn token. It creates its endpoint before VFS and uses a fixed stack registry and debug syscall; neither a VFS file, persistent write, UTC synchronization nor sunlightd is needed to answer initial registration. The bootstrap checks rely on capability/IPC tables, native stack mapping, scheduling and deadlines. Init waits for the VFS root receipt before spawning children that inherit namespace routing. Its storagectl wait drains registry traffic to prevent a boot deadlock. Protected builds also publish storage first and can stop at the existing recovery gate. Alpha maps immutable SUNRES01 RAMFS pages from the boot module, but the trusted bootstrap binaries are still selected by the embedded loader. Compatibility builds use embedded resources. A file in SUNRES01 is not by itself an authenticated replacement executable, a handoff receipt or proof it can be loaded before VFS.

Init observes kernel ownership state at the existing deadline and checks that the manager has an authenticated live registry binding. That binding is endpoint availability; the manager validates its graph later, and queue drainage still does not attest each unit. Ordinary init observes exiting and recovery-blocked states and does not launch a successor. D36R can still launch a bounded diagnostic successor after exact reap in its explicit test profile. The kernel quarantines that successor; it cannot start or control survivors. No adoption, durable replay or automatic recovery is implemented. Init does not reap or take over ordinary services formerly owned by sunlightd on manager loss. Kernel cleanup and existing parent/child retirement remain in force; a successor must reconcile each survivor or tombstone before any launch.

Future migration stages: (1) inventory immutable executables, origin proofs and early role grants for both profiles; (2) validate an init-triggered, kernel-mediated handoff with namespace inheritance and pre-VFS failure access, using a non-critical target; (3) consider TTY after proving input, UAC and login bootstrap without a circular dependency; (4) consider VFS only after the storage boundary is qualified, with a direct immutable loader path independent of VFS itself. Init remains the root of this graph. No critical bootstrap service moves in 03A.

## SERVICE-MANAGER-03B entry gates

1. Build a bounded reconciliation protocol over the existing epoch and incarnation ledger. Identify surviving children, in-flight spawns, authenticated endpoint owners, lease/hold state and exact reap tombstones. Reject unknown, stale, partial and conflicting inputs. Prove duplicate exclusion for manager loss during spawn, register, readiness, stop and reap before enabling a replacement manager.
2. Define per-unit observable readiness and loss contracts, plus dependency rebind rules. Demonstrate bounded refusal and exact release for old bindings; retain consumer authority boundaries. Confirm demand, session, UAC and existing enabled-state behavior in their feature profiles.
3. Establish repeatable native resource and regression baselines. Capture task wakeup causes if needed for power claims. Rebuild an exact pre-change SSH development control with the same worker and profile, and isolate the post-authentication disconnect before accepting interactive SSH parity. Keep the existing passing graphical and durable client checks and the separate incomplete records.
4. Keep storage owners outside recovery until the [STORAGE-DMA-01](sunlight-storage-dma-01.md) and [STORAGE-DMA-01A](sunlight-storage-dma-01a.md) gates are complete: used-ring cancellation/uncertain outcome, exact lease/DMA quarantine and release, remount/admission refusal, cold durable readback, dependency restoration, and final VFS/S5 settlement. Ordinary service development does not wait on this gate.

IPC activation can use the existing authenticated demand handshake and dependency holds; socket activation must retain listeners independently of workers. Timer and device activation can add bounded event sources, and session activation must retain authenticated session scope. Idle shutdown and memory pressure need explicit quiesce, hold/lease review, and exact reap. An automatic restart policy would use per-unit classification and bounded backoff after confirmed settlement. None of these policies is enabled here.

## Native qualification

Ten matched release cells passed on both builds: live ISO and disposable installed SATA OS disk with KVM at 1/4 vCPU and 512 MiB/2 GiB, plus 1-vCPU/2-GiB TCG smoke on each boot medium. The candidate passed 59 restarts across those cells (50 in the measured KVM live run). Both releases used the same Alpha features and the existing development trusted-state option on disposable FAT volumes. Installed boot was confirmed by the installation UUID. No physical disk or developer VM participated.

The 50-cycle run matched all replacement PIDs and generations to status and serial. Every old generation reaped before its replacement started; all 50 receipts returned 93 private pages and eight page-table pages, and the stale cached timezone token was refused. A fresh token answered a real timezone metadata request and the native date client returned local time on each cycle. One timezone address space remained. Broker inventories before/after were 38 endpoints, 76 capability entries and four shared regions; sampled service descriptions and storage leases are in the JSON. These counts do not measure all references in the system. Replacement spawn-to-verified-registration was 20/70/2700 ms (min/median/max), including supervisor dispatch and host scheduling.

| Measured KVM live, 1 vCPU, 2 GiB | Baseline | Candidate |
| --- | ---: | ---: |
| Init private physical memory | 64 KiB | 68 KiB |
| Sunlightd private physical memory | 824 KiB | 696 KiB |
| Cross-space shared pages, init / sunlightd | 0 / 0 KiB | 0 / 0 KiB |
| Init / sunlightd closed CPU, % of one core | 0.113 / 0.453 | 0.346 / 1.490 |
| Init IPC call / receive generation deltas | 0 / 183 | 0 / 180 |
| Sunlightd IPC call / receive generation deltas | 0 / 300 | 0 / 280 |
| Whole-guest timer IRQs / idle exits | 1485 / 1480 | 1488 / 1425 |
| Login screen from QEMU launch | 3641 ms | 3013 ms |
| Sunlightd endpoint from QEMU launch | 4120 ms | 3463 ms |
| Timezone registry from spawn log | 78 ms | 62 ms |
| Autostart queue drained from QEMU launch | 5690 ms | 4912 ms |

Separate 15.08 s and 16.07 s windows after console login. CPU is closed task runtime over host time; snapshots briefly pause the guest and startup timestamps are sampled serial markers. Private pages are exclusive mappings with the matching PMM owner; zero sharing means no common physical frames in the sampled user address spaces, not zero read-only ELF code or no kernel mappings. Timer interrupts and idle exits are whole-guest counters; per-service timer-caused wakeups are unavailable. The measured CPU charge is higher on the candidate; this pair does not isolate the cost of the code change from boot variation, host load or other guest work. Audio's private backing was 792 KiB in both snapshots; its recorded runtime was 0.678% versus 1.638% of one core. No CPU parity or speedup is established.

The repeat sampled the same topology serially after 30 s of settling. Private and shared backing matched the first pair. Over 25.12 s baseline and 25.07 s candidate, init used 0.118% / 0.143%, sunlightd 0.481% / 0.511%, and Audio 0.174% / 0.314% of one core. The guest recorded 2480 / 2488 timer IRQs and 2477 / 2487 idle exits. Whole-guest busy time was about 1.08 s on each. Boot latency varied substantially across pairs; the counters do not show a host-independent boot improvement or establish a performance acceptance threshold.

Additional checks on the final release: init blocked recovery after the manager's exact reap and an existing timezone instance still served date; no successor started during the observation. In a separate synthetic reviewer image, non-root status rendered in the graphical Terminal, Restart was refused, the existing UAC denial remained in effect, and Terminal and Files detached and reaped. MemoryDB reached Ready and both dependents registered throughout the matrix. Wise Owl rendered replies across two cold boots with the same MemoryDB identity. A separate extended run preserved a failure to verify turn seven after six rendered replies. Two installed-disk storage clients completed sync, rename and exact file/KV cold readback, with VFS shutdown settlement and ACPI S5. This work does not qualify storage-owner restart, live dependency rebound, or a full new DMA interruption matrix.

**SSH development is partial.** A separately packaged development build using the staged SSH worker accepted the non-root public key, then closed before a guest shell launch in three fresh local guests. The retained December 23 development ISO opened two shells, returned the sentinel output, and retired both with status zero under the same harness. That older ISO is a harness control; it is not a matched pre-change development build. The cause and attribution are open. No SSH source, networking policy, or developer VM state was changed. The ordinary images do not enable SSH.

Reproduce with [the release runner](../../tools/test_service_manager_03a.py), [the native probe](../../tools/tests/service-manager-03a.c), [the reviewer test](../../tools/test_service_manager_03a_desktop.py) and [supplemental checks](../../tools/test_service_manager_03a_regression.py). Compile the native probe with `cc -Wall -Wextra -Werror -Os -ffreestanding -nostdlib -static -no-pie -fno-stack-protector -Wl,--build-id=none tools/tests/service-manager-03a.c -o target/sm03a/SM03A.ELF`. Pass the exact release symbol file and matching kernel layouts for memory/IPC sampling. Raw evidence and artifact hashes are indexed in the JSON. Earlier unsuccessful attempts and the SERVICE-01/02 and STORAGE-DMA-01/01A ledgers remain independent.
