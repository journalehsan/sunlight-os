# MINIX-02 — experimental native read-write foundation

**PARTIAL.** See the [gate register](MINIX-02-results.json) and [evidence](minix-02-evidence/). No installed system, installer, FAT format, physical disk or original reference image was changed. Do not deploy this experimental profile to an installed machine.

## Baseline and scope

Reviewed the five local MINIX-01 changes before implementation. They cover Linux fixtures (ad0a657c5), bounded parsing (2e456b74f), scoped handles (885e35c79), the immutable service probe (0ab48b7f8) and the [report](MINIX-01.md), [source audit](minix-01-evidence/audit.md) and receipts (9e53bf29c). The previous 20.07 MiB/s and 180 µs measurements used embedded immutable media. No persistent comparison follows from those numbers. Its native read-only, busy, guest and GUI receipts remain historical. The four hosted fixture cases, 159 filesystem and 113 service cases were rerun, including the original Linux byte oracle, malformed media, random reads and 100 read-only mount cycles. The fixture hashes still match. No new dependencies.

## Ownership and admission

The kernel keeps the existing process descriptor, credential, storage control, extent and VirtIO mechanisms. Ordinary open, stat and mutation requests arrive through the copied VFS transports. Ring 3 validates caller anchors, permission and policy in DirectoryPair and the open description table. The namespace mutex serializes access to the shared Vfs and its existing MinixFs adapter. Volume retains MINIX-01's parser, lookup, link reader and address calculation. Its optional writer owns a short-lived list of sector versions. No second filesystem, persistent cache, writeback thread or kernel allocation policy was added.

The test profile explicitly selects a manual private mount at /mnt/minix-test. The existing StorageCtl mount opcode retains its historical FAT32 name. GPT Basic Data satisfies the registry's container filter. This does not identify a filesystem. The service additionally requires an opt-in build, exact target, non-USB unprotected lease, start 2048, 16384 sectors, a disposable marker in the reserved boot area and validated v3 media. The marker belongs to the test harness and is never written or interpreted by the format driver. Private publication requires the kernel-stamped UID 0 grant from the configured PARTUUID. The existing policy compares the resolved source and target including uniqueness. A marker or inode UID cannot grant access. Private-owner checks apply to ordinary anchored clients. The initial storage-only build had no private grant. Its StorageAdmin workload succeeded and Text Editor Save As was [denied](minix-02-evidence/saved.png). The later profile uses the normal private-volume gate. Files obtains type, space and read-only information from the validated mount incarnation. Its general /mnt mutation restriction remains for other volumes.

Read-only mounting remains separate. It requires a read-only provider at the VFS entry and never issues a mutation or barrier. The writer accepts only the Linux little-endian v3 dialect described in MINIX-01 with 1024-byte zones, up to 4096 inodes and 32768 zones for bounded validation. The v3 layout has padding where older layouts had state fields. No clean flag is written. Before enabling writes, traverse from root, check both maps, every reachable pointer and indirect ancestor, duplicate ownership, names, dot ancestry, reachability and exact link counts. Reject special files, privileged mode bits, empty indirect branches, pointers beyond EOF and leaks. No automatic repair. Inspect uncertain images offline before reuse. This cannot detect arbitrary wrong file data or prove an earlier clean shutdown.

## Mutation model and ordering

Acquire namespace and handle ownership before borrowing the volume. There is one mutable borrow, then synchronous block submission under the existing lease. Other readers queue. Re-read inode metadata on fstat, including through aliases. Busy handles, including directory anchors, prevent unmount and removal of the referenced inode. Hard links share inode identity. An unlink without a live handle decrements links and releases storage only at zero. No general orphan tracking. A delivered operation runs to completion or error even if the client disappears. A lost reply can leave an applied operation. Never retry a mutation automatically.

The new writer stages at most 64 ordered sector versions per change. Reads see the latest staged version. The plan is discarded on preflight failure, including ENOSPC. The allocator searches valid bitmap bits only, skips bit zero and inode 1, and never selects inode-table zones. Each submitted sector is followed by a device flush before the next write.

| Operation | Submission order |
| --- | --- |
| Create | Reserve inode bit, write a complete 64-byte inode, insert a zero-padded name, publish parent length and times. |
| Mkdir | Reserve inode, reserve and zero a zone, initialize dot entries, save child with two links, insert entry, save parent with one more link. |
| Growth | Clear stale old EOF tail when crossing a gap. Reserve and zero each missing zone. Link initialized descendants from the bottom up. Patch the data sector and save the inode roots, size and times. Existing indirect branches can point to initialized zeros before the payload arrives. |
| Truncate | For growth clear the old partial tail. For shrink clear retained boundary pointers, save shorter inode and roots, then free detached data and indirect bits. Never expose a retained tail on later expansion. |
| Unlink/rmdir | Reject dot names, type mismatch, active references and nonempty directories. Clear the entry, update parent times and links, then reduce links or zero the inode, release zone bits, release inode bit last. Free directory slots are reused. Parent directories retain their high-water length. |
| Failure | Discard an unsubmitted plan. After ambiguous submission stop, fence the volume and notify the provider. No compensating disk writes. |

Successful write counts only fully submitted and flushed sector fragments including inode updates. A later failure returns the earlier prefix. An errored fragment may already have changed disk bytes. File sync and directory sync (including root for volume sync) flush all prior writes. Unmount checks references, synchronizes, retires the device lease and removes the mount. A failed barrier leaves the mount installed and fenced. A failed release requires operator inspection. No journal, transaction atomicity, interrupted-write rollback or physical durability claim.

The 512-byte BlockDevice contract uses exact buffers, ownership transfer and explicit capacity, availability, read-only, error, uncertainty and flush hooks. Hosted qualification uses exclusively locked regular-file copies, positional exact transfers and sync_all. Memory visibility alone cannot establish persistence. Native qualification uses the existing bounded Device and authenticated generation operations 0x101–0x103. The kernel checks the current extent and lease, drains the queue and confirms a typed VirtIO virtual barrier. QEMU block counters independently observe flushes. No CachedBlockDevice or external alias is admitted. Raw storage remains unavailable to ordinary applications. Real removal, malicious transport changes and failed native command settlement are unqualified. The existing kernel qualification transport can fence and panic on unconfirmed completion. The Rust writer can return an error only if the transport returns control.

## Metadata and limitations

UID and GID come from the authenticated create request and must fit u16. Mode is restricted to ordinary permissions, type is assigned by the driver. New files get all three Unix-second times. Write and truncate update mtime and ctime, link changes update ctime, parent mutations update mtime and ctime. Both modes are noatime. Shared FileStat, coordinated stat replies and Linux stat carry access time. The internal metadata record grows from 72 to 80 bytes and file stat reply from 40 to 48. Rebuild service and kernel together. Existing 24-byte native stat and 40-byte native timed stat callers keep their layouts and still need a versioned API for native application atime. The public native truncation primitive remains O_TRUNC. Arbitrary lengths are covered in the shared driver and trusted VFS API. Rename, owner/mode changes, creation of links and general symlink resolution are deferred. The bounded sibling-link reader is unchanged.

## Hosted qualification

Run from the root with a fresh Linux fixture or the preserved absolute fixture directory. Each invocation allocates new scratch outputs. No loop devices or writable host mounts are needed.

```sh
bash tools/minix/fixtures.sh
export MINIX_FIXTURES=/absolute/directory/printed/above
SUNLIGHT_MINIX_RW=1 CARGO_TARGET_DIR="$PWD/target/minix02/host" bash tools/minix/rw.sh
```

[Hosted results](minix-02-evidence/hosted.txt) cover 485 passes including 203 IPC cases and six new writable tests. The seeded vector oracle compares sizes, random slices and periodic full contents. Three 140-entry directory passes compare ordered names and the initial and final allocation maps match. Space exhaustion accepted a 253952-byte prefix, rejected a triple-indirect allocation with only one free zone and then reused the remaining zone safely. Mount validation rejected eight altered copies without writing. Non-repairing fsck checks ran after every 25 mount cycles and at workload completion. Linux PID 1 on a read-only VirtIO image independently checked modified original contents, link count, ownership, Persian UTF-8 name, permissions, timestamps and sparse contents straddling all three indirect transitions.

[Fault matrix](minix-02-evidence/faults.tsv) records 259 injections. Read errors precede submission and leave the device unchanged. Before, After, Short and Flush mean rejection, failure after submission, first 256 bytes applied then error, and failed barrier. The wrapper enumerates ordinal calls on fresh copies, including publication boundaries. A fenced mount never continues. Reopen is the result of a fresh full validation. Treat any fsck error or rejected reopen as requiring offline recovery. Of 259 outcomes, 111 passed both checks, 140 failed both and eight passed fsck but failed writable admission because an indirect branch extended beyond the published length. The reported inconsistencies are leaked allocations and link-count discrepancies. No cross-links were reported. The aligned half-sector model does not exercise arbitrary torn pointers, controller reordering or silent payload corruption. Independent checking cannot establish intended contents after an ambiguous error.

The [timings](minix-02-evidence/hosted.txt) are warm hosted file I/O with sync_all after each sector and concurrent development load. One MiB took 6.2804 s to write and 12.920 ms to read. Random writes averaged 9.913 ms, random reads 19.193 µs. Mean create, open/read/close, delete and explicit sync times were 2.855 ms, 32.564 µs, 3.610 ms and 24.757 µs. Enumeration of 140 entries took 234–473 µs. No cold-cache control or comparable FAT32/tmpfs timing.

## Native procedure

The installed VM was stopped, generation 62, with unavailable running identity and no disposable or healthy designation. No deployment, duplication, recovery or startup of that VM was attempted. Live isolation was necessary. The [disk creation record](minix-02-evidence/disk.log) identifies the raw test disk and a separate empty read-only guard disk used to occupy the first VirtIO boot-discovery slot. Each raw disk is 12 MiB. The guard has a Linux-type empty extent. The test disk contains one 8 MiB data partition and no system data. The pristine volume is retained separately. Device 4 is partition 1 of parent 3 in these boots. Check the actual inventory before using any IDs.

```sh
bash tools/minix/disposable.sh
# Set d to its printed absolute scratch directory, then inspect both tables.
sfdisk -d "$d/guard.raw"
sfdisk -d "$d/test.raw"
uuid=$(sfdisk --part-uuid "$d/test.raw" 1)
export SUNLIGHT_MINIX_RW=1 SUNLIGHT_DOCUMENT_VIEWER=0 CARGO_NET_OFFLINE=true
export SUNLIGHT_DEV_HOME="$(cat sunlight-fs/etc/fstab)
PARTUUID=$uuid /mnt/minix-test minix3 rw,noauto,user-data=0"
./tools/build.sh --release target/minix02/manual
qemu-system-x86_64 -cdrom target/minix02/manual.iso -boot d -m 4096 -smp 2 \
  -accel tcg,thread=multi -cpu max -serial file:"$d/serial.log" -display none \
  -nic none -no-reboot -device virtio-rng-pci,disable-modern=on \
  -device qemu-xhci,id=xhci -device usb-mouse,bus=xhci.0 -vga std \
  -qmp unix:"$d/qmp.sock",server=on,wait=off \
  -drive if=none,id=guard,file="$d/guard.raw",format=raw,readonly=on \
  -device virtio-blk-pci,drive=guard,disable-modern=on \
  -drive if=none,id=minix,file="$d/test.raw",format=raw,cache=writeback \
  -device virtio-blk-pci,drive=minix,disable-modern=on
```

From an authorized TTY run storagectl devices, then storagectl mount 4 /mnt/minix-test and storagectl mounts. The opt-in storagectl minix 4 subcommands use ordinary libc file calls. Run stress once on empty media, cycles, long, bench, unicode, check and detach. Use check for subsequent boots. Close all open windows and leave the directory before detach. Request shutdown, wait for S5 and QEMU exit, then extract the partition into a fresh regular file. Run fsck.minix -fv and bash tools/minix/verify.sh on the extracted image. Repeat after a cold launch. Never check a live disk.

## Native results

The first Live payload [mounted](minix-02-evidence/mounted.png) and completed the [functional workload](minix-02-evidence/stress-done.png). The [serial extract](minix-02-evidence/first.txt) records empty creation, two nested directories, sparse binary boundary checks, O_TRUNC, 1000 seeded write/readback pairs in 3210 ms and 2000 create/write/seek/read/close/unlink cycles in 29940 ms. Append and overwrite produced the 18-byte keep.txt. File and directory sync completed. The [100 remounts](minix-02-evidence/cycles.png) took 580 ms. The provider has no persistent inode or block cache. The test uses warmed QEMU writeback caching, two TCG vCPUs and virtual flush after every staged sector. Throughput figures include service and syscall work.

The first QEMU process terminated with signal 15 during an additional mixed run after 4000 logged cycles. After checking that the process and attachment were gone, the partition was extracted. Its [Linux readback](minix-02-evidence/interrupt.log) and fsck succeeded. No repair was run. This isolated interruption does not qualify recovery. The next boot repeated the long run from the beginning. [Files](minix-02-evidence/concurrent.png) and [Text Editor](minix-02-evidence/editor-read.png) independently read the persistent file during lifecycle churn. Both applications exited via Alt+F4 and were reaped.

[Telemetry](minix-02-evidence/telemetry.txt) samples from the published v6 page at ffffffff87e75000 in live.sym use byte offset and width pairs. Sequence 674 to 710, sample ns at 80, PID 3 at 152, service runtime ns at 196, service pages at 204 and kernel heap backing at 6632. VFS consumed 14632525557 ns over 20623496356 ns, or 70.95% of one core. Service pages stayed at 21244 and kernel heap backing at 16 MiB. These are concurrent samples, not a proof of leak freedom. No exact live kernel allocation or systemwide descriptor census.

The second boot finished the 900000 ms loop with [32000 complete cycles logged by 882270 ms](minix-02-evidence/long.txt). Progress was recorded every thousand cycles. [QEMU](minix-02-evidence/end2.jsonl) counted 456625 writes and 456627 flushes without failed flushes. After detach, lease settlement and ACPI S5, [offline Linux](minix-02-evidence/offline2.txt) verified keep.txt (18 bytes, 0644, UID and GID 0). The [third boot](minix-02-evidence/restart.png) read the same file, [detached and shut down](minix-02-evidence/restart.txt). The [second extraction](minix-02-evidence/offline3.txt) was byte-identical. Both forced checks returned 0 with two inodes and 70 zones counted by fsck including metadata. The test disk SHA-256 was 929c143e92b13a045ff53717d50318310a3697bf373d39d257dec9d52bbfa6dd.

The private profile initially blocked [service startup](minix-02-evidence/noauto-before-4.txt) twice. QMP stopped those isolated boots before any manual mount. The disk hash stayed unchanged. The kernel's existing boot prerequisite check had required publication of every configured present partition, including the new manual one, before spawning StorageCtl clients. It now excludes noauto only from the startup prerequisite. Reservation, UUID and owner checks still inspect that entry. This is the only boot policy adjustment. The failing intermediate build is named final in the identity list, the corrected build is named manual.

### Private desktop profile

The [configuration regression](minix-02-evidence/config.txt) passed separately with the switch both disabled and enabled. [Boot six](minix-02-evidence/desktop.txt) completed the benchmark, 100 more remounts in 660 ms and the UTF-8 test. Every one of those 100 pre-detach samples had zero mount references, four global handles, two allocated inodes, two allocated data zones and 192961 requested VFS heap bytes. The benchmark reused fd 3 for all 256 creates. Two later detachments after desktop use both had four handles, zero references, five inodes, five zones and 193165 heap bytes. The extra three live objects were intentional. The 204-byte heap increase is unattributed. Repeated descriptor reuse and process reaping give partial cleanup evidence. Neither a full descriptor census nor long-duration heap stability on this revision was established. The 15-minute run was on the earlier storage profile.

The [native benchmark](minix-02-evidence/benchdone.png) wrote 512 KiB in 3260 ms (0.153 MiB/s including create) and verified it in 710 ms (0.704 MiB/s). Sequential transfers and random overwrites used 1 KiB buffers. Seed 42 selected aligned offsets. Per-sector barriers remained enabled. The following means divide 256 accumulated coarse guest-clock durations by 256. Individual calls often measured zero ticks. Directory timing covers one 1024-byte page of the small root directory.

| Operation | Mean ms |
| --- | ---: |
| Seek and read | 1.80 |
| Seek and overwrite | 4.57 |
| File sync | 0.66 |
| Create | 4.41 |
| Open, read one byte and close | 3.09 |
| Unlink | 6.17 |
| List | 1.76 |

[Files](minix-02-evidence/newfolder.png) created New Folder via Ctrl+Shift+N. In it the context menu created [New Text File.txt](minix-02-evidence/newtext.png). Text Editor saved [first](minix-02-evidence/save1.png) then [first second](minix-02-evidence/save2.png). Files [refreshed](minix-02-evidence/refresh.png). Its Delete key did not remove a second empty document and no deletion action was found. The [Shell](minix-02-evidence/cat.png) removed that file. No writable FAT32 disk was attached for either copy direction. [Guest](minix-02-evidence/deny.png) could neither create a directory nor mount nor read keep.txt. After a successful root detach and remount a new [editor process](minix-02-evidence/reopened.png) opened the saved content. Both GUI rounds closed with Alt+F4 and reaping. [QEMU](minix-02-evidence/end6.jsonl) counted 8760 writes and 9324 flushes without failed flushes.

After shutdown and again after [cold boot](minix-02-evidence/cold.png), [busy refusal](minix-02-evidence/busy.png), successful detach and [S5](minix-02-evidence/cold.txt), both [first](minix-02-evidence/offline6.txt) and [second](minix-02-evidence/offline7.txt) offline checks found five inodes and 73 zones including metadata. Both partition hashes match. Run `bash tools/minix/verify.sh "$image" desktop` for this layout. Linux checked keep.txt, خورشید.txt containing Unicode followed by LF, and the 12-byte editor file, plus absence of both the denied directory and removed file. [Initial](minix-02-evidence/hashes6.txt) and [repeated](minix-02-evidence/hashes7.txt) inode dumps include SHA-256 digests in that order, labelled by first zone and byte count. Both [TTY](minix-02-evidence/unicode.png) and Files render placeholders. The escaped Shell output in desktop.txt preserves the UTF-8 bytes. The graphical glyph path and standalone Terminal remain unqualified.

## Follow-up and installer recommendation

The Persian placeholder is reproducible in the code path from UTF-8 listing presentation to the TTY grid. sunlight-tui/src/lib.rs draw_terminal_glyph maps characters outside a small supported set to '?' and fontatlas.rs stops at 0x7e. There is no Persian shaping in that ASCII paint path. Preserve the byte spelling. Qualify bidi, shaping and font coverage separately in TTY and graphical Terminal.

Keep the installer unchanged. Retain FAT32 EFI, removable-media and rescue support. Require verified loader access to kernel and resources before even a read-only System experiment. Keep SunApps independent. Preflight every bundle component in UTF-8 bytes and the complete path, resource counts, file sizes and inode budgets. A tracked-path scan found 43462 paths with components over 60 bytes, including long audit traces. A narrower scan of tracked paths containing sunapp and the assets and sunlight-fs trees found none. That scan omits downloaded bundles and generated Cargo artifact names. Long crate names with hashes and extensions, package resources and user documents can exceed the limit. Reject incompatibilities explicitly without truncating names. The bounded writer is unsuitable for general Home. Experimental State needs independently verified recovery, schema compatibility and interrupted multi-file publication tests. Preserve independent Home and State backups, signed inactive generations, exact manifests, a recoverable selector and cold rollback.

MINIX-03 should address rename and replacement, open-unlink lifetimes including mappings, stat and symlink ABI, chmod/chown, link creation, umask, authorization races, directory sync, quotas and descriptor accounting. MINIX-04 must test actual transport faults and power cuts, independently inspect clones, detect cross-links and leaks, verify repaired data, and exercise generation rollback before any installer proposal. Follow the [servicing policy](sunlight-system-servicing.md) and [update roadmap](sunlight-system-update-roadmap.md).
