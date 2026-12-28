# SUNLIGHT-INSTALL-RECOVERY-01 — End-to-End Installation and Lifecycle Closure

**System servicing relationship:** This document addresses SunApp installation
and process recovery. The future guest system installer and System Updater
have separate signed generation and feature contracts in the
[system servicing policy](sunlight-system-servicing.md). The typed SunApp
binding here does not authorize system-image or patch publication.

**PASS for the requested disposable DevVM gates on 2026-12-29.**
The disposable guest started at generation
94 in `/tmp/sunlight-install-recovery-vm-20261228`. It shares the VM UUID and
installation UUID with protected generation 60. The private directory, disk,
payload hashes and generation distinguish the two installations.

## Implemented corrections

- `SSH_SHELL_SPAWN` children are marked `ChildWait::Pending` by the kernel.
  The existing generation-qualified `waitpid` path can therefore read the real
  exit code after scheduler resource cleanup, while slot reuse remains blocked
  until the parent consumes the receipt.
- `sunlight-libc::file_ops::remove_tree` removes owned nested staging trees.
  `sunpkg` invokes it after copy or atomic-publication failure, eliminating the
  abandoned-stage lockout on the next per-user install attempt.
- `ipc::sunapp_install` now exposes operation labels and an
  `InstallBinding::valid_for` check bound to authenticated caller PID and
  generation, session, transaction, bundle and destination digests, system
  scope, and expiry. UAC verifies the administrator and consumes the operation
  grant. SM checks the binding before staging and publishing with a no-replace rename.
- Existing SunApp catalog UI compile errors were corrected narrowly so the
  native kernel build can continue through the current concurrent catalog work.

## Persistent system applications

On a stopped disposable installation, `dev.sh init-applications` provisions
a 512 MiB GPT disk and a separate identity file. DevVM binds the PARTUUID to
the payload manifest and the boot fstab. Preserve both files alongside Home
and State across deployments. No change to the protected installation is
required for qualification.

The writable VFS boot root reserves an empty mountpoint and moves seed paths
under root-only `/.app-seed`. StorageCtl stages missing bundles on the mounted
volume before publishing them. Existing names survive generation changes.
The FAT backend exposes root ownership, mode 0755 for directories and bundled
Program files, and 0644 for other files. Only matching chmod requests succeed.
The ordinary image omits the embedded Git bundle. The explicit `helios-git`
fixture retains it.

## Discovery and publication

The installer registers `sunlight.application-catalog.v1` and derives the
requester's UID and live session from the pending kernel IPC call. List and
query return bounded JSON through a size-checked shared mapping. Generation
reflects the visible snapshot and completed system publications. The CLI
exposes the listing with `sun-exec --catalog` and an individual entry with
`sun-exec --catalog org.sunlight.helios.git`. Icon streaming, asynchronous
subscriptions and a virtual JSON file are outside this implementation.

Launchers rebuild the same bounded view from VFS under their own credentials.
They ignore hidden staging directories and invalid manifests. A system ID wins
over a duplicate user ID. Within a scope, an exact ID wins over an unambiguous
terminal command alias. Helios launch still checks the root-owned path,
permissions, ELF identity and manifest entry. The shell retains its existing
PATH precedence. The repository client verifies the selected release and
archive before forwarding a system installation to the same UAC service as
a local bundle.

The SM and installer binaries use reclaiming allocators. SM selects its own
allocator explicitly to avoid a second global allocator in block-probe. The
outer installer deadlines allow the existing 30-second SM operation to finish
before the caller cleans its staging tree. The one-use authorization deadline
is unchanged.

## Evidence

| Gate | Result | Evidence |
|---|---|---|
| Installer wire validation | PASS | `cargo test -p sunlight-ipc --lib --target x86_64-unknown-linux-gnu --locked sunapp_install` |
| Staging cleanup | PASS | `cargo test -p sunlight-libc --lib --target x86_64-unknown-linux-gnu --locked file_ops::tests::remove_tree_cleans_nested_staging_after_failed_install` |
| Sunpkg regressions | PASS | `cargo test -p sunlight-utils --lib --target x86_64-unknown-linux-gnu --locked sunpkg` |
| SM host regressions | PASS | `cargo test -p sunlight-sm --lib --target x86_64-unknown-linux-gnu --locked` |
| Kernel native compile | PASS | `CARGO_BUILD_JOBS=1 cargo check -p sunlight-kernel --target x86_64-unknown-none --locked` completed successfully after the embedded fixture allocator corrections. |
| VFS | PASS | 113 default and 121 candidate tests. The additional Applications remount and exact fstab policy tests passed. |
| UAC | PASS | 30 host tests. |
| Official repository | PASS | Signed sequence 3 and the 15,411,200-byte Git archive passed the hosted release test with the independently provisioned key. |
| Catalog | PASS (host) | Tests cover serialization, staging exclusion, ID and command lookup, alias ambiguity and system precedence. |

## Disposable installation

Generation 95 built and deployed. Three VirtIO disks were detected, but boot
stopped between the VFS shared-memory test and root registration. SSH missed
its deadline. ACPI timed out before powerd started. The guest had no mounted
volume or desktop shutdown action. QMP quit stopped that disposable instance.
The next build used a larger bounded VFS heap and added registration diagnostics.

Generation 96 reached the native prompt with the new VFS heap. The guest
mounted Home at runtime device 3 and Applications at device 5. The latter
uses PARTUUID `d6f76bc0-e418-409c-b584-d127f282e737`. Before installation,
`git --version` reported command not found. The disposable Home had no
repository configuration, so the existing DevVM-03 trusted configuration was
provisioned there while stopped. No signing key was fetched from the registry.

After NTP synchronization, `sunpkg sync` accepted signed sequence 3.
`sunpkg info git` selected `org.sunlight.helios.git` on stable. The guest ran
`sunpkg install git --system`. UAC authenticated the installer and authorized
the caller. SM published `/Applications/Git-Repository.sunapp` in transaction
258800. The CLI returned 0 and `sunpkg list --system` reported version
`2.56.1+sunlight.1`. Both the shell and `sun-exec git --version` ran the
4,429,976-byte VFS snapshot and reported `git version 2.56.1.sunlight-repo1`.
No PATH override was used.

Under `/home/user/Documents/recovery96`, Git initialized a repository,
configured a local author, added README.md, and created commit
`441a1f0d881738317c257961db978ba9072fd1a3` with subject `Recovery`.
The commit returned 0 but Git reported that it could not run maintenance.
`git status` showed a clean tree and `git log --oneline` showed the commit.
Both results survived a clean shutdown and cold start of generation 96 and
replacement by generation 97. The generation-96 cold start matched the saved
generation-96 manifest while staging had already moved to the next build.

### Independent byte verification

After shutdown, all 14 installed files were extracted from the Applications
partition with mtools and compared recursively against the verified archive.
The digest of the sorted per-file SHA-256 list includes relative filenames.
The shell and kernel serial trace independently identify the selected path.

| Object | SHA-256 |
| --- | --- |
| Official ustar | `bc14c89df58bb5d938c34dd735a6f8249995dde8ff2ee68a0bb179fea263f18e` |
| Program/git | `10db69c444f16065d50b3ac9eab071a7aea8f4ddb6f6ffd6aae8ed3aa1c3bc28` |
| Sorted file list | `d46e2ed8d4aeec960de638951e5de23c9783bf0527903b39d1cdd7b4cd9a15d7` |

### Catalog and lifecycle

Generation 97 registered the installer alias but returned an empty snapshot.
Generation 98 confirmed that VFS capability alone was insufficient. VFS
rejects ordinary file continuations while the process holds an IPC reply
target. The service now captures verified credentials first and defers the
catalog reply. The ordinary installer call retains its original UAC chain.
The generation-98 CLI launched Git on its invoking terminal. Bare
`sun-open git` printed Git usage and forwarded Git's no-argument status 1.
`sun-open git --version` returned 0. No graphical terminal is required.

Generation 99 returned 13 applications, including the system Git bundle.
`sun-exec --catalog org.sunlight.helios.git` returned its canonical entry.
A disposable native test bundle referencing the base `/bin/pwd` applet was
staged in Home. An incorrect password was denied and its destination and ID
remained absent. Authorization published it under
`/Applications/RecoveryCheck.sunapp`. The catalog generation changed from
`2715675477061201272` to `1242370079491035440` without restarting the guest.
The test exposed a second padded manifest read on native launch, corrected
in the following generation.

An empty password cancelled installation. Ordinary creation of
`/Applications/Unauthorized.sunapp` failed with permission denied. An
untrusted SSH key returned 255. Interactive SSH returned status 7 for
`exit 7` and 0 for Ctrl+D. The SSH session manager logged zero remaining
sessions after each disconnect. The development shell accepts interactive
PTYs. SSH exec-channel support is outside this qualification.

## Final generation 100

The final Alpha SSH build was made from `b3fd73c85` with pre-existing
documentation edits. The [machine-readable results](SUNLIGHT-INSTALL-RECOVERY-01-results.json)
record the exact hashes. DevVM verified installation, boot source, and SSH on
the initial boot and a cold restart. On each boot, expected, installed and
running identities matched. The kernel changed across deployments while the
resource archive remained identical after generation 96. This exercised
DevVM generation replacement with the same Applications disk. It did not
exercise a future signed system updater or a changed image seed.

- The catalog returned 14 entries. The Git query returned the same generation
  `2916049281552836077` before and after the cold restart. A duplicate authorized
  install of RecoveryCheck was refused without changing that generation.
- `sun-open git --version`, `sun-exec git --version` and `git --version` all
  reported the repository build on both boots. Bare `sun-open git` printed
  usage and returned 1. The native test ID ran the pwd applet through all
  three launchers and preserved the working directory.
- Git added SECOND.txt and created commit
  `04aa6a54f1e67954ab7b7933ff3dd859f8275520` using
  `git -c maintenance.auto=false commit -m Generation100`. The override was
  scoped to that command. After reboot, HEAD matched, the log contained both
  commits and the working tree remained clean.
- The untrusted key failed and five successive interactive sessions returned
  0, 0, 3, 7 and 0 for EOF, explicit exits 0, 3 and 7, and EOF. Before and after
  those probes the serial samples showed 39 tasks, 245,039,104 used bytes,
  8,192 shared bytes and 4,888,264 kernel heap bytes. The first boot recorded
  matching finish and reap counts for Git (10), sun-exec (4), sun-open (3)
  and sshl (7). No transaction directory remained in Home or tmpfs.
- Before ACPI S5 the three storage parents were vacant, with no leases,
  pending blocks, mappings or flushes. Offline read-only FAT checks returned
  0 for Applications, Home and State. Free-space summaries were uninitialized.
  State retains the [intentional BIOS signature difference](SUNLIGHT-DEVVM-03.md).
  The sorted file digest and all 14 files matched after both shutdowns.
- Both the disposable installation and protected generation 60 are stopped.
  The protected identity remains `6453a5e9d91824b55b497f85eb8f66f81100fe23e240a4073ae725d783f70fca`.
  No protected deployment or recovery was performed.

### Qualification limits

These results cover native interactive SSH, system installation, catalog
discovery and execution, reboot, and generation replacement. Graphical
desktop integration, new per-user online installation, and additional
catalog operations were not qualified here. The signed release digest was
checked by sunpkg and independently compared on disk. The existing IPC
binding uses path-derived identifiers. This run does not establish a
content-bound defense against concurrent substitution of a staged source.
