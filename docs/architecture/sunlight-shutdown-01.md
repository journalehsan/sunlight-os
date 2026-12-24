# SUNLIGHT-SHUTDOWN-01 — Loaded desktop shutdown

December 24, 2026 · **PARTIAL** · [Machine-readable results](sunlight-shutdown-01-results.json)

**Confirmed and repaired:** the shutdown coordinator logged out the desktop
shell before asking its applications to quit. Melody Mina's WAV decoder
worker remained alive with one open VFS service description. The kernel
correctly withheld the storage settlement request while that reference was
live. The request expired undispatched, so the guest never reached ACPI S5.
This was a guest lifecycle failure; QEMU still answered QMP with status
`running` after the guest had logged its own timeout.

The [SERVICE-MANAGER-03B.1](sunlight-service-manager-03b-1.md) recovery and
control failures both name PID 69, incarnation 137, VM generation 134, FD 3.
The control launches Melody Mina as PID 68 immediately before PID 69 creates
its worker endpoint. The matched audio-only reproduction identifies the same
relationship with application PID 48 and FD owner PID 49. The native WAV
decoder owns the descriptor until its worker drops the source, including
after EOF when replay and seek are still available. Storage had no block
request, mapping user, retained payload or flush in flight at either
historical shutdown entry. Its active leases were still legitimately held.
The two [STORAGE-DMA-01](sunlight-storage-dma-01.md)
[repairs and qualification](sunlight-storage-dma-01a.md) are unchanged.
[AUDIO-PERF-01](sunlight-audio-perf-01.md) covers audio wake and data flow,
not shutdown ownership transfer. [INST-1A](sunlight-inst-1a.md) verified
button delivery and session logout on its configuration; its logout marker
did not attest application teardown on a loaded desktop.

## Matched reproduction

Same preserved 03B.1 release ISO, Q35 BIOS, KVM 4 vCPU/2 GiB, VirtIO VGA,
legacy VirtIO network and two disposable VirtIO block images, and virtual
HDA with no audio sink. The historical complete runs also had Clock and
two local Terminal tabs. The independent H runs used one local Terminal and
kept authorized SSH open through shutdown; the historical runs had already
retired SSH. The pilot was present in both arms; the control did not inject
a timezone exit. The recovery driver needs a Terminal even in cases that
otherwise omit it.

| Case | Control | Five timezone recoveries |
| --- | --- | --- |
| A: boot to login, no desktop session | S5 | Not applicable |
| B: settled desktop | S5 | S5 |
| C: local Terminal | S5 | S5 |
| D: authorized SSH | S5 | S5 |
| E: Wise Owl with ready MemoryDB | S5 | S5 |
| F: Melody Mina streaming a WAV from the auxiliary mount | **Timeout** | **Timeout** |
| G: Files and Calendar | S5 | S5 |
| H: concurrent desktop workload | **Timeout** | **Timeout** |

Audio-only case F is the smallest workload demonstrated. The original
failures and the new pre-repair timeouts are preserved. A timeout follows
acknowledged button, closed recovery admission, Session Manager logout,
PowerCtl entry, and the VFS inventory containing one FD. The host observation
exceeded the guest's own refusal. No watchdog exit was counted as S5.

## Ownership and repair

```mermaid
flowchart LR
    Host[QMP / ACPI fixed button] --> Power[powerd]
    Guest[Terminal or Vortex request] --> Power
    Power --> Drain[Session Manager: exact desktop generation]
    Drain --> Display[Display: request application close and track owners]
    Display --> Clients[Terminal, Files, Wise Owl, Calendar, Melody Mina]
    Clients --> PTY[PTY broker and local shell]
    Clients --> Audio[audiod: playback STOP / flush]
    Clients --> DB[Wise Owl and MemoryDB]
    Clients --> VFS[VFS descriptor close / reap]
    DB --> VFS
    Power --> Logout[Session Manager: revoke and retire desktop]
    Logout --> VFS
    Logout --> Gate[PowerCtl settlement]
    Gate --> VFS
    VFS --> Lease[Sync, withdraw and confirm block lease release]
    Lease --> S5[Kernel pre-S5 inventory and ACPI S5]
    SSH[SSH worker and remote shell] --> PTY
    SSH --> TCP[Net server]
```

Powerd now drains the graphical clients before requesting the existing logout.
Display delivers each window's close event and keeps servicing IPC while the
client runs its normal cancel, confirm or close path. Display tracks the
original owners even after their last window detaches and rejects new
window owners during the drain. An existing owner can open a confirmation
dialog. The drain adds no force-kill fallback. The session retains its
providers during the drain and withdraws its authority only during logout.
Sessiond gets a lookup for the trusted Display and may call only the drain
operation at that receiver. Display authenticates Session Manager; Session
Manager checks the privileged caller and the exact desktop generation.

The Terminal and Vortex shutdown actions now queue the same coordination in
powerd as the ACPI button. Duplicate requests coalesce during a drain. The
timezone recovery latch stays closed even if poweroff is refused. The
coordinator uses an absolute five-second session budget and the existing
poll interval. A refusal remains visible in the serial log; powerd returns
to handling requests. Existing diagnostic callers of the low-level
PowerCtl settlement operation retain that interface and the same VFS guard.

The kernel publishes `SETTLE_SHUTDOWN` only after the other VFS publications
and global description references drain. VFS independently checks its
file and attachment owner state, runs the filesystem sync and lease release
sequence, and replies. The kernel then requires zero references, vacant
parents, no pending transport entries, mapping users, payload or flush,
and no unresolved attachment work. A nonzero settlement error refuses S5.
No storage timeout, flush rule, DMA fence or scheduler policy changed.
The observed dependency was a live client waiting for normal user input
without a close request. No provider had stopped and no circular IPC wait
was needed to reproduce it.

## Qualification and boundaries

- **PASS:** ten consecutive complete desktop cycles on KVM live at 4 vCPU /
  2 GiB, alternating initiators across the cohort (six host, four guest).
  The registered local apps reaped, both storage parents settled, and QEMU
  exited zero each time. The input WAV was still playing at the request.
- **PASS:** full workload host shutdown on KVM live and disposable installed
  disk at 1 and 4 vCPU / 2 GiB. TCG at 1 vCPU / 2 GiB passed the audio-only
  shutdown smoke on both media.
- **BLOCKED:** full workload at 512 MiB on both media and CPU counts. Melody
  Mina exhausted free frames while requesting its 4,096-page heap and
  panicked before a shutdown request was made. No full-load timing was
  collected for those cells. Audio-only shutdown passed at all four
  512 MiB KVM combinations.
- **PASS:** both hardware button and guest command closed recovery admission
  while the exact timezone restart was in backoff, with no subsequent
  recovery launch. Independent full-workload live and installed runs each
  completed five recoveries, shut down with WAV playback still active, and
  passed a cold reboot. The disposable `SUNSTATE` fixture preserved the
  exact KV records, two files and their directory entries, and the MemoryDB
  identity fingerprint and root/head/lineage bytes. Read-only FAT checks
  passed on each closed state volume after write and reopen. One earlier installed
  persistence attempt stopped at authorized SSH setup and is retained.
- **PARTIAL:** the graphical session and VFS settled; the active development
  SSH session is separate from the graphical generation. Successful loaded
  shutdown still has a TCP established sample and one remaining PTY after
  the local Terminal closes. The server's graceful remote retirement and
  final TCP wait cancellation were not established before S5. QEMU exit
  is not evidence of either. This is a distinct gap from the WAV blocker.
- **PARTIAL:** storage is accounted through S5. Each VirtIO parent retains its
  reserved 16 KiB queue and 4 KiB bounce/request page (40,960 bytes total).
  App window detach and local shell reaping are visible. The Display/TTY
  framebuffer, HDA service/controller, network listener, and resident
  providers remain resident. App playback termination does not prove HDA
  controller reset, policy-owned DMA reclaim, or device detach.
- **NOT_RUN:** physical shutdown, audible output, controller teardown and
  reclamation, all-service capability reconciliation, and a simultaneous
  census of every IPC queue, grant and device at each lifecycle boundary.

The audio-only paused guest census measured 41 to 44 process-table tasks,
39 to 41 broker endpoints, 76 to 78 broker capability entries, six to
eight SHM regions and zero to one VFS file references from the settled
desktop to active workload. The file-ref count was zero at kernel entry
and pre-S5. The audio worker and main process reaped before logout. These
are boundary samples, not global object leak or restart safety proofs.
PTY and TCP logs are owner samples; a last sample can precede the final
kernel inventory. The kernel storage snapshots and host census are separate
observations.

The ledger reports median, nearest-rank p95 and maximum per medium,
accelerator and initiator. Guest intervals use the guest monotonic clock
in milliseconds (10 ms resolution in the sampled release paths). Host
request-to-observed-exit includes QMP/input and observation overhead and is
measured entirely on the host. No subtraction crosses the host/guest clock
boundary. No measured stage includes artificial retries or forced exits.

The ten-run KVM live cohort measured the following milliseconds. Small
samples have nearest-rank p95 equal to the maximum.

| Interval | Host initiated median / p95 / max (n=6) | Guest initiated median / p95 / max (n=4) |
| --- | ---: | ---: |
| Guest acceptance to kernel entry | 570 / 690 / 690 | 720 / 1040 / 1040 |
| Session drain and logout | 570 / 690 / 690 | 540 / 570 / 570 |
| Display client shutdown | 440 / 550 / 550 | 405 / 450 / 450 |
| VFS dispatch to settlement reply | 15 / 40 / 40 | 5 / 20 / 20 |
| Settlement reply to S5 | 0 / 20 / 20 | 5 / 30 / 30 |
| Host input to observed exit | 944 / 1069 / 1069 | 969 / 1320 / 1320 |

Display closure is a measured subset of the session interval. There is
no all-service shutdown interval because resident service owners were
not uniformly stopped.

## SERVICE-MANAGER-03C prerequisites

| Track | Decision and relevant dependency |
| --- | --- |
| A. Ordinary stateless supervision | **GO** for continued scoped stateless qualification. The prior WAV block was outside the restart machinery. Preserve the boot-scoped suppression latch and verify no restart after either initiator, including a refused poweroff. |
| B. Dependency-aware supervision | **GO** for the two development fixtures. Qualify real dependency edges with providers alive until each client receives completion/cancellation. Startup declarations alone do not describe shutdown. |
| C. Sunlightd recovery | **GO** for ownership-ledger and fencing design; **BLOCKED** for automatic replacement. A successor must recover boot shutdown intent even if the old manager or powerd failed mid-drain and must not reopen admission. |
| D. IPC activation | **GO** for isolated development; **BLOCKED** for wider admission. Fence queued activation and readiness requests with the shutdown/owner epoch; verify completion or explicit refusal before owner revoke, including an endpoint lost in flight. |
| E. Critical service recovery | **BLOCKED.** Requires owner-specific protocols for release, quiescence and handoff, and independent qualification for desktop/session/SSH, Display, audio, storage, and hardware. S5 with intentionally retained memory does not qualify restart or reclamation. |

Acquire a consistent kernel/init survivor and reap snapshot after exact manager
death; reconcile executable identity, unit generation, live PID/address-space
generation, endpoint owner, in-flight launch reservation and terminal receipt.
Restore absolute deadlines, attempt reservations, rolling budgets, explicit stops
and the shutdown latch. Account for each uncertain attempt once. Positively
cancel or drain obsolete IPC and revoke stale epoch authority before granting
the successor mutation rights. Atomically publish the successor endpoint and
new epoch only when exact reconciliation is complete; fail closed on ambiguity
or overflow. Retain the independent failure, shutdown and readiness gates from
[03B.1](sunlight-service-manager-03b-1.md). No additional restart policy was enabled.

## Reproduction

Preserved and new traces are referenced in the ledger. The runner
`tools/test_sunlight_shutdown_01.py` uses fresh file-backed fixtures, the
03B.1 recovery ELF and the same local WAV fixture. Build with the ordinary
Alpha release packaging and the existing SSH development and timezone pilot
switches. `--require-drain` checks application reap, ordered guest timing,
VFS settlement and S5/zero QEMU exit; `--recovery` runs five exact timezone
replacements; `--persistence-probe` runs the STORAGE-DMA-01A write/cold-reopen
fixture. Optional matched symbol/layout inputs enable the paused census.
Original failures remain in their original directories.
