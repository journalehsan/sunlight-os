# OWL-CHAT-01: Minimal Grounded English Conversation

This bounded GroundedChat path is the current Route B baseline in the
[canonical cognitive architecture](COGNITIVE-ARCHITECTURE.md). Its lexical
limits do not define Wise Owl's future language, logic, or thinking
capabilities.

**Date:** 2026-12-26
**Status:** host integration implemented; native runtime not run

## Chat entry point

`wiseowl_brain::chat::GroundedChat::respond` is the bounded chat entry point.
It accepts one English turn, uses a `KnowledgeRetriever`, and renders the
retrieved `SearchHit::preview` with its existing `document_id` and `section`.
`IndexKnowledgeRetriever` is the production adapter over
`wiseowl_index::IndexerService::search_lexical`.

The session stores only the latest grounded topic, memory ID, source ID,
document ID, source path, section, and preview. It never stores an answer as
knowledge text. Follow-up recognition is an explicit allowlist and resolves
`that` only against this session's latest grounded reference.

## Reproducible demo

```sh
cargo test -p wiseowl-brain --target x86_64-unknown-linux-gnu --test owl_chat -- --nocapture
```

The test ingests `docs/wiseowl/informations` through the OWL-KNOWLEDGE-02
qualification manifest and the real `IndexerService`/MemoryDB pipeline.

Example transcript from the test:

```text
User: Rust ownership borrowing lifetimes
Wise Owl: Rust Ownership, Borrowing and Lifetimes/Main content
           Rust assigns each value an …
           Source: WOK-RUST-001 — Rust Ownership, Borrowing and Lifetimes/Main content

User: Can you say more about that?
Wise Owl: Rust Ownership, Borrowing and Lifetimes/Source references
           The Rust Programming L…
           Source: WOK-RUST-001 — Rust Ownership, Borrowing and Lifetimes/Source references
```

The integration test also verifies a fresh-session clarification, an explicit
no-result query, topic switching, and retrieval failure preservation. The
retrieval boundary rejects weak hits (`lexical_score < 2` or missing provenance)
without changing the last grounded topic.

## Known limits

- Matching is lexical and intentionally small; there is no model, embedding,
  synonym expansion, or answer generation.
- Only the explicit English follow-up forms in `is_supported_follow_up` are
  contextual. Other ambiguous references request a new question.
- The native GUI runtime was not available for this run: **native runtime not
  run**. The host integration exercises the real grounded chat and retrieval
  entry point; it does not claim an installed-guest UI transcript.

## OWL-KNOWLEDGE-02 metric check

The evaluator uses the same 46 supported questions for both Recall and MRR and
divides both by 46. However, its printed `Recall@5` is calculated with the same
`position(...)` test as Recall@1, so it is not a true top-five metric. MRR is
lower (0.665 versus Recall 0.717) because reciprocal rank gives partial credit
to relevant hits below rank one; that is compatible with the query set. The
report's statement that every matching relevant document was ranked first is
therefore inconsistent with the MRR value. This milestone does not change the
evaluator.
