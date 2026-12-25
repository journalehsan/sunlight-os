# Installed shutdown refusal — 2026-12-25

**FAIL: settlement. BLOCKED: deployment.** Left the guest running. No
third shutdown request. The two refusals below predate this investigation.

## Identity and recovery

The installed and running records from dev.sh version agree on generation
19, 0.3.11111-alpha.3, build
`8174204a66eb2b06cb7b7b669f405fb356b6a5d2ecacfe12471a2d5d7fd7fd42`.
Disk boot reported installation `38c48f7a-43bb-4dc0-ab08-68c4d3eb546f`.
The staged build is
`dc9917736548a73d9aa426c61303adbfae5ae9b383cfe5446ea4426ceb3ced0b`.

previous.json records generation 18 (a1945ea03933), same installation
and home. QMP query-block confirms dev-home-previous on the OS disk.
This checks snapshot presence, not a restore. tools/vm_install.py
record_tag/deploy replaces this slot and previous.json with generation
19 on the next changed deployment. The separate pre-home slot is not 18.

## Evidence from vm/dev/serial.log

- Lines 485–508: parent 1, source 1, lease 1 committed; parent 2,
  source 3, lease 2 committed for UID 1000 at /home/user, mount 4
  (fstab runtime 3), PARTUUID 27071291-96d8-418a-91c4-805a150bbcb9.
- Lines 13517–13570: ACPI at 1216850 ms, application owners empty,
  session settled at 1216980. Zero service descriptions and refs.
  Both parents active with zero pending blocks and mapping users,
  no transport or flush pending. Storage dispatch at 1216980:

      [VFS-SHUTDOWN] synchronized lease=1
      [VFS-N1O] settled lease=1 pending=0 mapping_users=0 queue=0x1168000 bounce=0x116c000 retained_bytes=20480
      [VFS-N1O] released lease=1
      [VFS-SHUTDOWN] released lease=1
      [VFS-SHUTDOWN] settlement refused errno=16
      [SHUTDOWN] storage_reply at_ms=1216990 errno=16

- Lines 13774–13779: login-screen Shutdown entered the kernel directly
  at 1312630 ms. Same dispatch and errno 16 within that tick. No
  per-mount log on retry. Neither attempt reached pre-S5 confirmation.
  The preceding boot's serial.log.old shows both leases synchronized
  and released before S5.
- Post-refusal: QMP running, zero failed read/write/flush operations
  reported for os, state and home. Scheduled timed syncs continued.
  A normal SSH PTY connection failed before shell launch (35989–35992):
  account file unavailable, account lookup denied, key verified, no
  binding. No live guest mount or process listing was obtainable via SSH.
  This is distinct from the earlier authenticated clock review failure.

## Producer and stopping condition

Both paths enter kernel/src/arch/x86_64/syscall.rs:17322 and request
SettleShutdown. The kernel returns the service errno. In
services/vfs_server/src/directory/attachment/native.rs:901 the first
attempt necessarily passed retained insertion and file/backing checks:
it processed lease 1. The loop retains the first withdrawal error.
Lease 2 is the remaining non-USB attachment; neither synchronization
success nor failure was logged for it. The shutdown branch at line 694
prepares withdrawal before synchronization; storage_errno at line 1084
maps FsError::Busy to 16.

In sunlight-fs/src/vfs/attachment.rs:356 an active attachment becomes
Closing before the open_handles check at line 368. Nonzero handles
return Busy at 369. The other Busy at 375 requires a state other than
Closing (already settling); no prior pending withdrawal is evident.
Thus a held mount handle is the supported explanation for the first
refusal, inferred from control flow, not a measured count. The retry
logs only the aggregate errno and cannot independently identify the guard.

The file gate in services/vfs_server/src/runtime.rs:57 does not count
directory pairs. Mounted root/cwd pins also own handles until Drop
(directory.rs:782). No logged owner, path or handle count distinguishes
a legitimate pin from missed retirement. There is no evidence of a FAT
writeback error or clock causation. The partial transition is observable:
lease 1 was released before all mounts could settle, and account access
is now unavailable. No identified client has a supported quiesce action.

Do not retry on elapsed time. Further attribution needs a live owner
inventory or VFS diagnostics at withdrawal (mount state, handle count,
and retained directory/caller identities). A changed VFS or shutdown
coordinator requires a stopped guest to deploy; it cannot repair this
running instance through the installed update path. Require clean
settlement and confirmed stop before deployment. Keep the generation
18 [desktop baseline](clock-operations.md) separate from pending tests.

## Offline VFS review

The original locations checked out: SETTLE_SHUTDOWN at native.rs:901,
open count at attachment.rs:368 (now 395). Kernel PowerCtl requests the
file operation at syscall.rs:17330. The service dispatch at main.rs:839
checks outstanding insertions and Runtime files/backing before iterating
in mount ID order. Previously each Active → Closing transition advanced
the topology and denied fresh resolution **before** checking handles.
Settling moves the backend out. The normal path syncs, obtains a release
pin (0x106), removes the mount and releases the lease (0x107). The loop
keeps the first error and continues. Busy left the second mount Closing;
there was no undo for the first.

The existing hosted two-parent fixture, using the extracted iteration
and hosted lease withdrawals, reproduced Busy with the first authority
vacant, the second active and neither mounted file accessible. A held
cwd was sufficient in the fixture. This does not identify a guest owner.

**Invariant:** A refusal during shutdown preflight does not change either
attachment's admission state, topology revision, backend or lease.
The serialized dispatcher refuses retained insertions, open descriptions
or retained backing, a latched DMA obligation, and an invalid epoch
before quiescing. Under the shared mounted VFS mutex it then checks
every device attachment for open handles or an in-flight withdrawal,
checks revision capacity, and reserves every withdrawal transaction.
Only after all checks and reservations succeed does it close admission
to all active attachments with one topology change. Previously closed
attachments stay closed. A failed reservation therefore cannot leave
the first mount closed or released. The serialized dispatcher owns
attachment publication; stale reservations fail revision validation.
The lock is released before device I/O.

Once withdrawal starts, the admission guarantee does not imply storage
rollback. On a sync failure the service requests lease cleanup (0x108)
and retains the undetached backend in Closing. The existing loop can
process other attachments. A provider revoke or unclean retirement can
change external state before local detach; a release-pin error can
involve transport loss. The service keeps those failures closed. After
local detach it cannot restore the backend on lease release or provider
completion failure. An unclean release with pending controller DMA
still blocks S5. None of these outcomes establishes clean settlement.

Reference inventory:

- Plain and anchored opens, directory descriptors, ordinary and exclusive
  creates, and guarded transfer creation reach the same closed-mount
  check through `open` or the create resolver. The resolver rejects a
  selected closed device rather than falling back to its underlying mount.
  Regular files and directory descriptors share the open table; close,
  file-owner retirement or registration cleanup drops descriptions.
  File::drop closes the VFS handle. Caller policy retirement is distinct.
  Legacy main.rs open/close_handle also uses Vfs directly; its path
  bookkeeping is not a second pin.
- Direct root/cwd pinning, anchored cwd changes and root narrowing take
  the same VFS mutex and resolve and open the directory on that mount.
  DirectoryPair owns root and cwd handles. Policy bindings, retained
  namespace leases and temporary caller views can keep them alive.
  Replacement or caller retirement drops bindings, not outstanding
  leases; release and final Drop close both handles. These are outside
  shutdown_files_settled. A pin counts only on its own mount.
- Duplicating or sharing an open description does not open another VFS
  handle; a description capable of being shared still holds the original
  handle. Retained backing is separately gated. Sealed range holds are
  the only handle producer that starts from an existing handle rather
  than a path, and only tmpfs supports them. Device release pins and
  controller DMA are separate obligations.

SSH UAC lookup reads /etc/passwd first through account_service::read
(open/read), then shadow, then /state/SSHAUTH.BIN. The first file is
seeded on the service root (boot_root.rs), not the state FAT. The later
authorization read needs state, but the recorded failure precedes it.
No causal link from lease 1 to that first error is established.

**Hosted PASS:** 117 service tests (`vfs-c2e-candidate`) and 25 filesystem
storage tests on `x86_64-unknown-linux-gnu`. The two-attachment service
fixture exercises an open file and an anchored cwd pin independently.
Both refusals preserve both active leases, the topology revision and
fresh reads from both mounts. Releasing the reference permits retry.
At the first withdrawal callback the fixture checks that direct opens,
direct and anchored directory pins, and creation are denied. A separate
filesystem regression injects failure on reservation of the second
transaction and verifies that both mounts still open and read normally
before a successful retry. Existing tests cover sync failure, unclean
withdrawal and retention of the DMA obligation separately from admission.

**Native-target compilation PASS:** `sunlight-vfs-server` release builds
compiled and linked for `x86_64-unknown-none` with the service linker
flags, both with default features and with
`vfs-c2i1-candidate,boot-resources` (including shutdown dispatch).

**Native deployment BLOCKED** for two independent reasons:

1. No supported safe path has been identified to stop or recover the
   running generation 19 guest. DEVVM-01 requires a stopped guest for
   installed recovery, and the recorded refusals and SSH failure do
   not supply a way to settle the guest.
2. No supported path has been identified to retain generation 18 as a
   bootable rollback across a changed deployment. The installer would
   replace its paired snapshot and manifest with generation 19. The
   existing snapshot was observed; bootability was not tested.

This review performed no guest operations. Native rejection and
settlement behavior, guest recovery, and the identity of the original
handle owner remain unverified. The VFS source and tests are separate
from the queued clock changes.
