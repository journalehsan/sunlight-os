# Filesystems, Namespaces and Paths

- **Document ID:** `WOK-FS-001`
- **Domain:** Filesystems and Storage
- **Subdomain:** names and objects
- **Short description:** Explains how filesystems map names to persistent or volatile objects.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Directories, files, mounts, path resolution, file descriptors, namespaces and special files.

## Main content

A filesystem provides objects and a naming structure. A path is interpreted component by component within a namespace; mounts can change which filesystem owns a prefix. Opening a path creates a handle or file description whose later operations need not repeat pathname lookup. This distinction matters when a name is renamed, replaced or unlinked after open.

A filesystem can be persistent, memory backed, virtual or a view generated from service state. A directory entry is not necessarily an executable image, and an installed marker is not necessarily the bytes that a loader executes. Explanations should distinguish the namespace object, the backing data and the authority that publishes it.

## Definitions and terminology

**Inode/file object:** filesystem object holding metadata and data references. **Directory entry:** name-to-object association. **Mount:** attachment of one filesystem view at a namespace path. **File descriptor:** process-local reference to an open file description. **Namespace:** set of names and attachment rules visible to a caller.

## Practical examples

Opening `/var/log/unit.log` and then renaming the path does not necessarily change the already-open file description. A service can read a generated `/etc/resolv.conf` view while the resolver owns the source state.

## Related concepts

Storage; permissions; VFS; durability; processes; path security.

## Source references

- POSIX filesystem and directory interfaces: https://pubs.opengroup.org/onlinepubs/9699919799/
- Linux VFS documentation: https://docs.kernel.org/filesystems/vfs.html
- SunlightOS hierarchy: [`sunlight-filesystem-hierarchy.md`](../../../architecture/sunlight-filesystem-hierarchy.md).

## Limitations and uncertainty

Filesystem semantics differ for links, rename, permissions, case sensitivity and persistence. A path in a repository is not evidence that the same path exists in the installed image.
