# SUNLIGHT-SERVICE-MANAGER-02 — Dependency recovery

23 December 2026 · **PARTIAL**. [Inventory, graph and samples](sunlight-service-manager-02-results.json) · [SERVICE-01](sunlight-service-manager-01.md)

## First failure and repair

Fresh boots of SERVICE-01 Alpha (target/sm02-repro/{live,disk}) independently reproduced the failure. Init had handed off storage; sunlightd submitted /sbin/wiseowl-memorydb (422448 bytes, mask 0x180 logging and secure-random) after VFS and rand. PID 37, parent 12, system 0:0, started before desktop login. NativeIdentityStorage::open handles missing stat by creating /state/wiseowl-memorydb mode 0700. That mkdir returned EACCES. The VFS namespace callback used Actor::User, with no service scope. Even provisioning the directory would hit syscall 154's unconditional EIO (2856acf59, November 29). Existing migration limitation, also observed in IDLE-02. Neither a missing ELF nor a spawn timeout. The 1 s spawn call succeeds; suspended startup parks before registration and has no exit or reap. Simple unit process state cannot prove readiness.

Kernel now stamps the existing embedded daemon identity and passes MemoryDB provenance through authenticated file OPEN and mutation requests. VFS checks UID, service subtree and protected FAT state mount. DIR_SYNC uses the namespace receipt and actual backend barrier. No broad root grant. Diskless and ordinary untrusted media still suspend; no volatile identity. Ordinary candidate ISO 91270949fd39698fd6d2e0b239163992ede31ecd3987f08dda9b9453be387b2e reproduced denial on both. A disk boot alone does not supply protected state.

## Dependency graph and inventory

Consumer → provider. MemoryDB requires rand and orders after VFS and rand. Memoryd orders after KV and DB; indexd orders after VFS and DB. Both want DB. Brain wants DB but can start degraded. Existing sunlightd deps_ready checks wiseowl.memorydb.v1; pending entries have no dependency deadline. Negative pair: no DB endpoint and neither dependent launched. Positive pair: identity Ready, DB publication, one memoryd and one indexd, both registered, index discovered DB, autostart drained. This demonstrates cold activation, not live recovery, concurrent duplicate exclusion or successful database operations.

JSON inventory retains SERVICE-01 observations and edges. live/disk are fresh negative captures; trusted_state refers to the successful topology. 44 rows including 22 manager units, 18 resident managed processes. 37 active leaders; storagectl and swapd completed, USB mouse probe failed, Solar manual, lock presenter and thumbnailer inactive, secret test excluded. Running and ready is provisional for non-DB services: process presence plus prior audit, not independent functional probes. Network has no NIC; Brain registration does not establish trust recovery.

## Reproduction and accounting

Build serially with SUNLIGHT_TRUST_LEGACY_STATE=1 ./tools/build.sh --release target/sm02-trusted. Development trust only. Create a fresh 64 MiB FAT32 SUNSTATE superfloppy (mkfs.fat -F 32 -n SUNSTATE -C target/sm02-state.raw 65536). Use snapshot overlays; install ISO through test_uac_gui.disposable_disk, boot SATA ide.0 so virtio-blk at 0xa selects state. With virtio OS first the kernel selected GPT and DB stayed parked. Q35 BIOS, host CPU, no NIC, virtio VGA 1280×800. Local sampler: PYTHONPATH=tools python3 target/sm02-sample.py NEW_DIRECTORY live 2048 1 (or disk). Build-specific SERVICE-01 layout, scheduler 0xffffffff86243b00 and frame owners 0xffffffff8628e948. Raw data target/sm02-{a,b,c,d,e,f}-{live,disk}. Concurrent guests; timing includes host contention and QMP pauses.

| Pair | MiB | CPUs | Managed frames live / disk | 180 s distinct user frames both |
|---|---:|---:|---:|---:|
| a | 2048 | 1 | 472292 / 472192 | 47300 |
| b | 512 | 4 | 78305 / 78205 | 47300 |
| c | 2048 | 4 | 471521 / 471421 | 47300 |
| d | 512 | 1 | 79076 / 78976 | 47300 |

One pair per configuration. Each reached 30/60/180 seconds from shell component ready. 4 KiB pages. 1005 cross-space shared frames included once in 47300; do not add mapped leaves, shared references, stack subsets or pinned module (21920 pages). DB 363 private pages, four stack. JSON columns specify per-leader page observations and per-interval summed task CPU ns and IPC generation deltas; divide by window seconds and 1e9 for cores. Audio is separate. Negative samples span ~30–40 s. Extra e-disk PMM owner capture at 180 s: image 32367, heap backing 4096, tables 418, user private class 23603, SHM 1004, other 26. Tag 255 is not a free-memory count. PMM class and user mapping counts overlap. No full synchronized class matrix, per-service heap, timer attribution or measured stop/restart reclaim. No savings inferred.

## Open gates before SERVICE-03

1. Resolve kernel/src/vfs_n1i_test.rs:50 write settlement panic with DMA pinned on e-live, f-live, f-disk and TCG live. Preserve failed overlays as retired; no durability inference. TCG disk drained. Repeat three stable pairs per configuration without host contention.
2. Validate durable reopen, service-only access including aliases, actual DB read/write and health, live dependency loss and restoration, duplicate start races, exact generation reap, resource return and refusal on stale ownership. No new restart policy.
3. Complete per-unit readiness probes, timer/heap and PMM matrix, safe optional-service reclaim. Files launched and reaped on both (5480 user frames, 20 tables each); Terminal and Wise Owl conversation UI opened. Typed greeting response unverified; poweroff timed out, host termination is not graceful shutdown. Require actual response, window detachment, session and storage settlement and ACPI exit.
4. VFS hosted release-feature suite 118 passed, one unrelated stale /etc/gitconfig absence assertion (now seeded in ramfs). Release builds passed. Keep scheduler, elevation and developer VM unchanged.
