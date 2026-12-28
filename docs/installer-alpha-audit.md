# Installer, SunFS and inbound SSH — December 22, 2026

**Later architecture decision:** The [official system servicing policy](architecture/sunlight-system-servicing.md)
and [roadmap](architecture/sunlight-system-update-roadmap.md) separate guest
installation, optional system features, signed system generations, patches
and SunApp installation. This audit remains evidence for its stated source
baseline; its proposed installer steps are not implemented update services.

Source baseline: `a7091807a`. Proposed scope: one disposable QEMU VirtIO
disk, one firmware path initially, one local user. No physical disk or
guest installation was exercised. Start by proving disk-only boot with
the current immutable payload. Persistent user data, persistent system
state and a disk-backed root are three independently testable outcomes.

## What survives from Phase 6

The [historical description](history/phases/PHASE6_INSTALLER_STRUCTURE.md)
overstates completion. The [guest wizard](../services/install_sunlightos/src/main.rs#L95)
is absent from ordinary workspace/build registration. It defaults to
`/dev/sda`, substitutes fixed credentials for input, prints each operation
and success without doing I/O to the target, then spins. Keep the question
sequence only. The old run.sh disk switches are not the current interface.

The [host script](../tools/install_sunlightos.sh#L304) really formats FAT32
and ext4. Its source for rsync is the executing host's `/`; it masks copy
and BIOS installation failures and writes a legacy users.json with plain
SHA-256 password digests. Do not use it to seed a SunlightOS image.
Retire it from instructions. Neither an ext4 fstab nor writing the hybrid
live ISO establishes an installed root.

## Recommended milestones and exit tests

1. **Image rehearsal (smallest independent deliverable).** Build a read-only
   planner and host image builder restricted to newly created image files.
   Use GPT and a FAT ESP with Limine UEFI. Consume the release staging
   manifest, matching kernel, config, EFI loader and pinned resource module
   from [current packaging](../tools/make_hybrid_iso.sh#L78). Check hashes,
   extents and free space before writing. Reopen and verify; remove the ISO,
   boot twice and launch a packaged app. Test embedded compatibility separately.
   This still boots the existing runtime root.
2. **Guest installer (substantial).** Register a live-only administrative
   frontend and its executable source. Reuse authenticated storage authority
   and exclusive bounded leases; first establish which partition-table writes
   require new authority. Exclude source, mounted and ambiguous disks. Bind
   confirmation to identity, generation and layout; revalidate before writes.
   Generate account state through Account/UAC provisioning, never by copying
   live credentials. Publish boot selection last, after flush and readback.
   Test cancellation, target replacement, failed flush and interrupted install.
   Quarantine uncertain targets; no automatic retry or success banner.
3. **SunFS data pilot (large).** First import a hosted fixture read-only in
   Ring-3 VFS. Bind the [block contract](../sunlight-sunfs/src/block.rs)
   to checked partition leases. Validate bounds, feature bits, checkpoints
   and media identity; reject corrupt fixtures. Before enabling writes,
   resolve the [SFS-5B.6 blockers](audit/sunfs/sfs-5b6/remaining-blockers.json):
   drain/cancel races, callback and DMA mapping lifetime, guest allocation
   receipts, fencing, retirement and safe reuse. Preserve quarantine when
   ownership is uncertain. Prove durable write/flush ordering and recovery
   across power cuts with an independent checker. Start at a test mount.
4. **Home alpha (large).** Scale the engine first. Exercise a real user's
   documents, application settings and caches; preserve UID/GID, private
   modes, rename, truncate, open-unlink, sync and error behavior across boot.
   Authenticate the volume and account mapping before starting the session.
   Confirm another account cannot access it. Save in an app, close, reboot,
   reopen and compare bytes. Test full volume, removal and interrupted saves.
   Keep `/root` a separate administrator-only home. The existing
   [private FAT mount](apps/helios-git-authorized-user-storage.md) can rehearse
   data access earlier; its projected permissions do not qualify SunFS.
5. **System root alpha (largest).** First persist selected system state
   separately from home, including account records and protected service
   keys. For a true SunFS `/`, retain a minimal immutable bootstrap capable
   of starting VFS and recovery without disk-resident dependencies. Select
   the volume by identity, validate the system manifest and activate the
   namespace before dependent services. Verify executable loading, mappings,
   hierarchy, transient mounts, service startup, rollback and missing/corrupt
   root recovery. Never silently boot an empty writable substitute.

## Why scaling is a prerequisite

The [engine](../sunlight-sunfs/src/engine.rs#L19) has transactions, namespace
operations, orphan handling, recovery and cleaning, but limits a volume to
16 files and 16 non-root directories, 16 entries per directory, depth 8,
64-byte names and 64 KiB per file. [Recovery](../sunlight-sunfs/src/engine/recovery.rs#L159)
enforces limits too. File contents reside in memory; new inodes use fixed
0644/0755 modes and default ownership. Codec fields alone do not implement
access policy. Measure the intended tree and peak working set; budget indexed
metadata, bounded data caching, incremental updates, cleaner reserve and
checker compatibility together. Raising constants alone is insufficient.

## Parallel SSH work

The [September audit](ssh/READINESS_AUDIT_2026_09_21.md) predates native
std support. [Rabbit](../rappid-rabbit/Cargo.toml#L483) selects Tokio
rt/sync/time. The crates.io sparse index (`ru/ss/russh`, non-yanked 0.66.2
record observed for this audit) additionally requires Tokio io-util and
non-Wasm net. Its default crypto provider is aws-lc-rs; ring is optional.
This is metadata inspection, not a resolved or qualified dependency graph.
No russh entry in Cargo.lock or installed sshd was found.

1. In an isolated native spike, lock the dependency graph and prove a
   supported provider, secure randomness, timers and Tokio/Mio network
   readiness against net_server. [Native std preparation](../tools/native-std/prepare.py#L41)
   does not supply a net port. Test accept, idle wake, backpressure, EOF
   and cancellation. A stream adapter alone does not remove Cargo features.
2. Fix [openpty](../sunlight-libc/src/lib.rs#L876): CREATE returns master
   and control, not slave. Preserve ID/generation and use ATTACH_SLAVE.
   [Broker](../services/pty_server/src/main.rs#L1014) slave waits now exist;
   qualify master output/hangup and disconnect cleanup. Bind PTY creation
   and shell startup to the authenticated user's grant while preserving
   owner checks. Provide conventional terminal editing without relying on
   [graphical OSC 9001](../sunshell/src/main.rs#L3748).
3. Run a separate opt-in sunlightd service. Reuse strict ssh_config and
   secret_store; provision a unique protected host key per install outside
   user home. Require stable fingerprint after reboot, distinct fingerprints
   across installs and refusal on unreadable keys. Start with one non-root
   account, forwarding disabled. Verify OpenSSH login, resize, logout,
   abrupt disconnect and process/PTY settlement. Full SunFS root is not a
   prerequisite if protected durable state is independently qualified.

## Verification

Hosted results: 55 SunFS tests passed (12 codec, 11 cleaning, 13
laboratory, 11 namespace, 8 transaction), including simulated crash
matrices. Six SSH configuration tests passed. No native mount, disk boot,
russh build or SSH session was tested.

```sh
cargo test --locked --offline --target x86_64-unknown-linux-gnu -p sunlight-sunfs -p sunlight-sunfs-check -p sunlight-sunfs-lab
cargo test --locked --offline --target x86_64-unknown-linux-gnu -p sunlight-libc --lib ssh_config::tests -- --test-threads=1
```
