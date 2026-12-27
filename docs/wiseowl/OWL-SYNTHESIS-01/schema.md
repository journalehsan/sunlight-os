# Structured knowledge schema v1

The reviewed sidecar is [knowledge.rs](../../../wiseowl-brain/src/synthesis/knowledge.rs), with [source digests](../../../wiseowl-brain/src/synthesis/digests.rs). Brain carries the typed schema as small read-only Rust data. Index assigns active source and record identifiers. MemoryDB persists the original documents, chunks, revisions and access scopes in its existing store. The sidecar has no mutable database or daemon.

| Record | Contents and identity |
| --- | --- |
| Concept | Stable namespaced ID, singular or plural English term, word-boundary aliases and optional aliases usable only in a comparison. The namespace scopes concepts to a technical domain. |
| Proposition | Subject ID, predicate, facet, object, polarity, modality, optional condition, optional product revision and optional explicitly named related concept. Objects are concept IDs, controlled noun or adjective phrases, or integer quantities with units. |
| Claim | Stable editor-assigned ID paired with the proposition. Identical propositions can retain multiple assertions. Keep an existing ID across review revisions when its meaning stays the same. Assign a new ID when the meaning changes. |
| Assertion | Stable review ID, claim ID, qualification-manifest document ID, whole-source SHA-256, canonical heading path and an exact supporting passage. Only explicit reviewed annotations enter this projection. Candidate text has no authority. |
| Attachment | Index source ID and import revision, source digest, relative path, heading, MemoryDB chunk record ID, ordinal, chunk digest, exact half-open UTF-8 byte range and quoted text. The same source bytes can have a different import revision after reimport. A product version describes the claim's subject and does not stand for that import revision. |
| Response plan | Intent, resolved focus IDs, disposition, ordered clause or aligned-contrast units, unavailable claim IDs and output limit. Each factual clause retains its selected proposition and attachments. A contrast groups two propositions with a common predicate and facet. It introduces no new proposition. |

The predicates in use are Definition, Provides, Permits, Property, Constrains, Protects, Establishes, Prevents, PartOf and Contains. The fixture also exercises Measures for a single-valued quantity. No predicate implies symmetry, transitivity or equivalence. Relationship plans select an explicit entity object or a reviewed related concept. Comparison aligns one compatible pair and preserves each side's qualifiers. A summary chooses at most three distinct units. The conflict rule detects opposing polarity for the same object and incompatible asserted quantities for a single measurement when scope, condition and numeric units agree.

## Review and revision

1. Use a document listed as eligible in the qualification manifest. Read the corresponding headings and surrounding paragraphs. Heading context helps resolve demonstratives such as “these rules.”
2. Encode a minimal proposition with a stable concept and claim ID. Preserve exceptions, qualifiers and direction. Keep the text fragments small enough to realize under several question types. Add an exact quote that supports the entire proposition.
3. Record the SHA-256 of the entire reviewed source. Compile and run the [synthesis tests](../../../wiseowl-brain/tests/synthesis.rs). Review the generated English against the cited passages, including the scope supplied by surrounding text.
4. Rescan a changed source through Index. An older assertion no longer qualifies even if its quote survives the edit. Review the changed source and update the assertion digest before the proposition can use it again. Other active assertions can continue supporting the proposition.

Index rebuilds its eligibility map from bytes accepted in a qualified scan. That map pins active source IDs to their digest. An exact-source read verifies the active document, expected chunk heading and import revision, MemoryDB visibility and the chunk digest. Brain requires a unique exact match for the reviewed span and reads the relevant locators again before publication. If the second read changes the plan or fails, the answer is withheld. Source revisions and tombstones remain governed by the existing import and deletion paths. An eligible source absent at startup is immediately ineligible for synthesis, even during the database's deletion grace period.

For the initial slice, typed annotation was chosen over heuristic extraction. Existing Markdown parsing and structural chunking provide reusable headings and spans. High-precision declaration patterns such as bold glossary terms could propose candidates later. Headings, token overlap and document metadata alone do not establish polarity, modality or entailment. This schema leaves the publication decision with reviewed annotations and active, scoped source evidence.
