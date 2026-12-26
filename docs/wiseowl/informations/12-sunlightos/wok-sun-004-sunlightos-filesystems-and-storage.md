# SunlightOS Filesystems and Storage

- **Document ID:** `WOK-SUN-004`
- **Domain:** SunlightOS Architecture and User-facing Capabilities
- **Subdomain:** runtime hierarchy and persistence
- **Short description:** Summarizes the installed namespace and storage boundaries.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

RAM root, `/boot`, `/state`, `/mnt`, VFS, FAT32, StorageCtl, persistent state and durability limits.

## Main content

The installed hierarchy distinguishes `/bin`, `/sbin`, `/usr/bin`, `/usr/sbin`, `/usr/libexec`, `/Applications`, `/state`, `/run`, `/proc` and `/sys`. The default boot path uses a RAM root; mounted storage and persistent state are separate concerns. `/state` requires its documented trust and mount path, while runtime storage operations are scoped by StorageCtl and VFS policy.

The architecture assigns namespace and enforcement mechanisms to the kernel/VFS boundary and filesystem interpretation to the documented owner. FAT32 support exists in the source, but metadata, permissions and crash recovery limits must be stated from the storage audits. A placeholder directory or boot image resource is not proof of a durable disk mount.

## Definitions and terminology

**RAM root:** memory-backed root namespace. **Protected mount:** mount whose lifecycle cannot be freely detached. **StorageCtl:** documented privileged storage control interface. **PARTUUID:** partition identifier, not an authorization proof. **Durability:** persistence guarantee after a specified synchronization boundary.

## Practical examples

To explain whether a file is persistent, identify its mount, owner, storage backend and synchronization path. “The file exists after boot” needs a reboot or installed-state observation, not only a source entry.

## Related concepts

VFS; FAT32; mounts; permissions; boot; Wise Owl MemoryDB state.

## Source references

- [`sunlight-filesystem-hierarchy.md`](../../../architecture/sunlight-filesystem-hierarchy.md)
- [`runtime-storage.md`](../../../storage/runtime-storage.md)
- [`filesystem-boundaries-and-roadmap.md`](../../../storage/filesystem-boundaries-and-roadmap.md).

## Limitations and uncertainty

The storage documents contain both current behavior and migration proposals. They explicitly limit claims about power-loss recovery, persistent identity and production activation.
