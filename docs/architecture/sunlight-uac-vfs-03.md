# SUNLIGHT-UAC-VFS-03 — Single-operation filesystem consent

This development candidate follows [UAC-VFS-01](sunlight-uac-vfs-01.md) and
[UAC-VFS-02](sunlight-uac-vfs-02.md), including the graphical request proposal.
RunAs command authorization still issues an Account launch ticket and launches
an approved native command as an ordinary account. Filesystem consent is a
separate route. It does not spawn a child, swap credentials, mint an application
bearer token, or give the application a privileged file descriptor.

## Activation and scope

Build with `SUNLIGHT_VFS_CONSENT_QUALIFICATION=1 ./tools/build.sh --release <output>`.
This includes the earlier RunAs qualification feature and independently gates
the new kernel, UAC, frontend and VFS entry points. Default Alpha and compatibility
builds do not opt in. This feature does not add an SSH listener or remote authority.

The installed `/bin/runas` image is the only eligible fixture application.
Its new explicit `--vfs-work` mode requests create, replace contents, or mkdir
at one of 26 single-letter leaves below `/run/uac-vfs-03`. Files contain at
most eight arbitrary bytes and use mode `0600`; directories use mode `0700`.
The mount is root-owned volatile tmpfs with independent byte and inode limits.
It is installed before publishing VFS namespace leases, and is unavailable if
installation or mount validation fails. Ordinary mutation is denied even for
the local administrator. There is no persistent or mounted-device write,
generic private-path override, deletion, ownership change, executable mutation,
or Account mutation route. The staged file is internal to VFS and never assigned
to the requester. Existing protected state and credential routes are unchanged.

## Authority and lifecycle

1. UAC matches the kernel IPC reply target to the synchronous requester. The
   kernel verifies the embedded executable, process incarnation and address
   space generation, local TTY-backed Account membership, UID and GID, and live
   Session Manager, TTY and UAC participants. The request supplies an action,
   leaf and bytes only. Remote Account registrations do not qualify.
2. VFS verifies the dedicated mount, parent and leaf state. The snapshot is
   scoped to the VFS incarnation and a nonwrapping per-leaf revision. Only
   this route can mutate those leaves. The revision advances after a successful
   publication; a subsequent replacement invalidates previous approvals even
   when the name and type match. The original VFS endpoint is retained in
   UAC's request record so a replacement service cannot inherit that record.
3. UAC creates a `Pending` record and promptly replies. There are eight fixed
   slots, at most one live request per application process, and a 60-second
   pending deadline. The request identifier is UAC process incarnation plus
   sequence. It is public correlation data used with peer verification.
4. A reviewer must be the verified frontend in a live primary console admin
   session with its three console descriptors. The console review is a decision
   inside that authenticated login. The existing RunAs password and launch
   flow is unchanged. The UAC record binds the decision to the same reviewer
   identity that obtained `REVIEW`. Approval sets a maximum 15-second deadline,
   also bounded by the original pending deadline.
5. The original requester sends a fresh `COMMIT` referring to the ID. UAC
   checks its live identity and session revision, then removes the approved
   entry before sending the operation to the original VFS endpoint. VFS
   authenticates the actual IPC chain (VFS ← UAC ← requester), checks the
   destination stamp and deadline under its VFS lock and rechecks the live
   chain at mutation admission. File changes publish through the existing
   prepared tmpfs rename, with the live check in the commit callback. Mkdir
   checks immediately before the bounded tmpfs mutation. Retirement or timeout
   after admission may race completion; an admitted mutation is not undone.
   If the reply is lost, the requester must inspect the destination. The old
   request cannot be retried, even if publication failed.

| Transition | Effect and cleanup |
| --- | --- |
| `Pending` → `Approved` | Preserve immutable operation and destination; start the shorter deadline |
| `Pending` → `Cancelled` / `SaveOrdinary` | No authority; discard on requester status observation, exit or expiry |
| Requester cancellation | Drop the entry immediately; a later commit is stale |
| Expiry, process exit/exec, Account withdrawal or suspension | Reap on the next request or idle sweep; resume cannot revive a prior session revision |
| `Approved` → commit attempt | Remove first; at most one VFS call even on stale destination, timeout or lost reply |
| UAC retirement | Drops the queue and invalidates the issuing Account authority |
| VFS retirement | Old endpoint closes; a fresh VFS incarnation cannot accept the old stamp |

VFS holds no lock while waiting for consent. UAC replies before the operator
interacts with the frontend; deadline reaping uses a timed receive. Only bounded
snapshot and apply calls briefly involve both services. A failed stage is
closed and unlinked under the namespace lock. If cleanup itself fails, the
exclusive staging name prevents another operation from treating it as fresh.

## Trusted graphical contract and UAC-GUI-01 prerequisites

The typed wire protocol is in `ipc/src/vfs_consent.rs`. `REVIEW` returns a
structured action and required permission, leaf, UID and remaining deadline
for the request ID. `DETAILS` resolves the live login name for that UID/GID.
The application name, executable and publisher state are fixed metadata for
the verified fixture image. No publisher is asserted without a verification
source. `DECIDE` supports **Cancel**, **Save to an ordinary user location**,
and **Authorize once**. Save returns control to the requester; it chooses and
writes to the ordinary location using its normal permissions. There is no
notification or dialog from an arbitrary background VFS denial.

Before enabling a graphical reviewer, qualify a provenance-bound System UI
peer, trusted display and input ownership, foreground session routing and
anti-spoof presentation. Bind review and decision to that UI instance and
clear state on lock, logout, session switch, UI and service restart. For
general apps, require verified executable metadata and publisher provenance,
and a VFS object or parent/leaf reference with namespace and mount incarnation
for every supported backend. Qualify stale targets, cross-session denial,
resource limits and cancellation with actual Terminal and graphical evidence.
Remembered authorization and remote review remain out of scope.

The [qualification ledger](sunlight-uac-vfs-03-results.json) separates hosted
checks, native observations and outstanding scenarios. In particular, consent
ticket expiry or replay does not establish the same result for a RunAs launch
ticket. See the [sanitized evidence](sunlight-uac-vfs-03-evidence.md).
