# SUNLIGHT-DEVVM-03 — protected DevVM recovery

**PARTIAL.** Protected generation 61 completed native online Git installation,
functional and cold-boot checks, but a subsequent final SSH shell retirement
check failed. The operator's stop-and-revert condition was applied. The
protected VM is now **stopped at generation 60**, with its original OS, State,
Home, firmware and installation receipts restored byte-for-byte. Generation
60 still contains the original State directory defect and is not recovered.
See the [protected qualification results](#protected-generation-61-qualification),
[final disposition](#final-verification-failure-and-rollback), and
[machine-readable results](SUNLIGHT-DEVVM-03-results.json).

## Preserved evidence and generation 60 identity

Private evidence: `vm/incident-03-gen60/`. The initial read-only capture
contains serial, QEMU, launch, installation and previous receipts, QMP
status/block/statistics/PCI, and host process and space samples. No active
image was copied. At capture, QEMU PID 36855 was running with UUID
`e44cea13-571a-4ca5-99f5-d9b683f4869f`. QMP reported `io-status=ok` on OS,
State and Home. The OS QCOW2 node had backing depth zero, `corrupt=false`,
and a 16 GiB virtual size. `qemu-img info` refused the live image lock.

The installation receipt reports generation 60, installation UUID
`38c48f7a-43bb-4dc0-ab08-68c4d3eb546f`, build ID
`6453a5e9d91824b55b497f85eb8f66f81100fe23e240a4073ae725d783f70fca`,
kernel SHA-256 `af7d041812c6e16210932a6a77217d3596c0aef4a894387e98832e0215223189`,
and resources SHA-256 `41e491fe6939fff2d0d54a9eb13eaec1eda123c74776b46c31657bc008230bb4`.
The staging ELF and resource file matched those hashes. SUNAPP-REPO-02 had
verified the same running payload. Host free space was 221 GiB; the host
filesystem did not expose meaningful inode totals.

QMP cumulative State counts were 86,335 reads, 1,098 writes and 25 flushes,
with zero reported failed or invalid operations. These counters do not cover
guest FAT, VFS, file-handle or service failures. State is the VirtIO drive
backed by `vm/ssh/state.raw`; Home is a separate VirtIO drive backed by
`vm/dev/home.raw`.

After explicit user approval, fresh serial, process and QMP observations were
saved as `prequit-*`. The QMP `quit` response reported `SHUTDOWN`,
`guest=false`, `reason=host-qmp-quit`. PID 36855 exited; `dev.sh status`
reported stopped and `fuser` found no image users. Stopped OS, State, Home
and firmware images were copied to `vm/incident-03-gen60/original-images/`.
SHA-256 for each copy matches its original (`stopped-image-hashes.txt`). No
image repair or generation rollback occurred.

## Offline integrity and State directory evidence

Read-only `qemu-img check` found no QCOW2 structural errors. `fsck.fat -n -v`
on the preserved State copy found three entries for
`/wiseowl-memorydb/SEGMENTS/s98c219e0.owlseg`; two are duplicates it would
rename if permitted to repair. It left the image unchanged. The primary
State boot signature is deliberately cleared for BIOS exclusion and differs
from its backup; the uninitialized FSInfo free count is expected. A read-only
FAT check of the exported Home partition found no structural error and
reported 41 files and 22,678 of 129,534 clusters used. Check logs are in
the incident directory.

State `SEGMENTS` uses one-sector clusters. Cluster 19 ends with two `0x00`
directory slots at offsets 448 and 480, then links to cluster 352. Cluster
352 contains three complete long-name entries at offsets 0–64, 96–160 and
192–256, all with short alias `S9100DAE` and long name
`s98c219e0.owlseg`. Normal FAT lookup stops at the first `0x00` in cluster
19 and cannot see them. Their first clusters and sizes are 338/7,103,
382/31,594 and 473/37,552 bytes. Each has an `OWLS` version 1 header,
segment ID 4 and database generation 2; record counts are 9, 45 and 54.
Their separate SHA-256 values and header fields are preserved in
`hidden-segment-metadata.json`. No entry was selected for deletion.

Read-only extraction of `SSHKEY.BIN` and `SSHAUTH.BIN` produced SHA-256
`7b90215da9c697d2faf65366718a9021acb8bdfaa59ed9e79af88dcc3882ed54`
and `9b5cc3a3e5cdbb47e28317d5530d0ba1638005f3d12c6be877b7cf844f1c1655`.
Both match [STORAGE-01A](sunlight-storage-01a.md). The extracted files
remain private under the incident directory. Their presence and matching
hashes support an availability failure rather than authorization-file loss.

## Failure chain and root cause

The first logged State service failure is `sunlight-kv` startup `BadFd`
(serial line 1500, after the first successful SSH session). Wise Owl Index
then reports `Io("create state temp")`. Repeated KV restart attempts fail
mount inventory with `errno=-5` (lines 1526–1626). The next SSH attempt
reports `authorization store unavailable` (line 1648), while the first had
authenticated UID/GID 1000. Authorization denial is downstream of State
unavailability. The exact first filesystem caller and request were not logged.

The demonstrated initiating code defect is `sunlight-fat::Fat32::free_slots`:
when a long-name entry needs more slots than remain at the end of one
directory cluster, it allocated the next cluster but reset its count of
preceding free slots. It wrote the new entry after a surviving `0x00` end
marker. `create_file_path` then could not resolve the entry it had just
written. Because the mutation modified media before failing, its uncertainty
latch fenced State. Normal VFS operations and retained handles subsequently
failed, matching KV `BadFd`, Index create failure, mount inventory EIO and
SSH authorization-store unavailability. The raw directory layout directly
shows this defect. The exact request that first triggered it was not logged,
so attribution of that first request remains inferential.
The near-identical generation 58 incident in [STORAGE-02A](sunlight-storage-02a.md)
was not independently reconstructed from its stopped image.

The ACPI request reached VFS shutdown at 21,250 ms. Both attachments had no
open descriptions, pending block requests, transport work, mapping users,
flush work or retained data. State lease 1 failed synchronization, while Home
lease 2 synchronized and released. VFS returned EIO and the kernel refused
S5 at 21,260 ms, preserving the uncertain State lease. This was a completed
negative settlement, not an observed timeout. QMP counted no failed host
I/O and host capacity was ample. No scheduler or IPC fault is proven.

## Isolated correction and tests

The one-line FAT correction carries the contiguous free-slot count across a
directory cluster boundary. It neither clears uncertainty nor changes error
handling or ownership. A new one-sector in-memory FAT test leaves two free
slots, creates a three-slot long name, writes and reads it after remount, and
rejects a second create of the same name. The focused test passed. The
related initial host suites passed: 28 FAT tests, 156 FS tests, 117 candidate
VFS tests and 113 default VFS tests. Subsequent isolated native deployments
and newer focused suites are recorded below.

## Approved copy-only recovery experiment

The operator approved modifying a further disposable State copy, explicitly
leaving the protected State image and preserved originals unchanged. The
working `state-recovery-test.raw` was copied from the original preservation
image. On that copy, `fsck.fat -a` renamed the two later duplicate entries
to `FSCK0000.000` and `FSCK0000.001` and initialized the free summary, but
left the `0x00` gap in cluster 19. `fsck.fat -n` then passed, yet normal
directory listing still could not see any of those three entries. A generic
FAT repair alone is therefore insufficient.

On the disposable copy only, the first two LFN slots of the next cluster
were moved into the two unused slots at the end of cluster 19; the remaining
directory slots were shifted up by two. `fsck.fat -n` then passed and normal
listing showed all three files. Extraction by those names yielded the exact
original SHA-256 for each stream. A second disposable candidate,
`state-recovery-latest-test.raw` (SHA-256
`0e2b95ae8d5c2e2effb15c09a064a41d00aa790674bcb4a8fd5ae31ed873381c`),
swapped the directory metadata references of the first and newest streams.
It passes `fsck.fat -n`; the canonical `s98c219e0.owlseg` now resolves to
the 54-record stream, while the 9- and 45-record streams remain separately
visible under the `FSCK` names. Read-only extraction confirmed all three
segment hashes, both authorization hashes, the KV log and WAL hashes. The
State BIOS exclusion signature remained `00 00`.

These are structural and byte-preservation results, not a MemoryDB semantic
recovery verdict. In particular, MemoryDB filters physical segment names;
the `FSCK` files are preserved as evidence but are not part of its normal
replay. A disposable VM copy booted the candidate with the original
generation 60 payload. `dev.sh verify` confirmed the installed/running
hashes and the first SSH authentication, then the original failure recurred:
KV `BadFd`, Index `create state temp`, and KV mount inventory EIO. After
stopping that disposable VM, a read-only scan found a newly hidden segment
entry in directory cluster 998 after an end marker in cluster 787 at offset
480. This is a second, native reproduction of the unfixed boundary defect,
not evidence that the copy-only structural recovery was sufficient. The
disposable serial and stopped State copy are preserved in the incident
directory. A fixed-build disposable deployment followed, as recorded below.

## Recovery boundary and qualification

The [STORAGE-01A procedure](sunlight-storage-01a.md) now reached its stopped,
preserved, read-only inspection stage. Repairing the protected State image
needs a separate approved data-preserving plan. A generic `fsck.fat` rename
would leave three names with the same logical segment ID and could change
which records MemoryDB recovers. No repair, rollback, protected boot or
installation has occurred. Generation 60 is stopped with its original images
and generations preserved. The SSH host identity and authorization data were
not regenerated or replaced.

The isolated results below qualify the repaired code and recovered State copy,
but they do not prove protected Home data or protected installed generation
recovery. No Sunlight Online backend change was made.

## Fixed-build disposable storage qualification

Generation 61 on the disposable VM booted the data-preserving State candidate
with the corrected FAT directory slot logic. KV reported State storage ready
with 16 keys. Ten consecutive authorized SSH checks passed. An unrelated key
was denied. `sunlight-kvctl` wrote and read `devvm03_probe`, and the values
survived three consecutive clean shutdown and cold boot cycles. Each cycle
reported State and Home lease synchronization and release, `storage_reply`
errno 0, no pending block or mapping users, and ACPI S5. This demonstrates
that the original KV `BadFd`, authorization-store failure and shutdown EIO
share the stranded-entry/uncertain-State chain in the tested copy. The exact
first request in generation 60 remains unlogged.

The native repository work exposed three additional, independently isolated
client-path defects:

1. Generation 61 downloaded and verified the signed index, but `DIR_SYNC`
   applied protected State authorization to every path. The VFS handler now
   uses its existing path authorization and filesystem sync owner. Host tests
   cover a Home owner, a neighboring UID and protected State. Generation 62
   then synchronized repository sequence 2 in 2.119 seconds.
2. Generation 62 could not complete its artifact transfer within 240 seconds;
   the stopped Home image held only 601,720 bytes in the hidden transaction.
   FAT scanned from the start of the chain on each small read/write and scanned
   from cluster 2 on every allocation. Cursor and next-free hints now bound
   sequential work without changing error or durability handling. The
   interrupted transaction was recorded and removed only from the disposable
   Home image after shutdown. The stopped Home FAT check passed.
3. Generation 63 downloaded and extracted the complete artifact in 78.153
   seconds but could not publish it: the installed FAT adapter deliberately
   rejects cross-parent directory rename. Its hidden staged Git executable
   matched the published SHA-256. The installer now copies to a hidden sibling
   of the final bundle and uses the supported same-parent no-replace rename.
   The failed hidden copy was preserved as evidence, then removed from the
   stopped disposable Home image. A Home-only, owner-only executable mode
   projection for SunApp `Program` files covers the repository transaction,
   installer stage and published bundle. Other private files remain `0600`.
   A focused host test covers this projection and generic private mounts.

The final isolated build is generation 64, build ID
`a29f24ac7ac33089775312f22ca48d1f9b876a0f187d78776100ecdd6deaab09`,
kernel SHA-256 `63ab414914fe17d5dfa0b5a1853427715be3adc0b70e74938347cfabdcddb060`,
and resources SHA-256
`41e491fe6939fff2d0d54a9eb13eaec1eda123c74776b46c31657bc008230bb4`.
Its boot and authenticated shell matched the installed receipt. Host suites
passed: 29 FAT tests, 157 FS tests, 12 sunpkg library tests (the external
hosted test is intentionally ignored), the focused same-parent copy test,
and the VFS candidate/default suites after the DIR_SYNC correction.

## Genuine native online Git installation and provenance

On isolated generation 64, `sunpkg sync` completed over verified HTTPS in
1.222 seconds and accepted signed repository sequence 2. The client used the
previously provisioned Ed25519 public key, not a key fetched from the server.
`sunpkg search git` and `sunpkg info git` selected package
`org.sunlight.helios.git`, version `2.56.1+sunlight.1`, x86_64 stable. The
signed release declares a 15,411,200-byte ustar artifact with SHA-256
`bc14c89df58bb5d938c34dd735a6f8249995dde8ff2ee68a0bb179fea263f18e`.
The native client checks TLS, index signature, identity, sequence, expiration,
artifact length and SHA-256, archive safety, and manifest/release match before
invoking the existing user installer. The successful native `sunpkg install
git --user` completed in 62.944 seconds with exit status 0. `sunpkg list
--user` then showed the bundle at
`/home/user/Applications/Git-Repository.sunapp`.

The shell executed
`/home/user/Applications/Git-Repository.sunapp/Program/git --version` and
reported `git version 2.56.1.sunlight-repo1`, exit 0. A qualification-only
shell `PATH` placed that exact Program directory first; the `git` command
then reported the same distinct version. The default shell path was not
changed, and the base `/bin/git` was retained. A stopped-image extraction of
the published executable yielded SHA-256
`10db69c444f16065d50b3ac9eab071a7aea8f4ddb6f6ffd6aae8ed3aa1c3bc28`,
matching both the generation 63 staged copy and the independent signed
artifact executable reference in [SUNAPP-REPO-02](../packages/SUNAPP-REPO-02.md).
The user scope, command path, distinct version and byte match establish
independent installed-binary provenance.

In `/home/user/Documents/devvm03-git-64`, that user Git binary created a
repository, stored local author name and email, created and added `README.md`,
committed it as `f88b2f6` (`Native SunApp qualification`), reported a clean
working tree and read the commit through `git log --oneline`. Every command
returned zero. Git printed `cannot fork() for maintenance: Function not
implemented` after the successful commit; no Git history or status failure
was observed.

Ten consecutive authorized SSH connections passed after installation; a
separate unrelated public key received `Permission denied (publickey)`.
The clean shutdown synchronized and released both storage leases with errno
0, zero descriptions, zero pending block work and zero mapping users. The
stopped OS QCOW2 check and read-only State/Home FAT checks found no structural
error. After a cold boot of the same generation 64, `sunpkg list --user`,
both explicit-path and shell-resolved Git version checks, clean Git status,
commit history, and KV read/write all passed. A second clean shutdown again
settled both leases and reached ACPI S5. A second stopped-image extraction of
the installed Git executable retained the same SHA-256, and the final
read-only QCOW2, State FAT and Home FAT checks passed. The isolated VM is
stopped.

The first interrupted native transfer and the generation 63 failed
publication never appeared in `sunpkg list --user`. Their hidden staging
trees required explicit cleanup on the stopped disposable image; automatic
stale-transaction reconciliation remains unqualified. Hosted sunpkg tests
reject truncated, modified and interrupted artifacts, but a modified artifact
was not injected into the native guest or official server. No incomplete
bundle was published in the observed attempts.

## Measurements and remaining boundary

Observed generation 64 boot verification reported an SSH listener at 1.11
seconds and authenticated shell at 1.72 seconds after its probe began; this
is not a separate boot-to-desktop-ready or pure SSH authentication latency
measurement. Repository sync took 1.222 seconds, the successful online
installation 62.944 seconds, and the first post-install clean stop call
0.558 seconds. The artifact size is 15,411,200 bytes. QMP after installation
showed Home cumulative 487,667,712 bytes read and 162,187,264 bytes written,
with zero failed read/write operations. The shutdown trace recorded zero
pending block and mapping users and 20,480 retained DMA bytes per withdrawn
attachment. Separate signature verification, download, SHA-256, extraction
and local-install durations; peak sunpkg memory; open FDs; peak temporary
storage; and a boot-to-desktop-ready time were not instrumented and are not
claimed. The installation consumed no permanent hidden stage after success.

## Protected generation 61 qualification

With explicit approval, the validated State candidate was copied into the
protected VM's active State path. The protected VM then deployed the same
fixed kernel and resource payload that passed isolated qualification. It
kept VM UUID `e44cea13-571a-4ca5-99f5-d9b683f4869f`, installation UUID
`38c48f7a-43bb-4dc0-ab08-68c4d3eb546f`, and Home PARTUUID
`27071291-96d8-418a-91c4-805a150bbcb9`.

| Payload | Identity |
| --- | --- |
| Build | `a29f24ac7ac33089775312f22ca48d1f9b876a0f187d78776100ecdd6deaab09` |
| Kernel | `63ab414914fe17d5dfa0b5a1853427715be3adc0b70e74938347cfabdcddb060` |
| Resources | `41e491fe6939fff2d0d54a9eb13eaec1eda123c74776b46c31657bc008230bb4` |
| Preserved State candidate | `0e2b95ae8d5c2e2effb15c09a064a41d00aa790674bcb4a8fd5ae31ed873381c` |

- Read-only checks passed for the OS QCOW2 and State and Home FAT volumes.
  State retained the three recovered MemoryDB segment byte streams. The
  recovered KV log retained its original 66,399-byte prefix byte-for-byte.
  The new KV probe changed from `alpha` to `beta` and returned `beta` on
  cold boot. Record-level MemoryDB replay remains unverified.
- The State authorization store and SSH host key file matched their original
  hashes. The pinned host fingerprint
  `SHA256:cszSrg29798j8nMJLqJy3mvTNcBWU01QkN9P5f2tuS4` remained unchanged.
  Ten authorized sessions authenticated as UID 1000, and a separate key
  was rejected.
- Final Home comparison verified all 24 pre-existing file contents and all
  16 pre-existing directories. The guest test shell had updated the existing
  zoxide index during qualification. Its original bytes were restored on the
  stopped Home image and reverified after cold boot.
- Native `sunpkg` verified the signed repository at
  `https://46.249.111.137` and accepted index sequence 2. User-scope
  installation of `org.sunlight.helios.git` `2.56.1+sunlight.1` took 49.658
  seconds. The package appeared in the user catalog after reboot. Its
  executable reported `git version 2.56.1.sunlight-repo1` and matched SHA-256
  `10db69c444f16065d50b3ac9eab071a7aea8f4ddb6f6ffd6aae8ed3aa1c3bc28`.
- The installed Git initialized a scratch repository in
  `/home/user/Documents/devvm03-git-protected`, configured a local identity,
  staged a file and created guest test commit `094a352`. A clean worktree
  and that commit remained readable after reboot. The scratch commit was
  confined to the guest test repository.
- Both clean stops returned storage errno 0 and reached ACPI S5. Each stop
  synchronized and released State and Home, with zero open descriptions
  and references, pending blocks, mapping users, flushes or retained data.
  Each withdrawn attachment retained 20,480 bytes of DMA buffers.

All four generation 60 images in `vm/incident-03-gen60/original-images/`
were rehashed against `stopped-image-hashes.txt` after qualification. The
State candidate matched its recorded hash as well. The original images and
pre-deployment receipts are retained. The private
`vm/incident-03-gen60/restore-generation-60.sh --check` preflight verified
all backup image hashes. The subsequent rollback used the same preserved
sources and reverified their hashes. The attempted generation 61 disk retains
the OS snapshot `dev-home-previous-g60` in its preserved copy.

Independent desktop app overrides were outside this qualification. The
current app override recipe identifies a different kernel than the fixed
generation 61 build. The local, ignored `./vm/redeploy.sh` uses the ordinary
build, clean stop, deploy, boot and verification workflow for future source
changes.

## Final verification failure and rollback

After the successful post-install reboot and second clean stop, a further
generation 61 cold boot ran `dev.sh verify`. The installed generation and
payload hashes matched. The SSH probe received the user prompt, authenticated
UID/GID 1000 and completed `pwd`. After the verifier sent `exit`, the SSH
client did not receive EOF before its 30-second deadline; the command failed
with `vm: SSH failed: exit\\r\\nexit\\r\\n`. The serial log showed the PTY
entering `closing=true` near 3.3 seconds and the SSH child retiring with
status 255 only after the client disconnected at about 32 seconds. QMP
reported no failed block operations. State KV startup succeeded, and no
`BadFd` or EIO was logged in that boot. The exact cause of the shell
retirement failure is unproven; it is a separate observed failure from the
original State directory incident.

Following the operator's instruction to stop and revert on any verification
failure, generation 61 was cleanly shut down. Its stopped OS, State, Home,
firmware and deployment receipts were copied to
`vm/incident-03-gen60/failed-gen61-images/` and verified against
`failed-gen61-images-hashes.json`. The final QMP and serial observations are
preserved alongside them. The active four images and installation/previous
receipts were restored from the original generation 60 preservation set and
match all six source SHA-256 values in `rollback-gen60-hashes.json`. The
original three QCOW2 snapshots remain present. The extra generation 61
snapshot is retained in the preserved generation 61 disk. Read-only
`qemu-img check` passed on the restored OS disk; Home FAT passed after
exporting its partition at offset 1 MiB. Read-only State FAT checking still
reports the original duplicate segment entries, as expected. No protected
image was booted after rollback, and no filesystem repair was run on it.

The final protected installation is generation 60, build
`6453a5e9d91824b55b497f85eb8f66f81100fe23e240a4073ae725d783f70fca`,
kernel `af7d041812c6e16210932a6a77217d3596c0aef4a894387e98832e0215223189`,
and resources `41e491fe6939fff2d0d54a9eb13eaec1eda123c74776b46c31657bc008230bb4`.
It is **stopped and not qualified for use**. The previously observed native
Git installation and persistence belong to preserved generation 61, not the
final active installation. The milestone therefore cannot be marked PASS.
The local staging payload still describes the tested fixed build and differs
from the restored installed generation 60; `dev.sh version` reports that
expected/installed mismatch. The current state and version observations are
preserved as `rollback-gen60-status.json` and `rollback-gen60-version.json`.
