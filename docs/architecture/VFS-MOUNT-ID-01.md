# VFS-MOUNT-ID-01 · Mount identity lifecycle

[Machine results](VFS-MOUNT-ID-01-results.json) · [Evidence checksums](vfs-mount-id-01-evidence/SHA256SUMS)

## Starting point and dependency audit

Clean HEAD 10c643536 followed a4d40cf8a by two evidence/documentation commits (69022c143 and 10c643536). Reviewed [final close](VFS-LIFECYCLE-01B.md), [accounting](VFS-ACCOUNTING-01.md) and its [closure](VFS-ACCOUNTING-01-addendum.md), [cancellation](VFS-CANCEL-01.md) and [timing limits](VFS-CANCEL-01A.md), [storage](STORAGE-CONTRACT-01.md), [errors](STORAGE-ERROR-01.md), [explicit sync](STORAGE-ERROR-01A.md), [fault lab](STORAGE-FAULT-LAB-01.md), [authorization](VFS-AUTH-01.md) and [follow-up](VFS-AUTH-01A.md). No change to those historical results.

```text
StorageCtl caller → syscall (UID 0 + StorageAdmin for mutation)
  → copied request (caller, registration, operation, source or mount token)
  → Ring 3 namespace reservation → leased device and prepared backend
  → Vfs::install_mount → mounts[slot] (path, tag, backend, source, pins)
       ├─ attachment rows → inventory / mountinfo → epoch + local ID
       ├─ anchored stat → slot + incarnation + backend object
       └─ open → private FileHandle → backend open slot → inode
                     ↑
FD → service row (epoch, token) → retention row → shared description
last alias → bounded CLOSE duty → final Arc drop → pin release
unmount → epoch + full tag check → busy/protection checks → sync + settlement
  → remove row and drop backend OR preserve failed/fenced ownership
```

| Source and representation | Dependency and validation |
|---|---|
| [Core](../../sunlight-fs/src/vfs.rs) MAX_MOUNTS, Mount.tag, next_tags, install_mount, resource_census | Historically u16 tags 0…511, initial 0…7, stride eight. Six vacant slots × 64 yielded 384. Publication alone spends a tag. u32 live tag and eight u64 cursors now hold the terminal stride without wrap. |
| Core make_local_handle, split_local_handle, pack_handle, unpack_handle, open, create, exclusive create and retention | Bits 0…4 local slot, 5…20 nonzero local generation, 21…29 low tag, 30…31 reserved zero, 32…54 remaining tag. Compare the entire reconstructed value before backend access, including any noncanonical high bits. Backend-only split rejects out-of-range words. No local generation reuse added. |
| Core mount_info, fat_capacity, unmount_inner, [lookup](../../sunlight-fs/src/vfs/lookup.rs), [MINIX](../../sunlight-fs/src/vfs/minix.rs), [mountinfo](../../sunlight-fs/src/vfs/mountinfo.rs) | Local ID = tag + 1 in u64, also for parent references. Exact ID selects the live backend. Inode IDs remain backend-local. FAT supports only its own identity capabilities. |
| [Attachment](../../sunlight-fs/src/vfs/attachment.rs) and [anchored paths](../../sunlight-fs/src/vfs/anchored.rs) | Device admission and tmpfs preview use the same next_tags and maximum. Rows bind ID, slot + 1, tag / 8 + 1, parent, topology revision and source. Both anchored stat producers use that slot/incarnation pair. [Policy](../../services/vfs_server/src/policy.rs) and [response](../../ipc/src/vfs_rpc/response.rs) preserve u64 fields. |
| [Native attachment](../../services/vfs_server/src/directory/attachment/native.rs), [StorageCtl](../../ipc/src/storage.rs), [client](../../sunlight-utils/src/bin/storagectl.rs) | Publication preflights the largest local ID before lease commit. Bit 63 service, bits 32…62 nonzero epoch, low 32 nonzero ID. Exact epoch decoding on withdrawal. Inventory record stays 160 bytes. Preparation cookies and device leases are separate. |
| [FD table](../../kernel/src/process/fd_table.rs), [publication](../../kernel/src/ipc/vfs_registration/file.rs), [wire](../../ipc/src/vfs_rpc/file_transport.rs), [open](../../services/vfs_server/src/open.rs), [directory](../../services/vfs_server/src/directory.rs) | Kernel u32 handle indexes a service row. Caller, token and epoch identify service state. Directory receipts and open descriptions own private handles. Pending work and cleanup retain their own bounded request and token identities. No packed FS handle in copied requests. |
| [Legacy OPEN](../../services/vfs_server/src/main.rs) | Separate raw compatibility route packs a four-bit kind and 28-bit payload, checks round trip and closes unrepresentable opens with Unsupported. Incoming raw words still require u32. This route cannot represent late mounts. Its metadata and Rust conversions accommodate wider private handles. |
| [Accounting](../../services/vfs_server/src/accounting.rs), [validator](../../tools/minix/settlement.py) | Budget sums remaining installs in currently vacant slots only. A full table reports zero even before exhaustion. Validator recognizes both historical and extended two-protected-mount starts and verifies release ordering. |

## Decision

| Option | Lifetime and active bound | Memory and lookup | Compatibility, migration and ownership |
|---|---|---|---|
| A, extended packed tag, selected | 2³²−1 global IDs, eight slots | +48 B cursors, +4 B per raw handle, direct unpack | Small change confined to private Rust users. Same external epoch, object and lease checks, same retirement and backend interface. Rebuild together. |
| B, separate slot and generation | Eight slots, same public ceiling unless token changes | u32 slot, generation and local word need 12 B before padding. Direct indexing | Rework handle consumers and conversions, still pack external IDs. Independent generation validation possible but redundant here. Same pin and settlement rules for all backends. |
| C, monotonic global ID | Eight slots share full public range, avoids stranded IDs | One counter, 8 B packed reference, scan up to eight or add slot bits | Changes anchored generation and ID ordering, attachment preview, tests and diagnostics. Exact live lookup still required. Wider public lifetime needs epoch or protocol migration. |
| D, token indirection through existing descriptions | Eight mounts, bounded by live tokens and token generations | Extra mapping for directory and non-description handles, extra lookup | Cannot replace public mount IDs for unopened volumes. Additional cleanup and revocation obligations across all backends. More invasive service migration. |

A preserves the existing low word, constant-time handle validation, allocator order and snapshot semantics. The width follows the actual StorageCtl field. A wider counter alone would generate unpublishable IDs. No on-disk, SDK, syscall, IPC version, installer or application change. Rebuild linked Rust consumers of FileHandle. Do not mix private layouts or transfer tokens between boots or service registrations. Deploy the matched system pair via an ordinary generation change. No transparent service restart.

## Capacity and lifecycle

Default and compiled maximum eight. No fixed system partition of the array. Root and the other protected installation occupy two in this configuration, leaving six simultaneous attachments. Enough for the tested desktop and small server topology. Larger server and network topologies remain constrained. At 3,256 B per hosted inline row, 8/32/64/128 rows cost 26,048/104,192/208,384/416,768 B before cursors, paths and dynamic backend state. Increasing this also requires reviewing stack copies, snapshot bounds, eight-entry client walks and device limits. This milestone keeps predictable admission and decouples churn from those costs.

Slots 0…6 each have 536,870,912 incarnations. Slot 7 has one fewer because ID zero is reserved. With slots 0 and 1 protected the total available is 3,221,225,471, approximately 102 years at one installation per second or 10.2 at ten. An exhausted slot stays unavailable. Churn restricted to one vacant slot gets only its own share. No general guarantee for high-rate container churn. No cursor reset in a registry. Once all eligible slots are occupied or exhausted, admission returns TooManyOpenFiles. A new boot establishes fresh scope. Other limits including lease, topology, handle generation, memory and authorization can reject earlier.

| State | Owner, references, operations and exit |
|---|---|
| Reservation | Ring 3 validates target, authorization and available slot under namespace control. No published reference. Duplicate, stale or full requests fail before spending a tag. |
| Initialization | Prepared owner retains source, lease and backend until publication or abort. Failed initialization unwinds under existing device rules. |
| Publication | Serialized install reserves path memory and advances topology before consuming the tag and installing the row. External IDs bind registration. |
| Active / busy | Service handles and directory pins permit authorized operations. Protected removal denied. Open pins yield Busy without retirement. Last close or owner retirement consumes references under existing final-close rules. |
| Preparation | Validate full epoch and ID, protection, pins and backend health. Missing instance cannot select a replacement. Device withdrawal transfers work under existing exclusion. |
| Settlement | MINIX final sync then lease settlement, FAT device withdrawal and barrier policy, volatile tmpfs drop. Controller owns DMA through completion. |
| Fenced / recovery required | Preserve failed barrier or settlement state and mutation restrictions. Device quarantine or unclean withdrawal cannot establish persistent success. Terminal receipt refusal still withdraws the exact service. |
| Retirement / reclamation | Successful removal drops path and backend and decrements count. Only the next cursor persists per slot. No retired row list or idle worker. |

## Implementation and regression evidence

31bab21aa widens the private handle, live tag and cursors. The extension leaves the old low word unchanged, rejects reserved bits and compares before narrowing. ca3a341c5 adds boundary, timing, churn and lifecycle coverage. fdf42d49e removes a native-only shadow binding which overrode volatile detection and would send tmpfs through its unsupported persistent directory sync. Explicit tmpfs sync still reports Unsupported. FAT and MINIX retain their previous barrier paths. 81db7a614 adds the opt-in self-test, FAT32 client and trace checks. The kernel build script tracks a qualification environment variable. No new syscall, diagnostic mutation authority, fallback or runtime kernel responsibility.

[Hosted commands and results](vfs-mount-id-01-evidence/hosted.txt) · [Diagnostics](vfs-mount-id-01-evidence/diag) · [Cost observations](vfs-mount-id-01-evidence/cost.txt)

Offline x86_64-unknown-linux-gnu tests ran serially by profile with the original fixtures. Compared sorted executed names with multiplicity against VFS-AUTH-01A. All 1,057 prior executions retained, 1,059 passed across 1,058 names with two additions. FS 166, IPC 209, server 117 plus three explicitly ignored service fixtures run separately, MINIX 4, writable 24, heap 1, FD 25, registration 167, block 78, compatibility 34, FAT 31, VirtIO 38, release storage trace off/on 1 each, UAC 30 and kernel capability 130. Diagnostics 26/26. Restored test-generated FD lockfile version changes before staging. Final-close pressure, reserved cleanup, retry, terminal withdrawal, orphan fencing, failed allocation, credentials and descriptor alias tests remain included.

[Hosted lifecycle tests](../../sunlight-fs/src/vfs/storage_tests.rs) run 100,000 ordinary tmpfs attach/open/busy/close/retire cycles on a single registry with two protected mounts, then seven capacity and replacement installations. Peak eight, final two, zero handles and initial name charge. A stale reference with identical low bits after 64 incarnations and extra upper bits cannot select the replacement. Two FAT fixtures retain 448 and 384 iterations respectively by placing the cursors at their final 64 legal generations. They verify terminal rejection, unchanged remaining budget, stale close, busy pins and the largest ID 4,294,967,295. IPC tests round-trip 512, 513 and the maximum, reject the wrong epoch and reject maximum + 1.

### Release timing and footprint

400 samples per build of the same NullDevice fixture. Each cell gives p50 / p95 / p99 in ns. Run `cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-fs --release --lib mount_registry_cost_sample -- --nocapture`. For the earlier comparison only the timing test was appended to 10c643536. Selection measures the vacant-slot scan and next tag read. Publication includes tmpfs creation, target validation, path allocation and insertion. Lookup measures private unpack and validation. Retirement excludes close. Timings include clock overhead, a changing host workload and different slot progression as the old slots retire. No speedup claim.

| Hosted operation | Original | Extended |
|---|---:|---:|
| Selection | 22 / 24 / 40 | 21 / 23 / 23 |
| Publication | 1322 / 1341 / 1401 | 1307 / 1390 / 1447 |
| Lookup | 21 / 22 / 23 | 22 / 23 / 24 |
| Retirement | 28 / 30 / 54 | 27 / 29 / 30 |

Hosted inline registry 26,088 → 26,136 B, eight cursor words 16 → 64 B in total, inline row unchanged. Private handles 4 → 8 B. Alignment and aggregate sizes depend on the embedding type. Native requested heap and controller memory are separate measurements. No worker, timer or polling added to ordinary operation. Native measurements below include real storage, scheduling, IPC and serial diagnostics.

## Installed candidate and reproducibility

[Build](vfs-mount-id-01-evidence/build.txt) · [Staging](vfs-mount-id-01-evidence/final-build.json) · [Deployment](vfs-mount-id-01-evidence/deployed) · [Baseline](vfs-mount-id-01-evidence/initial.txt) · [Installed inspection](vfs-mount-id-01-evidence/installed.txt)

Only clean 81db7a614ec0724de8b675abbb37849197754846, build 40e5ec4aad385bed85487e7b817e0c214bb187ecc734239528ef1e990d32ba1d, generation 5 of .vfs-lifecycle-01.mountid counts. The first generation 4 trial on ca3a341c5 exposed the lack of an empty FAT target. The configured /mnt contained minix-test and mkdir returned read-only. Excluded its entire workload, including its 30-minute run. A preliminary build overlapping hosted builds also had a different ELF and was never deployed. No reproducible binary claim.

Networkless TCG, BIOS, two CPUs, 4 GiB, VM 33322da4-9377-4aef-a40a-660c2230977d, installation 1431a452-6a67-413b-bf3d-4af52f511d4c. New qcow2 delta above the stopped storage-contract and accounting layers. Separate from authorization and storage-error generation 5, daily VM and VMware. Disposable guard and MINIX media from the accounting fixture. Before testing 182 GiB available. System IDE disk directsync, guard read-only. Parent 3 source 4 uses legacy VirtIO. QMP records direct I/O, effective writeback and no-flush false. MINIX partition UUID 87F4AE80-8AA5-4F51-894F-8EA307C48902 starts at 2048 for 16,384 sectors. Independent Linux native3b is the matching 14-inode baseline. Earlier exploratory contract and native3a inspections expected files absent in this fixture and were discarded without repair.

Reproduction uses the dedicated stopped overlay with the verified installation and environment from build.txt. Run [build.sh](vfs-mount-id-01-evidence/build.sh) from the clean repository with fresh staging, retain the resulting staging.json as final-build.json and use [deploy](vfs-mount-id-01-evidence/deploy) only in the matching isolated branch. Run [offline](vfs-mount-id-01-evidence/offline) with a fresh label and native3b while stopped. The [FAT launch](vfs-mount-id-01-evidence/launch-fat) and [MINIX launch](vfs-mount-id-01-evidence/launch) run from the private dev directory under running.lock. QMP drives normal root TTY input. Compare dev.sh version before counting workloads and archive serial.log before each new boot. The hashes come from the build, installed ESP verification and boot markers. No independent live memory measurement.

### Native tmpfs and capacity

[Service self-test](../../services/vfs_server/src/accounting.rs) runs only under the opt-in lifecycle, MINIX_RW and MOUNT_ID_TEST configuration. It creates seven empty root-owned fixture directories in the service namespace. The actual mounted owner stages, publishes, opens, checks Busy, closes and withdraws tmpfs 10,000 times before admitting external clients. These are native Ring 3 attachment transactions, distinct from StorageCtl operations. It fills the six vacant slots, checks TooManyOpenFiles for the seventh, removes one, admits a replacement, releases all six and checks protected rejection for IDs 1 and 2. Live count 2 → 8 → 2. Initial and final handle count zero. The six paths add 38 B at full occupancy, 171,403 → 171,441 → 171,403 B. The per-cycle assertion checks the baseline after each ordinary retirement. The test directories remain, adding 44 name bytes in this qualification image. No resetting counters. 10,007 retirements leave 3,221,215,464 available with slot 2 next ID 80,019. The principal boot took 1,470 ms for the 10,000 cycles. Full occupancy with eight physical devices was not tested.

### Native FAT32

[Boot](vfs-mount-id-01-evidence/fat-version.json) · [QMP](vfs-mount-id-01-evidence/fat-live.json) · [Receipts](vfs-mount-id-01-evidence/fat.txt) · [Before](vfs-mount-id-01-evidence/fat-before) · [After](vfs-mount-id-01-evidence/fat-after)

Separate boot with an aligned disposable GPT FAT32 extent, 129,024 sectors at 2048, label SUNAUX and KEEP.TXT containing `mount-id-fixture` plus LF. The first proposed image length was unaligned for direct I/O and QEMU rejected it before boot. Fresh aligned media preserved the extent. Use `storagectl mount 4 /mnt/fat`, `storagectl mounts`, `storagectl minix 4 fatcycles` (the existing qualification client dispatch), then inventory and shutdown. 200 remounts in 8,880 ms, 200 directory listings, ordinary reads, fstats and busy refusals. 201 settled device leases, 201 empty detach snapshots, 200 pinned attempts. Requested heap back to 192,166 B, with 312 B released after file access and 32 B on the last unopened attachment. Unmount exercises ordinary device settlement. This run made no FAT writes. The full disk, FAT extent and file hashes match after shutdown, fsck.fat -n clean. No cross-volume publication credit. Exclude these counts from the MINIX boot.

### Single-boot MINIX and endurance

[Focused identity](vfs-mount-id-01-evidence/focus-version.json) · [Final identity](vfs-mount-id-01-evidence/end-version.json) · [Device configuration](vfs-mount-id-01-evidence/end-live.json) · [Serial excerpts](vfs-mount-id-01-evidence/main-receipts.txt) · [Full trace analysis](vfs-mount-id-01-evidence/main.json)

On the same boot as the 1,470 ms tmpfs run, execute the following from the root console. Check the focused run and generation before starting mountlong.

```sh
storagectl mount 4 /mnt/minix-test
storagectl minix 4 mountids
storagectl minix 4 mountlong
storagectl minix 4 detach
storagectl mounts
shutdown
```

| Phase | New installations | Elapsed guest ms | Paired workloads |
|---|---:|---:|---:|
| tmpfs churn | 10,000 | 1,470 | 0 |
| tmpfs capacity and replacement | 7 | — | 0 |
| Initial writable MINIX | 1 | — | 0 |
| Focused writable remounts | 500 | 39,720 | 100 |
| Continuous writable remounts | 5,680 | 1,800,030 | 5,680 |

**16,188 runtime installations and retirements in one boot**, 16,190 identities including protected rows. No reset. MINIX IDs 80,019 through 129,459 in steps of eight. Occupancy three during persistent access, two after detach, empty external inventory. Remaining vacant-slot budget 3,221,209,283. This is a demonstrated lower bound on churn and a calculated remaining budget. Numerical exhaustion was tested only on the host.

Each paired workload overlaps a child holding an unlinked file with parent file and directory work including replacement, rename, truncate and synchronization. Across the two persistent phases the trace verifies 5,780 pairs, 11,560 busy refusals and 57,800 extra open/fstat/close checks. Busy attempts leave the original binding live. No unexpected MINIX storage failure or fenced release observed.

Run `python3 tools/minix/settlement.py target/mid02/main.serial target/mid02/end-version.json --mount-ids` on the retained local trace. The evidence includes the trace digest, extracted milestones, samples and validator output. All 6,181 sequential leases settled. No remaining test handles, inode references, orphans, staged sectors or retained path capacities. Four unrelated global handles at release. Settled inventories show zero service rows, references, file and stat slots, detached duties and pending closes. Two CLOSE acknowledgements reported EBADF immediately following storagectl reaping (PIDs 44 and 145), alongside 82,629 successful acknowledgements. Temporal association alone does not establish cause. Neither left a cleanup obligation. At ACPI S5 descriptions and references were zero, parent 3 Vacant with no lease, mappings, pending blocks, transport work, flush obligation or retained data. The controller retained its 20,480 B reserve.

Every MINIX release returned to **192,166 B** requested heap. Drops of 1,071 B occurred 5,780 times and 1,015 B occurred 401 times. The 56 B difference tracks orphan work. Compared with 192,058 B historically, the 108 B increase is consistent with 48 B of cursors, two root/cwd pairs growing by 8 B each and 44 B of fixture names. Ready heap increased by 100 B to 188,555 B. This is a size reconciliation, without independent tracing of every allocation.

[Idle](vfs-mount-id-01-evidence/idle) and [minute samples](vfs-mount-id-01-evidence/monitor) record timestamp, clock ticks per second, QEMU PID with user and system ticks, and host uptime. The latter include latest progress, release, inventory and serial tail. Idle 286 ticks over 10.01 s gives 28.6% of one host core. Endurance 250,229 ticks over 1,802.13 s gives 138.9% across QEMU threads. These include TCG and tracing. No matched historical idle sample or native per-operation latency percentiles. Host microbenchmarks isolate registry work from persistent synchronization.

### Offline and cold verification

[After endurance](vfs-mount-id-01-evidence/main.txt) · [Cold launch](vfs-mount-id-01-evidence/launch-ring) · [Identity](vfs-mount-id-01-evidence/cold-version.json) · [Readback](vfs-mount-id-01-evidence/cold-receipts.txt) · [Settlement](vfs-mount-id-01-evidence/cold.json) · [After cold shutdown](vfs-mount-id-01-evidence/cold.txt) · [Backing hashes](vfs-mount-id-01-evidence/base-after)

Preserved the disposable image and inspected the stopped system with qemu-img check, GPT and manifest verification, five ESP file hashes and read-only FAT checking. Extracted MINIX was checked without repair by fsck.minix -f and the independent Linux native3b reader. Before and after, 14 allocated inodes, 14 data zones, zero indirect zones or zero-link inodes. The 18-byte keep.txt (100644, root) and alias, directory and Unicode fixtures survived. Metadata changes can change the raw digest. Both backing layers retained their original hashes. The guest is stopped.

**Cold-start limitation.** Two ordinary retries, a CPU affinity trial and a single-threaded TCG trial reached the correct payload and passed tmpfs but showed `SE admit 1 1 0 5 52` without a traced begin and failed to open /etc/fstab before a persistent lease. See retry-needed, retry2, affinity and single receipts and version files. The same symptom appears in [earlier controls](vfs-accounting-01-evidence/control-failed.txt) and VFS-AUTH-01A. QMP stopped stalled trials when orderly shutdown was unavailable. The test disk remained byte-identical across those attempts. An exploratory instruction-count trial never showed serial kernel entry and earns no credit.

A fresh two-vCPU TCG boot on the same disks and build used a 4 MiB QEMU serial ring drained through QMP and -no-shutdown for final capture. Successful root TTY mount, `storagectl minix 4 check`, detach and shutdown verified persistence and settlement through S5 before QMP exit. Logging causality remains unknown. Credit covers eventual cold readback after orderly shutdown only. Boot reliability, crash consistency and physical power loss remain unqualified.

## Mandatory gates and admission

| Gate | Decision | Scope |
|---|---|---|
| Existing identity architecture audit | PASS | Source and dependency audit above |
| Architecture alternatives | PASS | Four options evaluated |
| Selected identity representation | PASS | Existing external field bound |
| Active capacity policy | PASS | Eight rows, two protected here |
| Cumulative scalability | PASS | 100,000 hosted cycles and native evidence |
| Registry capacity reclamation | PASS | Full refusal and replacement |
| Identity lifetime contract | PASS | Stale tags and terminal boundary |
| ABI and IPC compatibility | PASS | Matched deployment and wire tests, legacy raw limit retained |
| Shared filesystem integration | PASS | tmpfs, writable MINIX v3, read-only workload on FAT32 |
| Resource accounting regression | PASS | Stable released heap and controller reserve |
| Final-close regression | PASS | Hosted failure paths and native settlement |
| Existing authorization preservation | PASS | Existing conformance and legitimate mounted operations only |
| Native single-boot scalability | PASS | 16,188 retired |
| Focused endurance | PASS | Continuous 1,800,030 ms on final generation |
| Independent offline integrity | PASS | Read-only checks and eventual cold readback |

**Mount identity scalability PASS. Previous 384-installation ceiling resolved.** Final-close remains CLOSED, accounting CLOSED (15/15), storage contract PASS (14/14), VirtIO implementation audit PASS. Storage-error remains BLOCKED (10/14), native cancellation BLOCKED, authorization BLOCKED and MINIX-04 BLOCKED. No credit for future drivers, untested filesystems, general authorization, fault or cancellation campaigns, or integrated MINIX admission. MINIX remains experimental. Installer defaults unchanged.
