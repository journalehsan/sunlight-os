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
