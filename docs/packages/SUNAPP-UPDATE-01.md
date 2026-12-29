# SUNAPP-UPDATE-01

**PARTIAL.** See [machine-readable results](SUNAPP-UPDATE-01-results.json).
The starting revision was 74fa268a8. The disposable VM was stopped on generation
104. The default installation is protected generation 60. The two share a VM
UUID, so qualification selects the directory explicitly.

## Interface

```sh
sunpkg sync
sunpkg outdated --user
sunpkg outdated --system
sunpkg update org.sunlight.helios.git --user
sunpkg rollback org.sunlight.helios.git --user
sunpkg update org.sunlight.helios.git --system
sunpkg rollback org.sunlight.helios.git --system
```

Discovery and update use the last accepted index. Sync before use. The
signature, configured pin, sequence policy, trusted UTC, expiry, HTTPS
origin, size, SHA-256, ustar paths and executable metadata use the repository
client. Update requires a unique installed ID in the selected scope and
a signed baseline for its exact version on one channel. Legacy local
installations have no signed channel receipt. An absent baseline, ambiguity
or mismatch blocks selection. The supported target is format 1 Helios
x86_64 HLNX01. Other runtimes need their own signed compatibility policy.
SemVer precedence orders upstream releases and prereleases. A plain release
precedes its positive decimal +sunlight.N revisions. Unknown build metadata,
leading zeroes, overflow and conflicting latest entries require inspection.

The package ID and visible directory stay fixed. Catalog snapshots re-read
the manifest, executable and relative icon. The CLI checks the published
version, path and full inventory. Launchers retain their existing scope
policy. The system copy wins across scopes. The privileged scanner cannot
traverse private Home and the Helios alias resolver only admits system
bundles. Use the full path for user Git. There is no new pin registry,
graphical refresh protocol or hardcoded application registration.

## Authority and persistence

A user mutation runs under the authenticated account. A contender directory
in the account Home identifies the process and generation. The ordinary
PID liveness probe conservatively treats a reused live PID as busy.
The installer validates the session and scoped runtime key. SM serializes
protected operations. The existing installer to UAC to SM call chain uses
distinct update and rollback broker operations. UAC checks the administrator
password and consumes a one-use grant. The SM binding covers the caller,
incarnation, session, epoch, operation, transaction, expiry, desired tree
SHA-256 and a SHA-256 commitment to the installed ID, path and old tree.
SM checks the UAC peer, seed inventory, replay floor, runtime key and
version direction. A rollback selects a locally recorded predecessor.
No repository access or trusted network clock is needed for rollback.
The configured signing pin is per account. SM authorizes the exact tree
through UAC and does not independently maintain an official registry key.

1. Download and extract in exclusive private volatile scratch. Validate the
   release before staging on the target volume. System publication uses
   the existing temporary handoff pattern with the caller PID.
2. Hash a sorted, bounded preorder inventory with types, relative paths
   and file bytes. Write an exclusive .copy- journal before copying to
   the sibling .version- slot. File sync requires writable descriptions.
   Sync directories from children to parent. Rehash and compare against
   the selected release tree. Reuse an existing slot only after verification.
3. Before update, seal the mapping from new digest to old digest in an
   exclusive .undo- record. Both this and the .switch- intent contain the
   path hash, old and new SHA-256 values and a checksum, 128 bytes total.
   Sync the record and parent. Check running state immediately before the
   first rename. Preserve the active tree in its own digest slot, sync the
   parent, then rename the incoming tree to the original path without
   replacement. Sync before and after removing the intent. Rollback uses
   the same publication sequence with a verified older slot.
4. SM scans at startup and protected activation. Private recovery runs
   under the account on scoped installer activation, including list --user.
   A complete original name wins before preservation. In the gap, verify
   the saved original and publish verified incoming bytes or restore the
   original. A completed switch requires an intact saved tree. FAT writes
   the destination link before removing the source. Two names can share
   one chain. Leave either such pair and the intent intact for inspection.
   Never unlink an apparent duplicate on the strength of matching hashes.

No data-directory migration runs. Bundles are executable distributions.
Keep repositories, documents, preferences, credentials and other writable
state outside them. A retained tree preserves its original contents, but
bundle-local changes do not transfer to a different release. Applications
may migrate external data when launched. Restoring an executable cannot
reverse a data migration and an older build may reject the newer format.
Changed trees fail closed when they disagree with a rollback receipt.
Older slots are retained without automatic pruning. Reserve space for
additional releases. A short staged file, torn record or foreign entry
can require inspection. A same-UID writer racing pathname operations and
a launch between the runtime sample and rename remain open limitations.

## Qualification method

```sh
export SUNLIGHT_VM_DIR=/tmp/sunlight-install-recovery-vm-20261228
./tools/vm/dev.sh version
./tools/vm/dev.sh update --headless
./tools/vm/dev.sh verify
./tools/vm/dev.sh ssh
```

The evidence directory is update-01 under that VM. The first artifact is
the immutable SUNAPP-REPO-02 reference. The second uses its complete source
archives and included build recipe with GIT_VERSION=2.56.1.sunlight-repo2
and JOBS=8, the updated manifest and matching source instructions.
The isolated registry serves both ustar archives on loopback with a fresh
Ed25519 key. The guest uses a temporary TLS root only for 10.0.2.2 port
18443. This fixture is outside the production source. No public artifacts
were changed. The original signed index and repository configuration were
saved before offline provisioning on the stopped guest.

Hosted tests use the locked x86_64-unknown-linux-gnu target. Run the
sunapp_remove filter with sunlight-libc, --features file-ops and --lib.
Use the sunapp_install filter for sunlight-ipc and the sunpkg filter
for sunlight-utils. The hosted_registry_release test takes
SUNPKG_QUALIFICATION_INDEX, SUNPKG_QUALIFICATION_PUBLIC_KEY,
SUNPKG_QUALIFICATION_VERSION and SUNPKG_QUALIFICATION_ARTIFACT.
Hosted sync failures simulate return errors and restart of the recovery
routine. They do not model torn sectors, firmware caches or actual loss of power.

[SUNAPP-REMOVE-01](SUNAPP-REMOVE-01.md) and its [results](SUNAPP-REMOVE-01-results.json)
remain the baseline. Its partial gates include prepared-only and dual-name
FAT cuts, partial unlink, volatile secondary Home, durable reciprocal
isolation, forged native IPC, launch exclusion and full per-cycle accounting.
Prior removal cycles do not count as update cycles.

## Native investigation

### Generation 105

The isolated two-release index was initially provisioned offline. A native
TLS 1.3 sync then retrieved and verified sequence 1. Both scoped outdated
queries offered revision 2. System update transaction 83400 and rollback
239970 completed. The CLI reported 40,630 and 29,370 ms respectively,
including the password interval, SM work and reconciliation. The original
system executable returned git version 2.56.1.sunlight-repo1. Shell Git,
sun-exec and sun-open reported 2.56.1.sunlight-repo2 after update. The
shell returned repo1 after rollback. Git hash-object on the installed
executable matched the corresponding reference blob for repo2 then repo1.
The initial shell had no sha256sum command. The personal repository
Documents/recovery96 retained HEAD 04aa6a54f1e67954ab7b7933ff3dd859f8275520.

A second interactive SSH session could not install user Git while the
system update held the account guard. After completion a local install
from the preserved Downloads source succeeded. User update and rollback
reported 47,170 and 31,010 ms. The explicit Home executable returned the
corresponding version and read Preserved from Documents/remove101. An
incorrect password for system rollback reached UAC and exited 1. Empty
input returned 130. The first cycle collector rejected an unhandled
terminal control sequence before its first mutation. After correcting the
matcher, four full user cycles passed. The next download deliberately
ended after 4,096 bytes. PID 117 exited 1 with a signed-size mismatch.
A clean shutdown followed a successful dev.sh verify. Offline mtype and
cmp matched all 14 files in each of four trees across both volumes,
including retained revision 2. Three storage parents reached Vacant.

The measured cycles returned to 40 tasks, 114 descriptors, two pending
calls, two deferred targets and zero receipts and grants. Kernel heap
grew from 5,235,896 bytes after the first update to 5,416,120 after the
fourth. The first and fourth rollback commands took 36,446 and 72,659 ms.
The receive path issued one SHM token per 4 KiB page on both the fetch
and TLS sides. Each token contributes eight bytes to the broker's
non-reassignment history, bounded at 65,536 tokens per boot. The observed
growth in 2,048-byte chunks is consistent with that code path. This is
an inference from global counters, not a token census. The fix reuses
one receive page per synchronous connection on each side. The peer
releases each mapping before replying. Close and uncertain completion
release the page. Grant history and limits are unchanged.

### Generation 106

**Boot failed.** The installed and running hashes matched. VFS reported
Filesystem(NameTooLong) during required Applications attachment. Service
admission stopped before SSH, desktop or powerd. ACPI timed out. The
operator verified the disposable PID, working directory, generation and
failed admission before QMP stop and quit. No disk replacement or
reinstallation was performed.

The attachment probe had passed every FAT root name through the legacy
64-byte listing ABI. The .version- and .undo- entries exceed that length.
The corrected host and native probes walk full names and still validate
UTF-8 and embedded NUL. The legacy ABI still rejects overlong names.
The regression exercises both contracts on one root.

### Generation 107

The same disks booted with full-name validation. Every measured boot used
dev.sh verify. The temporary CA and checkpoint patch were confined to
disposable builds. The checkpoints paused UID 1000 only when the matching
/tmp/cut-* marker existed. The test registry and these pauses are absent
from the normal build.

Run tools/vm/sunapp_cycles.py with an explicit disposable VM directory,
generation, the extracted first and second Git bundle paths and --cycles 20.
It uses a real interactive SSH PTY. At entry and after each transition it
checks the executable version, Git blob identity of that executable, and
git -C Documents/remove101 config user.name. The same settled state is the
next operation's starting state. Update downloads and checks the signed
tar even when an existing on-volume slot can be reused. Rollback rehashes
the retained tree. The result file distinguishes executable blob IDs from
SHA-256 of archive and executable. There is no tar download on rollback.

18 full pairs completed in session 2. At the nineteenth rollback the
30-minute lease in services/sunlight-sessiond/src/ssh_shell.rs expired.
The shell and PID 196 exited 129. The SSH collector timed out waiting for
a prompt. A new login found revision 2 intact. Version, blob and config
matched. PID 202 retried rollback, reported 27,670 ms, and passed the
same checks for revision 1. Two further complete measured pairs ended with
orderly SSH exit. The runner now reauthenticates between pairs after 20
minutes. The interrupted pair is excluded from the following statistics.

| 20 measured pairs | Minimum ms | Mean ms | Maximum ms |
| --- | ---: | ---: | ---: |
| Update | 29,453 | 37,121.55 | 51,744 |
| Rollback | 35,714 | 45,327.45 | 62,058 |

Times measure PTY submission through return to prompt, excluding the three
follow-up Git commands. The 40 samples after these checks agreed at 40
tasks, 247,156,736 used bytes, 16,384 shared bytes, 114 descriptors, two
pending calls, two deferred targets, one session and zero ordinary reply
targets, receipts and grants. Heap moved from 5,023,616 to 5,027,712 bytes
across the campaign. Each measured command was reaped with ipc_cleared=0.
After SSH exit the guest returned to 39 tasks, 111 descriptors, one pending
call, one deferred target and no sessions. These are sample points for the
whole guest. They cannot establish zero transient or service-local leaks.

A changed signature failed sync. A signed sequence 2 with HLNX02 yielded
no compatible update. Sequence 3 restored HLNX01. Changing one body byte
failed the signed digest. An update overlapping a second session's ten Git
source hashes rejected the busy application. All ten hashes agreed. Direct
mkdir in /Applications was denied and rollback of Btop had no eligible
receipt. A system update through SM transaction 55180 completed in 19,470
ms. Both launchers and shell returned repo2. Both scopes retained the
expected 14 files in each of two releases at orderly shutdown.

### Interruption evidence

Each row used a distinct QMP stop and quit against the PID and cwd of the
verified disposable generation. The operator recorded the serial checkpoint
and offline FAT listing, cold-started the same disks, verified the boot,
ran sunpkg list --user and checked version, binary blob and personal Git
configuration. These are guest execution cuts with host caches intact.

| Cut | Observed on disk | Recovered revision |
| --- | --- | --- |
| First nonempty download chunk | Old name, no switch intent | 1 |
| Copy plan synced before copying | Old name, 704-byte copy journal | 1 |
| Original preserved and parent synced | Two hidden slots, no live name, 128-byte intent | 2 |
| Rollback after preservation | Two hidden slots, no live name, 128-byte intent | 1 |
| Incoming name published before parent sync | Live name, original slot and intent | 2 |
| Rollback cleanup before intent unlink | Live name, newer slot and intent | 1 |
| Before catalog reconciliation | Live name and original slot, no intent | 2 |

For space and fresh staging, the unneeded cached revision 2 was held under
a different hidden name while stopped. With a temporary 156 MiB reservation
leaving 5,007,360 bytes on Home, PID 49 rejected update. The error grouped
storage failure with changed or incompatible bundles. The original blob
and config matched. The reservation was removed. The held test copy was
removed only after comparing its inventory and files with the reference.
The staging cut covers a prepared copy journal. It does not cover every
possible partial file or a torn journal. The two-name FAT case remains
fail-closed and needs inspection.

### Generation 108

The isolated server was stopped. The saved repository configuration and
accepted index were restored and compared byte for byte. This build removed
the TLS fixture and checkpoints and enabled the temporary secondary login
from the removal campaign. UID 2101 could not list /home/user/Applications.
Its scoped catalog was empty. User rollback reported a missing or wrongly
owned Applications directory. Installing from the system bundle failed
the directory sync check and left Applications empty. UID 1000 could not
list /home/iris. This exercises the earlier volatile Home failure and the
new preflight guard. Reciprocal updates on two persistent Homes remain open.

Both catalogs still listed revision 2 after replacement. Both executable
versions and blobs matched and both read Preserved. The repository HEAD
was unchanged. With the test server offline, system rollback through UAC
and SM transaction 182510 took 26,260 ms. User rollback took 27,520 ms.
Both revision 1 executables passed the same checks. After SSH verification
and shutdown all 56 files matched. The SSH authorization slot was compared
to the dual account fixture before restoration and verified against the
original afterward. The original seed files were restored for generation 109.

### Generation 109

The clean alpha-ssh build at ac1959ffe booted with matching expected,
installed and running payloads. Both revision 1 binaries survived the
replacement and matched their Git blob and configuration checks. Removal
cleared the user catalog entry. System Git still read the original HEAD.
A user reinstall from Downloads/Git-Repository.sunapp returned revision 1,
the reference blob and Preserved. A second confirmed removal cleared the
entry again. System Git still passed all three checks. After exit, serial
showed 39 tasks, 111 descriptors, one pending call, one deferred target
and no sessions, grants or receipts. DevVM verification passed. The guest
was stopped. All 42 files across the system active bundle and two retained
revision 2 slots matched their references. Removal leaves the hidden
version and predecessor record on disk.

## Verdict

**PARTIAL.** The 20 measured pairs cover user updates on generation 107.
System transactions were exercised separately. No equivalent system cut
matrix was run. The verified cuts do not settle FAT dual-link recovery,
torn records or partial writes. Atomic launch exclusion, same-account
writer races, service-local resource accounting, durable second-user
isolation, native forged-grant tests and graphical pin behavior remain open.
The clean generation covered persistence and install/remove regressions.
Online and interruption evidence belongs to the fixture builds listed
above. The prior removal results remain unchanged.
