# Wise Owl Memory Layers

- **Document ID:** `WOK-OWL-001`
- **Domain:** Wise Owl Architecture and Capabilities
- **Subdomain:** foundation, runtime, conversation and learned memory
- **Short description:** Defines the boundaries among Wise Owl’s distinct data lifetimes.
- **Document version:** 1.1
- **Creation date:** 2026-12-26

## Intended knowledge scope

Foundation Memory, Runtime Context, STM, MTM, LTM, conversation state and what each layer may contain.

## Main content

Foundation Memory is immutable build-time identity, product and policy knowledge compiled into `wiseowl-braind`. Runtime Context is a fresh, read-only snapshot gathered from existing service owners and discarded rather than learned. Conversation is request/session input. STM is bounded request-local working context. MTM stores selected user or session preferences through `sunlight-kv`. LTM stores durable records and indexes in `wiseowl-memorydb`.

The layers have different authority and retention. Runtime facts must not be promoted merely because they were observed. Learned or imported records require provenance and trust metadata. A response should say whether it came from immutable foundation data, a live snapshot, a user/document record or the current request.

## Memory service quota

The default working and hot RAM accounting ceiling for wiseowl-memoryd is 2 MiB. This quota covers the service’s bounded working and hot accounting, not whole-process residency or cold spill.

## Definitions and terminology

**Foundation Memory:** immutable shipped records. **Runtime Context:** transient live snapshot. **STM:** bounded working memory. **MTM:** medium-lived preferences/onboarding state. **LTM:** durable long-term records and indexes. **Provenance:** record of origin and derivation.

## Practical examples

A current hostname belongs in Runtime Context; a user-confirmed preference may belong in MTM; an indexed document fact belongs in LTM with source provenance. None of these categories is automatically a policy grant.

## Related concepts

MemoryDB; indexing; identity; policy; conversation; privacy.

## Source references

- [Repository reference](../../../wiseowl/WISE_OWL_MEMORY_FOUNDATION.md)

- [`wiseowl-runtime-context-v1.md`](../../wiseowl-runtime-context-v1.md)
- [`WISE_OWL_MEMORY_FOUNDATION.md`](../../WISE_OWL_MEMORY_FOUNDATION.md)
- [`WISE_OWL_LONG_TERM_MEMORY.md`](../../WISE_OWL_LONG_TERM_MEMORY.md)
- [`wiseowl-foundation-memory.md`](../../wiseowl-foundation-memory.md).

## Limitations and uncertainty

The repository contains implemented, partial and planned phases. This corpus is human-reviewable source material and is not itself learned or ingested by Wise Owl.
