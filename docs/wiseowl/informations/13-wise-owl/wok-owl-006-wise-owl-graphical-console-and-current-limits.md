# Wise Owl Graphical Console and Current Limits

- **Document ID:** `WOK-OWL-006`
- **Domain:** Wise Owl Architecture and Capabilities
- **Subdomain:** presentation and qualification
- **Short description:** Summarizes the documented graphical console boundary and current capability limits.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Native IPC, presentation ownership, conversation scope, activity/health/privacy views, model status and qualification evidence.

## Main content

The Wise Owl graphical console is a presentation client over native IPC. It renders bounded conversation responses, clarification and confirmation states, activity receipts and health information. It does not access MemoryDB directly, execute commands, decide policy or create authority. Conversation history shown in the UI is bounded presentation state unless a separate documented memory operation stores something.

The current architecture explicitly limits claims: no general chat model, embeddings or semantic search are assumed; online providers are future boundaries; autonomous execution and hidden telemetry are excluded. The roadmap distinguishes designed, implemented, integrated and verified. A local response or source-level IPC path is not evidence that an installed QEMU conversation completed end to end.

## Definitions and terminology

**Presentation client:** UI that renders service results without owning authority. **Receipt:** bounded record of an action outcome. **Local bounded provider:** deterministic offline provider. **Qualification gate:** named evidence needed before accepting a workflow.

## Practical examples

For a console feature, qualify the UI layout, native IPC request/reply, session attestation, MemoryDB dependency behavior and visible result separately. If a provider is unavailable, show a bounded degraded state.

## Related concepts

Graphical console; Brain; session identity; policy; document corpus; testing.

## Source references

- [`WISEOWL_GRAPHICAL_CONSOLE_V1.md`](../../WISEOWL_GRAPHICAL_CONSOLE_V1.md)
- [`WISE_OWL_BRAIN_FOUNDATION.md`](../../WISE_OWL_BRAIN_FOUNDATION.md)
- [`WISEOWL_MERCURY_ROADMAP.md`](../../WISEOWL_MERCURY_ROADMAP.md)
- [`WISE_OWL_DOCUMENT_INGESTION.md`](../../WISE_OWL_DOCUMENT_INGESTION.md).

## Limitations and uncertainty

This corpus is an authored source set, not a trained model and not an assertion that runtime ingestion has occurred. Wise Owl capabilities remain version and qualification dependent.
