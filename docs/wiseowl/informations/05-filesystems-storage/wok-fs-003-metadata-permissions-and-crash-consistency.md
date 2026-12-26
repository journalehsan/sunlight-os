# Metadata, Permissions and Crash Consistency

- **Document ID:** `WOK-FS-003`
- **Domain:** Filesystems and Storage
- **Subdomain:** ownership and recovery
- **Short description:** Covers metadata policy and the limits of filesystem consistency claims.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

UID/GID, modes, timestamps, atomic rename, journaling or logging, fsync, recovery and fault injection.

## Main content

Metadata includes names, ownership, permissions, sizes, timestamps, allocation state and sometimes extended attributes. A permission check normally combines the caller identity, the object metadata and the requested operation. An application’s displayed owner or mode is not authority by itself.

Atomicity has a scope. An atomic rename can make a new name visible in one namespace operation, while the data blocks, directory entry and parent directory still need synchronization for a durability guarantee. Journaling, copy-on-write and write-ahead logging protect different sets of invariants. Recovery claims require tests that inject crashes at relevant points.

## Definitions and terminology

**Mode bits:** permission fields traditionally associated with read, write and execute. **Owner:** identity associated with an object. **Atomic rename:** namespace replacement appearing as one operation. **Journal/WAL:** log used to recover or order updates. **Crash consistency:** preservation of specified invariants after interruption.

## Practical examples

A safe configuration update commonly writes a temporary file, flushes its contents, renames it into place, then synchronizes the parent directory when the filesystem contract requires it.

## Related concepts

Authorization; storage I/O; transactions; recovery; path traversal.

## Source references

- POSIX `rename`, `fsync` and permission interfaces: https://pubs.opengroup.org/onlinepubs/9699919799/
- Linux filesystem documentation: https://docs.kernel.org/filesystems/
- SunlightOS filesystem audit: [`filesystem-boundaries-and-roadmap.md`](../../../storage/filesystem-boundaries-and-roadmap.md).

## Limitations and uncertainty

Permissions and durability guarantees differ across filesystems. The exact sequence needed for durable replacement is filesystem specific and must be stated by the owner.
