# Wise Owl Runtime Context and Grounding

- **Document ID:** `WOK-OWL-004`
- **Domain:** Wise Owl Architecture and Capabilities
- **Subdomain:** fresh facts and degraded answers
- **Short description:** Defines how Wise Owl should use current SunlightOS state.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Context providers, refresh classes, snapshot generations, provider failure, unknown values and source ownership.

## Main content

Runtime Context is a read-only snapshot assembled by small adapters over existing state owners. Providers identify themselves, declare a refresh class, clear only their fields and collect bounded data. The snapshot is published as a complete candidate so a reader sees an old complete snapshot or a new complete snapshot, not a partially updated one.

A failed provider clears its fields to unknown and does not stop request handling. The Brain does not directly own subsystem state or grant itself management authority to answer a status question. Freshness and generation checks matter when a proposed action depends on current state.

## Definitions and terminology

**Context Provider:** adapter that reads one existing owner. **Refresh class:** static, slow or fast collection schedule. **Snapshot generation:** monotonically changing identity for a published snapshot. **Grounding:** connecting an answer to trusted current or stored evidence.

## Practical examples

If the storage provider has no read-only capacity operation, Wise Owl should say storage capacity is unavailable instead of inferring it from unrelated mappings or write-oriented control data.

## Related concepts

Foundation Memory; policy; action intents; service health; evidence boundaries.

## Source references

- [`wiseowl-runtime-context-v1.md`](../../wiseowl-runtime-context-v1.md)
- [`WISE_OWL_BRAIN_FOUNDATION.md`](../../WISE_OWL_BRAIN_FOUNDATION.md)
- [`WISEOWL_MERCURY_ROADMAP.md`](../../WISEOWL_MERCURY_ROADMAP.md).

## Limitations and uncertainty

Runtime Context availability depends on the current services and permissions. A source audit or mock provider does not prove a live native snapshot.
