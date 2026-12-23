# SUNLIGHT-STORAGE-DMA-01 — Storage DMA settlement

24 December 2026 · **PARTIAL** · [Results and panic records](sunlight-storage-dma-01-results.json) · [SERVICE-MANAGER-02](sunlight-service-manager-02.md)

## Failure and repair

**Confirmed in reproduction:** the synchronous VFS write adapter stopped observing a live
request after one million calls to poll_write. This CPU-dependent loop was independent
of VirtioBlk's transfer state machine and skipped its timeout transition. It fenced
the lease and panicked even when the device subsequently completed normally.
No evidence of a double free, lost interrupt or early DMA reuse was needed to reproduce it.

All four historical serial logs remain in place, with hashes and crash tails in the ledger.
They report kernel/src/vfs_n1i_test.rs:50:17, “write did not settle; DMA remains pinned”,
PID 3 (vfs_server), CPU 0, one CPU online, legacy VirtIO block, parent/source 1,
131072 sectors, lease 1 epoch 1, queue 0 at 0x10bc000 and request page 0x10c0000.
The three KVM failures (e-live, f-live, f-disk; ticks 942, 1442, 1175) followed
publication; TCG live-state (464) failed during attachment. All were startup,
before shutdown. The pre-loop assertions establish one live write, one retained payload
and one mapping user. The historical LBA, request generation, originating application
and subsequent device result were not logged. Neither proximity to DB registration
nor the common panic site proves those exact requests completed late.

The loop dates to 541ea7045 and panic to b8ffc60e0, before the MemoryDB repair.
On the original trusted ISO (SHA-256 3a30c569ed0e4cb9d37793c08d190573bf495f0c23dcf7af3f006b108fa18400)
two new KVM live guests failed before DB startup. In target/dma01/ordered.log
QEMU handles a one-sector write at LBA 32, the guest starts printing the panic,
then the same host request 0x563803660c20 returns 0 and completes with status 0
during the message. This is host completion, not guest retirement or durability.
Both failed images are retired. The original unthrottled intermittent events
remain separate from this controlled latency reproduction.

Reproduce with Q35 BIOS, host CPU, 1 vCPU, 2048 MiB, no NIC, virtio-vga,
fresh mkfs.fat -F 32 -n SUNSTATE -C IMAGE 65536, legacy virtio-blk-pci
at 0xa (disable-modern=on), raw drive throttling.iops-write=15,
-serial stdio and -trace 'virtio_blk_*' with stderr merged into stdout.
Use a fresh file per attempt. The repaired delayed guest (delay2/0) reached
both dependents and settled before S5. No write was retried.

The change in Probe::execute uses write_typed like the existing read and flush paths.
The driver exclusively owns submission through completion or quarantine. Its normal
bounded poll (50 million iterations with spin hints outside tests) still has a finite,
machine-dependent limit. This removes the competing deadline and restores the
driver's timeout handling; it cannot guarantee progress under arbitrary stalls.
A true timeout still leaves DMA pinned, fences the lease and reaches the existing
fail-stop confirmation path. Recoverable transport failure is not qualified.

## Ownership and ordering

| Boundary | Authority and release condition |
| --- | --- |
| Client → Ring 3 | VFS owns descriptions, permissions, FAT mutation and directory barrier. MemoryDB owns identity policy; KV owns its logs. StorageCtl publication binds the authorized extent. A client exit is not device completion. |
| Ring 3 → kernel | The attachment's block adapter calls native_block in kernel/src/vfs_n1j_test.rs. The locked parent binding checks registration, lease and extent. DeviceLease retains the operation and write payload; the caller's memory is not the DMA buffer. |
| Physical memory | Kernel setup allocates four contiguous queue pages and a separate request page. The attachment retains both for the device lifetime. Neither process reaping nor dropping a Rust handle revokes device access. |
| Submission | sunlight-virtio/src/blk.rs assigns device, queue incarnation, generation and head. One live slot binds the mapping; descriptors reference header, bounce data and status (flush omits data). Publication precedes notification. |
| Completion | Polling observes the volatile used index with fences. Validate one index advance, head, descriptor resources, running device, status and active identity. Legacy used length is diagnostic. The wire head alone cannot distinguish a stale generation. Owner retirement, terminal slot and mapping retirement precede lease completion. |
| Success | verify checks successive identity, success, exact data amount, retired ownership, zero mapping users and drain. complete_live consumes the ticket; duplicate completion must be stale. Write alone establishes no durability. FLUSH must cover the previous generation before complete_flush. |
| Cancellation or loss | Timeout requests cancellation, records uncertainty and quarantines; it cannot free a device-visible mapping. Registration withdrawal denies new work. The staged fixture can abandon credit while retaining data; image retirement and settlement are separate. Never substitute process death for a used entry or reset fence. |
| Shutdown | VFS synchronizes, settles and releases the lease; kernel checks remaining descriptions and parent obligations before ACPI. Device pages remain reserved through S5. No runtime detach/reclamation claim. |

This follows [ownership boundaries](ownership-boundaries.md), [SunFS SFS-5A](../filesystems/sunfs/sfs-5a-native-block-durability.md)
and [5B6 uncertainty](../audit/sunfs/sfs-5b6/durability-uncertainty.json).
The exercised backend was FAT32, not native writable SunFS or USB.

## Release evidence

Build: SUNLIGHT_TRUST_LEGACY_STATE=1 ./tools/build.sh --release target/dma01/repaired.
Development trust only. Installed images use test_uac_gui.disposable_disk on SATA
ide.0 with snapshots; the separate managed state file survives successful cold boots.
Local evidence under target/dma01 includes run.py, matrix.log, per-guest serial.log
and trace. For each cycle the console requested shutdown and QEMU exited zero.
Every matrix row recorded DB ready, DB and both dependent registrations, queue drain,
settlement confirmation and ACPI S5. Some auxiliary probes ran concurrently on the host.

| Accelerator | CPUs | MiB | Live S5 | Installed S5 |
| --- | ---: | ---: | ---: | ---: |
| KVM | 1 | 2048 | 10/10 consecutive | 1/1 |
| KVM | 1 | 512 | 1/1 | 1/1 |
| KVM | 4 | 2048 | 1/1 | 1/1 |
| KVM | 4 | 512 | 1/1 | 1/1 |
| TCG max | 1 | 2048 | 1/1 | 1/1 |

All 19 shutdown inventories agreed:

| Resource | Before shutdown | Pre-S5 |
| --- | ---: | ---: |
| Active lease | 1 | 0 (Vacant) |
| Outstanding blocks / transport pending | 0 / false | 0 / false |
| Mapping users / retained payloads / flush pending | 0 / 0 / false | 0 / 0 / false |
| VFS descriptions / references | 0 / 0 | 0 / 0 |
| Retained DMA bytes | 20480 | 20480 |
| Device descriptor and completion record counts | NOT_RUN | NOT_RUN |

These are shutdown boundaries, not a synchronized boot inventory. Five pinned
4 KiB frames in two regions follow from the allocation layout and retained bytes.
No independent allocator census. Host trace completions are cumulative, not live records.
The 180 s desktop sample (account/live, same scheduler and FRAME_OWNER addresses
verified in repaired.sym) counted **47,301** distinct user frames versus 47,300
in sm02-a-live. audiod mapped 198 versus 197; the workspace included independent
audio changes. No causal attribution or reclaim estimate.

- **PASS:** kv/0 stored first then second via sunlight-kvctl; kv/1 returned second
  after cold boot. Offline hashes of kv.store and MemoryDB ROOT, HEAD and LINEAGE
  matched; LOCAL changed. This verifies identity continuity, not general DB transactions.
  The console created, overwrote, read and removed a file and directory on /tmp only.
  Direct /state/dma creation was denied (files/0); no permission change.
- **PASS:** hosted block 78, VirtIO 36 and VFS library lease 29, including cancellation,
  late completion and withdrawal. Initial VFS binary host test compilation failed
  on native imports and panic handler; library-only results are separate.
- **PARTIAL:** apps/live shows Files close and reap (PID 46, 5480 frames, 20 tables),
  Terminal visible and Wise Owl Conversation open. No verified greeting response;
  graphical shutdown timed out. Installed focus probe could not locate the cursor.
  Earlier shortcut/login trials and the first delayed console attempt were host-stopped,
  excluded from S5 counts. No repaired matrix settlement panic observed.
- **NOT_RUN:** verified simultaneous storage clients, interruption synchronized to live DMA,
  service kill, logout, full process settlement, persistent arbitrary file/directory stress,
  injected native timeout and per-barrier failure. Hosted tests do not close these gates.

**SERVICE-MANAGER-03: BLOCKED.** The original inventory remains unchanged (44 entries,
22 sunlightd units). Require the open lifecycle, inventory, conversation, dependency
loss/recovery and duplicate activation gates before enabling restart or expanding activation.
