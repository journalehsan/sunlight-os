# SUNLIGHT-UAC-VFS-02 — Native RunAs

This follows the [UAC-VFS-01 audit](sunlight-uac-vfs-01.md), its
[results ledger](sunlight-uac-vfs-01-results.json), and
[SHELL-HOME-01](sunlight-shell-home-01.md). See the
[qualification ledger](sunlight-uac-vfs-02-results.json) for executed checks.

The candidate accepts `runas --user LOGIN /bin/COMMAND [absolute operands]`
on the primary native console. An existing administrator reauthenticates
and launches an embedded applet as an existing ordinary account. Admitted
applets are `id`, `cat`, `cp`, `mkdir`, and `rmdir`. Root targets,
arbitrary ELF files, shells, scripts, and ordinary-user elevation remain
closed. The old generic command and mock opcode refuse. The candidate uses
the explicit `SUNLIGHT_RUNAS_QUALIFICATION=1` build option. Ordinary Alpha
and compatibility builds keep command RunAs unavailable. Group mode
retains the existing Account mutation publication guard.

| Decision | Authoritative owner |
| --- | --- |
| Requester and image | Scheduler and synchronous IPC authenticate PID, process incarnation, VM generation and pending call. The loader records the actual immutable frontend image at successful native image commit. A copied executable has no such provenance. |
| Session | Session Manager owns login and teardown. The kernel Account registry checks actual active membership, credential match, the original trusted TTY registration, and live Session Manager and UAC identities. The primary console is the only admitted terminal. |
| Administrative approval and target | Ring 3 UAC verifies the live administrator password against shadow and resolves a unique named ordinary UID and primary GID from Account records. A payload cannot assign credentials. |
| Scope | The existing Account broker binds the delivered ticket to requester account, process and VM, issuer, session generation, target credentials and the exact embedded applet. The kernel checks argv[0] and the number and form of operands. VFS checks the operands. The grant authorizes an applet launch, not a destination or file operation. |
| Child | The kernel assigns UID/GID before ELF setup. The private child has a fresh environment and descriptor table, console stdio, no inherited tokens or service lookup rights, and no privileged service roles. Existing retained namespace publication fences execution. Parent and session attribution are retained. |
| Files | The existing file and metadata IPC channels stamp the child's live UID/GID and incarnation. Ring 3 VFS authorizes namespace search, modes, path policy, leases and file descriptions. Namespace retention shares root/cwd objects without sharing the parent's credentials or open descriptions. |

The frontend sends the secret only to the authenticated UAC endpoint for
the session. It refuses redirected descriptors and does not echo or accept a
password argument. The qualification profile restricts primary console ring
producers and drainers to the trusted TTY service and restricts attachment
through numbered aliases. TTY authenticates keyboard messages. Password
buffers are cleared after IPC. The publication record contains process and
session coordinates, the command, and the resulting credentials.

Admission conveys no ticket. UAC verifies each request; there is no password
cache. A cancelled, timed out or failed reply cannot deliver a usable grant.
The broker clears pending or delivered recipient grants on process exit or
successful exec. Session suspension, revocation, expiry, or service
retirement removes session grants. A replacement UAC or Session Manager has
a different identity.

Spawn removes a delivered ticket before construction, so replay or retry
after a failed build cannot start a second child. At publication, it checks
the existing 500-tick grant deadline and the session launch revision again.
Suspension followed by reactivation cannot restore the staged authority.
After publication the child has the target's ordinary credentials for its
lifetime. Revocation of authorization does not rewrite those credentials or
undo completed I/O. Session teardown can terminate processes via the existing
lifecycle; service restart alone is not a promise to kill every already
running child. Neither parent nor siblings change credentials.

No VFS root override is added. Protected boot, state, shadow and the SSH host
identity retain their current policy. Mounted FAT applies its usual lease
and mode rules. Graphical Terminal, nested PTYs and SSH cannot obtain a
command grant through this candidate.

## Graphical request proposal

Give UAC a pending request with kernel-verified application identity, process
incarnation, account, session generation, operation enum, required right,
destination and deadline. VFS supplies the verified destination as an object
reference, or as parent object and leaf for create, with namespace generation
and mount incarnation. The trusted surface presents those values and offers
cancel and deny. App labels and typed target text are descriptive only.
Credentials never pass through the requesting app.

VFS returns the original denial promptly. After approval, the requester can
retry the exact operation. VFS revalidates the requester, session, target,
operation, mount and policy at the point of use, then consumes the approval
once. A replaced destination, remount, logout, cancellation or expiry
requires new consent. This gives the operation the required right without
elevating the whole process. This milestone adds no graphical surface.

The historical hosted `/etc/gitconfig` assertion and installed VirtIO
network initialization failure are tracked separately. Disk boot does not
establish persistence of the account seed or home directories.
