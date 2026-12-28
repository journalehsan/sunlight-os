# SunFS security architecture

**DRAFT policy boundary.** The filesystem stores metadata; it does not issue runtime authority. See [SUNFS-00](SUNFS-00.md) and [architecture](ARCHITECTURE.md).

## Authorization ownership

The VFS and kernel enforce caller credentials, descriptor rights, path ancestry, mount policy, capability scope, user isolation, and protected-path restrictions. SunFS validates object graphs and stores uid, gid, mode, and future ACL data. Those fields inform VFS decisions but do not grant device access, administrator authority, SM permission, or executable admission. A filesystem UUID, inode, path, volume label, PARTUUID, or checksum is an identifier, not authentication.

System writes continue through SM and the authorized installer/update owner. SunFS cannot publish or replace protected system files based on metadata bits. Home, State, Applications and system generations retain separate storage and rollback boundaries. Multi-user isolation requires VFS permission checks and mount/descriptor capabilities on every access, including mmap, execution, metadata queries and retained descriptors. Rename/unlink and mounted-directory operations preserve those checks across races.

## Untrusted media and malformed input

Treat all bytes from a volume as hostile. Validate checksum and record type, version, UUID, self-address, generation, ranges, alignment, arithmetic, lengths, feature masks and reserved bytes before following references. Use bounded iterative graph walks and fallible allocation; reject cycles, duplicate object identities, overlapping extents, duplicate physical owners, invalid UTF-8, excessive depth/fanout, invalid timestamps and inconsistent allocation counts. Never use disk-provided recursion depth or count directly as an allocation size. The independent checker must not share mount/allocator acceptance logic.

Names preserve valid UTF-8 spelling. Exact-match case-sensitive lookup is the recommended baseline; no locale-dependent folding. Normalization remains open until collision and portability policy is specified. ACL encoding, inheritance, mask behavior and maximum xattr sizes remain open. Until implemented and qualified, report unsupported operations rather than synthesizing success.

## Encryption, secure deletion, integrity

These are separate designs. Do not invent cryptographic algorithms. If encryption is later needed, use an established reviewed construction through a maintained provider, with key lifecycle owned outside the filesystem and a versioned authenticated metadata/data scheme. Secure deletion on SSDs cannot be promised by overwriting logical blocks because wear leveling and remapping may retain data; use device sanitize or cryptographic key destruction where appropriate and state the limits. Checksums detect accidental corruption and do not provide authenticity. Verified system integrity requires signed manifests/boot trust and update policy above the filesystem; an ordinary checksum is not a signature.

## Capabilities and lifecycle

The block lease is exclusive to the published filesystem owner while mounted. Revocation stops new requests, accounts for pending I/O and mappings, and retires DMA/request storage only after completion or proven fencing. A timeout alone does not release ownership. Uncertain writes quarantine the attachment and make the filesystem fail-stop until a recovery path validates media. No application, checker, or service may bypass lease admission by opening a raw device or reusing a stale attachment.
