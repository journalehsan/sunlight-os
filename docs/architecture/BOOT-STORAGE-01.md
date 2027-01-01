# BOOT-STORAGE-01 · Installed boot and storage admission

[Machine results](BOOT-STORAGE-01-results.json) · [Attempt ledger](boot-storage-01-evidence/ledger.json) · [Checksums](boot-storage-01-evidence/SHA256SUMS)

## Finding and correction

A test running inside the first real file syscall could spend that request's entire queue budget before publication. This was specific to builds with `SUNLIGHT_VFS_LIFECYCLE_TEST=1`. The two ordinary baseline boots succeeded. Adding host UART write tracing to a diagnostic build reproduced the guest failure with an explicit expiry record.

| Guest event, diagnostic generation 6 | Observation |
|---|---|
| Device and namespace | Parent 3 retained, two protected mounts, root stat valid, init launched storagectl |
| First file call | Scheduler lock held, isolated runtime exercises 200 rounds, 13,000 valid CLOSE acknowledgements plus stale and copy-failure cases |
| Calibrated elapsed time | 9,030,168,952 → 14,792,986,831 ns, or 5.763 s. Scheduler mirror still at tick 902 |
| Copied OPEN | Epoch 1, request 1, op 0, PID 5, incarnation 52. Queued with start 902 |
| First expiry | Tick 1479, delta 577 against 500 allowed, dispatched=false |
| Visible failure | No service begin. OPEN failed, storagectl returned 1 and init withheld ordinary services. ACPI request did not achieve S5 within 45 s |

The BSP timer in `kernel/src/arch/x86_64/interrupts.rs` advances the [timekeeper](../../kernel/src/timekeeping.rs) from calibrated elapsed nanoseconds. [Scheduler::tick](../../kernel/src/sched/mod.rs) catches its mirror up under serialization. The [file channel](../../kernel/src/ipc/vfs_registration/file.rs) stamps a publication with that mirror. Previously `file_call` ran [run_once](../../kernel/src/ipc/vfs_registration/close_qualification.rs) first, under the same scheduler serialization. The synthetic runtime was separate, but the elapsed time was shared. Catch-up at the next opportunity could immediately fail the real request in `expire_files`. A wake hint cannot make expired work pullable. No device request, backend failure, lost completion, fstab parse or mount rejection is needed to explain this trace.

Commit 129f9cc2e adds two bounded observations in lifecycle builds, one fixture timing record and a conditional first-OPEN expiry record. Commit e6e6e0549 moves the same workload to kernel initialization after IPC setup and before creating init. No live user request can span it. The scheduler, timer, IPC protocol, timeout, storage driver, registration, fstab and service policy are unchanged. The fixture still performs every assertion and prints every acknowledgement. The cost of the new observations is two clock reads and one summary on success, plus at most one expiry line for this first request. The measured fixture interval includes the synthetic logging and excludes its own summary. Individual probe time was not isolated.

The hosted test `first_fstab_open_budget_starts_after_isolated_boot_work` replays the observed clock pair, checks EIO before pull and verifies that fresh work is still pullable one tick before the deadline. The installed control verifies placement independently. The correction removes the confirmed cause in the qualification build. It does not certify every possible stall under arbitrary host load.

### Historical comparison

Reviewed [authorization](VFS-AUTH-01A.md), [mount identity](VFS-MOUNT-ID-01.md), [close](VFS-LIFECYCLE-01B.md), [accounting](VFS-ACCOUNTING-01-addendum.md), [storage](STORAGE-CONTRACT-01.md) and [DevVM](sunlight-devvm-01.md). Between c75bcf9c8 and the starting clean HEAD 3d161e92d the changes were confined to Prism, Terminal storage client code and its documentation. No boot path change was found.

* [AUTH failed boot](vfs-auth-01a-evidence/failed-boot.txt) used a different ELF and resource digest. [Accounting control](vfs-accounting-01-evidence/control-failed.txt) shows the same first-OPEN symptom. The historical `cannot open` path maps any open error to -5. Two copies of the diagnostic come from debug and output reporting. They do not prove two OPENs.
* The four generation 5 file-serial failures were [retry](vfs-mount-id-01-evidence/retry-needed-receipts.txt), [retry 2](vfs-mount-id-01-evidence/retry2-receipts.txt), [affinity](vfs-mount-id-01-evidence/affinity-receipts.txt) and [single-thread TCG](vfs-mount-id-01-evidence/single-receipts.txt). All completed the mount test. The meaningful difference from the successful main and ring boots is after admission, at the missing begin **plus** explicit open failure and admission stop. Historical logs lacked expiry ticks, so the common cause is a supported inference for those individual boots. The instruction-count trial lacking kernel output remains indeterminate.
* The original [ring launch](vfs-mount-id-01-evidence/launch-ring) also used -no-shutdown. Its 4 MiB ring needed QMP draining. A ring may overwrite earlier evidence, and file output entails synchronous host handling of UART traffic. Host tracing adds per-write work. Neither capture backend is a readiness signal. CPU affinity, thread scheduling and host load were not held fixed historically. No inference of guest failure from a missing line alone.

## Installed dependency graph

Paths below are relative to the repository. Arrows mean a prerequisite for the indicated operation. Creation and registration have weaker conditions than use.

```text
BIOS → IDE ESP → Limine → kernel _start + SUNRES01
  → memory, clock, IRQs, block discovery/registry → SMP, scheduler and IPC setup
  → isolated lifecycle fixture (opt-in) → create init, vfs_server, tty_server
  → enter_first_process
       ├─ init → nameserver + spawn endpoint ← register VFS and TTY
       ├─ tty_server → login surface (keyboard and session services still needed)
       └─ vfs_server → inventory → seeded root + Downloads → retention bind
                       → poll retention, stat and copied files
init root_metadata validated ← authenticated Ring 3 reply
  → protected FAT handoff when required → storagectl fstab
       → read root configuration → resolve inventory → prepare, commit, publish
       → child exit 0 → init service list → sunlightd dependencies → sessiond
              ├─ TTY account session → sshl → ordinary storage operations
              └─ Desktop session → Vortex ready + Display activation
       → failure → init drains nameserver, ordinary admission stopped
```

### Dependency and failure matrix

| Component and owner | Prerequisite and operational proof | Notification, limit, failure and recovery |
|---|---|---|
| Firmware, Limine, kernel entry | Selected BIOS disk, verified GPT/ESP, Limine config, ELF and indexed resources. `kernel/src/main.rs::_start` consumes boot responses | BOOT, BOOT-SOURCE and DEV markers. No service timeout. Missing output is ambiguous. Inspect stopped manifest and boot media |
| Kernel memory, IRQ and time | PMM/VMM, descriptor tables, LAPIC, TSC calibration or BSP tick fallback. AP online before scheduling | PMM, VMM, TIME, CPU-ID, HR2 and BOOT-MEM. Fatal initialization cannot admit processes. Tick fallback lacks calibrated elapsed precision |
| PCI and block driver | `init_boot_block`, `init_discovered_virtio`, `sunlight-virtio/src/blk.rs`. Unique controller, queue, request memory, capacity, negotiated features and completed reads | Synchronous probe, BLK and PART. Bounded reset and capacity sampling. Unsupported or failed device stays unavailable to required mount |
| Registry and controller | `kernel/src/storage.rs`, `persistent_boot_mount.rs`, `vfs_n1j_test.rs`. Bounds-checked partition, retained DMA and lease authority | Enumeration and retained-parent log. Registration alone may survive bad media. Reject ambiguous identities. Fence uncertain device ownership |
| IPC, scheduler, bootstrap tasks | `kernel/src/main.rs`, `sched/mod.rs`, `ipc/mod.rs`. Process images loaded, run queues seeded, first user transition | IPC and PROC logs establish setup. No bootstrap watchdog inferred. Creation cannot prove dispatch |
| init and nameserver | `services/init/src/main.rs::_start` creates endpoint, installs spawn token and answers REGISTER/LOOKUP | Batches of eight, 2 ms receive during spawn. Lookup/registration may fail. Missing valid root reply keeps init draining with no overall deadline |
| Copied VFS | `services/vfs_server/src/main.rs`, `boot_root.rs`, `kernel/src/ipc/vfs_registration*`. Authenticated owner and epoch, root scope, retained authority and serving loop | Snapshot and status, control wake, validated directory stat with positive links. Five-second stat/file budgets. Owner loss withdraws registration. No transparent restart |
| Protected boot and configured filesystems | Init handoff, `sunlight-utils/src/bin/storagectl.rs`, Ring 3 `directory/attachment/native.rs`. Valid source, target, rights, healthy backend and published identity | Prepared receipt then exact commit/publication. Required error or unsuccessful child enters recovery in protected builds. No aggregate fstab deadline |
| System services | `ipc/src/service_lifecycle.rs::INIT_SERVICES`, init, `services/sunlightd/src/main.rs::deps_ready` | Requires and enabled After edges. Most check endpoint presence. Timezone additionally checks live instance readiness. Unit-specific timeout/recovery, no universal functional probe |
| Login and session | `services/tty_server/src/main.rs`, kbd, `services/sunlight-sessiond/src/main.rs`. TTY endpoint, actual input, eligible bundles and account authorization | Input-ready can precede root admission. Session creation 15 s, query 1 s. Shell endpoint and actual command prove usability. Account or IPC failure cannot earn session credit |
| Desktop | `create_desktop_session`, sessiond, sunlight-display and sunlight-vortex-shell | Display activation timeout 2 s. Require Vortex component and framebuffer ownership. No Desktop credit from a shell alone |
| Shutdown | powerd, `sys_powerctl` in `kernel/src/arch/x86_64/syscall.rs`, Ring 3 settlement, ACPI | Command 0 waits for service settlement and clean pre-S5 inventory. Failure returns an error. Command 1 requests ACPI reset directly. Only test warm reset after explicit withdrawal |

## Storage and VFS contract

Legacy VirtIO reset must report zero within 64 reads. The driver accepts implemented feature bits, checks stable nonzero sector capacity in up to eight paired reads and configures queue memory before DRIVER_OK. The first disk is registered before LBA 0 validation. Additional parents are partition-probed and retained by the coordinated reserve path. GPT discovery requires successful I/O. Inventory does not grant writes. A usable persistent backend requires the correct extent, capabilities and lease, available request and completion path, validated filesystem and a permitted target. Ring 3 owns validation, namespace exclusion, preparation, publication, sync and withdrawal. Preserve typed completion, DMA ownership, quarantine and FLUSH. No cache-policy change.

The service registers its name before reading the inventory. It builds a writable seeded tmpfs root on this path (compatibility can use RAMFS), mounts the private Downloads volume, binds the copied registration and drains retention, stat and file work. The operational fence for inherited namespace use is init's validated root reply. Nameserver visibility alone is insufficient. New work wakes parked receivers and the final receive check is level-triggered in `wakeup.rs`. Service registration cannot guarantee a later successful OPEN. An admitted request must survive to NEXT and authenticated completion. The five-second queue budget does not cancel a dispatched mutation or discard a final-close obligation.

The immutable seed comes from `sunlight-fs/etc/fstab` with the recorded development override. Kernel policy and service root construction use `sunlight-fs/src/fstab.rs`. Runtime storagectl opens the file through the service, reads at most 4096 bytes plus an overflow probe, closes it, checks UTF-8 and parses at most eight four-field entries. Invalid options, duplicates or ambiguous UUIDs fail. Bootfs is a legacy declaration. Root precedes protected handoff, which precedes configured FAT32 entries in table order. There is no general dependency sorter. An exact live source and target can be reused. Missing nofail media may be skipped. An ambiguous source or failed resolved mount still fails. Automatic /mnt is best effort. Applications seeding failure is fatal. The manual MINIX entry is noauto and does not participate in automatic FAT admission.

The policy distinguishes temporary missing root readiness (continue nameserver service), invalid seed (no valid root or parser failure), missing required source, failed publication and uncertain device state (deny ordinary progression or preserve fencing). In the protected build `await_mount_recovery` drains registration traffic with 100 ms receives indefinitely. It does not repair or retry storage. The early TTY surface cannot guarantee operational input, powerd or a usable recovery shell. The unprotected branch lacks this same failure stop. Neither an untested branch nor general recovery is certified here.

The generation 7 fixture has no required external persistent FAT entry. Its ESP provides boot files to Limine. A boot marker does not establish a writable mounted ESP. The generation 6 diagnostic failed on a mandatory configuration read. A separate generation 8 control covers a missing mandatory FAT partition. The two protected service rows are independent of a later manual MINIX lease.

Mount tags remain u32, private handles u64, eight slots, two protected. The initial six-slot budget of 3,221,225,471 falls to 3,221,215,464 after the existing opt-in 10,007 tmpfs retirements. Each boot runs that built-in self-test. No repeat of the large MINIX campaign, identity reset, ABI change, on-disk change or installer change.

## Provenance and reproduction

* The isolated, networkless BIOS guest has VM UUID `33322da4-9377-4aef-a40a-660c2230977d`, installation `1431a452-6a67-413b-bf3d-4af52f511d4c`, q35, max CPU, two TCG vCPUs, 4096 MiB and standard VGA. QEMU 11.2.0, no KVM. Initial free space 176 GiB. See [configuration](boot-storage-01-evidence/vm.json), [effective block settings](boot-storage-01-evidence/devices.json) and [host provenance](boot-storage-01-evidence/provenance.txt).
* Used a new qcow2 child in `.vfs-lifecycle-01.bootstorage` above the stopped, hash-checked generation 5 mount-identity layer. No installed disk copy. Separate disposable raw media. The IDE system disk uses directsync, the read-only guard and test disk legacy VirtIO. QMP observed direct I/O, no-flush false throughout and effective writeback on VirtIO. Device 4 is the GPT extent starting at 2048, length 16,384 sectors, PARTUUID 87F4AE80-8AA5-4F51-894F-8EA307C48902 on parent 3. No daily-use, VMware, authorization, error or earlier qualification guest was launched or deployed to.
* [Baseline](boot-storage-01-evidence/baseline-build.json) generation 5, [diagnostic](boot-storage-01-evidence/diagnostic-build.json) generation 6 and [final](boot-storage-01-evidence/final-build.json) generation 7 were checked against staged, installed and running identities. The final clean revision is `e6e6e0549cd876ab068f34888fdc28afe1ba75b8`, build `7d9455ff1dd659006c1216cf2e72ba41c5c712ab48eed80f5048f5999a51f9c9`. Only the ELF changed across the three builds. Running refers to the boot source and two DEV markers matched to the installed manifest by dev.sh version. These are provenance checks, not independent memory attestation.
* Use a stopped, verified, disposable overlay and private directories with the matching VM and installation manifests. Export absolute SUNLIGHT_VM_DIR and SUNLIGHT_MINIX_INSTALLATION. The archived [build recipe](boot-storage-01-evidence/build.sh) invokes tools/minix/stage.py --clean-build for artifacts only. Review the [deployment](boot-storage-01-evidence/final.deploy) and [offline inspection](boot-storage-01-evidence/offline) paths before use. They assume the specific parent and fresh work directories in target/boot-storage01. Never run these against a historical parent or production guest.
* Preflight [generation 5](boot-storage-01-evidence/before.txt), [generation 6](boot-storage-01-evidence/diagnostic.txt), [after failure](boot-storage-01-evidence/postfailure.txt) and [generation 7](boot-storage-01-evidence/final.txt) used qemu-img check, GPT/manifest/ESP verification, fsck.fat -n, sfdisk, non-repairing fsck.minix and independent Linux native3b. The failed guest stopped without confirmed S5 after its host wait expired. Test media stayed byte-identical. That stop does not count as an orderly transition. The generation 7 trace control separated it from the ordinary acceptance boots.
* The baseline launch initially failed to bind QMP in the sandbox before guest execution. All counted launches used the isolated private socket with execution approval. Two generation 5 boots used [ordinary file capture](boot-storage-01-evidence/launch), reached the session service and settled. No interactive baseline login was attempted. The [second sample](boot-storage-01-evidence/b2.time) spans about 3.3 host seconds between the first synthetic acknowledgement and summary. The diagnostic and first corrected control both used [file capture plus QEMU serial_write tracing](boot-storage-01-evidence/trace). Compare [expiry](boot-storage-01-evidence/expiry.txt) with the control in [receipts](boot-storage-01-evidence/receipts.txt). The control fixture took 4.025 guest seconds. Its successful placement alone is stronger evidence than comparing raw boot durations.
* Raw serial logs, QMP captures, builds and extracted extents remain under target/boot-storage01 locally. The ledger hashes each serial, block capture and version file. Numbered excerpts and aggregate measurements are committed. The initial file runner used the storage DMA login helper and test_run_dialog Guest QMP interface. The probe stopped after session eligibility. The activation runner used TTY login, mount, check, detach, inventory, logout and Desktop login. The visible runner additionally waits for visible-window and on-ready completion. Host input pacing is confined to QMP. The guest has no injected delay.

## Hosted checks

[Commands](boot-storage-01-evidence/tests) · [Counts](boot-storage-01-evidence/counts) · [Names](boot-storage-01-evidence/names) · [Diagnostics](boot-storage-01-evidence/diag)

Offline x86_64-unknown-linux-gnu, same MINIX fixtures and release trace-off/on builds. Sorted executed names with multiplicity retained all 1,059 previous executions. The sole addition in that set is the first-OPEN deadline case. The baseline-equivalent total is 1,060. Filesystem 166, IPC 209, VFS server 117 plus three separately run ignored cases, MINIX 4, writable 24, heap 1, FD 25, registration 168, block 78, compatibility 34, FAT 31, VirtIO 38, release traces 2, UAC 30 and kernel capabilities 130. The mount registry regression includes 100,000 hosted cycles. No weakened assertions. Reverted only the generated FD fixture version churn.

Additional coverage comprises 34 sunlightd tests, three kernel persistent boot selection tests and four timekeeper tests. The kernel host library's timekeeping filter matched zero, so the existing standalone tools/timekeeping-proof.rs was compiled and run. Total **1,101 Rust executions plus 26 diagnostic tests**. Host checks do not substitute for installed observations.

## Desktop activation and shutdown boundary

The first ordinary sequence has 30 successful TTY readbacks, Vortex component registrations, desktop layer registrations, first draws, Display activations and settled S5 exits. Its [latencies](boot-storage-01-evidence/activation-ms.json) end at component readiness. Only 20 traces include visible-window confirmation before shutdown. The other ten cannot prove visibility. Therefore this sample is separate from the stricter acceptance sequence.

Ten requests at this early boundary produced `application_drain_refused` (boots 10, 11, 12, 17, 18, 20, 22, 25, 27 and 29). A second ACPI request after Vortex initialization succeeded in each case. See [boot 10](boot-storage-01-evidence/drain-10.txt). Powerd's `settle_desktop` uses 500 ms calls. Sessiond's `drain_shutdown_applications` checks session identity and calls Display with a 250 ms budget. The refusal does not distinguish an invalid response, stale state or timeout. No first-request success credit for these ten. No forced stop, filesystem error or waiver of settlement. The ordinary readiness markers do not by themselves guarantee immediate application drain.

The fixture also reports Wise Owl memory database identity storage unavailable, as in the generation 5 cold trace. This lab lacks the normal persistent State configuration. Session readiness here cannot qualify that service, its persistent storage or a fully provisioned Home/State installation.

## Visible Desktop acceptance

All **30 consecutive installed cold boots** in `visible/1` through `visible/30` passed. Each followed a stopped guest after checked S5. Every iteration checked the UUID and matching staged, installed and running generation, controller retention, fixture order, root metadata, first OPEN dispatch, fstab status, login, account shell, manual mount, keep.txt byte comparison and fstat, detach, unpinned mount census and empty ordinary inventory. TTY logout was followed by Desktop login. Display activation, Vortex's first draw, visible-window marker and on-ready completion were present. The last two markers were awaited before the power request. No screenshot or general UI functionality claim.

Three boots (14, 16 and 17) needed a second orderly request after an explicit application drain refusal. Thus 27/30 succeeded on the first request. Boot 17 recorded on-ready completion at 29,020 ms, the button at 29,230, refusal at 29,590, another button and applications settled at 30,090. This also occurs after visibility. The difference from ten refusals in the earlier sample is descriptive only. No causal claim or change to Desktop, powerd or its timeouts. All three guests stayed running until a supported shutdown succeeded. No reboot, forced exit or missing storage receipt was counted as success.

### Performance

[Per-attempt times](boot-storage-01-evidence/ledger.json) and [nearest-rank summary](boot-storage-01-evidence/latency-ms.json). Times below in ms for the 30 visible runs. Host monotonic launch to observed marker unless stated. File size sampled approximately every 25 ms plus log parsing and host scheduling. Closely spaced stages can share a timestamp. First serial is CPU identification, so the first interval includes QEMU, firmware, bootloader and early guest execution. It does not isolate QEMU startup alone.

| Boundary | Min | Median | p95 | Max |
|---|---:|---:|---:|---:|
| First guest output | 7229 | 7480 | 10080 | 10387 |
| Common kernel entry to scheduler marker, host interval | 5891 | 7414.5 | 10202 | 10249 |
| Controller retained after partition discovery | 11260 | 12641.5 | 17298 | 17666 |
| Early TTY login surface | 13511 | 15174 | 20247 | 20544 |
| VFS root admission, protected namespace usable | 15443 | 17359.5 | 22694 | 22966 |
| fstab complete | 15499 | 17388 | 22724 | 23025 |
| Session bundle eligibility | 16382 | 18284 | 23645 | 24000 |
| Interactive shell endpoint after login | 17459 | 19359.5 | 24782 | 25154 |
| Visible Desktop and on-ready complete | 31383 | 33291 | 38784 | 39030 |
| First guest output to fstab, host interval | 7861 | 9833 | 12895 | 12945 |
| Isolated lifecycle fixture, guest clock | 1996.8 | 2399.0 | 2954.5 | 3163.3 |

Desktop times include scripted TTY input, storage checks, logout and a second login. They are unsuitable as standalone GUI latency. The controller timestamp is a readiness proxy followed by actual mounted I/O. There is no separate required runtime FAT timestamp in this sequence or any Server sample. Hosted compilation overlapped early activation trials. Hardware load and TCG scheduling were uncontrolled. No cross-profile speedup estimate.

### Accounting and close analysis

[Accounting](boot-storage-01-evidence/accounting.json) uses the last available dispatcher sample at each boundary. These are requested bytes, not RSS. There is no VFS heap at PCI discovery. The retained DMA reserve was 20,480 B. Early TTY rendering precedes namespace completion, so it has no synchronized VFS sample. BOOT-MEM kernel heap at session-ready ranged from 4,326,992 to 4,460,616 B. The VFS inventory is separate.

| Visible campaign boundary | VFS observations |
|---|---|
| Owner ready | 188,555 B, 155 name bytes, two mounts, no files or sessions |
| fstab | 188,555 B seven times, 188,715 B 23 times. The 160-byte open charge can outlive the child's return |
| Session eligible and TTY | 188,774 B at eligibility. Shell 188,614 or 188,774 B |
| All 30 explicit releases | 192,166 B, four unrelated global handles. 120 clean inventory reports with zero service rows, refs, stat/file slots, detached duties and closes |
| Vortex on-ready | 194,098 or 194,258 B. One session, 96 B tuple reserve, 322 name bytes |
| Before S5 | 194,059 B on every run. Zero session and file rows. Parent 3 vacant, no lease, mappings, pending blocks, transport, flush, retained data or unresolved state. Zero descriptions and refs |

Shell retirement releases 64 B to 192,102. Runtime creation goes to 194,029 (+1,927). This matches 96 bytes for four tuples, 39 bytes of runtime names and 1,792 bytes for 16 entries in [DirectoryEntries::try_push](../../sunlight-fs/src/tmpfs.rs). The [host layout](boot-storage-01-evidence/layout.txt) is 112 B per entry, checked with `cargo rustc --offline --locked --target x86_64-unknown-linux-gnu -p sunlight-fs --lib -- -Zprint-type-sizes`. The theme directories add 69 name bytes. Session retirement removes 39, leaving 283, with the tuple capacity retained. See [earlier accounting](VFS-ACCOUNTING-01.md). This reconciles the repeatable delta without claiming individual allocator tracing. The inline registry remains 26,136 B per the unchanged private layout in [mount identity](VFS-MOUNT-ID-01.md).

Excluding synthetic acknowledgements, 1,440 CLOSE replies succeeded and 51 reported EBADF. All 51 followed a storagectl reap within 20 lines, including 23 first closes. The generation 5 cold trace also has EBADF for IDs 4 and 89. In Ring 3, `retire_caller` can consume entries before `close_index` sees the token. This is consistent with the observed release before acknowledgement. Proximity does not prove a specific owner sweep. No leaked pin, residual close, failure of explicit synchronization or basis to reopen final-close was observed. A CLOSE acknowledgement alone makes no persistence guarantee.

## Continuous endurance

[Monitor](boot-storage-01-evidence/monitor.jsonl) · [Storage receipts](boot-storage-01-evidence/endurance.txt) · [Stopped inspection](boot-storage-01-evidence/sustained.txt)

After the stricter sequence, one additional installed TTY boot ran for 910.27 host seconds of continuous command activity. QMP typed commands through the normal shell. The interval includes input pacing and command waits. Two storagectl processes first performed 500 writes, readbacks and explicit file syncs each, plus 100 chmod and 102 directory syncs each. There were 62 mount / overlap / check / detach / inventory rounds with child activity, linked and unlinked descriptors, truncate, Busy, replacement, directory sync, metadata and persistent payload comparison. All 311 command statuses were zero.

All 62 post-release heap samples returned to 192,166 B. IDs advanced 80,019 to 80,507 without reuse. All 62 after-barrier receipts were unfenced with no orphan, staged sector or staged payload. Active work could temporarily hold rows and file/stat slots. Each final inventory settled and pending work was zero at shutdown. Of 61 EBADF close replies, 60 followed a storagectl reap within 20 lines. [The other](boot-storage-01-evidence/close-sample.txt) fell between PID 144 termination and physical reap, after the retain sample dropped its file count to zero. No storage-operation failure or growth trend. The controller census is authoritative at shutdown, not a continuous sample of every request.

QEMU used 35,241 user plus system ticks at 100 Hz over 910.27 seconds, about 38.7% of one host core across its threads. Includes TCG and serial logging, excludes the QMP client. No guest CPU or throughput equivalence is assumed. The independent reader again found 14 allocated inodes, 14 data zones, no indirect allocation and no zero-link inode. This verifies orderly use only.

## Warm reboot, serial comparison and offline verification

[Warm log](boot-storage-01-evidence/warm.jsonl) records 10 guest-initiated transitions under one QEMU process. The only launch change was removing -no-reboot. The shell's reboot command invoked PowerCtl(1) and the guest ACPI reset path. The initial boot and all ten new incarnations independently matched installation and both running payload markers, passed the root and fstab checks, accepted a TTY command and verified the expected payload. Storage was manually detached and inventory empty before every reset. Host elapsed from starting to type reboot to the next shell capability ranged from 19.041 to 23.473 s, median 20.397 s. The last incarnation shut down through S5. This covers the supported guest reset with withdrawn test storage. dev.sh reboot performs stop/start. An active persistent writer across reset was neither required nor exercised.

| Serial configuration | Guest fixture seconds | First output / fstab, host ms | Outcome |
|---|---:|---:|---|
| Generation 6 file plus serial_write tracing | 5.763 | 7479 / failed by 22284 | First OPEN expired before pull |
| Generation 7 same trace | 4.025 | 7954 / 19839 | First OPEN dispatched, Desktop and S5 |
| Generation 7 file, visible sequence | Median 2.399 | Median 7480 / 17388 | 30/30 |
| Generation 7 file plus serial_* tracing | 4.382 | 8031 / 20608 | TTY readback, S5 |
| Generation 7 4 MiB ring, -no-shutdown | 1.552 | 7777 / 17133 | Guest settled at S5. Host reader attempted QMP after quit and received connection reset |
| Same ring, corrected host read | 1.386 | 7724 / 16183 | TTY readback, S5 and host exit confirmed |

The first ring run is retained as a host observation failure. After draining the final ring in the shutdown state, read only the archived bytes and wait for QEMU exit. That host-only change fixed the collection error. The ring had ample capacity for this short trace and was drained in 64 KiB reads. It cannot certify completeness for arbitrary workloads. No post-fix sample forced an identical 577-tick gap. The code ordering, replay regression and matched launch together support the correction. Serial cost varies, while the stale publication timestamp was the violated invariant.

The [separate FAT run](boot-storage-01-evidence/fat.txt) replaced the disposable test medium with aligned GPT FAT32, used storagectl to mount source 4, read KEEP.TXT by ordinary cat and unmounted the exact inventory ID. The [before](boot-storage-01-evidence/aux-before.txt) and [after](boot-storage-01-evidence/aux-after.txt) extents matched byte for byte. fsck.fat -n was clean. File SHA-256 `122a73e6e64ab6f16eced9cb6a906134cd67f41d298e49d717a99ba9b685e9fb`.

[Final stopped generation 7](boot-storage-01-evidence/stopped.txt) and [backing checks](boot-storage-01-evidence/verify) verify the qcow2 child, unchanged parent chain, installation manifest, GPT and five ESP files. The FAT32 ESP had 11 files and 59,350 of 130,811 clusters. The independent read-only Linux checker in tools/minix/verify.c compares exactly 18 bytes in keep.txt and its alias against the reference, SHA-256 `3f60d63706fce5f82c424f9f8b173cd31c8cd2b8a6c8d65e105e2b024cabcc80`. Allocation remained 14 inodes, 14 data zones, zero indirect zones and zero zero-link inodes. The writable MINIX image digest can change with metadata. No repair, automatic format, physical power-loss or crash-consistency credit.

## Supplemental required storage controls

A separate stopped child `.vfs-lifecycle-01.bootstorage.required` above generation 7 used the same clean source with a different [configuration](boot-storage-01-evidence/required.build.sh) and [generation 8 pair](boot-storage-01-evidence/required-build.json). It added a required FAT32 PARTUUID on /mnt/fat and an absent nofail UUID on /mnt/b. The service self-test already supplies both empty targets. The generation 7 acceptance identity is unchanged.

* **Present.** The [guest](boot-storage-01-evidence/required-mount.txt) published source 4 before the completion marker at 18,716 host ms, logged the missing optional entry, returned the expected payload from ordinary cat, and reached visible Desktop at 27,634 ms. The lease remained active until normal shutdown, which synchronized and released lease 1 and confirmed a vacant controller before S5.
* **Missing.** Substituting the lab MINIX medium removed the required FAT partition. The same payload returned valid root metadata, dispatched the fstab OPEN, explicitly reported Missing for the required UUID and tolerated the separate nofail absence. Init stopped service admission at about 18,793 host ms. The login surface appeared earlier, but no ordinary session was admitted. QMP exited this expected denial before powerd was available. No orderly shutdown credit.
* [Stopped child](boot-storage-01-evidence/required-stopped.txt) and [FAT extent](boot-storage-01-evidence/required-fat.txt) passed independent inspection. Both test media and the generation 7 backing image retained their prior hashes. These single observations do not constitute a 30-boot generation 8 campaign.

## Attempt accounting and replay

72 installed cold launches plus ten warm transitions, 82 guest starts. One sandbox socket bind rejection before execution is outside the guest count. The ledger contains 72 cold rows and individual warm outcomes inside warm/1. All 70 normal-outcome cold launches reached S5. Two others stopped at required admission, one reproduced defect and one expected negative result. One of the 70 S5 runs had a post-stop host collection error. No cold failures were removed from a sequence.

| Generation | Cold launches | Outcomes |
|---|---:|---|
| 5 | 2 | Ordinary baselines, no failure |
| 6 | 1 | Reproduced defect with UART tracing |
| 7 | 67 | Trace control, 30 early activation, 30 visible, endurance, warm-series launcher, two ring runs, full UART trace and FAT manual boot. All reached S5 |
| 8 | 2 | Required FAT success and expected denial |

The longest measured consecutive **visible acceptance** sequence is 30. Runs with different checks and warm transitions are separate. A refused shutdown request followed by clean supported shutdown in the same running guest is a retry, not another launch. No first-attempt shutdown guarantee is claimed.

For reproduction from the repository root, copy the evidence runners into a fresh private work directory. Use only a verified stopped disposable child in the storage lab. The launch files record the full argv. Confirm the parent, installation and media paths first. The ordinary runner takes output path, installation UUID, generation, mode, count and launch file. For example, with the matching generation 7 SUNLIGHT_VM_DIR and SUNLIGHT_MINIX_INSTALLATION set, run the following in a fresh output location.

```sh
e=docs/architecture/boot-storage-01-evidence
python3 "$e/extended.py" target/boot-repeat "$SUNLIGHT_MINIX_INSTALLATION" 7 desktop 30 "$e/launch"
```

The runner uses the repository QMP Guest, storage DMA login helper and [workloads](boot-storage-01-evidence/workloads.py). The visible sequence used extended-initial.py. The corrected extended.py avoids querying a stopped ring. Modes endurance, warm, ring and fat use long-launch, warm-launch, ring-launch and fat-launch respectively. The earlier activation run used installed_boot.py with bash and the launch path, plus drain-retry after the manual retry on boot 10. The diagnostic probe preceded the runner's corrected-order assertion. The configured.py controls require the separate generation 8 branch. The missing mode explicitly quits the denied guest. Retain raw files locally. Run summarize.py and accounting.py with the raw lab root and a separate output directory to regenerate aggregates. Archived excerpts normalize terminal line endings and trailing whitespace. Raw SHA-256 values refer to original files.


## Mandatory gates

| Gate | Decision | Scope |
|---|---|---|
| Existing boot architecture audit | PASS | Installed BIOS path and feature boundaries |
| Boot dependency matrix | PASS | Readiness owners, failure and timeout behavior |
| Historical startup failure analysis | PASS | Reproduced signature and expiry. Historical clocks unavailable |
| Storage readiness contract | PASS | Tested legacy VirtIO parents, completed reads and settled leases |
| VFS readiness contract | PASS | Root reply and copied first OPEN dispatch |
| fstab startup contract | PASS | Configuration read and separate configured FAT controls |
| Serial capture investigation | PASS | File and ring observations, one host collection failure retained |
| Confirmed defect correction | PASS | Lifecycle fixture precedes init. No timeout change |
| Clean-source candidate provenance | PASS | Generation 7, clean staged pair, installed and running match |
| Installed cold boot reliability | PASS | 30 consecutive visible Desktop starts with storage checks and S5 |
| Supported warm reboot | PASS | 10 guest ACPI resets after explicit withdrawal |
| Desktop startup | PASS | 30 visible boots. First-request shutdown separately limited |
| Server startup | NOT_RUN | No verified installed Server profile |
| Post-boot storage regression | PASS | Manual MINIX, FAT32 guest and ESP inspection, tmpfs |
| Resource accounting regression | PASS | Bounded reserves and stable released heap |
| Final-close regression | PASS | Hosted regressions, EBADF observations, zero residual duties |
| Mount identity regression | PASS | 100000 hosted cycles and native protected registry checks |
| Focused post-boot endurance | PASS | 62 cycles in 910.27 seconds |
| Independent offline integrity | PASS | Stopped host images, ESP, FAT and Linux MINIX readback |

## Admission

**18 PASS, one NOT_RUN. Installed boot reliability PASS for the tested installed Desktop configuration.** The reproduced fstab OPEN expiry is resolved. Desktop startup PASS. First-request shutdown remains PARTIAL. Server NOT_RUN because no verified isolated installed Server profile was available. Desktop TTY access does not qualify Server. No general guarantee for untested profiles, heavier loads, unprotected builds or persistent Home/State provisioning.

Mount identity PASS (15/15), final-close CLOSED, accounting CLOSED (15/15), storage contract PASS (14/14) and VirtIO audit PASS remain within their documented scope. Storage-error BLOCKED (10/14), native cancellation BLOCKED, authorization BLOCKED and MINIX-04 BLOCKED. MINIX is experimental. Installer defaults are unchanged.
