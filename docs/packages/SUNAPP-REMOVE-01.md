# SUNAPP-REMOVE-01

## Interface

```sh
sunpkg list --user
sunpkg remove org.sunlight.helios.git --user
sunpkg list --system
sunpkg remove org.sunlight.helios.git --system
```

Specify the exact manifest ID and one scope. Review the name, version and
bundle path. Only a single y or Y followed by Enter confirms. An empty
administrator password cancels system removal. Exit codes are 0 for
completion, 1 for failure, 2 for usage, 3 for unavailable installer and 130
for cancellation. After a timeout check the scoped list before retrying.

Only terminal and graphical bundles with relative Program payloads are
eligible. Chronos, external entrypoints and background services are excluded.
The protected operation requires a readable image seed inventory and rejects
matching bundle names. Data inside a removed bundle, including any mutable
files, is removed with it. Documents, preferences, shortcuts and application
data elsewhere are outside the transaction.

## Authority and discovery

The CLI uses the catalog scanner before cross-scope deduplication. Multiple
launchable matches within the selected scope fail closed. Normal lookup
keeps system precedence. Catalog JSON and native launchers rebuild their
manifest snapshots. Hidden transaction entries are excluded. The installer
also advances its publication counter on successful SM completion. No icon
streaming, subscription or graphical refresh is claimed.

The installer derives the caller and live session from the pending request.
User validation runs after reply deferral. The caller performs the filesystem
work under its own UID. System authorization preserves the synchronous
caller → installer → UAC → SM chain. The broker consumes a separate
RemoveSystemApp grant. SM checks its live UAC peer, expiry, transaction
high-water mark, caller binding and SHA-256 digests of the scoped ID/path
and sorted tree. The latter covers names, types and file bytes. An install
grant cannot authorize retirement. Runtime observation uses the loader's
bundle path across processes and threads. It does not kill processes.

## Commit and recovery

The transaction uses an exclusive sibling journal and a same-parent hidden
directory. The bounded journal contains the active path hash, one hash per
node in preorder and a checksum. The maximum is 512 nodes at depth 16,
or 16,448 journal bytes. Files stream through a 32 KiB buffer. No payload
copy is needed. The journal and parent are synced before no-replace rename.
The namespace commit occurs when the active name is absent and the hidden
name is present. Directory sync must succeed before reclamation. Cleanup
checks the remaining tree against the recorded prefix and removes nodes in
reverse order. Reinstallation at the same path retries committed cleanup.
The parent is synced before and after journal removal.

A successful rename alone cannot establish power-loss safety. The hosted
FAT test remounts durable bytes at each flush and observes active only,
both names sharing one cluster chain, then retired only. With both names
present, preserve the installation and refuse automatic deletion. An
unrecognized journal, foreign entry or changed remaining file also requires
inspection. Never recursively delete a hidden directory based on its name.

## Initial qualification on 2026-12-29

**PARTIAL overall.** Both Git lifecycles passed on the disposable VM. The
[results](SUNAPP-REMOVE-01-results.json) separate measured behavior from
open gates. The baseline was d3a7e02e2 plus two documentation commits at
ffabd2aac. The disposable VM started at generation 100. Its UUID alone is
insufficient to distinguish it from the protected installation. All VM
commands used the explicit disposable directory below. Generation 60 was
not started or deployed.

### Reproduction and observations

Use interactive SSH. Wait for each prompt before sending another command.
The source in Downloads was copied offline to the stopped disposable Home
from the local verified reference. Its 14 files matched generation 100.
It is an installation source and is outside the removal transaction.

```sh
export SUNLIGHT_VM_DIR=/tmp/sunlight-install-recovery-vm-20261228
./tools/vm/dev.sh version
./tools/vm/dev.sh verify
./tools/vm/dev.sh ssh
```

On generation 101 the authenticated catalog returned Git 2.56.1+sunlight.1
at /Applications/Git-Repository.sunapp. The shell returned git version
2.56.1.sunlight-repo1. An incorrect password reached UAC and failed. The
catalog remained at generation 2916049281552836077. Wise Owl was rejected
as image-owned or unsupported. The missing user scope was rejected.

```sh
sunpkg install /Applications/Git-Repository.sunapp --user
/home/user/Applications/Git-Repository.sunapp/Program/git --version
/home/user/Applications/Git-Repository.sunapp/Program/git init Documents/remove101
sunpkg remove org.sunlight.helios.git --system
sun-exec --catalog org.sunlight.test.recovery
ls -a /Applications
git --version
```

The loader identified the user and system paths separately, both with
4,429,976-byte snapshots. SM transaction 308030 succeeded. The catalog
generation changed to 768913111768048032. RecoveryCheck and the other 12
bundles remained. The system name disappeared and the user copy remained.
The existing Helios resolver only admits system-owned bundles for alias
launch. Use the actual user executable path for the per-user Git exercise.
A private Home is also inaccessible to the privileged catalog scanner.
Neither restriction was relaxed. The first generation-101 user removal
attempt failed safely when the installer attempted private Home traversal.
Generation 102 uses the authenticated UID and unique protected passwd record
to check the scoped path digest and runtime key. The user process reads the
private catalog and verifies the tree.

After SSH EOF, dev.sh stop, start --headless and verify, the cold boot
retained 13 bundles. The same 13 were present after dev.sh update --headless
deployed generation 102 with the same Home and Applications PARTUUIDs.
The kernel changed and the resources archive stayed identical. This was a
DevVM generation replacement. A signed updater was outside this run.

```sh
/home/user/Applications/Git-Repository.sunapp/Program/git -C Documents/remove101 config user.name Preserved
sunpkg remove org.sunlight.helios.git --user
sunpkg list --user
sunpkg list --system
cat Documents/remove101/.git/config
sun-open git --version
sun-exec git --version
git --version
sunpkg install Downloads/Git-Repository.sunapp --system
sunpkg install Downloads/Git-Repository.sunapp --user
/home/user/Applications/Git-Repository.sunapp/Program/git -C Documents/remove101 config user.name
git -C Documents/recovery96 rev-parse HEAD
```

With both copies absent the scoped lists contained 38 user and 13 system
entries. The shell reported command not found and both launchers returned 1.
SM published the reinstall in transaction 98740. Both launchers returned
the repository version again. The original clean repository retained HEAD
04aa6a54f1e67954ab7b7933ff3dd859f8275520. The new project retained Preserved
through repeated removal and reinstallation. An empty administrator response
returned 130 without changing catalog generation 1242370079491035440.
A direct mkdir under /Applications was denied. The CLI refused the ambiguous
org.sun.test.su1 and traversal syntax.

For the running test, wait at the user removal confirmation, then run the
following in a second SSH session before confirming in the first.

```sh
cd Applications/Git-Repository.sunapp/Sources
/home/user/Applications/Git-Repository.sunapp/Program/git hash-object git-2.56.1.tar.xz git-2.56.1.tar.xz git-2.56.1.tar.xz git-2.56.1.tar.xz git-2.56.1.tar.xz git-2.56.1.tar.xz git-2.56.1.tar.xz git-2.56.1.tar.xz git-2.56.1.tar.xz git-2.56.1.tar.xz
```

PID 80 returned 1 with a request to close the application. PID 81 returned
ten matching hashes and exited 0. After closure PID 83 removed user Git.
The final stopped installation has system Git, no user Git, 38 prior user
entries and no retirement debris in either Applications directory. Offline
mtype and SHA-256 comparison matched all 14 system files. The disposable
project and verified Downloads source remain available for repeat tests.

### Timing, settlement and limits

User timings include work after confirmation through cleanup. Serial samples
bound the system transaction at about 11–12 seconds from transaction timestamp
308030 to the next settled sample at tick 31986. They do not measure catalog
latency independently. The 20-node Git journal uses 704 logical bytes.
DEV-MEM samples cover the whole guest. Per-process peaks were unavailable.
All 34 sunpkg processes finished and were reaped. The final five independent
SSH probes used EOF, exits 0, 3 and 7, then EOF. Their statuses matched.
Before and after, tasks, used and shared bytes matched. Kernel heap increased
by 2,048 bytes. All three storage parents were vacant before S5, with no
pending blocks, mappings, leases or flushes. Sending input ahead of shell
readiness caused disconnects or left queued stdin for a later command.
This run does not qualify pipelined SSH input or fully account for resources.

Hosted tests use cargo test --locked --target x86_64-unknown-linux-gnu
with --lib and the package names in the results. Use --features file-ops
for libc, --features vfs-c2e-candidate for the second VFS run and the sunpkg
filter for sunlight-utils. Separate cargo check --bins invocations passed for
the installer, SM and UAC. A combined check unified conflicting allocators.
The unfiltered utils run had failures outside sunpkg and was stopped with
comm and regex tests still running. The hosted online-release test remained
ignored. The new failure injection is test-only. It covers journal-write
failure, four directory sync boundaries, changed contents, wrong owner,
duplicate operations, partial cleanup and FAT flush snapshots.

The current implementation samples runtime state immediately before rename.
It has no atomic launch exclusion spanning the scheduler and VFS. Paths and
contents are rechecked, but FAT lacks the retained-object mutation guard for
a hostile same-UID writer racing the final pathname operation. An abrupt
stop after journal creation but before rename can leave a valid installation
with a stale journal blocking a retry. Preserve it for inspection. Recovery
of committed cleanup is lazy on same-name reinstall. No initial guest power-cut or
live cross-account test was run. Cancellation ends at submission of the
confirmed request. There is no asynchronous in-flight cancel dialog.

## Continuation on 2026-12-29

**PARTIAL overall.** The disposable VM finished stopped on generation 104
with the original two account records and SSH authorization slot, system Git
installed and user Git absent. Generation 60 stayed untouched. See
[continuation results](SUNAPP-REMOVE-01-results.json) for exact running
build identities, serial and PTY hashes, process IDs and sample ticks.
The original counts and measurements describe the first campaign.
All six continuation boots matched expected and installed payloads and
passed dev.sh verify. The evidence remains under remove-01 in the same VM
directory. Generation 103 included a temporary account seed and the new
DevVM counters. Generation 104 included the sunpkg sync correction.

### Identity and scope

The hosted registry verifier accepted the current sequence 3 index using
the pinned SUNAPP-REPO-02 key and the 15,411,200-byte HTTPS artifact.
All 14 files matched the extracted reference. Offline mtype and cmp matched
all 14 paths in both Downloads and system Git after the last shutdown.
FAT presents some short names in uppercase. The repeat run used that
Downloads source through the ordinary local installer.

On 103, an extra ordinary boot account with a random password hash and
a distinct SSH key enrolled through SSH-2B authenticated as 2101:2101.
The shell reported /home/iris, mode 0700. UID 1000 installed Git.
With HOME=/home/user and USER=user, UID 2101 could neither stat that
bundle nor remove it by ID or absolute path. UID 1000 then ran its Git
successfully and could not stat the other private bundle. On 102, traversal,
an absolute system path, conflicting scopes and Wise Owl removal failed.
Hosted regressions independently changed PID, incarnation, session, epoch
and destination digest. Moving the selected bundle and replacing its
catalog path failed before authorization and preserved both trees and
the project. These tests complement the existing scope, expiry, replay,
operation, content, traversal and owner checks.

Only UID 1000 had a persistent FAT Home. The second account's volatile
Home failed directory sync after publishing a copy from system FAT.
Its Program directory listed GIT while the manifest requested git.
The catalog rejected it. The CLI incorrectly claimed zero changes.
Generation 104 checks directory sync before staging or recovery and
reports uncertain durability after a failed final sync. Its normal FAT
lifecycle passed. The volatile failure path needs a repeat with the
secondary fixture. Reciprocal durable installs and forged raw native
IPC remain open. The original slot was restored and compared byte for
byte before the last 103 boot.

### Repetition and settlement

After one warmup, 20 consecutive confirmed UID 1000 Git install/remove
pairs on 102 completed in one interactive SSH session. All 40 commands
exited zero and were reaped with ipc_cleared=0. The shell retired with
status zero. The host transcript collector treated that expected EOF
as an error after recording the twentieth completion. The serial log
confirms the exit. Post-confirmation times ranged from 10,820 to 28,480 ms
with concurrent host compilation during part of the run. The first two
idle samples included a second SSH session. For cycles 3–20 the first
40-task samples all showed 246,960,128 used bytes, 16,384 shared bytes
and 4,866,088 heap bytes. No sustained growth appeared. The stopped
Applications directory contained 38 prior entries and no transaction
debris. Home reported 199,424,000 free bytes.

On 103 three further removals returned to the interactive baseline of
114 open descriptors, two pending calls, two deferred targets, zero
ordinary reply targets, one session and zero receipts and grants.
On 104 a live system operation reached one receipt, then returned to
zero. Before and after the final SSH session the guest had 111 descriptors,
one pending call and one deferred target, zero sessions, receipts and
grants. Counters sample process tables and the account broker globally.
They cannot establish every transient allocation or attribute queue
entries to a service. Generation 102 lacked those counters. Both 102
and 104 clean shutdowns reached zero service descriptions and references
and three vacant storage parents with zero pending blocks, mappings,
retained data, unresolved work or flushes. Each retained 20,480 DMA bytes.

### Power cuts and discovery

For each cut, the operator checked the disposable launch PID and working
directory, issued QMP stop, recorded the FAT listing while paused, then
killed that QEMU process without guest shutdown. Cold boots reused the
same disks. These cuts model loss of guest execution with host caches intact.

| Generation and point | Cold boot and recovery |
| --- | --- |
| 103 user, after confirmation during pre-rename work | Active Git alone, executable hash matched. Scoped list and Git config returned the installation and Preserved. |
| 103 user, hidden name and 704-byte log | Active name absent, executable hash matched under the hidden name. List omitted Git and repeat removal rejected it. Same-name reinstall cleared both artifacts and Git read Preserved. |
| 104 system, after UAC and SM rename before completion | Hidden name and 704-byte log. Git absent from system list and shell. RecoveryCheck visible at catalog generation 17849914295667521247. Fresh authorization and transaction 19350 restored Git at generation 1242370079491035440. |

Before the system cut, SM completed removal 72750 and reinstall 108470.
After recovery both launchers returned the repository version and the
original HEAD and project config hash matched. The broker authorized
the Btop request, SM denied retirement, and catalog generation and Btop
executable hash stayed identical. Final /tmp and Applications listings
showed no Git staging or retirement debris.

The native cuts cover discovery across an interrupted publication.
Catalog snapshots rebuild from manifests. Prepared-only journals, dual
FAT names and partial unlink still lack native cut coverage. The existing
inspection requirements and same-UID race limits above apply. The
instrumented runs supplement the 20-cycle campaign. Full per-cycle
accounting, reciprocal durable isolation and the earlier open gates
prevent an overall PASS.
