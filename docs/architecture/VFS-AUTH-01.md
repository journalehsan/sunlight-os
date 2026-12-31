# VFS-AUTH-01 · Resource ownership and request identity

**Authorization admission BLOCKED.** The independent-process fixture covers
private numbers and shared file content. It cannot establish the complete
lifetime of a service stream across a credential boundary. MINIX v3 remains
experimental. Installer defaults, production code and ABI are unchanged.

[Results](VFS-AUTH-01-results.json) · [Checksums](vfs-auth-01-evidence/SHA256SUMS)
· [Prior inventories and launch](vfs-auth-01-evidence/provenance.txt)

## Authorities on the copied path

Reviewed clean e8249d15c, with no later commits. The [03B handoff](MINIX-03B.md)
and [B5 baseline](VFS-LIFECYCLE-01.md#independent-callers-b5) require separate
evidence for admitting a caller, retaining a reference, delivering the result
and releasing it. The diagram follows native Alpha with the installed MINIX
qualification switches. The hosted adapter, legacy paths and opt-in consent
fixture do not establish native behavior in other configurations.

```mermaid
flowchart TD
  A[UAC verifies local account] -->|request grant for IPC caller| B[Kernel capability broker]
  B -->|recipient bound grant| S[Authenticated session and spawn]
  S --> P[Scheduler process and image]
  P -->|syscall| F[Kernel task or shared FD table]
  P -->|live caller and credentials| K[Copied VFS registration and publications]
  F -->|description token and epoch| K
  V[Boot designated VFS image] -->|owned endpoint| B
  B -->|live endpoint owner| K
  K -->|retained scope or descriptor request| R[Ring 3 VFS runtime]
  R --> D[Directory policy and anchored lookup]
  R --> O[Token owner and open description]
  D --> M[Mount and backend]
  O --> M
  M -->|persistent IO| L[Kernel lease and controller]
  R -->|correlated receipt| K
  K -->|live take or detached settlement| P
```

[UAC](../../services/sunlight-uac/src/bin/uac_service.rs#L184-L218) verifies
account records and requests a grant for the badged requester.
[Issuance](../../kernel/src/capability/lifecycle.rs#L86-L117) requires the
trusted auth role and a live reply relation. The broker binds delivery and
[expiry](../../kernel/src/capability/lifecycle.rs#L232-L253).
[Spawn](../../kernel/src/arch/x86_64/syscall.rs#L2400-L2455) uses the validated
attachment's UID and GID. Session membership has its own generation and
lifecycle. A session ID grants no file handle. Native setuid/setgid accept
root or the current value [under scheduler control](../../kernel/src/arch/x86_64/syscall.rs#L7286-L7358).
This is a single UID and primary GID model for VFS. No supplementary groups
are captured. No general effective/saved-ID, ACL or cross-user delegation
semantics are assumed.

[Registration](../../kernel/src/ipc/vfs_registration.rs#L1179-L1255) joins
the [boot trust marker](../../kernel/src/main.rs) with the broker's endpoint
owner and live service image. The [name registration path](../../kernel/src/ipc/mod.rs#L1836)
binds endpoint, PID, foreground incarnation and address-space generation
to a registration epoch. A name or service PID alone is insufficient.
[Capture and revalidation](../../kernel/src/ipc/vfs_registration.rs#L991-L1049)
use the non-exiting task, nonzero caller tuple and live registration under
scheduler and broker serialization. The kernel selects [wire credentials](../../kernel/src/ipc/vfs_registration/file.rs#L810-L844)
per operation. Zero fields on descriptor-only operations convey no root
authority. The [runtime](../../services/vfs_server/src/runtime.rs#L944-L980)
decodes against independently authenticated registration. Path work also
uses a retained root and directory binding with a namespace generation
[installed by local policy](../../services/vfs_server/src/policy.rs).
Application bytes alone neither provision this binding nor establish UID.

## Authorization matrix

H identifies [hosted executions](vfs-auth-01-evidence/hosted.txt), M the
[first installed boot](vfs-auth-01-evidence/main.txt), U the
[cold user boot](vfs-auth-01-evidence/cold.txt). Outcomes below describe
the contract. The last column limits the evidence for each row.

| Operation | Identity and enforcing authority | Success and ownership | Refusal or cleanup | Coverage and limit |
|---|---|---|---|---|
| Process | Scheduler caller tuple at VFS capture | Associate exact image with work | Reject missing, exiting or changed identity | H production adapter and retirement, M child exits. No forced native PID reuse |
| User | Broker grant, scheduler UID/GID, Ring 3 credentials | Use captured principal for lookup | Refuse stale derivation, compensate pins | H changed credentials, U separate logins. Primary GID only |
| Descriptor | Kernel issuing table and per-entry access | Install or retain reference | Bad FD, no other table changed | H fd_table, M FD 199. Private child case |
| Open description | Service epoch, token, caller relation and access | Share cursor on dup, hold inode | Bad handle or denied access. Final owner releases | H open_files, M multi. Stream derivation limited below |
| Read | Anchored search and read at open, readable description thereafter | Return bytes and advance by returned count | Access refusal before open, failed read publishes no bytes | H anchored and permissions, M KEEP, U private refusal |
| Write/create | Namespace policy, existing write or writable searchable parent, writable description | Create under caller, write accepted prefix | Denied access leaves destination untouched. Storage errors have separate rules | H anchored, guarded FAT, M metadata and multi, U private refusal |
| Metadata | Resolved owner or root plus path and backend policy | chmod when representable | Access, operation denied, read-only or unsupported. Native chown unsupported | H mode tests, M chmod, U denial. No ownership-change credit |
| Directory | Retained anchors, search, listing read, parent write and search, sticky checks where applicable | Create or mutate authorized entry | No new entry on denied lookup | H anchored, U tmpfs and private mkdir. No general POSIX claim |
| Mount | Kernel UID 0 and StorageAdmin, source policy, service reservation and device lease | Publish exact prepared mount | Refuse or abort preparation, retain uncertain exclusion | H storage and attachment, M authorized, U denied. No new sharing |
| Unmount | Same administrative gate plus current service epoch and mount identity | Release after teardown and settlement | Busy, protected, stale or failed barrier retains protection | H exhaustion and teardown, M overlap, U live ID |
| VFS request | Kernel admission plus service registration and operation-specific scope | Retain work and references through terminal classification | Invalid scope cannot install a result | H transport, M ordinary traffic. No native cross-user pending join |
| Completion | Kernel exact publication and service image | Deliver once or consume detached receipt | Reject mismatches, retain obligations until settlement | H detached SYNC and CLOSE, historical native detached receipt only |
| Privileged work | Broker role or explicit operation-specific capability | Consume scoped grant or perform authorized control | Deny absent authority without implicit elevation | H StorageAdmin, U denied. No general consent qualification |

## Descriptor and request lifetime

* [Kernel FD table](../../kernel/src/process/fd_table.rs#L577-L636)
  entries refer to a counted service row containing a token and epoch.
  Dup shares status and the open description. Close-on-exec belongs to the
  descriptor. Dup2 replacement, exec and reaping each owe the displaced
  reference. A worker can use a shared table while [admission still names
  the issuer](../../kernel/src/ipc/vfs_registration.rs#L820-L865).
  Independently opened FDs have independent positions even on the same inode.
* [Spawn derivation](../../kernel/src/ipc/vfs_registration/spawn.rs#L170-L218)
  checks captured parent entries and the pending child. Native service
  streams are limited here to slots 0–2. [Control](../../services/vfs_server/src/runtime/control.rs#L402-L454)
  derives the child binding from retained authority and unwinds on refusal.
  [Ring 3](../../services/vfs_server/src/open.rs#L586-L669) checks capacity
  before publishing child aliases, deduplicates stream tokens and holds
  the shared description. This does not offer a general FD-passing API.
* [Token lookup](../../services/vfs_server/src/open.rs#L319-L355) requires the
  owner or recorded opener. CLOSE additionally accepts a unique related
  row under the [transfer relation](../../services/vfs_server/src/runtime.rs#L1479-L1484)
  for a continuing process incarnation or shared address space. Transfer
  rekeys ownership and clears the opener. Retiring an opener leaves a
  surviving owner's row intact. The access mode travels with the description.
  A subsequent chmod is not a general revocation protocol. Mapping and
  executable references have separate backing obligations.
* [Publication](../../kernel/src/ipc/vfs_registration/file.rs#L650-L850)
  holds issuer, registration, operation, fresh ID and relevant receipt or
  handle. [Transport](../../kernel/src/ipc/vfs_registration/transport.rs#L511-L542)
  checks the trusted image and broker endpoint for the requested epoch.
  [Reply matching](../../kernel/src/ipc/vfs_registration/file.rs#L1391-L1425)
  requires the same registration, caller, ID, operation, unreplied state
  and dispatch for single-delivery work. Check failure state as well as
  replied. A live result is taken by the matching continuation. A dispatched
  mutation can outlive its caller. [Retirement](../../kernel/src/ipc/vfs_registration/file.rs#L1841-L1935)
  keeps required detached work until receipt or exact withdrawal. No wake
  is owed for a detached result. Neither dispatch nor caller death locates
  a device command or proves rollback.
* [Final close](../../kernel/src/arch/x86_64/syscall.rs#L13981) consumes the
  local reference once. Reserved publication capacity survives ordinary
  queue pressure. Failed installation after successful OPEN reuses its slot
  for compensation. An unaccepted OPEN result stays with the service for
  cleanup. A delayed CLOSE can find the row already swept. Retry the
  receipt only. [01A](VFS-LIFECYCLE-01A.md) retains parent exclusion and
  [01B](VFS-LIFECYCLE-01B.md) makes persistent receipt failure terminal.
  The service consumes handle and inode pins. Kernel lease retirement and
  controller drain cannot clear recovery-required media. No restart or
  replay added.

## Filesystem and administrative policy

[Permission selection](../../sunlight-fs/src/permission.rs) uses owner,
otherwise primary group, otherwise other. UID 0 bypasses this mode helper.
[Anchored traversal](../../sunlight-fs/src/vfs/anchored.rs) separately
checks private UID, directory search, symlink boundaries, parent modification
and leaf access. [Directory authorization](../../services/vfs_server/src/directory.rs#L922-L977)
checks protected targets, private ownership and path policy including home
ownership. The storage-admin exception is limited to the specified paths.
Native [chown](../../kernel/src/arch/x86_64/syscall.rs#L13973) returns
unsupported on a valid path before the backend. A backend test changing
ownership cannot qualify that syscall.

| Backend | Representation and constraints | Evidence boundary |
|---|---|---|
| [MINIX v3](../../sunlight-fs/src/vfs/minix.rs#L181-L194) | Persistent inode UID/GID, mode, links and timestamps. Backend ownership conversion is bounded. Private open checks owner write bit separately. | [Directory tests](../../sunlight-fs/tests/minix_rw.rs#L1111) and [denied publication](../../sunlight-fs/tests/minix_rw.rs#L1550), native root and private-user tests. Private refusal does not isolate a group-bit decision. |
| [FAT32](../../sunlight-fs/src/vfs.rs#L572-L630) | Synthetic metadata varies by attachment, private UID, State path and read-only flags. [chmod](../../sunlight-fs/src/vfs.rs#L962-L977) can acknowledge an unchanged private or Applications mode. No general persistent POSIX chmod/chown. | Hosted FAT alias, fencing and guarded refusal tests, offline system FAT only. No guarded cross-volume publication. |
| [tmpfs](../../sunlight-fs/src/tmpfs.rs#L297-L326) | In-memory entry owner, group and mode, subject to the same lookup policy, quotas and runtime sealing. | Hosted quota and metadata tests, native ordinary temporary entries. No reboot persistence. |

[StorageCtl](../../kernel/src/arch/x86_64/syscall.rs#L7519-L7594) consults
[the explicit mask](../../ipc/src/storage.rs#L201-L203). Inventory, mount
inventory, access status and volume info have designated read-only routes.
Legacy enumeration is distinct. [Attachment inventory](../../services/vfs_server/src/directory/attachment/native.rs#L834-L874)
uses a [caller view](../../sunlight-fs/src/vfs/attachment.rs#L582-L650) that skips closed, out-of-root, permission-denied and unsearchable mounts. A visible record conveys no file or administrative right.
[Configured sources](../../kernel/src/persistent_boot_mount.rs#L364-L394)
bind the target, extent UUID and selected owner. [Publication](../../services/vfs_server/src/directory/attachment/native.rs#L1286-L1317)
requires a committed lease and reservation. This writable MINIX fixture
requires private UID 0 and excludes protected boot. Shared namespace
attachments remain subject to normal checks. No independent shared MINIX
mount policy was qualified.

The service ID carries a high marker, epoch and local ID. The underlying
nine-bit tag has eight slots with 64 incarnations each. Local IDs are
tag plus one. [Unmount](../../sunlight-fs/src/vfs.rs#L1773-L1811) checks
the current incarnation, protection, handle count and teardown barrier.
Failure can retain the mount or fence the volume. Exhaustion retires slots.
VFS-MOUNT-ID-01 owns redesign. [01 storage contract](STORAGE-CONTRACT-01.md)
and [error containment](STORAGE-ERROR-01A.md) still govern settlement.

Ordinary open and mutation do not prompt for elevation. The [single-operation
consent route](../../services/vfs_server/src/vfs_consent.rs#L67-L106)
is [opt-in](sunlight-uac-vfs-03.md), restricted to a fixture, peer, revision,
operation and deadline. It does not confer StorageAdmin. The [execution
grant](../../kernel/src/capability/vfs_grants.rs) is a separate scope.
The existing Shell cp/mv staging, finish, close, no-replace and refusal
rules remain in force. No production defect was confirmed and no correction
or authority expansion was made.

## Hosted qualification

The [baseline log](vfs-auth-01-evidence/hosted.txt) contains commands, test
names, fixture hashes and results for rustc nightly 8954863c8 on
x86_64-unknown-linux-gnu, offline. The sorted executed names including
multiplicity match [STORAGE-FAULT-LAB-01](STORAGE-FAULT-LAB-01.md).
The three initially ignored service fixtures ran explicitly. Linux
read-only interop and 659 hosted injection points completed.

| Configuration | Passed |
|---|---:|
| tools/minix/rw.sh debug FS, IPC, server, explicit server fixtures, MINIX, RW, heap | 164 + 209 + 116 + 3 + 4 + 24 + 1 |
| FD descriptions and VFS registration host | 25 + 167 |
| Block, Linux compatibility, FAT, VirtIO libraries | 78 + 34 + 31 + 38 |
| Release storage_trace with MINIX_RW=1 and trace off then on | 1 + 1 |
| Baseline Rust executions / distinct names | 896 / 895 |
| [Additional UAC and kernel capability](vfs-auth-01-evidence/authority.txt) | 30 + 130 |
| Total Rust executions / distinct names | 1056 / 1055 |
| [Python diagnostics](vfs-auth-01-evidence/diagnostics.txt) | 24 |

The first supplemental build stopped with status 143 before test execution.
The locked offline retry completed. Kernel capability tests used the host
model with one test thread and 125 unrelated tests filtered. Cases cover
auth grant issuance versus cleanup and exec, stale recipient images,
root-child policy, account membership and stale sessions. The registration
suite covers copied credential changes, stream and owner relations, queue
saturation, exact compensation, terminal receipt failure and detached SYNC.
It cannot determine native scheduling. No storage-error or cancellation
gate is advanced here.

## Installed candidate and observations

[Preflight](vfs-auth-01-evidence/before.txt) recorded 188 GiB free, QEMU
11.2.0, backing hashes and clean checks. The networkless TCG guest
e07d10e1-d1ba-404e-ae97-b53b31c14138 uses a private qcow2 delta in
.vfs-lifecycle-01.auth over the stopped contract and accounting layers.
The historical backing hashes matched again after shutdown. The guard and
test media are disposable copies. Generation 5, daily and VMware disks were
not booted or deployed to. Preserve both backing layers with the stopped
delta. Raw traces and extracted partitions are under target/auth01.

vm_install.deploy advanced the isolated branch from generation 3 to 4,
installation 1431a452-6a67-413b-bf3d-4af52f511d4c. Reused the recorded
**dirty** Alpha MINIX artifact based on 1f6bd528c. Subsequent tracked
changes outside docs were hosted tests and settlement tooling. Qualification
is by artifact hash. This was not a clean rebuild of e8249d15c.
[Installed and running version](vfs-auth-01-evidence/cold-version.json)
matches both boots' serial markers and stopped ESP readback. The first
launch had no live dev.sh lock sample. Its identity comes from QMP, the
installation marker and both serial hashes. Both registrations recorded
endpoint 1, PID 3, incarnation 50, image 25, epoch 1 within separate boots.

[QMP first](vfs-auth-01-evidence/live.json) and
[cold](vfs-auth-01-evidence/cold-live.json) show direct I/O with flushes
enabled on all three devices. IDE system writeback was off, legacy VirtIO
read-only guard and writable test writeback were on. Source 4 is the 16,384
sector extent at LBA 2048 on parent 3. Each boot began with 384 available
identities, mounted once at /mnt/minix-test with local ID 3, and ended
with 383 after detach. The mounted budget of 320 excludes the occupied slot.

| Fixture and expected behavior | Observed on generation 4 | Settlement and scope |
|---|---|---|
| [isolation](../../sunlight-utils/src/bin/storagectl/minix.rs#L1021-L1047) keeps the parent's alias private | M, 100 independent UID 0 children got BadFd closing 199. Parent sought and verified 18 bytes after each exit | Parent closes alias. Equal UID conveyed no descriptor |
| [metadata](../../sunlight-utils/src/bin/storagectl/minix.rs#L434-L481) allows owner creation and chmod | M, 1,000 mode changes matched symlink stat and open fstat. Short readlink passed | File and link removed, directory synchronized |
| [multi](../../sunlight-utils/src/bin/storagectl/minix.rs#L702-L769) retains valid references | M, 500 append records per process, 1,000 ordered records read through the duplicate after reading the header on the original | Peer exited with open FD. Parent read after unlink, closed and synchronized. Independent opens across processes |
| [overlap](../../sunlight-utils/src/bin/storagectl/minix.rs#L623-L691) protects an orphan | M, busy unmount returned -16 with one handle, one inode reference and one orphan. Child saw old bytes, parent saw replacement | Last reference retired, replacement removed, next check passed |
| [denied](../../sunlight-utils/src/bin/storagectl/minix.rs#L531-L565) rejects independent access | U, root logged out, UID/GID 1000 ran 4 × 32 rounds. Read, write-open, follow, lstat, readlink, chmod and mkdir each returned Access. Chown returned Unsupported | 896 access refusals. Four processes reaped. Copy-out and subsequent destination read failed. Root logged back in and verified KEEP and five names |
| Administrative denial precedes mount mutation | U, 128 mount and 128 unmount calls returned -1. The repeated unmount argument was source 4. A separate command with 9223372041149743107 also returned -1 | Live attachment survived. Authorized detach and empty inventory on both boots |
| Independent ordinary tmpfs work succeeds | U, mkdir/rmdir and touch, empty cat and rm succeeded | Temporary names removed. No serial receipt for the additional shell chmod input, excluded from credit |

The [cold request excerpts](vfs-auth-01-evidence/cold-requests.txt) contain
96 distinct denied OPENs per caller. For each boot-local epoch 1 request ID
and op 0, the ordered records were admit, begin, filesystem errno 13,
publish errno 13 and take. PID/incarnation pairs 49/98, 50/99, 51/100 and
52/101 correspond to exit image generations 114, 116, 118 and 120.
The admission lines carry PID and incarnation. Image generation comes from
the terminal records. These sequential calls cannot demonstrate simultaneous
ownership during another user's retirement. The bounded trace omits many
operation classes. [VFS-CANCEL-01](VFS-CANCEL-01.md) and
[01A](VFS-CANCEL-01A.md) retain their separate detached evidence.

### Settlement and independent checks

Both boots returned to 117 owner-table FDs, zero worker FDs, zero pending
calls at detach, five reply waits, zero service rows, references, stat/file
slots, detached publications and closes. The five waits were also present
before the workloads. [Transient references](vfs-auth-01-evidence/main-references.txt)
include two service rows and three references during multi. Both releases
had four global handles and zero test handles or inode references, no staged
bytes, orphans or fence, and 15 allocated inodes and 15 data zones.
The first mounted heap grew from 193,073 to 193,129 bytes after unlink.
The 56 bytes match the hosted retained empty orphan node. Unmount released
1,071 bytes on M and 1,015 on U, both reaching 192,058. [Late CLOSE
receipts](vfs-auth-01-evidence/cold-close.txt) include errno 9, consistent
with prior owner sweep. No unresolved release remained. Both pre-S5
records show no lease, pending block, mapping user, retained payload,
transport or flush obligation. Retained DMA was 20,480 bytes. Both boot
self-tests settled to zero with 26,112 bytes of reserved channel storage.
These are observations within the [accounting](VFS-ACCOUNTING-01.md)
and [closure](VFS-ACCOUNTING-01-addendum.md) scope.

The copy-specific CLI diagnostic rejected U because it requires a guest
cat of proof. That command was absent. [Resource summary](vfs-auth-01-evidence/cold-resources.json)
uses the existing resources function with copied=True for the 15-inode
layout only. No CLI copy pass claimed. M uses direct census comparison
because it includes a busy attempt and the additional orphan allocation.

[Baseline](vfs-auth-01-evidence/baseline.txt), [first shutdown](vfs-auth-01-evidence/main-offline.txt)
and [cold shutdown](vfs-auth-01-evidence/cold-offline.txt) include independent
read-only Linux contract verification. Both shutdowns reached ACPI S5.
qemu-img check, GPT validation, fsck.fat -n, manifest and five ESP hashes,
fsck.minix -f without repair, allocation and independent copy checks passed.
KEEP is 18 bytes, UID/GID 0/0, mode 100644. Linux also verified the 0640
fixture and UTF-8 names. [Before](vfs-auth-01-evidence/before-user.json)
and [after](vfs-auth-01-evidence/after-user.json) test counters stayed at
one 512-byte write and one flush. The whole raw test disk hash and extracted
partition matched across the cold boot. Authorized work on M had changed
the initial image. No crash, power-loss or durability credit.

## Mandatory gate decisions

| Gate | Decision | Scope |
|---|---|---|
| Authorization architecture | PASS | Source map and operation matrix for the installed path |
| Authoritative credential sources | PASS | Broker, scheduler, primary GID and registration traced |
| Process identity contract | PASS | Hosted replacement and native independent child lifetimes within scope |
| Descriptor ownership | PASS | Private FD 199 and surviving parent reference |
| Supported descriptor sharing | PARTIAL | Dup and independent opens passed. Native service-stream inheritance across session or credential transition unobserved |
| Independent-user authorization | PASS | 128 private rounds and ordinary tmpfs use in separate TTY sessions |
| Filesystem permissions | PASS | Supported subset only. FAT policy hosted, no native chown credit |
| Mount authorization | PASS | Admin gate, busy rejection, live-ID denial and orderly detach |
| IPC request ownership | PARTIAL | 384 exact denied OPEN sequences. No native overlap of independent credential contexts with pending ownership and settlement |
| Service identity contract | PASS | Authenticated boot registrations plus hosted exact epoch and withdrawal tests. No restart claim |
| Privileged operation policy | PASS | Explicit UID and mask preserved. Optional consent outside this build |
| Resource settlement | PASS | Both observed detaches, lease drains and S5 settlements |
| Final-close regression | PASS | Hosted compensation, bounded receipt and exclusion tests plus native cleanup |
| Focused native endurance | NOT_RUN | Conditional on complete focused qualification |
| Independent offline integrity | PASS | Both stopped checks and cold persistent state |

**Authorization and request identity remain BLOCKED.** The missing
capability is an approved native observation of a supported service-backed
standard stream from parent capture through child use and retirement,
including the applicable credential transition or explicit policy exclusion.
Also require two independent credential contexts with overlapping pending
work, joined to full caller images, registration, operation, completion
recipient and drain. Existing sequential denials and the same-UID multi
fixture do not supply those observations. No new handoff, supplementary
group feature, cancellation cut or privileged control is proposed.
After focused closure, run ten minutes of combined authorization and
settlement work on the final candidate and repeat stopped and cold checks.

Final-close remains **CLOSED**, resource accounting **CLOSED 15/15**,
storage contract **PASS 14/14** and VirtIO implementation audit **PASS**
in their original scopes. [Storage-error](STORAGE-ERROR-01.md) remains
**BLOCKED 10/14** and native cancellation **BLOCKED** independently.
**MINIX-04 remains BLOCKED** pending those campaigns, authorization,
MINIX-ADMISSION-01 including integrated 30 minutes and separate crash
qualification.
