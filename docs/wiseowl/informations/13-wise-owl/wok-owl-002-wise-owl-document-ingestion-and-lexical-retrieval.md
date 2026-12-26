# Wise Owl Document Ingestion and Lexical Retrieval

- **Document ID:** `WOK-OWL-002`
- **Domain:** Wise Owl Architecture and Capabilities
- **Subdomain:** sources, chunks and indexes
- **Short description:** Explains the documented ingestion path for structured documents.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Authorized roots, scanning, SHA-256 content identity, parsing, chunking, lexical tokenization, provenance and transactional import.

## Main content

`wiseowl-indexd` discovers documents only under explicit authorized roots, computes strong content identity with versioned SHA-256 metadata, parses supported text formats, chunks deterministically and imports records into the independent `wiseowl-memorydb` service. FNV-1a may remain a prefilter or token identity component; it is not the final content proof in the documented Phase 3.5 path.

The indexer is not a model trainer and does not provide embeddings, semantic search, OCR or unrestricted crawling. Import is transactional and has reconciliation behavior for a crash between database commit and manifest update. Source identity, content identity, parser/chunker/tokenizer versions and provenance are separate fields.

## Definitions and terminology

**Source identity:** stable identity for an input root or source. **Content digest:** strong identity of content bytes and algorithm/version. **Chunk:** bounded document segment. **Lexical retrieval:** matching normalized tokens or postings. **Provenance:** source path, ranges, parser and derivation metadata.

## Practical examples

An unchanged Markdown document can skip reparse when the strong digest and pipeline versions match. A changed source creates or updates records through MemoryDB; it does not train a language model.

## Related concepts

MemoryDB; tokenization; provenance; quotas; authorization; retrieval.

## Source references

- [`WISE_OWL_DOCUMENT_INGESTION.md`](../../WISE_OWL_DOCUMENT_INGESTION.md)
- [`WISE_OWL_LONG_TERM_MEMORY.md`](../../WISE_OWL_LONG_TERM_MEMORY.md)
- SHA-256, FIPS 180-4: https://csrc.nist.gov/pubs/fips/180-4/upd1/final

## Limitations and uncertainty

The documented tokenizer is lexical and versioned. Semantic retrieval, embeddings and model inference remain outside the described ingestion phase.
