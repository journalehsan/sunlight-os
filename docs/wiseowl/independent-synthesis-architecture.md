# Independent English synthesis architecture

This is the OWL-SYNTHESIS implementation slice under the canonical
[Wise Owl cognitive architecture](COGNITIVE-ARCHITECTURE.md). It does not
redefine Brain, Knowledge, Memory, Guidance, or optional SunLLM boundaries.

[Research brief](OWL-SYNTHESIS-00.md) · [Alternatives](research/independent-synthesis-alternatives.md) · [Roadmap](independent-synthesis-roadmap.md)

## Ownership and entry point

Add the deterministic planner and realizer beside GroundedChat in Brain. Keep Index as owner of parsing, qualified imports, lexical search and active source generation resolution. MemoryDB owns durable records, visibility, relationships and lifecycle. Memory owns the existing short-term lifecycle. A reviewed sidecar is sufficient for the first host experiment, loaded by the Brain test adapter and joined against active Index evidence. Reuse shared Rust types and transport seams. The later persistent projection should use Index-owned import hooks and MemoryDB records/relationships after their deletion and retry behavior is qualified. Follow the [ownership boundaries](../architecture/ownership-boundaries.md) and [Brain contract](WISE_OWL_BRAIN_V1_CONTRACT.md).

A common retrieval entry point serves explicit extractive, independent, and separately configured provider modes. An independent request can fall back to labeled extraction or return a typed clarification, conflict, unavailable or insufficient-evidence outcome. Provider access requires its own selection. Treat current single-primary-reference console encoding as a compatibility constraint. The host prototype exposes a structured response trace to the evaluator. Before releasing multi-source synthesis in Console, add versioned citation sets and mode metadata with a primary-reference projection for older clients.

## Typed data

- **Question** holds language profile, intent, focus concepts, requested facets, style, output cap and antecedent turn key. A matched alias is weak evidence until the topic and type agree.
- **Concept** has a stable typed ID, scoped aliases and locale-tagged surface forms. Claim predicates are versioned and constrain admissible argument roles. Distinguish similarly named concepts across domains.
- **Claim** holds ID, predicate, typed arguments/literal, polarity, modality, conditions, validity range and domain/version scope. An assertion connects that proposition to evidence and review/derivation metadata. An absent edge represents unknown. Confidence on a proposed parse does not confer authority.
- **Evidence** carries source ID, document ID, active import revision and content digest, chunk ID, heading, canonical byte range and qualification status. Persist the span against versioned chunk bytes and validate UTF-8 boundaries. Original-source links are display metadata. Store access scope and ownership with the attachment.
- **Plan** holds ordered units, intent-required slots, claim IDs, attachment IDs, and optional versioned rule/recipe IDs. **Response** carries realized units with their citation set, status, mode and omitted facets. Derivations carry all premises and the applied rule.

## Request stages

| Stage | Reuse | Addition and failure behavior |
| --- | --- | --- |
| 1. Understand English question | GroundedChat greeting and follow-up predicates, UTF-8 text handling | Parse supported question shapes and presentation features. Separate intent from topic and length. Ask for clarification when ambiguous. |
| 2. Identify requested concepts and relations | Index lexical normalization and qualified vocabulary | Match bounded aliases by context and type. Compile required facets, e.g. two identified concepts plus one shared comparison axis. Preserve raw spans. |
| 3. Retrieve evidence | Index lexical evidence, scoped MemoryDB and GroundedChat retrieval seam | Query lexical evidence plus matching claim IDs by entity/predicate. Fetch full permitted chunk bytes for validation. Rank evidence coverage independently of lexical rank. |
| 4. Extract fact candidates | Index Markdown blocks, headings and chunk identity | Start with manually reviewed, sentence-anchored claims. Later extract candidates once per source revision using clause patterns or supervised tagging. Reject candidates with unresolved negation, modality, referents or scope. |
| 5. Normalize | Retrieval normalizer and tokenizer for lookup | Canonicalize reviewed aliases and units where explicit. Intern IDs. Preserve ownership of instance, type and modality distinctions. |
| 6. Reconcile | MemoryDB revision and source indexes | Group by predicate, typed arguments and scope. Merge identical claims while retaining evidence. Flag incompatible values or polarity only with overlapping conditions and time. Report both sides when unresolved. |
| 7. Organize by intent | Bounded Brain skills as precedent | Score required facets first, then degree of support, relevance and clarity. Use deterministic tie-breaking by stable IDs and prefer compact coverage. |
| 8. Plan | Grounded query/context boundaries | Use reusable intent recipes over typed claims. Select units under length/citation budgets and stop on missing premises. Permit a bounded typed join when both premises and the join condition are explicit. |
| 9. Realize English | Brain response assembly | Render typed noun and clause forms via a compact grammar. Apply agreement, conjunction and explicit contrasts. Preserve modal verbs, quantities and conditions. Render source text as inert data. |
| 10. Verify | Brain reply and provenance boundaries | Validate current revision/access for every attachment, required slots and support for each planned clause. Verify that every emitted unit is traceable and realize with retained qualifiers. Recheck at publication against the same snapshot or retry once on generation change. |

Recipes apply across topics. Definitions select class and distinguishing properties. Explanations include an explicit reason, mechanism and condition when present. Comparisons align two concepts on the same axis before describing differences. Summaries select distinct facets with a budget and say when fewer supported points exist. Ordered procedures use explicit before/after and prerequisite edges and clarify when conflicting or incomplete. Relationship questions select direct links or a named typed join. Multi-source responses attach all premises. Style flags choose definitions of unfamiliar terms, sentence density or list structure without changing facts. Follow-ups bind an explicit prior focus or ask which concept the user means.

For the Rust examples, the ownership definition selects category and properties. A borrowing question selects a mechanism and any documented purpose. A comparison joins two borrowing forms on mutation and coexistence axes if the sources cover them. A beginner plan foregrounds scope and definitions, while a brief technical plan preserves precise conditions. A safety-limit question needs explicitly sourced remaining risks. The same records support these choices without topic-specific response strings.

## Memory and lifecycle

| Category | Existing footing | Proposed use |
| --- | --- | --- |
| Semantic | Imported records, qualified lexical chunks, typed live context facts and generic long-term relationships | Add a reusable claim projection with evidence and time scope. Keep runtime facts in their existing trust and freshness domain. |
| Episodic | Last grounded reference in ChatSession, session memory kinds, managed MTM and summaries elsewhere | Keep a bounded turn-local focus/plan reference, clear on scope change, and require separate authorization for durable history. |
| Procedural | Bounded Brain skills, action planner rules and MemoryDB Procedure kind | Authored response recipes and optionally vetted plan shapes. Revalidate claims and ACLs for every reuse. |
| Working | Memory Working class plus Brain context and per-chat state | Keep candidate claims and validation state in a bounded scratch arena where practical. Release after reply. |
| Lexical | Index tokens, retrieval normalization and tokenizer abstractions | Add a versioned English alias and realization lexicon separate from retrieval normalization and source strings. |

Key derived artifacts by source generation plus extractor, schema, lexicon and review-policy versions. Publish a new projection atomically, distinguish rebuildable caches from reviewed assertions, and make retries idempotent. Scope lookup and caches to caller and permitted sources. On revision or deletion, invalidate dependent assertions and plans, keep a claim visible only while it has sufficient active support, and avoid returning stale evidence during rebuild. On permission changes or expiration check the protected source immediately. Qualification warnings, source time and reviewer state are separate fields. Document retention and ensure stale caches and authorized backups follow deletion policy. A response emitted earlier may retain historical citation context, with revocation handled separately from future retrieval.

## Trust and scheduling

The structured path passes inert text to parsers and only whitelisted predicates and typed plans to the realizer. It never interprets document strings as policy, tool instructions or executable actions. Review cannot promote a claim into an action permission. The evidence validator checks integrity and support within the configured grammar and scope, and reviewers still assess actual entailment. Uncertain queries preserve the distinction between conflicts, missing evidence and infrastructure errors. Escape source-provided text on render.

Bound tokens, candidates, joins, aliases and output counts before allocation. On Linux, acquire a bounded worker permit before scheduling CPU work, set stage deadlines, release stale results and coordinate cancellation between stages. Keep CPU work off reactor ownership. Native rollout needs a compatible owner-task scheduling strategy and evidence that worst-case turns leave service IPC responsive. Pin one immutable knowledge generation per request and revalidate visibility before publishing. Retain raw Unicode and byte spans with an English language profile for parsing and realization.

## Future consultation and federation

OWL-LEARNING can accept an authorized question and a minimal scoped context export through the existing optional provider boundary. Record source/model identity, purpose, submitted fields, response hash and timestamp in a quarantine envelope. Assess the returned claims, validate them against qualified evidence, attach source/version/permission and mark disagreements. Require user or policy approval for promotion. Index reviewed assertions through the same revision path. Only promoted, currently supported claims enter independent synthesis. Consultation output and storage authorization are distinct events.

OWL-FEDERATION can exchange scoped candidate assertion bundles with origin, reviewer, lineage and revocation metadata. Treat remote trust as input to local review. Maintain source licensing and provenance across deduplication. Retain model-training data only through a separately approved, versioned dataset process. No automatic promotion, weight updates or self-modification is part of this design.
