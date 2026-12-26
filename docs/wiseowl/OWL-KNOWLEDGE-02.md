# OWL-KNOWLEDGE-02: Lexical Knowledge Pipeline and Retrieval

**Date:** 2026-12-26
**Status:** implemented and host-qualified; native compile-qualified

## Architecture findings

`OWL-KNOWLEDGE-01B.md` correctly identified two separate limits:

1. `IndexQuotaConfig::max_tokens_per_chunk` is 256.
2. `WiseOwlLexicalV1::tokenize` stops emitting when that quota is reached.

The old `chunk_blocks` implementation only enforced `max_bytes_per_chunk` and
ignored `ChunkingProfile::maximum_tokens`, so a document could be stored as one
payload while only its first 256 lexical tokens were indexed. The limit is not a
query limit, MemoryDB serialization limit, or IPC body limit. MemoryDB stores the
caller-supplied token set and has a separate bounded record quota.

Long URL failures came from character-count truncation in `bound_token`: a
multi-byte prefix could still exceed the 64-byte token quota. The fix bounds the
UTF-8 byte length and retains a stable hash suffix. The original URL remains in
the chunk payload and source provenance.

## Implementation

The existing `wiseowl-index` scan remains the owner of discovery, hashing,
Markdown parsing, chunking, tokenization, and atomic MemoryDB import. The new
`knowledge` module adds an explicit qualification manifest parser and a
`scan_qualified_listing` service entry point. It filters a discovered listing
before the normal scan; it does not create a second database or bypass the
existing transaction path.

The pipeline is:

1. Discover a deterministic sorted listing.
2. Filter it using `informations/qualification.tsv`.
3. Validate UTF-8 and parse Markdown blocks.
4. Keep heading context with each chunk and split at heading, block, byte, or
   lexical-token boundaries.
5. Normalize and tokenize with `WiseOwlLexicalV1`.
6. Insert the document and chunks through `ingest_source_atomic`.
7. Reconcile the stable import key and persist the source manifest.
8. Query MemoryDB through the existing lexical token index.

Qualification is explicit. `README.md` is `needs_revision`, `TEMPLATE.md` is
`rejected`, and neither is indexed. Topic documents and `TAXONOMY.md` are
`qualified_with_warnings`; warnings remain a corpus property and are not
silently promoted to verified runtime claims.

## Chunking and URLs

Heading blocks now establish the active heading path and are included as context
in the following chunk. Chunks flush before a new heading and before the
configured byte or token budget is exceeded. Oversized blocks are emitted as
bounded UTF-8 pieces. The default 256-token limit remains unchanged and is now
enforced by chunk generation, so tokenizer truncation is not used as a hidden
document-loss mechanism.

URL text is preserved in the original payload. Lexical normalization may split
URL punctuation into searchable components, while a long path component is
bounded to the tokenizer byte quota with a deterministic hash suffix. Query
parameters, percent-encoded characters, multiple URLs, and adjacent ordinary
text have regression coverage. The `source_path` and `original_source` retrieval
fields identify the original document; the chunk payload is the recovery source
for exact URL text.

## Idempotency and persistence

Stable import keys combine source identity, revision, strong SHA-256 digest,
parser, tokenizer, chunker, scope, owner, and ingestion configuration. An
unchanged scan reuses the existing generation. A changed source creates a new
generation with `supersedes`; MemoryDB source deletion and generation state keep
obsolete chunks out of ordinary queries. The existing pending-import and
reconciliation path remains responsible for interrupted transactions.

The integration test verifies unchanged re-ingestion and changed-source
replacement while preserving unrelated records through the existing source
scoping rules. MemoryDB's durable-store recovery tests remain the persistence
authority; this milestone did not add a second persistence implementation.

## Retrieval API

`search_lexical` still uses the existing token inverted index and now orders by
`TokenRelevanceDesc`. Each result includes the memory ID, source ID, lexical
score, preview, WOK document ID, title, source path, heading section, and an
original-source reference. `record_role=document_chunk` and the source ID let
callers distinguish imported knowledge from conversation memory. No semantic
matching, embeddings, or answer generation were added.

## Evaluation

`OWL-KNOWLEDGE-02-evaluation.tsv` contains 50 stable English questions: 46
qualified topical questions and four deliberately unsupported no-result
questions. The test runs them against a real in-memory MemoryDB through the
service API after ingesting the repository corpus.

Measured host run on 2026-12-26:

| Measure | Result |
|---|---:|
| Documents considered | 49 |
| Documents accepted | 47 |
| Documents rejected | 2 |
| Generated chunks | 376 |
| Documents requiring multiple chunks | 47 |
| Average chunk lexical tokens | 31.5 |
| Maximum chunk lexical tokens | 126 |
| Chunks at 256-token limit | 0 (0%) |
| Recall@1 | 0.717 |
| Recall@5 | 0.717 |
| Mean reciprocal rank | 0.665 |
| No-result accuracy | 1.000 |
| Duplicate retrieval rate | 0.000 |
| Ingestion duration | 31–33 ms |
| 50-query duration | 19 ms |

Recall@5 equals Recall@1 for this fixed lexical query set because relevant
documents that matched were ranked first; the remaining misses are lexical
vocabulary mismatches, not semantic failures. The result is intentionally
reported as lexical retrieval quality rather than semantic understanding.

## Compatibility

`cargo test -p wiseowl-index --target x86_64-unknown-linux-gnu` passes all 100
crate tests, and the knowledge integration tests pass. The native compile check
`cargo check -p wiseowl-index --no-default-features --features sunlightos
--target x86_64-unknown-none` also passes. No native SunlightOS daemon execution,
guest ingestion, or guest retrieval was run, so those remain unqualified.

## Known limitations

- Qualification metadata currently contains status, path, and document ID; rich
  aliases, related-document IDs, and evidence-status fields remain future
  metadata extensions.
- URL lexical matching is component-based; exact URL search should use the
  preserved payload/source reference.
- Lexical retrieval has no stemming, synonym expansion, or semantic ranking.
- The report does not claim native runtime or installed-VM execution.

## Recommended next milestone

Add explicit qualification metadata for aliases, related WOK IDs, evidence
status, and source revision, then compare this stable lexical baseline with a
separately qualified semantic retrieval experiment. Keep the lexical pipeline
and its evaluation dataset unchanged for that comparison.

## Changed files

- `wiseowl-index/src/chunk.rs`
- `wiseowl-index/src/ingest.rs`
- `wiseowl-index/src/knowledge.rs`
- `wiseowl-index/src/lib.rs`
- `wiseowl-index/src/protocol.rs`
- `wiseowl-index/src/scan.rs`
- `wiseowl-index/src/service.rs`
- `wiseowl-index/src/stats.rs`
- `wiseowl-index/src/tokenize/lexical.rs`
- `wiseowl-index/tests/knowledge_evaluation.rs`
- `docs/wiseowl/informations/qualification.tsv`
- `docs/wiseowl/OWL-KNOWLEDGE-02-evaluation.tsv`
- `docs/wiseowl/OWL-KNOWLEDGE-02.md`

No original Markdown corpus file was modified.
