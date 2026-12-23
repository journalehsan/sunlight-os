# SUNLIGHT-UAC-VFS-01 — RunAs and Ring 3 VFS

## Before the change

Baseline: `98a5db948`, December 23, 2026. The [shell home qualification](sunlight-shell-home-01.md)
recorded successful mkdir and chdir in an ordinary SSH user's home, failed
rmdir, and an explicit recursive rm refusal. The source explains the failure:
the applet sent file unlink after stat; the retained namespace and tmpfs both
reject a directory on that route. Parent traversal and authorization preceded
the type rejection. The applet discarded the returned error. A pinned CWD,
missing ownership, or a failed storage write was not needed to trigger it.

The second ordinary SSH account also reproduced a separate seed issue:
`cd /home/user` succeeded while mkdir in that home was denied. The bundled
home template had mode 0755, and startup correctly preserved it instead of
applying the 0700 used for new homes. The shipped entry now starts private,
matching the new-home default. Account startup still preserves existing
entries and does not change deployed directory modes.

The [older UAC audit](../security/UAC_CAPABILITY_AND_ELEVATION_AUDIT.md)
described two unrelated operations. Its finding still holds: generic RunAs
verified the caller's password, then sent an unrelated OP_RUNAS request with
caller and target UIDs supplied in the message. The broker updated a mock
cache, and a path rule assessed executability for UID 0. Ordinary spawn
inherited the original credentials. Neither the mock response nor the
path rule was a grant to change identity.

Account management uses a separate typed path, including RunAs group mode.
Its older [architecture note](../security/ACCOUNT_MANAGEMENT.md) describes
kernel VFS ownership that no longer applies to ordinary runtime I/O.

## Identity and authorization today

1. UAC reads native passwd and protected shadow through VFS and verifies login.
   The kernel delivers a bound login proof. The console/desktop login uses
   sessiond and Account; the development SSH worker first verifies the SSH
   peer and obtains UAC admission against the protected SSH authorization slot
   and live native account. Session Manager binds the initial shell to the
   corresponding Account session and PTY. The SSH root account is excluded.
2. The kernel owns process UID, GID, process incarnation and address-space
   generation. An initial authenticated spawn consumes the session grant and
   permits the fixed shell route. Ordinary spawn retains the parent's process
   credentials; shell environment and PTY identity do not select credentials.
   The local desktop's active session is distinct from an SSH Account session.
3. The retained file channel in
   [the kernel](../../kernel/src/ipc/vfs_registration/file.rs) copies the
   credentials from the live task into the authenticated request. It binds
   the caller and registration to the namespace receipt and directory
   generation. File operations on an open description use the bound owner
   and descriptor rights. Applications cannot submit an alternate UID in a
   libc path request.
4. [Ring 3 VFS](../../services/vfs_server/src/directory.rs) validates the
   retained root and cwd, searches parents, checks the required mode bits,
   and applies the namespace policy to the resolved paths. The mounted
   backend then enforces object type, write and lease constraints, and returns
   completion. StorageAdmin is checked independently by the kernel.
   Neither UID 0 nor a UAC executable path check substitutes for that right.

The revised generic `runas <command>` returns unavailable without accepting
a password or spawning a child. UAC denies the old mock opcode; its advisory
checks retain no elevation semantics. Release packaging now explicitly builds
and embeds RunAs; the first revised ISO had carried a stale executable.
There was no elevated command identity
or token lifetime to requalify. Successful command elevation is **BLOCKED**
on an approved operation or spawn contract, including which credentials,
FDs, capabilities, environment, executable identity and session bindings
survive the boundary.

RunAs group mode still uses
[UAC's typed Account handler](../../services/sunlight-uac/src/bin/account_service/mod.rs).
It resolves the actual synchronous requester and active desktop account,
requires the existing admin UID, checks the specified group/member and
revision, and authenticates that account's password. The kernel broker
checks operation, scope, process incarnation and session generation,
limits lifetime, and consumes the grant once. This is authorization for a
specific mutation, with execution still in UAC. Its existing
`require_verified_mutation_publication` guard returns
`SessionAuthorityUnavailable` before publication. Do not equate a grant
issued by the handler with a successful group mutation. Expiry, cancellation,
process retirement and replay still need live evidence on this image.

The separate [UAC VFS grant](../../kernel/src/capability/vfs_grants.rs)
requires a delivered root password proof and issues recipient-bound,
one-use execute authorization on an exact path or one of the fixed base
prefixes. Its expiry inherits the proof deadline; consume checks the
recipient and exact scope. That grant authorizes a VFS execute operation.
It does not change process credentials or allow writes.

## Directory removal and completion

`rmdir` now calls a dedicated native operation on the same authenticated
mutation channel as mkdir. Ring 3 checks parent search and write permissions,
namespace delete policy, directory type, sticky parent ownership, mount
boundaries, and backend support under the namespace lock. Tmpfs removes only
empty, mutable, unpinned directories; pinned directories return busy. File
unlink still refuses directories. Recursive deletion remains unsupported.
FAT directory removal through this operation is unsupported; the code does
not repurpose the lower level FAT unlink behavior.

The path distinguishes missing, invalid, wrong type, denied, read-only,
nonempty, busy and unsupported. An unavailable VFS route or storage I/O
failure can still surface as generic failure; this does not establish a
distinct native device-unavailable error for all operations. The copy applet
now handles short writes and checks destination completion before success. The
completion call allows tmpfs and still requires a flush on persistent FAT.
The existing stable-media sync operation continues to reject volatile
backends. Native
close queues service teardown, so the explicit sync is the write completion
boundary here. Move's existing copy fallback propagates sync failure and
reports failed source removal; a failed move can leave a destination copy.
This does not make copy or cross-filesystem move transactional.

## Filesystem policy matrix

This table is the source audit. Explicit results in the accompanying JSON
identify which cells were exercised. For copy, apply read policy to the source
and create/write policy to the destination. Same-backend move uses rename;
the CLI also has a regular-file copy and delete fallback.

| Location | Read | Create / write / append | Rename / file delete | Mkdir / rmdir | Copy / move |
| --- | --- | --- | --- | --- | --- |
| Own home | Search and file mode | Allowed within owned home subject to modes | Parent permissions and namespace policy | Allowed for ordinary tmpfs folders; rmdir additionally requires empty and unpinned | Uses source and destination permissions |
| Other user's private home | Denied by parent search | Denied | Denied | Denied | Denied across the private boundary |
| `/tmp` | File mode | Shared parent; file write mode | Parent permissions; existing file operations are a separate sticky-policy review | Dynamic directory removal checks sticky parent ownership | Uses the corresponding file and parent policy |
| `/root` | Search denied to ordinary UID | Denied to ordinary UID | Denied to ordinary UID | Denied to ordinary UID | Ordinary requests cannot cross the private boundary |
| Root and system directories | Public entries by mode | Protected by parent mode or path policy | Protected by parent mode or path policy | Protected; root itself cannot be removed | Reads may be copied out to an authorized destination |
| `/state` | Backend policy and protected path routing | Service-only except explicitly scoped own numeric UID subtree | Same scope; backend operation coverage varies | Same scope; new rmdir unsupported on FAT | Source and destination both checked |
| Mounted ordinary storage | Subject to mounted metadata and policy | No blanket write; admitted rights and backend writability both matter | Same; cross-backend rename is unsupported | Mount point protected; FAT rmdir unsupported | Public readable files may be copied out |
| Private user-data mount | Assigned UID and effective modes | Assigned UID and writable lease | Same mount policy, subject to backend semantics | Same mount policy; FAT rmdir unsupported | Both sides independently authorized |

FAT ownership and modes are projections, not stored POSIX metadata; ordinary
mounts do not infer ownership from a device label or a writable block lease.
Trusted boot and state retain service-specific admission. A removable-media
policy should name owner, rights, mount incarnation, lifetime and revocation;
it should define how attribute projection and read-only media interact.
Unmount, media change or lease withdrawal must retire the scope and stale
descriptions. Do not reuse a grant for a replacement volume at the same path.

## Trusted graphical authorization

Use an asynchronous UAC request with a verified executable identity, current
process incarnation, account and session generation. The trusted surface
should show the exact operation, verified target and mount incarnation,
required right, expiry and an unprivileged alternative destination when
available. UAC should own cancellation and record the approved scope without
recording secrets. VFS must return the denial promptly and never wait for the
dialog. After approval, the requester submits a fresh scoped operation.
VFS must revalidate caller, session, target identity and policy under its
operation boundary, then consume the authorization once. A path change,
destination replacement, remount, logout, timeout or cancellation invalidates
approval. The application cannot collect the broker password, declare the
dialog authentic, or mint its result. No graphical elevation was added.

## Qualification — December 23, 2026

The milestone is **PARTIAL**. The [results ledger](sunlight-uac-vfs-01-results.json)
records image digests, the exact coverage boundary and preserved attempts.
Evidence lives under `target/uac-vfs-01/`.

| Gate | Result | Evidence |
| --- | --- | --- |
| Baseline directory failure | PASS | Reproduced from the published SHELL-HOME-01 ISO in a fresh SSH PTY, before entering the directory |
| Baseline fixture replay | PASS | The unmodified feature-enabled fixture again expected ENOENT for `/etc/gitconfig` and received success; that assertion is unchanged |
| Hosted | PARTIAL | FS 150, IPC 195, UAC 19 and VFS 113 passed; VFS also retains the one historical fixture failure; both ownership checks report zero findings |
| Live ISO, KVM and TCG | PASS | 32 checks each, including SSH reconnect and prior session retirement, home and tmp operations, mounted FAT read and write refusal, and RunAs refusal |
| Installed disk, KVM and TCG | PASS | Both booted with no ISO and reported the expected installation UUID; each passed eight native console checks as the disposable seeded admin |
| Installed SSH | BLOCKED | Guest VirtIO-Net initialization failed with this disk topology; the SSH worker could not bind |
| Independent ordinary accounts | PASS | UID 1001 entered its own home and removed an empty directory but could no longer traverse or read UID 1000's seeded home |
| Concurrent desktop and SSH | PASS | Native Terminal ran in UID 1001's graphical login while SSH stayed in UID 1000's session. Each denied a read of a file created by the other; SSH read the Terminal's independent `/tmp` control |
| Positive command elevation and Account publication | BLOCKED | No command credential transition exists; Account publication remains explicitly disabled |
| Live grant expiry, revocation, invalid state and nested interactive PTYs | NOT_RUN | Session reconnect and process retirement evidence do not establish grant retirement or nested PTY behavior |

The installed tests verify disk boot, not persistence of the account seed or
shell home. The alternate two-account resource modules and all test storage
were disposable. The graphical run with the first custom hash exceeded UAC's
heap; the passing fixture uses the shipped parameter policy. Validation of
parameters in future imported shadow records is a separate hardening item.
Device removal and an injected persistent destination flush failure were not
qualified in native guests. No real user data or developer VM was modified.
