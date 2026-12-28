# SunFS on-disk format (SUNFS-00 proposal)

**DRAFT — no binary structure below is approved.** The existing [v0.2 format](sunfs-on-disk-format-v0.2.md) is a historical experiment, not this format's normative definition. SUNFS-01 must implement and test byte codecs before offsets are frozen. Never cast Rust structures onto disk or rely on compiler padding.

## Format design

Use a volume-relative address space and fixed 4096-byte metadata pages as a starting point, while the device adapter translates to 512-byte sectors. All multi-byte integers are little-endian. UUIDs and magic values are byte arrays. Every offset, count, multiplication, range and conversion is checked before allocation or I/O. Pages are 4096-byte aligned; reserved bytes are zero and unknown mandatory features reject. Reader limits cap every count and traversal. Exact CRC choice, checksum coverage and file-data checksum policy are **open proposals**; CRC detects accidental corruption and never authenticates hostile media.

## Proposed volume map

```text
volume block 0       primary superblock copy
volume block 1       secondary superblock copy
volume blocks 2..N   checkpoint slots / reserved bootstrap records
volume block N+1..   append/allocation space for immutable metadata and data
```

Actual placement, alignment to device atomicity hints, checkpoint slot count, log segmentation, and metadata reserve are open until tested. Two independently checksummed superblock copies identify the same filesystem UUID, volume geometry, format version and feature masks. Disagreement is an inspection condition, not a reason to guess. A checkpoint is valid only if its entire dependency graph validates. A secondary root is fallback only while its full allocation closure remains protected.

## DRAFT structures

The table states a proposed logical record, not a byte-frozen ABI. `u16/u32/u64` are unsigned little-endian, `i64` is signed little-endian, and `bytes[n]` is a literal byte array. Each page includes a common header and type-specific payload. Candidate common header fields, in order:

| Field | Width | Purpose |
|---|---:|---|
| magic | bytes[8] | Identifies SunFS and record family. |
| record_type | u16 | Superblock, checkpoint, object, directory, extent, allocation or xattr. |
| header_version | u16 | Header codec version. |
| header_bytes | u16 | Explicit header length. |
| flags | u16 | Type-scoped flags; unknown mandatory flags reject. |
| filesystem_uuid | bytes[16] | Volume identity. |
| self_address | u64 | Volume-relative filesystem block address. |
| generation | u64 | Record/checkpoint generation. |
| payload_bytes | u32 | Exact initialized payload length. |
| checksum_algorithm | u16 | Explicit algorithm identifier. |
| checksum_bytes | u16 | Encoded checksum length. |
| checksum | bytes[16] | Reserved checksum width; exact use is OPEN. |
| reserved | bytes[12] | Zero in this draft. |

This candidate header is 84 bytes before alignment padding. Its size and checksum field are not approved. Checksums must include the complete encoded record with checksum bytes zeroed, including defined zero padding, and bind type, UUID, address and generation to detect accidental relocation.

| Record | DRAFT fields and intent |
|---|---|
| Superblock | Major/minor version; minimum reader; compatible, read-only-compatible and incompatible feature masks; UUID; volume block count; metadata/data geometry; root/checkpoint locations; format limits; creation time validity; copy index; reserved zeros. |
| Checkpoint | Monotonic generation; previous generation; root object ID; object-index, allocator and snapshot-table roots; transaction sequence; completion state; digest/checksum. Publication record, not an in-place active bit. |
| Object/inode | Stable object number and incarnation; kind; mode; uid/gid; link count; logical size; parent identity where applicable; extent/directory/xattr roots; timestamps with validity flags; object generation. |
| Directory leaf/index | Owning directory ID; level/page identity; sorted variable-length records mapping UTF-8 name bytes to object ID and incarnation; lengths and flags. B-tree or equivalent bounded structure is OPEN. |
| Extent record | Logical starting block; run length; physical starting block; allocation generation; optional checksum reference/flags. Extents do not overlap; holes have no physical extent. |
| Allocation record | Region/range, allocation state, generation/epoch and checksum. Cross-check against retained checkpoint closures and runtime reservations. Bitmap/tree/region-summary choice is OPEN. |
| Xattr record | Namespace identifier, name length, value length and bytes; bounded values; no runtime capability material. |
| Snapshot record | Snapshot UUID/name, immutable root checkpoint and retention metadata. Enabled only after SUNFS-06. |

The following field widths make the design review concrete while remaining
**DRAFT**. References are proposed as `address:u64, generation:u64,
checksum:bytes[16]` (32 bytes). Object IDs are proposed as
`number:u64, incarnation:u64` (16 bytes); UUID remains in the common header.
Payloads are followed by zero padding to 4096 bytes.

| Payload | Ordered fields and widths |
|---|---|
| Superblock | `major:u16, minor:u16, minimum_reader_major:u16, minimum_reader_minor:u16, compatible_features:u64, readonly_features:u64, incompatible_features:u64, volume_blocks:u64, filesystem_block_bytes:u32, device_sector_bytes:u32, root_checkpoint:Ref32, checkpoint_slot_count:u32, reserved:u32, checkpoint_slots:u64[3], max_objects:u64, max_file_bytes:u64, created_seconds:i64, created_nanos:u32, created_valid:u32, copy_index:u32, reserved:bytes[12]`. UUID is in common header. |
| Checkpoint | `generation:u64, previous_generation:u64, root:ObjectId16, object_index:Ref32, allocation_root:Ref32, snapshot_root:Ref32, transaction_sequence:u64, state:u32, reserved:u32, graph_digest:bytes[16]`. |
| Object | `object_id:ObjectId16, kind:u16, flags:u16, mode:u32, uid:u32, gid:u32, link_count:u32, size_bytes:u64, parent:ObjectId16, extent_root:Ref32, directory_root:Ref32, xattr_root:Ref32, atime:(i64,u32,u32), mtime:(i64,u32,u32), ctime:(i64,u32,u32), birth_time:(i64,u32,u32), object_generation:u64`. Each time tuple is seconds, nanoseconds, validity/reserved word. |
| Directory record | `record_bytes:u16, name_bytes:u16, flags:u32, target:ObjectId16`, then `name_bytes` UTF-8 bytes and zero padding to 8-byte alignment. |
| Extent record | `logical_start:u64, physical_start:u64, block_count:u32, flags:u32, allocation_generation:u64, data_checksum_ref:u64`. |

Proposed initial limits, all requiring codec/scale tests before approval: 255
UTF-8 bytes per name component; 4096 bytes per encoded path at the filesystem
boundary (the current native path ABI may impose a lower limit); 1 TiB minimum
design target volume; 16 TiB maximum logical file size; 1 billion objects as a
scale target; metadata pages 4096 bytes; timestamps as signed 64-bit seconds
plus nanoseconds below 1,000,000,000. These are design targets, not claims that
the current prototype meets them. The actual format ceiling must be consistent
with every index, allocator, tool and recovery budget.

Stable object identity is proposed as `(filesystem_uuid, object_number:u64, incarnation:u64)`. IDs do not wrap or silently recycle. Reuse requires durable generation/tombstone proof and no references from open objects, mappings, retained checkpoints, snapshots or in-flight operations. Maximum volume and file sizes must be explicit and cannot be inferred from integer width alone.

## Versioning and compatibility

Major version changes may alter required semantics. Minor changes may add only structures a compatible reader can skip or interpret under explicit lengths. Feature masks have three classes: compatible (old reader may ignore), read-only-compatible (old reader may inspect but must not write), and incompatible (old reader must refuse mount). Unknown flags never silently enable a writer. A minimum-reader version is checked before following pointers. Format upgrades use a separately crash-tested copy/migration process; never rewrite a version number in place and assume compatibility.

## Decisions still open

Select checksum algorithm and coverage; 4 KiB versus device-aware metadata granularity; checkpoint count and placement; scalable object and directory indexes; allocation map versus region summaries; physical record alignment; timestamp range and clock provenance; maximum filename/component/path lengths; normalization/case policy; ACL record encoding; data-checksum default; sparse extent granularity; and whether segment cleaning remains in v1. Each choice needs a golden codec vector, malformed fixtures, compatibility behavior, and stated failure model.
