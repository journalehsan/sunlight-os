# Wise Owl MemoryDB, Identity and Provenance

- **Document ID:** `WOK-OWL-003`
- **Domain:** Wise Owl Architecture and Capabilities
- **Subdomain:** durable records and installation continuity
- **Short description:** Describes the documented durable store and identity authority.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

WAL, segments, indexes, records, trust, tombstones, source deletion, persistent identity and generations.

## Main content

`wiseowl-memorydb` owns durable long-term records, provenance, trust metadata, relationships, tombstones, indexes, WAL recovery and persistent identity authority. `sunlight-kv` remains the medium-term store and is not the complete LTM backend. Records can be active, superseded, tombstoned or quarantined; insertion alone does not make a record a verified fact.

Persistent identity is distinct from a boot, hardware or user session identity. The design separates installation ID, activation ID and `IdentityId`, and requires explicit recovery rather than silently regenerating an established identity. Service generations and session bindings fence stale clients and records.

## Definitions and terminology

**WAL:** write-ahead log. **Segment:** append-oriented storage file. **Tombstone:** durable marker that hides or removes a prior record. **Trust level:** metadata describing confidence/origin. **Generation:** incarnation identifier used to reject stale references.

## Practical examples

When a MemoryDB service restarts, the client should reconnect to the expected endpoint and identity generation, then distinguish “database unavailable” from “database returned no records.”

## Related concepts

Durability; document ingestion; security; session identity; recovery.

## Source references

- [`WISE_OWL_LONG_TERM_MEMORY.md`](../../WISE_OWL_LONG_TERM_MEMORY.md)
- [`wise-owl-persistent-identity-design.md`](../../wise-owl-persistent-identity-design.md)
- [`identity-phase-a.md`](../../identity-phase-a.md).

## Limitations and uncertainty

Some identity and recovery documents are design proposals or qualification plans. Source implementation and installed runtime evidence must be checked before claiming a particular recovery path is available.
