# CHRONOS-INTEGRATION-01 · Virtual drives

[Gate ledger](CHRONOS-INTEGRATION-01-results.json) · [Evidence](chronos-integration-01-evidence/)

## Audit

The baseline is 96ed7dde842a757a1625bf8e2b3f885c7be96aa3. [SUNTERM-01B](SUNTERM-01B.md) introduced the independent guest view. [02](SUNTERM-02.md) attached it to a Terminal pane. [02A](SUNTERM-02A.md) covered input, lifetime and PTY limits. [03](SUNTERM-03.md) consolidated the programs in ChronosDosShell.sunapp version 0.2.0 and added numbered workspaces. Based on Dos Navigator by RIT Research Labs. The original fixture conditions and checksums remain in the [package record](../apps/dos-navigator.md).

The desktop route goes through the Terminal profile, bundles loader, ChronosView session and Runtime. The loader admits the installed SunExec entry and imports the fixed Program list. Guest video, CP437, keyboard and timers remain in the existing session. The standalone sunlight-chronos host separately imports Program, overlay and authorized Documents on D, then exports overlays on exit. That legacy route has no new share. Its D policy differs from Terminal. No new package, port, disk controller, image, mount service, privileged syscall or polling loop was added.

In chronos-core, INT 21h dispatch copies bounded guest strings and resolves DOS paths against DriveTable. AH 3Ch creates, 3Dh opens, 3Fh and 40h transfer bytes, 42h seeks and 3Eh closes. Handles carry path, offset and mode. AH 39h, 3Ah, 3Bh and 47h manage directories, 41h deletes and 56h renames. AH 43h accesses attributes. AH 4Eh takes a bounded snapshot and 4Fh advances through it using the guest DTA. EXEC reads the selected program through the same table. The original maps held immutable bytes, copied-up entries and tombstones. INT 11h advertises no disk controllers. There is no INT 13h disk backend involved in these calls.

## Terminal mapping contract

The native adapter derives Home from the authenticated process UID and protected passwd entry, checks ownership and uses ordinary VFS requests with the caller's credentials. The installed manifest must permit Documents read/write. This is separate from the VFS access decision. Session Manager and the Account broker continue to establish desktop identity. There is no RunAs, new token, child host execution or user-supplied absolute path. The app directory below is relative to that Home.

```
.config/sunlight/chronos/org.sunlight.chronos.shell/terminal/
```

| Drive | Backing | Policy |
|---|---|---|
| C | Program plus c1 through c8 in the app directory | Private writable SCOW01 snapshot per numbered workspace |
| R | Shared reference to original C base | Read only, no overlay |
| D | dos in the app directory | APPS, BIN and CONFIG created on first use |
| S | Documents/Chronos/Shared | Host-visible documents |
| H | One selected child of Documents | Absent by default |
| T | Private memory | Discarded at session end |

Terminal takes the first available cN.lock by exclusive creation. Only the holder of c1 can write to directory drives. Additional guests have read access and retain their own writable C and T. A reader never upgrades in place. C saves via an exclusive .new file and rename at orderly close. A failed save keeps the tab open. SCOW01 limits changed content to 512 KiB including record overhead and 4096 records. After an abnormal exit preserve orphaned lock and staging files for offline review with all guests stopped. Reopening selects the lowest free slot, so a particular tab has no permanent slot reservation.

The defaults are fixed per bundle. To opt in, the account owner creates a regular, non-group/world-writable home.map in the app directory containing a single line such as `ro Exchange` or `rw Exchange`. The directory Documents/Exchange must already exist. Only letters, digits, underscore and hyphen are accepted. Chronos itself is excluded. No hidden paths, nested paths or whole Home. Remove the file and reopen to disable. Existing sessions retain their initial policy. Invalid configuration fails the launch. The host can inspect DriveTable::mappings and use Runtime::mount_directory and unmount_directory. A current drive or one held by an open file or suspended parent is busy. Mapping changes require trusted host code.

An installer can place an authorized DOS tree under dos/APPS, for example APPS/MINES/MINES.EXE. Use explicit DOS paths such as `D:\APPS\MINES\MINES.EXE`. BIN is reserved and is not appended to PATH. Discover changes by reopening or refreshing the directory. Replacing the packaged Program tree leaves these directories and SCOW01 data alone. Existing overlay entries continue to shadow new base files. Persistence requires persistent Home storage. Package management and migration of legacy standalone state are out of scope.

## Compatibility and confinement

DirectoryBackend scopes authority to one host directory. The core resolves each component against an enumeration, preserving exact host spelling. Only ASCII 8.3 components accepted by the DOS parser are visible. Wildcards are search patterns only. No generated aliases or LFN API. Case duplicates disappear from enumeration and block lookup and creation. Invalid components, devices, root escape and cross-drive rename fail. DOS absolute paths start at virtual roots. AH 0Eh reports the range through the highest available letter, including gaps. AH 36h still requires a real allocation snapshot and can report unavailable. AH 57h reads packed UTC timestamps with two-second precision when available. Zero denotes unknown. Directory, archive and read-only flags are exposed. Attribute and timestamp mutation on host files are unsupported.

Host creation requires vacancy, including AH 3Ch. Existing files can be opened and written at an explicit offset. Seek to end for append. Length-changing zero-byte truncation, directory removal and directory rename on mapped drives are unsupported. Searches snapshot names until the next FindFirst. Opens retain DOS state, with a fresh host lookup per operation. A same-user replacement within the share can therefore change what an existing DOS handle sees. There is no DOS share-mode enforcement or isolation from concurrent host edits. Avoid editing one document concurrently. Whole guest executable reads are bounded to 1 MiB, directory scans to 512 entries and writes to a 16 MiB end offset. Existing native path and volume limits also apply.

Sunlight VFS currently has no native symlink objects. Its anchored walk checks traversal and private volume ownership, with authorization and opening under the namespace lock. Native reads and writes use no-follow descriptors checked by fstat for ownership, regular type and single link. No host path is returned to DOS. Authorization covers the configured directory name and current contents, without pinning a directory incarnation for the entire session. A link-capable host would require a confined resolver at operation time before enabling this backend. The Linux fixture adapter is test-only.

## Reproduction and hosted results

Use the repository root and the Linux host target x86_64-unknown-linux-gnu for these Cargo tests. Run each package separately. [Core and shell](chronos-integration-01-evidence/guest.txt) and [view and Terminal](chronos-integration-01-evidence/regression.txt) record the scope. The pinned inventory check is python3 tools/dos_navigator_package.py.

* cargo test -p chronos-core --target x86_64-unknown-linux-gnu
* cargo test -p sunlight-ui-chronos --features hosted --target x86_64-unknown-linux-gnu
* cargo test -p sunlight-terminal --target x86_64-unknown-linux-gnu
* cargo test -p chronos-core --release --test directories --target x86_64-unknown-linux-gnu -- --nocapture
* cargo test -p sunlight-ui-chronos --release --features hosted --target x86_64-unknown-linux-gnu --bin chronos-view-demo profile -- --ignored --nocapture

The guest source previously printed a fixed C prompt and delegated a bare drive letter to external execution. SUNSH now calls ChDir for a drive command and GetDir for the prompt. REN accepts two DOS paths. The original guest build script produced the included EXE using the locally installed Free Pascal 3.2.4 sources copied to a temporary directory. Build the compiler with make -C compiler cycle CPU_TARGET=i8086 OS_TARGET=msdos PP=/usr/bin/ppcx64. Use the resulting ppcross8086 for make -C rtl/msdos CPU_TARGET=i8086 OS_TARGET=msdos with BINUTILSPREFIX empty and OPT set to `-WmLarge -Wh -O1 -FD/usr/bin -XP`. Set PPC8086 to that compiler and FPC_I8086_RTL to rtl/units/msdos for guest/sunshell/build.sh. No Navigator or Mines binaries changed.

[Before](chronos-integration-01-evidence/profile-before.txt) and [after](chronos-integration-01-evidence/profile-after.txt) use one run apiece with concurrent machine activity. They time the attached Navigator to its menu, excluding import, native mounts and display scanout. The second sample includes R and precedes the final SUNSH rebuild. Both reached 4,507,648 instructions. The difference is insufficient to establish a performance trend.

| Linux release measurement | Before | After |
|---|---:|---:|
| Attached Navigator to menu | 58.84 ms | 59.66 ms |
| Runtime inline size | 3,720 B | 3,720 B |
| RSS after each tenth lifecycle through 100 | 6,444 KiB | 6,452 KiB |
| Open descriptors at each sample | 4 | 4 |
| 100 mount/unmount pairs | unavailable | 205 µs |
| 100 single-file lists | unavailable | 538 µs |
| 1 MiB write / read in 32 KiB blocks | unavailable | 463 / 479 µs |

The [stress run](chronos-integration-01-evidence/stress.txt) used a test-only Linux adapter and cached temporary storage, with no flush barrier. It measures the common resolver and API. No such mount existed in the baseline. The 1,200 operations include 200 create, split write, rename, independent reader comparison and delete sequences. Each compares four deterministic bytes in DOS and on the host. The larger transfer checks every byte modulo 251. There were 4,900 adapter path requests across the workload, including mount and list calls. Native IPC counts, memory per drive, isolated small-file latency and durable throughput remain unmeasured.

Hosted negative coverage includes forged components, above-root traversal, devices, case collisions, a replaced file becoming a symlink, invalid mount, disabled H, read-only S and immutable R. A COM fixture opens a real mapped handle through INT 21h before busy unmount and runtime destruction 100 times. The final reference count returns to one. The shell regression copies a 17-byte CRLF payload S → C → S, switches to S, changes directory, renames and lists it. The Navigator regression loads the pinned program list, chooses S with Alt+F1, focuses the left pane with Tab and creates T using F7.

In a separate hosted Navigator F5 attempt from C to S, the guest read all 964 bytes of FILES.BBS. The next guest EXEC restarted DN.COM before creating a destination. Its dialog reported an open error for exit. Tracing the recovered child trap identified missing INT 21h AH 6Ch followed by AH 0Dh. Extended open now routes through the same admission, mode, handle and exclusive-create checks. Disk reset has no pending sector cache to flush. The expanded hosted regression copies FILES.BBS with F5 and compares every byte with the original. No CPU workaround or Navigator binary change was applied.

## Isolated installation

Every VM command ran with SUNLIGHT_VM_DIR set to the absolute path of .sunterm-02-vm. The dedicated SUNTERM fixture was stopped and settled, with recovery snapshots and a clean qcow2 check. [Baseline](chronos-integration-01-evidence/baseline.txt) and [verification](chronos-integration-01-evidence/verify-before.txt) identify generation 6. The disposable user had standard seeded Documents and no existing Chronos workspace. The installed program listing included DN.COM, DN.PRG and SUNSH.EXE. No daily-use VM or daily-use Home operation was performed.

The tooling rejected two staging attempts when source inputs changed during development. Neither was deployed. The standard init-home action created a new 256 MiB private disk for this installation only. Its explicit 260096 KiB filesystem size matches the 520192-sector GPT partition, excluding the gap before the backup GPT. The formatter reported the larger available device span. GPT verification passed. The [Home profile](sunlight-storage-01.md) binds the partition UUID to /home/user. Native exclusive create and mkdir use VFS vacancy checks. Guarded rename and deletion use retained objects on tmpfs. For an unsupported guarded operation, non-root callers use ordinary VFS name-based unlink and no-replace rename. This relies on current-name authorization on the private FAT volume. Same-user races between inspection and mutation are not fully qualified.

[Generation 7](chronos-integration-01-evidence/deployment.txt) booted through the original EFI installation. Desktop Guest and SSH used UID 1000. Terminal bank 0 PID 54 matched its base and deployed digest. The standalone app expectation was empty after full deployment. The following captures are from the native VirtIO scene, with no synthetic guest content.

* [Drive selection](chronos-integration-01-evidence/drive-menu.png) and [Navigator S panel](chronos-integration-01-evidence/navigator-s.png) show the right pane after Alt+F2. The [host Files view](chronos-integration-01-evidence/files-share.png) shows CHECK, DOS, HOST.TXT and ENT.TXT. SSH created CHECK and the 14-byte HOST.TXT using echo. SUNSH created DOS, copied HOST.TXT and renamed the copy to ENT.TXT. The intended SENT.TXT lost the initial S during automated input. The [guest transcript](chronos-integration-01-evidence/dos-write.png) shows the actual name. A disposable DEL.TXT was subsequently created over SSH and removed from DOS.
* [Two guests](chronos-integration-01-evidence/two-sessions.png) and [read-only guest](chronos-integration-01-evidence/reader.png) show separate Terminal sessions. The second guest retained D's APPS directory, switched back to S and observed the first workspace's changes. A create failed in the reader. [Denied operations](chronos-integration-01-evidence/denied.png) cover disabled H, read-only R and above-root CD. [C save](chronos-integration-01-evidence/saved.png) copied the shared text to KEEP.TXT.
* SSH copied the existing TESTS/SUNMINE.EXE to dos/APPS/MINES.EXE. [Mines](chronos-integration-01-evidence/mines.png) ran in SUNSH. [Resource samples](chronos-integration-01-evidence/lifecycle.txt) bracket this run. Guest tab construction took 600–640 ms including imports. With the same external SSH connection, tasks returned to 45 and descriptors to 131. Used memory increased 24,576 bytes and kernel heap 259,992 bytes. Closing the window released 4,659 frames. These samples do not establish leak freedom.
* After closing Terminal, the owner wrote ro Exchange to home.map and created Documents/Exchange/HOME.TXT. [Orderly stop](chronos-integration-01-evidence/cold-stop.txt) captured offline hashes via mtype and sha256sum. [Cold start](chronos-integration-01-evidence/reboot.txt) verified generation 7 and post-desktop SSH. [Persistence](chronos-integration-01-evidence/persistence.png) shows C and S text, H enumeration, denied H mkdir and D listing. [Mines after reboot](chronos-integration-01-evidence/mines-after.png) ran again. [Navigator D](chronos-integration-01-evidence/navigator-d.png) and [APPS](chronos-integration-01-evidence/navigator-apps.png) show discovery. Direct launch from Navigator returned to its launcher. [F7](chronos-integration-01-evidence/navigator-mkdir.png) created DNMADE. [The guest error](chronos-integration-01-evidence/navigator-error.png) also appeared while moving to a text file. [Second stop](chronos-integration-01-evidence/second-stop.txt) confirmed DNMADE and unchanged shared and application digests.

## Final qualification · PARTIAL

[Generation 8](chronos-integration-01-evidence/g8.txt) deployed the extended open and reset changes with dev.sh update --headless. The verified running installation matched staging and the Terminal bank and PID 51 matched the embedded Terminal digest. SSH authenticated again after desktop readiness. The [initial panel](chronos-integration-01-evidence/g8-navigator.png) still contained generation 7 documents. This exercised a system payload upgrade. The fixture uses a statically seeded bundle and did not exercise independent SunApp replacement.

* [F5](chronos-integration-01-evidence/g8-copy.png) copied the 53-byte AUTOEXEC.BAT from C to S. SSH created Z.TXT with TEST and LF. [Selection](chronos-integration-01-evidence/g8-selected.png) and [F3](chronos-integration-01-evidence/g8-view.png) verified size and content. [F6](chronos-integration-01-evidence/g8-rename.png) renamed it to ZZ.TXT.
* In F4, prefixing x and [saving in place](chronos-integration-01-evidence/g8-edit.png) failed under exclusive creation. The original retained five bytes. [Save As](chronos-integration-01-evidence/g8-save-as.png) produced UPDATED.TXT with xTEST and CRLF. [F8](chronos-integration-01-evidence/g8-delete.png) deleted ZZ.TXT. The [final Navigator panel](chronos-integration-01-evidence/g8-after.png) and [Sunlight Files](chronos-integration-01-evidence/g8-files.png) agree. SSH read the edited text.
* [Selecting the 14-byte text fixture](chronos-integration-01-evidence/g8-host-view.png) could still return to the launcher. A hosted diagnostic with CHRONOS-12345 followed by LF captured an [unsupported instruction](chronos-integration-01-evidence/selection.txt) in the child at decimal CS 15572, IP 5224. Opcode F5h is independent of the F5 copy command. The trace does not establish that length alone triggers the problem. CPU expansion is outside this milestone. [Launching Mines from Navigator](chronos-integration-01-evidence/navigator-launch.png) also remains unqualified despite successful execution via SUNSH.
* [Final tests](chronos-integration-01-evidence/final-tests.txt) passed. The [final release rerun](chronos-integration-01-evidence/final-stress.txt) included all five integration tests. Native Terminal logged 650 and 780 ms for Navigator construction. The final close reported zero tabs. [Offline inspection](chronos-integration-01-evidence/final-stop.txt) confirmed exact payloads, absence of ZZ.TXT, DEL.TXT, locks and staging files, and both C snapshots. VFS reported zero descriptions, references and pending blocks and confirmed settlement before ACPI S5. GPT verification and qcow2 checks passed. The [isolated installation](chronos-integration-01-evidence/final-status.txt) is stopped with the disposable read-only Exchange selection retained.

The drive policy and hosted tests do not establish native resistance to simultaneous name replacement or cross-account attacks. No native second account, writable H, prolonged dual-session contention or live lock recovery was qualified. The security and compatibility gaps preclude a release pass.
