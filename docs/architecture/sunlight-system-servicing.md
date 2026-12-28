# SUNLIGHT-UPDATE-ROADMAP-01 — system servicing policy

**Status: architecture and policy, 2026-12-28.** No production System Updater, signed system release, patch transaction, optional feature manager, or kernel live patch facility is implemented by this document. Implementation follows qualification of the independent SunApp lifecycle. [Roadmap](sunlight-system-update-roadmap.md) defines delivery gates.

The [Experience Platform architecture](sunlight-experience-platform.md) consumes this servicing contract for kiosk, signage and Big Screen profiles. Fleet management selects and observes updates but never bypasses the qualified updater, generation activation or recovery boundaries described here.

## Distribution domains

| Domain | Content and authority | Lifecycle |
| --- | --- | --- |
| Core System | Kernel, bootloader inputs, core services, essential runtime components and shared system resources with documented boot/system consumers. | Dedicated future System Updater; signed, compatible system generations. No application enters this domain solely because it is first-party or preinstalled. |
| Optional System Features | System-integrated services, runtimes or policy with explicit dependency and privilege contracts, either already present but disabled or supplied by verified system artifacts. | One future feature-management contract used by installer and Control Panel, coordinated with System Updater. |
| Native and third-party applications | Independent SunApp bundles, including optional command-line applications and their private resources. | `sunpkg` and the future Sunlight App Store, under the [SunApp-First policy](../packages/SUNAPP-FIRST-DISTRIBUTION.md). |
| User data | Documents, application data, preferences, personal configuration and user identities. | Persistent Home and State owners; preserved across system image replacement, with explicit schema migration and backup/recovery. |

`/Applications` and user `~/Applications` are application scopes, never arbitrary system patch destinations. System release signing keys, metadata and transaction state are separate from SunApp repository metadata and installed application databases. [Installed hierarchy](sunlight-filesystem-hierarchy.md), [installation mapping](sunlight-installation-manifest.md) and [ownership boundaries](ownership-boundaries.md) remain authoritative.

```mermaid
flowchart LR
  O[Sunlight Online: separate signed release domains] --> U[Future System Updater]
  O --> P[sunpkg / future App Store]
  U --> G[Core generation / feature artifacts]
  P --> A[User or system SunApp scope]
  G --> B[Authenticated boot selection]
  H[Home + Persistent State + identity] --- B
  H --- A
```

## Evidence and current limits

| Area | Source and qualification evidence | Disposition for servicing |
| --- | --- | --- |
| Installation and boot image | [INST-1](sunlight-inst-1.md), [installer audit](../installer-alpha-audit.md), [INSTALL-RECOVERY-01](SUNLIGHT-INSTALL-RECOVERY-01.md); `tools/vm_install.py`, `tools/make_hybrid_iso.sh`, `tools/alpha-release.sh`, `services/install_sunlightos/src/main.rs` | Installed disk boot and host image construction exist. Guest installer is retired/unregistered; no production upgrade admission. `installation.json` hashes are evidence, not signatures. |
| DevVM generation | [DEVVM-01](sunlight-devvm-01.md), `tools/vm_install.py`, `tools/vm.py` | Stopped, host-managed ESP payload replacement, pending marker and one QCOW2 previous snapshot; hash/readback/boot verification. Snapshot excludes firmware and SUNSTATE. This is developer deployment, not an on-device signed updater or atomic multi-file guest transaction. |
| RAMFS and boot seed | `sunlight-fs/src/ramfs.rs`, `kernel/src/boot_resources.rs`, `kernel/build.rs`, [installation mapping](sunlight-installation-manifest.md) | Immutable early resource/launch-marker foundation. Many executables remain embedded in kernel, so replacing a disk file does not replace them. Optional apps must migrate out under SunApp-First. |
| Runtime namespace and persistence | `services/vfs_server/src/{main,boot_root,policy}.rs`, `sunlight-fs/src/{vfs,policy}.rs`, [storage assessment](sunlight-storage-persistence-02.md), [State policy](sunlight-state-policy-01.md) | Ring-3 VFS owns runtime namespace and file descriptions; current root includes boot seed and volatile tmpfs. FAT protected/attached volumes have limited native operations. Persistent State has partial service-specific paths; general durable Home, native State Storage transport and SunFS root are unqualified. Do not equate disk boot with durable root/home. |
| Protection and consent | `sunlight-fs/src/policy.rs`, `services/sunlight-sm/src/{main,block}.rs`, `services/sunlight-uac/src/bin/uac_service.rs`, `kernel/src/capability/`, [State policy](sunlight-state-policy-01.md) | Ordinary writes outside admitted scopes are denied; protected paths require owner/broker policy. SM has a static whitelist and bounded operations, not general publication. UAC and scoped capability machinery exist, but no system-update-specific grant or transaction broker exists. |
| Service lifecycle | `services/sunlightd/src/{dependency,supervisor,activation}.rs`, [service manager reports](sunlight-service-manager-03b.md), [recovery](../services/sunlightd-d36-recovery.md) | Unit dependencies, stop confirmation, restart policy and readiness exist. There is no update-wide quiescence, client reconnection, state migration or rollback coordinator. |
| SunApps and Online | `sunlight-utils/src/sunpkg{,/repository}.rs`, [authorization audit](../packages/SUNAPP-AUTH-AUDIT-01.md), [repository](../packages/SUNAPP-REPO-02.md), [INSTALL-RECOVERY-01](SUNLIGHT-INSTALL-RECOVERY-01.md) | Signed SunApp repository and per-user installation have evidence. System-wide SunApp installer remains fail-closed; Sunlight Online's Actix/PostgreSQL/artifact service serves the app domain, not signed system releases. Native end-to-end app lifecycle still has qualification gaps. |
| Recovery filesystem | [SunFS roadmap](../filesystems/sunfs/sunfs-implementation-roadmap.md), [SFS-2](../filesystems/sunfs/sfs-2-persistent-transactions-recovery.md), [SFS-5A](../filesystems/sunfs/sfs-5a-native-block-durability.md) | Hosted checkpoint transactions and crash replay exist within bounded engine limits. Native writable SunFS, general root, physical durability and full fault matrix are unqualified. FAT namespace replacement is not a multi-file durable transaction. |

The DevVM's independent application ELF selector ([DEVVM-02A](sunlight-devvm-02a.md)) changes only later launches of listed apps. It is not a general service update channel.

## Capability-protected base

A universally read-only mount is not the sole security boundary. VFS checks authenticated caller identity, path/mount owner and operation; ordinary users and applications cannot directly mutate protected system files. Root or a generic filesystem capability does not mean unrestricted `/`: [`sunlight-fs/src/policy.rs`](../../sunlight-fs/src/policy.rs) refuses root-scoped and protected-path generic capability minting. `sunlightd` applies declared capabilities to authenticated service images, while SM brokers only its admitted protected paths and block leases. The kernel retains privileged extent, transport and process enforcement; VFS owns namespace and backend state. UAC is required for administrative actions according to the particular operation's contract. A trusted service receives only its declared rights, not blanket filesystem access.

Future system mutation requires an update-specific broker operation: bind authenticated updater process/session, UAC approval where applicable, release signature and digest, target generation, exact path set, operation rights, transaction ID, expiry and revocation. The broker must revalidate at publication, audit the decision and refuse symlink/mount-incarnation/path substitution. It may extend the appropriate existing owner/IPC, but must not widen SM's generic whitelist or issue `StorageAdmin`/`/` rights to the updater. State, account, home and SunApp owners remain separate. Existing policy and SM lack this operation, durable journaling and signed release trust; those are blockers, not implied permissions.

| Operation | Authoritative owner | Required authorization |
| --- | --- | --- |
| Release selection, verification and transaction plan | Future System Updater | Pinned system release trust, architecture/channel/baseline and anti-replay policy |
| Protected file staging/publication | VFS/backend plus SM or existing authorized protected owner | Narrow, expiring, transaction-bound capability; UAC when administrative consent is required |
| Boot payload/selection | Authorized boot/generation owner with kernel/firmware boundary | Signed candidate, readback, preserved prior generation, no unbounded block lease |
| Persistent State and identity migration | Existing State, Account/UAC and service-specific owners | Versioned schema, own capability and recovery receipt |
| Unit stop/restart/readiness | `sunlightd` and service owner | Dependency-aware control, confirmed retirement, bounded health contract |
| SunApp install/update | `sunpkg` and its future authorized installer | SunApp trust and application-scope authorization, separate from system grant |
| Repository publication | Sunlight Online release authority | Offline/controlled signing and immutable artifact identity; server transport is not trust root |

## Generation and patch contracts

A complete image candidate must carry signed identity, architecture, compatible bootloader/ABI/storage schema, file hashes, release channel and rollback policy. Download to bounded staging; verify signature and exact bytes; preserve a known-working boot selection; stage and read back a separate candidate generation; publish a boot-selection record last; boot it; verify kernel/module identity, essential services, VFS, State and user session/SSH as applicable; commit only after health evidence. An absent/failed health receipt or boot deadline selects the previous generation through a recovery-capable path. Recovery must work when the new kernel or VFS never starts. The boot mechanism must retain verifiable prior bytes and avoid coupling their lifetime to writable State. Production design can reuse DevVM's manifest/readback and generation lessons, but its host QCOW2 snapshot and private lock are unavailable on physical installations.

Preservation means independent volumes or explicitly excluded namespaces plus verified migration/rollback rules for Home, Persistent State, user identities, SSH host keys, independently installed SunApps, preferences and recovery metadata. No system image overwrite may silently recreate them. State schema changes need forward/reverse compatibility or a recoverable snapshot; a boot rollback cannot reverse a destructive State migration by itself. A protected state failure must enter recovery, never create an empty replacement.

A small system fix should use a signed patch archive and manifest. Required fields: patch ID, source generation or supported baseline range, resulting build identity, architecture, compatibility constraints, changed path and component identities, expected previous digests, new digests, permissions/ownership, affected services, restart/reboot requirement and recovery information. Include archive hash, signer/key epoch, channel, expiry/revocation and anti-replay sequence. Reject any missing/mismatched previous digest, unsafe path, unsupported baseline, mixed ABI or component combination without an explicit compatibility set. Prefer immutable component bundles or a new candidate generation when the backend cannot guarantee a multi-file cutover.

| Guarantee | Meaning | Current support and missing contract |
| --- | --- | --- |
| Authorized replacement | Only an approved actor may change a target. | VFS/SM/UAC foundations exist; update-specific grant absent. |
| Atomic file publication | Readers see an old or new single name after same-filesystem rename. | Some VFS/SunApp paths use rename; backend-specific persistence and existing open handles still matter. |
| Multi-file transaction | All related names/component identities become one compatible visible state. | No general installed-root transaction. Sequential copies, even with per-file rename, do not meet this. Require generation switch or journaled commit indirection. |
| Power-loss durability | Acknowledged commit survives crash with an old or new recoverable state. | FAT and native barriers are limited; SunFS hosted checkpoints are not native/physical qualification. Require ordered file, directory, device flushes and replayable journal/receipts. |
| Generation activation | Boot selects one complete kernel/service/resource set with a recoverable predecessor. | DevVM host workflow is a partial foundation; production boot selection/health/recovery is missing. |

```mermaid
stateDiagram-v2
  [*] --> Download
  Download --> Verify: complete bytes
  Verify --> Validate: signed identity + compatibility
  Validate --> Stage: old digests and space match
  Stage --> Authorize: replacement files read back
  Authorize --> Preserve: scoped grant + UAC if needed
  Preserve --> Commit: recovery journal durable
  Commit --> Restart: atomic selection or journaled publication
  Restart --> Health: affected services settled
  Health --> Finalize: pass
  Verify --> Reject: failure
  Validate --> Reject: failure
  Stage --> Reject: failure
  Commit --> Rollback: interruption or failure
  Restart --> Rollback: failure
  Health --> Rollback: failure
  Rollback --> [*]: previous state verified
  Finalize --> [*]
```

The journal must record transaction identity, old/new digests, protected path/mount identities, prepared files, committed selection, flush receipts, service state and recovery disposition. Replay must be idempotent and distinguish pre-commit discard from post-commit roll-forward or rollback. Retain recovery bytes until health succeeds. A full generation switch is preferable for kernel, boot resources, ABI-coupled services and any patch whose files cannot be atomically observed as a unit.

## Live service updates and kernel boundary

A disk replacement never changes an executing process. `sunlightd` can supervise restart and dependencies, but an updater must first identify clients and dependency edges, stop new requests, drain or cancel pending IPC, preserve versioned state, confirm process death, select the verified executable identity, start and check readiness, reconnect clients and roll back on failure. Configuration and persistent schema must be compatible in both directions. Candidate eligibility is **conditional** for leaf services with proven restart isolation and client reconnection; the service manager's restart tests alone do not qualify any service for rebootless replacement. Network/resolver, audio or desktop leaf services may be investigated individually. VFS, SM/UAC/Account, State/KV, `sunlightd`/init, boot services and any embedded or ABI-coupled executable require coordinated activation until specific native restart and recovery evidence exists. Kernel updates use a complete generation plus reboot for initial releases.

Kernel live patching is long-term research only. It needs signed patch admission, exact ABI/layout and symbol identity, safe task stack inspection, SMP rendezvous, memory-safe text publication, migration of live data and an explicit rollback boundary. A patch that modifies irreversible kernel state may not be rollable back. No production eligibility follows from a working service restart or DevVM ELF selector.

## Optional feature and Online contracts

The installer and Control Panel must call one authoritative feature service: list supported feature IDs, state, dependencies/conflicts, required artifacts and privileges; plan; obtain UAC; verify and stage; activate; health-check; deactivate; recover. A disabled feature whose bytes already belong to the verified base differs from one requiring a signed system artifact. Ordinary optional applications always remain SunApps. Candidate review: SSH server (`sunlightd`/PTY/session/account dependencies), enterprise identity integration (future Account/UAC provider contract), Helios compatibility runtime (ABI and kernel coupling), development tools (mostly SunApps unless system-integrated), and extra system services (unit/capability dependencies). These are candidates, not a declaration that all can be toggled today. Deactivation must refuse live dependents or drain them and preserve user data. Feature state must survive upgrade and rollback without silently enabling privileged services.

Sunlight Online already has Rust/Actix-web, PostgreSQL, controlled artifact storage and signed SunApp repository infrastructure ([SUNAPP-REPO-02](../packages/SUNAPP-REPO-02.md)). A separate system-release domain should publish signed release/channel metadata, full images, patch archives, optional feature artifacts, architecture/baseline/compatibility constraints, hashes, revocation notices and recovery images. Immutable content IDs and signed sequence/expiry prevent replay or silent channel substitution. TLS protects transport; neither IP, DNS, TLS nor server database content alone authorizes installation. Signing keys, rotation/revocation and offline recovery trust need an independently provisioned client root. Reuse server plumbing without merging SunApp and system signing authority or release catalogs.
