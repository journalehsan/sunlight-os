# SUNLIGHT-STORAGE-PERSISTENCE-01 — 19 December 2026

**Withhold production approval.** An ordinary native application overwrote an existing FAT32 file, synchronized it and recovered the exact bytes after an ordinary shutdown and reboot. Creating a new file, renaming an existing one and creating a directory on that same mount were refused. A successful overwrite does not qualify an application that saves through a temporary file and rename. MemoryDB still cannot initialize durable state.

[Machine results](sunlight-storage-persistence-01-results.json) include native calls in order, hashes, health and historical references. Evidence paths below are under `target/storage-persistence-01/` unless specified. Tree base ffd522f021617fa53af69868b08b4edcbecbf00f with incoming modifications; no production edits. Release build verification and runtime qualification are separate: guests used the retained IDLE-03A ordinary event image matching IDLE-03C final1, SHA-256 aa85fcbfb63199668190645a70b580d0b54f2b7ea66acf71e8712d1a62f703f9. No claim that the newly built ELF was booted.

## Live ownership

```mermaid
flowchart TD
  A[Native app or MemoryDB] --> L[sunlight-libc]
  L --> K[Kernel FD table and authenticated copied requests]
  K --> V[Ring 3 vfs_server: namespace, policy, descriptions]
  I[Bootstrap RAMFS entries] --> T[VFS root tmpfs]
  V --> T
  V --> F[VFS FAT32 metadata and file operations]
  F --> D[Leased block adapter]
  D --> B[Kernel VirtIO queue and DMA]
  D --> U[Admitted USB volume and transport owner]
  S[sunlight-sm scoped grants] --> U
  B --> P[Disposable disk]
  U --> R[Removable medium]
```

Follow [ownership boundaries](ownership-boundaries.md), [root cutover](../filesystems/vfs-coordinated-production-root-cutover.md) and [KV migration](../filesystems/vfs-persistent-kv-migration.md) over older kernel-VFS descriptions in [runtime storage](../storage/runtime-storage.md). Source paths below are repository relative.

* Native libc owns application buffers and converts syscall results. Kernel descriptor slots, caller identity, epochs, copied requests and continuations connect to the service. The service owns live path traversal, mount identity, metadata, open descriptions, shared offsets, backend handles and authorization. Event receive changes when the owner runs, not which backend acknowledges a write. See sunlight-libc/src/lib.rs, kernel/src/arch/x86_64/syscall.rs, services/vfs_server/src/{main,open,directory}.rs.
* RAMFS supplies bootstrap content, not a writable disk. VFS seeds the mutable RAM root, excluding private /state descendants on the relevant path. Tmpfs owns inodes, pages and directory entries; kernel page backing or reclaim does not confer restart durability. FAT owns on-volume chains, directory entries, lengths, timestamps and filesystem bookkeeping. File data traverses backend sector buffers; adapter or device caching is below the application. A kernel bounce buffer is transport state, not an authoritative copy of a saved file.
* [Storage manager](../storage/SUNLIGHT_SM_STORAGE_MANAGER.md) describes the narrow path broker. services/sunlight-sm/src/main.rs dispatches whitelisted requests; block.rs binds grants to authority, attachment and scope. It is neither the namespace owner nor a universal write proxy. Kernel discovery validates extents and leases; services/vfs_server/src/directory/attachment/native.rs performs retained attachment and device calls (read 0x101, write 0x102, flush 0x103). The VirtIO owner manages hardware submissions, completion and pinned memory. Sector completion does not imply a stable-media barrier.
* Kernel xHCI mass storage and the opt-in shared Ring 3 controller owner are separate configurations. The latter supports HID and BOT storage, with diagnostic read-only access distinct from registered VFS volumes. Authenticated grants, generation, media admission, write consent and app access remain separate. Committed USB operations check availability/lease; read-only volumes reject writes, uncertain write/flush and unclean retirement cannot earn clean persistence credit. See [USB qualification](../drivers/hw-usb-11b-2a-2-qualification.md) and [ownership](ownership-boundaries.md). No new USB, physical-media or removal qualification.
* kernel/src/main.rs selects an eligible partition as partition media (normally /mnt), a primary superfloppy as /boot, or legacy /state only with build-time SUNLIGHT_TRUST_LEGACY_STATE=1 **and** SUNSTATE at the label check. Protected publication requires successful lease preparation and commit. Ordinary BOOT and MEDIA produced protected /boot and secondary runtime /mnt. Runtime mount authority below /mnt cannot promote a label to trusted state. Private user storage and protected service logs are separately authorized. /tmp and ordinary RAM home data are volatile. Live-session KV success does not establish /state/sunlight-kv/{kv,broker}.store recovery. Earlier dedicated trusted KV two-boot evidence applies only to that configuration.

## Operation contract

| Native operation | Bootstrap RAMFS | Live tmpfs | Leased FAT32 including state when authorized | SunFS |
|---|---|---|---|---|
| Open/read/list | Seed source | Yes | Yes, subject to policy and lease | No ordinary mount |
| Create/write | No disk writes | RAM acceptance and filesystem completion | Existing write returns completed byte count; creation policy separate | Offline lab only |
| Close | No durability | Release reference | Release handle; no implicit sync promise | No live FD |
| File sync | N/A | Unsupported | Writable non-directory handle; backend sync invokes device flush | No native contract |
| Directory sync | No | EIO | EIO through native syscall even though FAT has backend sync_dir | No live route |
| Rename | No mutable seed | Same-mount policy checks | Backend supported, native /mnt refused here | Lab semantics only |
| Truncate | No | Writable regular file, clear contents | Backend zero-length operation; writable handle required | Lab only |
| Mkdir | No | Yes under writable parent | Backend supported; /mnt refused, protected state scoped | Lab only |
| Unmount | N/A | Root retained for session | Authorized withdrawal of eligible mount; protected boot mounts reserved | N/A |
| S5/restart | Re-seed from image | Changes lost | Clean sync and release before S5; observed existing-file recovery | Unqualified |

SunFS format codecs and the simulator are separate from sunlight-fs/src/vfs.rs backend dispatch. The [proposal](../sunfs/README.md) and [block contract](../filesystems/sunfs/sfs-5b1-native-block-contract.md) do not establish live application support. USB inherits filesystem semantics only for an admitted mount and a provider capable of the required barrier.

A positive write covers the reported count, not necessarily the whole buffer. Tmpfs has no device stage. For FAT, completed filesystem writes can still depend on volatile lower caches. Check write, file sync and close separately. In sunlight-fs/src/vfs.rs and sunlight-fat/src/{fat.rs,fat/write.rs}, sync preserves barrier errors; an error after modification can latch uncertainty. Rename publishes the destination and flushes before deleting the source, then flushes again; both names may survive interruption. No cross-mount atomicity or general crash guarantee. Truncate clears the entry and barriers before freeing the old chain. Mkdir modifies namespace metadata; success alone supplies no native directory barrier. Truncate and explicit administrative unmount were source-reviewed, not exercised by the probe.

Normal withdrawal prepares and checks ownership, outstanding references and synchronization before release. In seeded and verify, PowerCtl via S5.ELF produced zero descriptions/references, synchronized and released leases 1 and 2, then service settlement, both parents Vacant, no pending blocks, mapping users, transport or flush and no unresolved state before ACPI S5. Retained boot DMA 20,480 bytes per parent, reclaimed zero. A successful S5 is not proof of recovery without rereading the medium.

## Native restart evidence

PC BIOS KVM2, 2048 MiB, VirtIO, root Terminal, fresh 64 MiB FAT32 BOOT/MEDIA per cohort, snapshots disabled for persistence. See boot.py, seed.py, nested.py, probe/src/main.rs, nested/src/main.rs, each run's serial.log, results.json and health.json. Harness PASS means completion and health; individual operations can fail. The verify argument suppresses all probe mutations. audit.py checks native receipts against independent closed-image mtype bytes, SHA-256 and read-only fsck.fat.

| Evidence | Outcome |
|---|---|
| first | /mnt/FIRST.BIN O_RDWR\|O_CREAT → Failed; stat/open and update without create → NoEntry. Rename with absent source and mkdir AUDIT → Failed. Child creation/list → NoEntry; root list 6. S5 passed. |
| second | Same first image, ticks/periodic missed harness clock admission before probe. Harness stopped guest without S5; excluded and retired pair. |
| deep | Pre-existing /mnt/WORK enumerated dot and dot-dot. Missing-file create, rename and mkdir again Failed; no child. Clean S5. |
| seeded | Host seeded FIRST.BIN with 4096 Z bytes. Open flags 66 returned fd 3. Wrote 4096 A, file_sync and close OK, reopened FNV-1a 653848005. Rename to FINAL.BIN → Failed; original intact. O_RDWR wrote 4096 B, sync/close OK, reopened FNV 833658309. Mkdir Failed; child NoEntry. List 8, including FIRST.BIN and WORK. |
| verify | Same seeded raw files via symlinks, independent new guest. FIRST.BIN 4096 B, FNV 833658309; both boots stat (size,uid,gid,mode,type,links) = (4096,0,0,33261,1,1). FINAL.BIN and AUDIT/ITEM.BIN NoEntry. List 8. Both S5 exits zero. |
| /tmp control | Create/write A, rename, update B, mkdir AUDIT, create ITEM.BIN with 4096 C (FNV 2304011717), close/reopen OK. Mode 33188, uid/gid 0, type 1, one link. List 5 and child list 1. File sync Unsupported. After reboot all probe names absent; root list 3. |

Closed FIRST.BIN SHA-256 725bcd6c66d02acf6ebeab9c92410e010ea22e336876256aaf05a211f4ce1902. MEDIA SHA-256 8a080a1fe38b74858e2bfa27b2019c084671996092b2f66369b3fb70958f0020 after each shutdown. Read-only FAT check: 9 files, 3613/129022 clusters, exit zero. No evidence for close-only durability or successful creation of a persistent file by this caller.

All tested directory syncs returned Failed. Native sys_dir_sync validates the string then returns EIO (5), without consulting the backend. Elsewhere libc Failed can mean either generic failure or EIO; no raw errno inferred. NoEntry is ENOENT (2). See [earlier /mnt policy analysis](../apps/helios-git-persistent-storage-semantics.md): mutation_leaf checks the parent, authorize_write applies ordinary user policy even for root, with scoped exceptions. Existing file writes and namespace changes have distinct checks. These refusals are consistent with limited authority; neither device failure nor exact rejection site proved. Do not broaden permissions to pass this fixture.

## MemoryDB compatibility

[IDLE-02](sunlight-idle-02.md) p2 recorded initial lookup ENOENT (2), then mkdir 0700 EACCES (13). The fresh ordinary boots again logged Access and suspended startup. /state belongs to the VFS RAM root here, without an attached trusted volume. In target/idle-02/trustedFresh and trustedExisting the primary trusted FAT leases committed before startup. Fresh mkdir still failed: directory.rs passes Actor::User even for uid 0; service state needs scoped authority. Precreation moved failure to dir_sync /state/wiseowl-memorydb → Failed (EIO 5). This is independent of admission and of the directory's existence.

wiseowl-memorydb/src/bin_parts/wiseowl-memorydb-native-body.rs requires durable directory preparation, staging, file synchronization, publication and directory barriers for identity and database recovery. Neither ordinary nor precreated trusted configuration meets that contract. No readiness, identity adoption, permission exception or volatile replacement. Parking on a private endpoint until restart solved CPU consumption only. Hosted restart fixtures do not qualify native storage.

## Media

players.py reused the existing app harnesses with ordinary S5 and unchanged binaries. The native file probe separately opened every listed FAT source, read sequentially through EOF, sought to zero, reread 16 bytes, closed, reopened and closed successfully on seeded and verify. Host extraction agreed with both native FNV values; SHA-256 in ledger. These seek receipts are not player UI seek tests.

| Source | Bytes / FNV-1a | Player result |
|---|---|---|
| WAV | 1152044 / 3864654022 | Melody Mina visible, playback and EOF twice |
| Ogg Vorbis | 11869 / 3501816581 | Same |
| MP3 | 145197 / 2766326397 | Same |
| MJPEG AVI | 430092 / 64202392 | Timed MJPEG WIDE.AVI as MAIN.AVI, 640×360/30, EOF 150 and cleanup twice |

audio ran WAV, OGG, MP3 twice in one guest, closing and waiting for process cleanup each time. video and relaunch used separate fresh guests with target/media04b/original.elf. All three reached settlement and S5. No source error or player media-error observed. Decode and initialization evidenced by playback progress, not a physical audio or pixel-fidelity test.

## Prior evidence and incident disposition

Reviewed [02](sunlight-idle-02.md), [03](sunlight-idle-03.md), [03A](sunlight-idle-03a.md), [03B](sunlight-idle-03b.md), [03C](sunlight-idle-03c.md) and companion ledgers. Polling, tick blocking and event delivery are distinct. Retain quiet event median/P99 0.621/2.228 ms versus polling 0.685/4.467; old 23.17 ms tail open. 03C final1 settled VFS **0.277%**, MemoryDB **0.000%**, guest **8.988%**. No new latency claim.

Paths in this table relative to target/idle-03c. ISO SHA-256 prefixes identify distinct builds; full delayed hashes in ledger. Diagnostic release evidence is not ordinary release evidence.

| Artifact and operation | Application and storage outcome | Health and uncertainty |
|---|---|---|
| pending1, device1 event trace edb13315c388, FAT concurrent S5 | Each had three reads and one write outstanding across entry. All accepted completed, 12,288 changed bytes verified each, clean FAT checks. | Both settled and exited zero. No proof of outstanding hardware sector at entry. |
| ordinary bef9435ba90f polling and candidate c6b26b898d3b event, cloned SUNSTATE/SUNAUX | Both stopped at mkdir /state/users/0 exit 11. Protected /boot, runtime /mnt, no protected /state. KV worked in session, absent from closed state images. | S5 both. Failed intended topology, no demonstrated loss of an acknowledged trusted write. Native final1 NoEntry is separate from shell exit status. |
| device2 event edb13315c388 and delay-poll f7f21cc1d4ef, historical delayed FAT writes | PID 3 kernel panic vfs_n1i_test.rs:50, write did not settle, DMA pinned. Completion and durability unknown. | Before shutdown, both guests lost, fixtures retired. Separate unresolved reliability blocker; no delay or panic replay. |
| alias-loaded-traced edb13315c388 FAT concurrent AVI launch | Io(Failed), exit 101 before playback. No failing operation trace. | Application failure, no kernel panic established, no clean shutdown credit. alias-loaded2 passed 150 submissions; cause open. |
| 03B live-kvm/vl30r, frame 22 | 79.835 ms interval, source IO measured zero, wait to publish 74.838 ms | Timing outlier during completed playback, no specific storage error identified. |

## Regression and decision

checks.sh and separate.sh logs: host filesystem 147, FAT 26, block 78, sm 6, MemoryDB 86, media 38, audio 36 passed. SunFS library selected zero; codecs integration passed 12. The additional host SunFS namespace suite entered its simulated crash/fault matrix contrary to scope. Stopped that process, excluded the incomplete lab run; no guest injection or production disk involved. VFS 109 passed, retained boot_root_seed_precedes_registration_and_writable_service_publication failure at file_channel.rs:111 (None unwrap). Unfiltered libc stopped with two secret_store tests stalled; skipping three as in 03B gave 126 passes and one dirent empty-stream errno mismatch (5 vs 123), then 127 passed serially. Parallel discrepancy open. Combined service build had conflicting allocators; separate release builds as in tools/build.sh passed for VFS and sm, as did ordinary release kernel. No full green regression claim.

| Gate | Assessment |
|---|---|
| Event idle correction | Retain; ordinary CPU and progress pass. |
| Ordinary filesystem | Partial: tmpfs workflow and FAT reads/updates pass; no general save qualification. |
| Restart | Pass only for synchronized existing FAT data plus S5. Protected state remains unqualified on both implementations. |
| Directory support | Volatile mutations pass. FAT caller restrictions and missing native barrier limit durable workflows. |
| MemoryDB | Blocked independently by provisioning, authority and sync. |
| Multimedia | Ordinary access and replay pass; loaded failure remains open. |
| Storage reliability | Withhold approval: unresolved settlement panic on both implementations. |
| Historical disposition | Preserve failures, including regression discrepancies. No common cause or event-specific defect established; new ordinary operations were not paired polling comparisons. |

Prioritize safe write settlement and DMA ownership first. Then qualify trusted provisioning, scoped service authority and real directory synchronization with native two-boot identity recovery. Separately capture exact namespace rejection and loaded media request errors and resolve regression discrepancies. **IDLE-04 may proceed independently only as diagnostic observation** of background activity, keeping failed-startup CPU separate from healthy readiness. This revises the earlier blanket hold only for diagnostics; no production gate waived. IDLE-04 not started.
