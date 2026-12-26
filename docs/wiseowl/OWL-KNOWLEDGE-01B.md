# OWL-KNOWLEDGE-01B: Knowledge Qualification and Ingestion Preparation

**Audit date:** 2026-12-26
**Corpus root:** `docs/wiseowl/informations/` (the proposed `qualified/` subtree is excluded from the source set)
**Runtime inspected:** `wiseowl-index`, `wiseowl-memory`, `wiseowl-memorydb`, `wiseowl-brain`
**Decision:** content is useful and mostly internally coherent, but the corpus is **not ready for reliable ingestion as-is**. The current lexical pipeline truncates most documents and rejects three documents at tokenization time.

## 1. Corpus audit summary

The original source set contains 49 Markdown files: 46 topic documents, `README.md`, `TAXONOMY.md` and `TEMPLATE.md`. There are 49 unique `Document ID` values; the template's `WOK-<DOMAIN>-<NNN>` value is intentionally a placeholder. The measured total for that source set is 123,345 bytes and 14,982 whitespace-delimited words. The original README reports 122,378 bytes and 15,066 words, so that statement needs correction. A proposed correction is in [`informations/qualified/README.md`](informations/qualified/README.md); the original remains unchanged. Proposed derivatives under `qualified/` are not part of the source set and must not be recursively ingested.

All files contain the expected metadata and section headings. All relative Markdown links resolve to files in the repository. The Markdown parser accepted all 49 files. No exact duplicate definition lines were found. The closest topical overlaps are intentional but should be represented explicitly in retrieval metadata:

- `WOK-PROC-001` and `WOK-UNIX-001` both cover process/session lifecycle.
- `WOK-NET-003` and `WOK-PROT-001` both cover sockets and transport behavior.
- `WOK-SUN-001` and `WOK-SUN-002` both describe platform ownership.
- `WOK-MEM-001` and `WOK-MEM-002` both describe ownership and protection of memory.

The generic computing documents are coherent as explanatory material. SunlightOS and Wise Owl documents are careful to mention proposals, partial states and qualification limits, but they still summarize an actively changing tree and therefore require versioned provenance at retrieval time.

## 2. Per-document qualification status

`qualified_with_warnings` means the authored content is usable after human review, but ingestion, citation or versioning warnings must remain attached. The status does not mean that the document is currently indexed or verified in a running SunlightOS image.

| Document ID | File | Status | Main finding |
|---|---|---|---|
| WOK-GEN-001 | `01-general-computing/wok-gen-001-computer-systems-as-layers.md` | qualified_with_warnings | Coherent; broad external references; lexical index will truncate after 256 tokens. |
| WOK-GEN-002 | `01-general-computing/wok-gen-002-data-representation-and-encoding.md` | qualified_with_warnings | Coherent; standard citations lack section anchors; lexical truncation applies. |
| WOK-GEN-003 | `01-general-computing/wok-gen-003-hardware-and-software-boundaries.md` | qualified_with_warnings | Coherent; repository ownership reference is source-level evidence only. |
| WOK-OS-001 | `02-operating-systems/wok-os-001-operating-system-responsibilities.md` | qualified_with_warnings | Generic claims are sound; platform examples need implementation status metadata. |
| WOK-OS-002 | `02-operating-systems/wok-os-002-privilege-system-calls-and-protection.md` | qualified_with_warnings | Sound security model; exact enforcement remains platform/version dependent. |
| WOK-OS-003 | `02-operating-systems/wok-os-003-boot-services-and-interprocess-communication.md` | qualified_with_warnings | Correct distinctions between spawn, endpoint, health and readiness; runtime evidence is separate. |
| WOK-PROC-001 | `03-processes-threads-scheduling/wok-proc-001-processes-and-threads.md` | qualified_with_warnings | Overlaps UNIX-001 intentionally; add related-document IDs. |
| WOK-PROC-002 | `03-processes-threads-scheduling/wok-proc-002-scheduling-and-responsiveness.md` | qualified_with_warnings | Sound concepts; benchmark claims need measurement provenance. |
| WOK-PROC-003 | `03-processes-threads-scheduling/wok-proc-003-synchronization-deadlock-and-signals.md` | qualified_with_warnings | Conceptually correct; examples are not complete correctness proofs. |
| WOK-MEM-001 | `04-memory-management/wok-mem-001-physical-memory-and-allocation.md` | qualified_with_warnings | Content is coherent; current tokenizer rejects the long Intel/AMD URL before indexing completes. |
| WOK-MEM-002 | `04-memory-management/wok-mem-002-virtual-memory-paging-and-protection.md` | qualified_with_warnings | Coherent; generic page/fault language needs platform scope metadata. |
| WOK-MEM-003 | `04-memory-management/wok-mem-003-caching-reclaim-and-swap.md` | qualified_with_warnings | Coherent; SunlightOS storage reference is audit/proposal material, not blanket runtime proof. |
| WOK-FS-001 | `05-filesystems-storage/wok-fs-001-filesystems-namespaces-and-paths.md` | qualified_with_warnings | Coherent; POSIX/Linux references must not be read as SunlightOS implementation claims. |
| WOK-FS-002 | `05-filesystems-storage/wok-fs-002-storage-i-o-caches-and-flushes.md` | qualified_with_warnings | Coherent; durability depends on the named backend and sync boundary. |
| WOK-FS-003 | `05-filesystems-storage/wok-fs-003-metadata-permissions-and-crash-consistency.md` | qualified_with_warnings | Coherent; crash-consistency examples remain conditional on filesystem implementation. |
| WOK-NET-001 | `06-networking-fundamentals/wok-net-001-network-layers-and-ip-delivery.md` | qualified_with_warnings | Coherent; IPv4/IPv6 standards are not SunlightOS capability evidence. |
| WOK-NET-002 | `06-networking-fundamentals/wok-net-002-ethernet-routing-nat-and-dhcp.md` | qualified_with_warnings | Coherent; DHCP/NAT behavior is described generically. |
| WOK-NET-003 | `06-networking-fundamentals/wok-net-003-sockets-and-i-o-models.md` | qualified_with_warnings | Overlaps PROT-001 intentionally; separate API and protocol metadata. |
| WOK-PROT-001 | `07-network-protocols/wok-prot-001-tcp-and-udp.md` | qualified_with_warnings | Coherent; protocol semantics are distinct from SunlightOS transport support. |
| WOK-PROT-002 | `07-network-protocols/wok-prot-002-dns-name-resolution.md` | qualified_with_warnings | Coherent; version-sensitive resolver behavior needs source version metadata. |
| WOK-PROT-003 | `07-network-protocols/wok-prot-003-http-and-tls.md` | qualified_with_warnings | Coherent; HTTP/TLS standards do not establish local implementation support. |
| WOK-PROT-004 | `07-network-protocols/wok-prot-004-unix-domain-sockets.md` | qualified_with_warnings | Coherent; POSIX/Linux behavior is reference material only. |
| WOK-PROG-001 | `08-programming-fundamentals/wok-prog-001-programming-models-types-and-state.md` | qualified_with_warnings | Coherent; examples are explanatory rather than normative. |
| WOK-PROG-002 | `08-programming-fundamentals/wok-prog-002-data-structures-and-algorithms.md` | qualified_with_warnings | Coherent; complexity claims are appropriately scoped. |
| WOK-PROG-003 | `08-programming-fundamentals/wok-prog-003-errors-testing-and-debugging.md` | qualified_with_warnings | Coherent; procedure examples need environment and version metadata. |
| WOK-RUST-001 | `09-rust-systems-programming/wok-rust-001-rust-ownership-borrowing-and-lifetimes.md` | qualified_with_warnings | Coherent; Rust edition/compiler version should be attached during ingestion. |
| WOK-RUST-002 | `09-rust-systems-programming/wok-rust-002-rust-traits-errors-and-concurrency.md` | qualified_with_warnings | Coherent; standard-library behavior is version-sensitive. |
| WOK-RUST-003 | `09-rust-systems-programming/wok-rust-003-unsafe-rust-no-std-and-systems-boundaries.md` | qualified_with_warnings | Coherent; `no_std` and FFI claims require target/toolchain metadata. |
| WOK-UNIX-001 | `10-linux-unix/wok-unix-001-unix-process-model-and-sessions.md` | qualified_with_warnings | Coherent; overlaps PROC-001 intentionally; Linux/POSIX scope must remain explicit. |
| WOK-UNIX-002 | `10-linux-unix/wok-unix-002-files-descriptors-and-the-shell.md` | qualified_with_warnings | Content is coherent; current tokenizer rejects a long POSIX URL before completion. |
| WOK-UNIX-003 | `10-linux-unix/wok-unix-003-linux-abi-and-compatibility-environments.md` | qualified_with_warnings | Coherent; Helios claims are repository/version dependent. |
| WOK-ENG-001 | `11-english-technical-terminology/wok-eng-001-technical-english-precision-and-scope.md` | qualified_with_warnings | Coherent; requirement vocabulary is guidance, not runtime policy. |
| WOK-ENG-002 | `11-english-technical-terminology/wok-eng-002-explaining-commands-and-procedures.md` | qualified_with_warnings | Content is coherent; current tokenizer rejects a long POSIX URL before completion. |
| WOK-ENG-003 | `11-english-technical-terminology/wok-eng-003-uncertainty-versioning-and-source-quality.md` | qualified_with_warnings | Coherent and useful; status vocabulary should become structured metadata. |
| WOK-SUN-001 | `12-sunlightos/wok-sun-001-sunlightos-platform-overview.md` | qualified_with_warnings | Repository-grounded, but mixes active, proposed and qualification-dependent features. |
| WOK-SUN-002 | `12-sunlightos/wok-sun-002-kernel-and-user-space-ownership.md` | qualified_with_warnings | Ownership summary matches the cited inventory; source audit does not prove every build profile. |
| WOK-SUN-003 | `12-sunlightos/wok-sun-003-boot-login-and-sessions.md` | qualified_with_warnings | Wiring is documented; installed-image and concurrent-user evidence remain separate. |
| WOK-SUN-004 | `12-sunlightos/wok-sun-004-sunlightos-filesystems-and-storage.md` | qualified_with_warnings | Correctly warns that RAMFS placeholders and source FAT support do not prove durability. |
| WOK-SUN-005 | `12-sunlightos/wok-sun-005-sunlightos-networking-and-services.md` | qualified_with_warnings | Correct ownership split; v0/fallback behavior needs explicit status fields. |
| WOK-SUN-006 | `12-sunlightos/wok-sun-006-sunlightos-applications-desktop-and-user-controls.md` | qualified_with_warnings | HIG and launch claims are sound but some application paths are planned or incomplete. |
| WOK-OWL-001 | `13-wise-owl/wok-owl-001-wise-owl-memory-layers.md` | qualified_with_warnings | Layer model is coherent; implementation and promotion status must travel with each fact. |
| WOK-OWL-002 | `13-wise-owl/wok-owl-002-wise-owl-document-ingestion-and-lexical-retrieval.md` | qualified_with_warnings | Matches the index crate's non-goals and APIs; current corpus exposes tokenizer/chunker blockers. |
| WOK-OWL-003 | `13-wise-owl/wok-owl-003-wise-owl-memorydb-identity-and-provenance.md` | qualified_with_warnings | Matches MemoryDB design; persistent identity and recovery remain qualification-sensitive. |
| WOK-OWL-004 | `13-wise-owl/wok-owl-004-wise-owl-runtime-context-and-grounding.md` | qualified_with_warnings | Architecture is bounded; a source audit or mock provider is not native runtime proof. |
| WOK-OWL-005 | `13-wise-owl/wok-owl-005-wise-owl-policy-confirmation-and-actions.md` | qualified_with_warnings | Typed action boundary is clear; executor availability is version/profile dependent. |
| WOK-OWL-006 | `13-wise-owl/wok-owl-006-wise-owl-graphical-console-and-current-limits.md` | qualified_with_warnings | Correctly limits claims about models, embeddings and QEMU verification. |
| WOK-CORPUS-001 | `README.md` | needs_revision | Reported corpus byte/word totals are stale; proposed corrected copy is provided separately. |
| WOK-TAXONOMY-001 | `TAXONOMY.md` | qualified_with_warnings | Stable domain scheme is coherent; related-document references are prose rather than structured IDs. |
| WOK-<DOMAIN>-<NNN> | `TEMPLATE.md` | rejected | Authoring template, not knowledge content; must be excluded from ingestion. |

## 3. Factual and structural issues

The main factual issue in the authored corpus is the stale size statement in `README.md`. The repository measurement on 2026-12-26 is 123,345 bytes and 14,982 whitespace-delimited words across the 49 original source files. The later-created `informations/qualified/` derivative is excluded from that count.

The main runtime issue is not Markdown validity. The existing `wiseowl-index` parser accepted every file, but the actual lexical path has these behaviors:

- `IndexQuotaConfig::default()` sets `max_bytes_per_chunk = 4096`, `max_tokens_per_chunk = 256`, `max_unique_tokens_per_chunk = 256`, `max_positions_per_token = 32` and `max_token_length = 64` (`wiseowl-index/src/quotas.rs`).
- `chunk_blocks()` uses the byte limit and parsed block boundaries. It does not use `ChunkingProfile::target_tokens`, `maximum_tokens` or `overlap_tokens`; the default overlap is zero (`wiseowl-index/src/chunk.rs`).
- The Markdown parser records heading paths on blocks, but a chunk carries only the heading path from its first block. A single chunk therefore does not preserve every section path as retrievable metadata.
- The lexical tokenizer stops after 256 emitted tokens. It does not report that the remainder of the source was omitted from the token postings.
- Long URL tokens can fail before the cap is reached. `bound_token()` keeps 52 characters and appends a 16-hex-digit `u64` hash, producing more than the 64-byte quota for long ASCII URLs; `TokenDictionary::intern()` then returns `QuotaExceeded("token length")`. This was reproduced in `WOK-MEM-001`, `WOK-UNIX-002` and `WOK-ENG-002`.

These are preparation and runtime findings. The original source text was not changed.

## 4. Duplicate and overlap findings

No exact duplicate document bodies or repeated definition lines were found. Overlap is primarily conceptual and useful for retrieval, but it should not be left to lexical coincidence. Add explicit `related_document_ids` and `aliases` in a sidecar manifest or future metadata extension for the pairs listed in Section 1.

The control documents duplicate some inventory information by design. `README.md` lists all files, `TAXONOMY.md` repeats the domain map, and `TEMPLATE.md` repeats the required headings. The template should not be indexed with the knowledge corpus.

## 5. Source quality and citation integrity

The audit verified all relative repository links in the corpus; none were missing. Topic documents have two to four source entries each. The external references are mostly primary or near-primary standards, manuals and official documentation, but the citations generally identify a whole document or landing page rather than an exact section, revision or paragraph. The 78 external URLs were not treated as live verification evidence in this audit.

SunlightOS and Wise Owl claims point to repository architecture, design and audit documents. Those sources mix current implementation, proposals, test fixtures and qualification records. The corpus often states that limitation, which is good, but retrieval metadata still needs an explicit evidence status such as `implemented`, `source_audit`, `proposed`, `fixture_only`, `host_verified`, `native_verified` or `unknown`.

Version-sensitive source claims include Rust/compiler behavior, Linux/POSIX semantics, SunlightOS service ownership, network v0 behavior, filesystem migration state, MemoryDB identity/recovery and graphical console qualification. The source path and repository revision must be retained with every imported record.

## 6. Metadata recommendations

Keep the existing `WOK-*` document ID as the authored stable ID. Do not use the indexer's `SourceId` as a substitute: `SourceId` is allocated by the authorized root/path index and is an operational identity, while the WOK ID identifies authored content.

Prepare a sidecar metadata record for each source with at least:

```text
document_id             WOK-...
source_path             relative path under the corpus root
title                   Markdown title
domain                  GEN, OS, ..., SUN or OWL
subdomain               bounded string
keywords                normalized retrieval terms
aliases                 spelling and product aliases
related_document_ids    stable WOK IDs
source_digest           SHA-256 of original bytes
source_revision         authored revision or corpus revision
created_at              source creation date
updated_at              qualification date
status                  qualified / warning / proposed / verified / unknown
provenance              repository path, commit or external citation
parser_id/version       current parser identity
chunker_id/version      current chunking identity
retrieval_tokenizer     WiseOwlLexicalV1 id/version
```

The current `SourceManifest` already preserves path, `SourceId`, root, owner, SHA-256 digest, parser/tokenizer/chunker versions, source revision, modified time and failure state. It does not carry domain, aliases, related WOK IDs or evidence status. Do not silently overload existing fields; add a sidecar or an explicitly versioned metadata extension later.

## 7. Chunking strategy

The current implementation supports deterministic, block-preserving byte chunks and atomic MemoryDB import. With the default profile, every one of the 46 topic documents produced exactly one chunk because each is below 4,096 bytes. That is operationally bounded but retrieval-poor: definitions, examples, source references and limitations share one posting set, and only the first 256 lexical tokens are indexed in most files.

The preparation plan is:

1. Keep each original file as the provenance root and never split away its WOK ID or source digest.
2. Form proposed semantic units at `##` sections, keeping a heading with its following paragraphs, lists and code block. Keep a definition with its explanation and its practical example when they are one concept.
3. Attach the complete heading path and document metadata to every proposed unit.
4. Use a byte ceiling below the runtime 4,096-byte hard limit, leaving room for any future context envelope. Do not claim a token budget until a model tokenizer is selected.
5. If a section is still large, split only at paragraph/list/code-block boundaries, then at sentence boundaries as a last resort. Do not split inside code, identifiers, URLs or a definition/example pair.
6. Use zero overlap for the current lexical index unless a future version implements overlap explicitly. Preserve cross-section context through metadata rather than duplicated text.

For the current runtime without code changes, the safe ingestion choice is a reviewed subset of files whose lexical postings are known to be complete, or pre-authored section files kept under the original corpus as proposed derivatives. Importing the full directory now would create records whose payload contains the full text while lexical retrieval indexes only a prefix, and three files would fail tokenization.

## 8. Tokenizer and embedding capability assessment

A real tokenizer exists: `wiseowl-index::WiseOwlLexicalV1`. It is a deterministic retrieval tokenizer, not a model tokenizer. It normalizes whitespace, ASCII case, selected Arabic/Persian letters and digits, then keeps alphanumeric runs and identifiers containing `_`, `-`, `.`, `/` and `:`. Token IDs are versioned FNV-1a64 values with collision checks.

There is no BPE, WordPiece, model-context tokenizer, embedding model, vector index or semantic retrieval implementation in the inspected crates. `wiseowl-index/src/lib.rs` explicitly lists embeddings, vector search, model training and answer generation as non-goals. The available retrieval mode is lexical token/postings search through MemoryDB.

The corpus was measured by invoking the actual Rust Markdown parser, `chunk_blocks()` and `WiseOwlLexicalV1` in a temporary host-target measurement harness. No invented model token counts were used.

| Measurement | Result |
|---|---:|
| Topic documents measured | 46 |
| Topic chunks produced by current chunker | 46 |
| Topic chunks reaching 256-token cap | 40 |
| Topic documents with tokenizer error | 3 |
| Topic documents below cap and without error | 3 |
| All 49 source files, including controls: chunks | 52 |
| All 49 source files, including controls: emitted lexical tokens before errors/caps | 11,697 |
| Corpus bytes (`wc -c`) | 123,345 |
| Corpus words (`wc -w`) | 14,982 |

The three tokenizer-error documents are `WOK-MEM-001`, `WOK-UNIX-002` and `WOK-ENG-002`. Their long source URLs reach the current 64-byte token check. This is a runtime defect to resolve in the tokenizer implementation or by a reviewed source representation; it is not a reason to silently rewrite the original corpus.

## 9. Ingestion readiness

The existing APIs clearly support an isolated ingestion path:

- Host mode uses `HostMemoryDbBackend` and the standard `wiseowl-index` scan/parse/chunk/tokenize/ingest engine.
- Native SunlightOS mode uses `NativeMemoryDbClient`, nameserver discovery, bounded IPC and validated shared memory to the independent `wiseowl.memorydb.v1` service. Native indexd does not embed MemoryDB.
- `ingest_source_atomic()` requires a strong SHA-256 digest, a bounded chunk list and a single atomic transaction, and reconciles the stable import key before replacement.
- Existing host tests cover atomic ingest, idempotent reconciliation, scan/reindex behavior and lexical search. `cargo test -p wiseowl-index --features host --target x86_64-unknown-linux-gnu` passed 97 tests in this checkout.

No production ingestion was performed. The corpus root is not registered as an authorized runtime root, and doing so would import the current truncation and tokenizer failures. The appropriate qualification test is an isolated host scan of a small reviewed subset containing one normal topic document, one overlap pair and one long-URL document, asserting source digest, parser/chunker/tokenizer versions, complete token coverage or explicit rejection, provenance and idempotent re-scan. The existing `wiseowl-index` APIs can support that test without changing MemoryDB semantics or adding a database.

Linux and SunlightOS remain distinct at the transport boundary. Host tests use `std` filesystem discovery, a Unix-domain-socket daemon and an in-process test backend. Native production uses `no_std` service binaries, SunlightOS filesystem calls, nameserver capabilities, IPC timeouts and SHM ownership rules. Host success therefore does not prove native installed-image ingestion.

## 10. Outstanding blockers

1. Fix or explicitly version the long-token bounding behavior so a bounded token can never exceed `max_token_length`; add a regression case for long URLs.
2. Decide whether lexical indexing may intentionally truncate at 256 tokens. If not, change the pipeline or introduce semantic section chunks before ingestion.
3. Implement heading-aware chunk boundaries or prepare reviewed section derivatives. The current `target_tokens`, `maximum_tokens` and `overlap_tokens` fields are not enforced by `chunk_blocks()`.
4. Add a sidecar metadata contract for WOK IDs, domain, aliases, related documents, evidence status and source revision.
5. Add exact section/revision anchors to external citations where the claim depends on a narrow standard rule.
6. Exclude `TEMPLATE.md` from any authorized ingestion root.
7. Re-measure after any tokenizer/chunker change and persist the parser, tokenizer, chunker and source digest versions with the qualification result.
8. Perform native SunlightOS ingestion qualification separately. Host unit tests do not establish service startup, `/state` durability, endpoint identity, SHM settlement or installed-image behavior.

The originals under `docs/wiseowl/informations/` remain recoverable and unchanged. The only proposed corrected copy is [`informations/qualified/README.md`](informations/qualified/README.md), which corrects the stale size statement and explicitly identifies the template as non-ingestible.
