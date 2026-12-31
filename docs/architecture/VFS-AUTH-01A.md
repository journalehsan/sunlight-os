# VFS-AUTH-01A · Credential transitions and concurrent ownership

**Authorization and request identity remain BLOCKED.** The installed local
seat permits sequential logins and same-account child processes. Neither
establishes overlapping work by two independently authorized users. No
production defect was confirmed. MINIX remains experimental. Installer
defaults, kernel, IPC, service policy and Shell publication rules are unchanged.

[Results](VFS-AUTH-01A-results.json) · [Evidence inventory](vfs-auth-01a-evidence/SHA256SUMS)
· [Historical matrix](VFS-AUTH-01.md#mandatory-gate-decisions)

## Evidence required for closure

Reviewed 61e79cc25 and 5099e71cc. The latter was clean HEAD with no
subsequent changes when work started. Rechecked the [original inventory](vfs-auth-01a-evidence/prior.txt).
The following limits apply to the installed Alpha path.

| Prerequisite | Earlier observation | Required observation and facility |
|---|---|---|
| Inheritance and credential change | FD 199 was private and dup shared a cursor. Login changed the session | Follow explicit service-backed slots from capture to child use, correct rights, close or exit and last release across an applicable supported change. Match both process images and session lifetime. A separate login alone cannot do this |
| Concurrent ownership | 384 sequential denied opens and two writers of one UID | In one registration show overlapping pending intervals for two different trusted user contexts. Join each operation to its issuer image, permission decision, filesystem result, publication, recipient and release. Require ordinary reads, writes, metadata and permitted sharing with correct outcomes |
| Copy | Offline copy and census passed, guest cat absent | Repeat Shell cp then mv, compare both guest payloads and successful exits, run unmodified copy settlement validator, verify length, digest, distinct inode and metadata offline and after cold boot |
| Build | Imported 1f6bd528c artifact marked dirty | Build from clean committed sources into fresh staging, validate identity and both hashes against installed ESP and running boot markers on each boot |
| Endurance | Deferred | Only after focused closure, run at least 600 continuous seconds on one matching candidate with both identities, streams, metadata, descriptors and concurrent operations. Require consistent results, bounded diagnostics, stable heap and explained reference, request, mount and controller settlement, then stopped and cold checks |

## Stream and identity contract

[Native spawn](../../kernel/src/arch/x86_64/syscall.rs#L5828-L5908)
inherits scheduler UID and primary GID. It captures selected parent entries
for child slots 0, 1 and 2. Other private numbers do not follow the child.
[Shell redirection](../../sunshell/src/main.rs#L1672-L1766) opens the selected
files, passes explicit descriptors and closes its temporary copies after
spawn. Console defaults and pipes alone establish no service-file inheritance.

[Staging and publication](../../kernel/src/ipc/vfs_registration/ordinary.rs#L66-L86)
require the live epoch, a pending child, unchanged parent entries, derived
tokens where present and matching live membership. A session allocation
does not own an open description. [Kernel child entries](../../kernel/src/process/fd_table.rs#L1228-L1248)
reuse the child service row for equal token and epoch.
[Derivation](../../kernel/src/ipc/vfs_registration/spawn.rs#L170-L219)
ties the retained source to the authenticated spawn. [Control](../../services/vfs_server/src/runtime/control.rs#L402-L454)
unwinds refused retention. [Service aliases](../../services/vfs_server/src/open.rs#L591-L636)
consume one row per distinct token after capacity checks and share the
description, access and offset. A parent close leaves a surviving child
reference usable. Last close or owner retirement must release the pin.

[Actual UID or GID changes](../../kernel/src/arch/x86_64/syscall.rs#L7286-L7358)
withdraw the process VFS root profile under the scheduler lock. Only root
can change to another value. Scope withdrawal affects subsequent path
authority. Existing description rights and file-owner retirement have separate
lifetimes. [Session launch](../../kernel/src/ipc/vfs_registration/ordinary.rs#L215-L225)
validates an attachment on a different launch path from explicit native
stream selection. The optional runas profile is disabled. No approved
installed fixture was found that keeps a service stream live through an
in-process credential change. The [protected boot stdio fixture](../../sunlight-utils/src/protected_boot_io.rs#L106-L154)
uses a separate test build and a publication refusal checkpoint, and does
not supply this transition. No policy exclusion is inferred.

## What the observer can establish

The [retained seat check](../../sunlight-tty/src/login.rs#L172-L197)
requires the same account. [TTY tabs](../../services/tty_server/src/main.rs#L3196-L3224)
come from the authenticated shell. A networkless guest has no independent
remote login. The writable MINIX fixture is private to UID 0. Shared file
work between processes of that UID cannot demonstrate cross-user ownership.
No change to the seat, scheduling, credentials or mount policy is justified.

[VFS-CANCEL-01](VFS-CANCEL-01.md) established detached SYNC settlement.
[STORAGE-CONTRACT-01](STORAGE-CONTRACT-01.md) joins bounded storage
observations under a single synchronous owner. The [128 device completion
prefix](../../ipc/src/vfs_rpc/storage_trace.rs) is distinct from the
[request filter](../../kernel/src/ipc/vfs_registration/file.rs#L1983-L1986).
The latter selects IDs through 1024 for OPEN, READ, WRITE, PREPARE_STORAGE,
SYNC and DIR_SYNC. Admission records epoch, ID, operation, PID and
incarnation. Image generation can sometimes be joined at exit. Begin,
filesystem result where emitted, publish and take use the request key.
Take does not independently identify a recipient image. Neither a session
login nor zero aggregate counters bind a principal and a release to every
request. Metadata and CLOSE lack this complete sequence. More logging
alone cannot supply a missing concurrent workload. No new observer or
authority was added.

## Hosted conformance

[Execution log](vfs-auth-01a-evidence/hosted.txt) and
[diagnostics](vfs-auth-01a-evidence/diagnostics.txt) record offline
x86_64-unknown-linux-gnu tests on nightly 8954863c8. Baseline 9dd106fb5
matched both historical logs combined by sorted executed test names with
multiplicity. Three ignored MINIX tests ran explicitly. The FD host crate
refreshed its local package versions during testing. The generated lockfile
change was restored before the serialized candidate build.

| Configuration | Passed |
|---|---:|
| FS, IPC, server, explicit service fixtures, MINIX, RW, heap | 164 + 209 + 116 + 3 + 4 + 24 + 1 |
| FD and registration host | 25 + 167 |
| Block, compatibility, FAT, VirtIO | 78 + 34 + 31 + 38 |
| Release storage_trace off and on with MINIX_RW | 1 + 1 |
| UAC and kernel capability filter, latter single threaded | 30 + 130 |
| Baseline executions / distinct names | 1,056 / 1,055 |
| Supplemental service test / combined executions / distinct names | 1 / 1,057 / 1,056 |
| Python diagnostics | 24 |

The [added hosted regression](../../services/vfs_server/src/runtime/tests/open_files.rs#L736)
uses a two-row service table, one token in both output slots and one
child identity. It checks cursor continuity, preserved write-only access,
parent profile withdrawal, parent close, child retirement and return to
the initial backend handle count. It exercises the alias table directly.
It cannot establish native launch or an actual credential change.
Focused baseline tests include changed-credential compensation, PID reuse,
final close under queue pressure, failed allocation and copyout, reserved
cleanup credit, missing receipts, terminal withdrawal and filesystem fencing.

## Candidate and environment

[Build record](vfs-auth-01a-evidence/build.txt) · [Manifest](vfs-auth-01a-evidence/final-build.json)
· [Deployment](vfs-auth-01a-evidence/deploy.txt) · [Launch](vfs-auth-01a-evidence/launch.txt)

The existing import path in tools/minix/stage.py always sets dirty. Its
new --clean-build mode checks HEAD and git status before and after the
offline Alpha artifacts-only build in a fresh temporary output directory.
It uses the ordinary Cargo caches. Imported artifacts retain the dirty flag.
Run the [recorded commands](vfs-auth-01a-evidence/commands.txt) as separate
build, deployment and stopped inspection steps in the selected isolated
environment. Serialize builds that share embedded outputs.

Two preliminary 9dd106fb5 builds produced different ELF hashes with the
same resources. The first overlapped the FD lockfile refresh. The second
overlapped the hosted kernel build. On that [generation 4 boot](vfs-auth-01a-evidence/failed-boot.txt)
the first OPEN was admitted without a traced begin. Required fstab startup
failed. ACPI and login shutdown input did not complete. QMP quit stopped
that failed attempt before any qualification mount. [Stopped inspection](vfs-auth-01a-evidence/failed.txt)
verified the unchanged test partition. No orderly shutdown credit. The
cause is unresolved. The retry changed build concurrency, test revision
and the final fstab newline. No causal attribution or bit-for-bit
reproducibility claim follows.

Only the serialized clean a4d40cf8a build, ID
`080d627363ab97fd7fb42615493ccf09375c98bb9866bda4706aeebf91b040a8`,
counts below. Virtual machine cff245a0-4acd-4c51-b2e6-a2964a4dfcfa
uses installation 1431a452-6a67-413b-bf3d-4af52f511d4c, generation 5
of the separate .vfs-lifecycle-01.autha delta. This is separate from
STORAGE-ERROR-01 generation 5. The [stopped backing layers](vfs-auth-01a-evidence/before.txt)
are the storage-contract and accounting images. The standard vm_install.deploy
path checked the ESP and installed only on the delta after backing validation.
No daily, VMware, historical authorization or fault campaign disk was deployed
or booted. [Initial inspection](vfs-auth-01a-evidence/pre.txt) checked
the GPTs, system FAT, five payloads and 14-inode MINIX fixture on the
disposable accounting media copy. The test GPT extent starts at sector
2048 and contains 16,384 sectors on parent 3, source 4.

[Copy](vfs-auth-01a-evidence/copy-version.json),
[regression](vfs-auth-01a-evidence/reg-version.json) and
[cold](vfs-auth-01a-evidence/cold-version.json) dev.sh version samples
were taken with the running lock held. Expected, installed and running
identities matched. Running hashes come from the serial boot markers,
without independent live memory measurement. QMP confirmed the UUID and
three drives, direct I/O and flushes enabled. After initialization writeback
was off for IDE system and on for legacy VirtIO read-only guard and
writable test. BIOS Q35 TCG, two CPUs, 4096 MiB, no NIC or SSH.
Each boot authenticated endpoint 1, PID 3, incarnation 50, image 25,
epoch 1. Never join request numbers across boots.

## Copy closure and stream observation

[Copy boot](vfs-auth-01a-evidence/copy.txt) · [Request records](vfs-auth-01a-evidence/copy-requests.txt)
· [Guest payload hashes](vfs-auth-01a-evidence/payload.txt) · [Settlement](vfs-auth-01a-evidence/copy-resources.json)

**Copy PASS on this candidate.** The owner checked keep.txt, read it with
cat, copied to receipt and moved receipt to proof on the same MINIX
mount. Both commands exited zero. Guest cat of proof exited zero with
the same literal bytes as the source, including the final LF. On the host
the [bounded comparison](vfs-auth-01a-evidence/analysis.txt) required
the exact guest lines before decoding the escaped LF. Both 18-byte payloads
hashed to `3f60d63706fce5f82c424f9f8b173cd31c8cd2b8a6c8d65e105e2b024cabcc80`.
This is a digest of guest output. The guest did not compute SHA-256.
The original VFS-AUTH-01 exclusion stands.

Root shell 42/91 opened redirected input and output (108–109). Child
49/98, image 114, issued READ, WRITE and READ (112–114) with successful
publication and take. It exited zero and cat of /tmp/stdout reproduced
the source. Child 51/100, image 118, got ENOENT on the deliberately
absent input (121), wrote its error through redirected stderr (122–124)
and exited 1 as expected. Reading /tmp/stderr returned the expected error.
Both tmpfs files were removed. The [cold login](vfs-auth-01a-evidence/cold.txt)
ran a second successful stdin/stdout redirection as UID 1000. Child
48/97, image 112, completed [116–118](vfs-auth-01a-evidence/cold-requests.txt).
The output matched alpha01a plus LF. Both files were removed.

These are functional same-principal stream observations. The serial path
does not log the complete token derivation. Both earlier shells exited
and were reaped before their replacements. No live stream was observed
crossing a credential change. Session logout cannot substitute for that test.

## Ownership and permission observations

[Regression boot](vfs-auth-01a-evidence/reg.txt) · [Requests](vfs-auth-01a-evidence/reg-requests.txt)
· [Overlap counts](vfs-auth-01a-evidence/reg-overlap.txt)

On the next cold start, proof still read correctly. The existing multi
fixture used independent append descriptions for parent 45/94/image 106
and child 46/95/image 108. Both were root. Admissions 102 and 103 preceded
either completion. Each filesystem result was four bytes, errno zero.
Publication and take matched both keys, with separate terminal records.
Of 468 and 460 traced WRITE admissions respectively, 16 and 10 had
explicit successful filesystem results. The remaining 902 had successful
publication and take without that result. There were 918 admissions
while the peer had an admitted request awaiting take. The count includes
the initial marker in the traced workload. It measures pending calls,
not simultaneous execution in the filesystem. The child exited with an
open FD. The parent verified 1,000 ordered records through a duplicate
after unlink. The trace limit precludes a full per-record join.

[Isolation](../../sunlight-utils/src/bin/storagectl/minix.rs#L1021-L1045)
completed 100 children with private FD 199 rejection and parent readback
after each exit. Metadata completed 1,000 owner-authorized mode changes and 1,000
symlink stat checks. No independent-user concurrent metadata or shared
MINIX authorization credit.

On the final cold boot the root and regular synthetic accounts ran
sequentially. Four [denial fixtures](../../sunlight-utils/src/bin/storagectl/minix.rs#L531-L565)
passed 128 rounds covering seven Access results per round, unsupported
chown and rejected administrative calls. [384 denied OPENs](vfs-auth-01a-evidence/cold-denials.txt)
matched admit, begin, filesystem errno 13, publish errno 13 and take,
96 per PID 52–55, incarnations 101–104, images 120–126 stepping by two.
The repeated unmount argument was source 4. Historical live-ID coverage
is preserved. Test disk counters [before](vfs-auth-01a-evidence/before-user.json)
and [after](vfs-auth-01a-evidence/after-user.json) remained 512 written
bytes and one flush. Root returned and verified KEEP before detach.

## Settlement and integrity

All three final boots started with two protected mounts and 384 available
installations across six free slots of 64 incarnations each. One mount
used local ID 3 per boot. Available capacity during occupancy was 320
and after detach 383. No identity was reclaimed by unmount.

| Boot | Mounted bytes before release | Released heap level | Verification |
|---|---:|---:|---|
| Copy | 193,073 | 192,058 | --copy-resources PASS |
| Regression | 193,129 | 192,058 | Direct census PASS within this workload |
| Cold | 193,073 | 192,058 | [--copy-resources PASS](vfs-auth-01a-evidence/cold-resources.json) |

The copy validator rejected the regression boot's 1,071-byte release.
It requires 1,015 bytes. The 56-byte difference after unlink matches the
hosted empty orphan node and prior multi measurement. No CLI pass for
that boot. During multi, two service rows, three references and one
file slot were observed. Each detach returned to 117 owner FDs, no worker
FDs, five background reply waits, zero pending IPC calls, service rows,
references, stat/file slots, detached work or closes. Four global handles
remained. No test handles, inode references, orphans, staged bytes or
fence remained. Each final boot reported settled lifecycle self-tests,
26,112 reserved channel bytes, zero pre-S5 descriptions and references,
no active lease, block, transport, mapping, retained data, flush or
unresolved obligation and 20,480 retained DMA bytes. Late CLOSE errno 9
receipts occurred after owner retirement with no outstanding release.
These are boundary measurements. They cannot explain individual releases
for the unobserved cross-user scenario.

[Copy inspection](vfs-auth-01a-evidence/copy-offline.txt),
[regression inspection](vfs-auth-01a-evidence/reg-offline.txt) and
[cold inspection](vfs-auth-01a-evidence/cold-offline.txt) followed ACPI S5.
Each passed qcow2 check, GPT validation, fsck.fat -n, manifest and five
ESP digests, non-repairing fsck.minix -f and read-only Linux contract
verification. KEEP and proof were distinct regular inodes 2 and 15,
UID/GID 0/0, mode 0644, identical expected bytes and length. Proof had
one link and receipt was absent. Allocation was 15 inodes and 15 data
zones. The final cold boot repeated both guest reads. Its raw test disk
and partition hashes matched the stopped regression state. Earlier
authorized mutations changed the disk as expected. [Local inventory](vfs-auth-01a-evidence/local.txt)
covers target/auth01a logs, partitions and unchanged backing hashes.
Preserve the stopped delta with its backing chain and disposable media.
No repair, crash consistency or physical power-loss credit.

## Admission matrix

| Gate | Decision | Scope |
|---|---|---|
| Architecture and credential authorities | PASS | Historical contract preserved |
| Process identity and private descriptors | PASS | Hosted identity and native child lifetimes |
| Supported descriptor sharing and service streams | PARTIAL | Dup, same-user redirected streams and hosted alias retirement |
| Applicable live credential transition | BLOCKED | No approved native stream spanning an identity change |
| Independent-user authorization | PASS | Sequential logins and per-user work |
| Filesystem permissions and mount authorization | PASS | Prior subset, owner operations and denials |
| IPC ownership and completion | PARTIAL | Same-user overlap and sequential denied joins |
| Overlapping independent users | BLOCKED | Missing two authoritative contexts with concurrent pending work |
| Per-request completion and resource settlement across users | BLOCKED | Missing recipient and final release joins |
| Service identity and privileged policy | PASS | Scope preserved, no optional consent claim |
| Observed resource settlement and final-close regression | PASS | Three clean detach and shutdown boundaries |
| Copy-specific guest readback | PASS | Separate closure above |
| Final candidate provenance | PASS | Clean source and matching hashes on three boots |
| Ten-minute endurance | NOT_RUN | Mandatory focused native gates remain blocked |
| Independent offline integrity | PASS | Final candidate and cold persistence |

**Final-close CLOSED**, **resource accounting CLOSED 15/15**,
**storage contract PASS 14/14** and **VirtIO implementation audit PASS**
remain scoped to their original evidence. **Storage-error BLOCKED 10/14**
and **native cancellation BLOCKED** remain independent. **Authorization
and request identity BLOCKED** pending the live transition, independent
overlap and individual completion and settlement joins, then endurance
and repeated stopped and cold checks on the qualifying candidate.
**VFS-MOUNT-ID-01 can proceed independently** while preserving current
limits for this baseline. **MINIX-04 BLOCKED** also requires the other
open campaigns, MINIX-ADMISSION-01 including integrated 30 minutes and
separate crash qualification.
