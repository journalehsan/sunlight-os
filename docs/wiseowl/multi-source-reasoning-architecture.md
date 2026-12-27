# Wise Owl multi-source reasoning architecture

OWL-THINKING-02 extends the existing typed Thinking planner. Brain coordinates the request, Knowledge supplies reviewed propositions and active source attachments, Memory supplies explicitly selected private records, and ContextManager holds request-local references. Logic executes the plan and verifies arithmetic. Synthesis renders the conclusion and its evidence. Console displays the answer, citations, explanation, and recorded stages.

## Entry and ownership

Guidance checks ordinary greetings, identity, exact expressions, reviewed procedures, and existing Thinking forms first. It recognizes the new controlled goals through the same route selector. Direct Knowledge and Synthesis continue to use their existing paths. The structured evidence route is independent of provider configuration. An optional provider still requires its existing authorization and request path.

The production adapter extends the Synthesis reviewed concept, proposition, assertion, and attachment schema. Its assertion binds a claim ID to a qualified document ID, a content digest, a heading, and an exact supporting passage. Index checks the unique eligible active source, active chunk, document ancestry, revision, and chunk digest through MemoryDB. Brain accepts the assertion only when the quoted support occurs exactly once in the requested section. A source change that invalidates a reviewed digest requires a new review. Retrieval rank has no role in this adapter.

The typed claim uses a canonical subject, predicate, object, optional unit, polarity, modality, and semantic scope. Conditions and version-qualified assertions remain ineligible for unconditional proof. Corpus qualification and annotation review are separate requirements. Alias resolution uses the existing lexical normalization and explicit reviewed entity aliases. The reasoning-only entity aliases do not change matching for ordinary Synthesis.

## Planning and verification

1. Resolve the controlled question to a typed goal and identify candidate roles or graph endpoints.
2. Read the initial reviewed locators. A positive eligible relationship from that response may open one additional bounded batch of candidate locators. A compiled metadata scan selects the batch. Support for every link still comes from the live Index response.
3. Match named premises, enforce shared semantic scope and conditions, and test for competing active assertions. Search simple paths with a per-request depth and operation limit. Bind the selected proof to the Thinking relation graph.
4. Insert scoped STM references and pin the goal and proof nodes. Each proof leaf records its origin. Each derived node points back to its two inputs. The existing typed planner lowers the graph to Logic operations and stores working values in its request-local buffer. Exact quantities retain their units and binary conversion steps.
5. Verify the numerical result and independently replay the semantic graph against the requested goal. Reread the complete set of requested locators, including possible competing and previously missing assertions. For a memory-backed goal, confirm the record ID, revision, value, and unit through the same authorized query. Confirm the STM leases and settle the request context.

Grounded arithmetic currently supports exact MiB and GiB. A budget difference can be positive, zero, or a verified shortfall. A fit constraint can be established or refuted by two known quantities. Results from explicit user assumptions or saved personal capacities are conditional. Memory holds the user's statement, and it has no authority over the subsystem facts in a qualified document.

Proof nodes are request-local. A source leaf includes all supporting attachments, including the document, source ID and digest, source revision, section, chunk ID and digest, and supporting byte span. A memory leaf records the authorized record revision. An assumed leaf uses only the turn input and carries no external citation. Derived nodes carry the operation and dependencies. A conclusion has no independent qualification as a source. The transport exposes the verified explanation and actual citations. Machine traces identify the graph and revisions and omit personal-memory values and record IDs.

The second read catches changes observed before publication. Index and MemoryDB do not provide a joint cross-service snapshot through this interface. Changes after the final reads can affect the next request, which always reacquires evidence. No proof, retrieved private value, or computed result from this route is stored in MTM, LTM, or a cross-turn answer cache. ContextManager's cache policy remains available to other routes. STM uses its Linux in-process policy, and this work adds no native KV integration.

## Supported proof rules

| Rule | Supported join | Limits |
| --- | --- | --- |
| Conjunction | Two to four named, positive facts | Same documented scope |
| Forward implication | A positive fact and reviewed directed implications | Exact antecedent and consequent, same scope, no inverse inference or unsupported self-proof |
| Startup ancestry | Successive reviewed start edges | Documents a launch chain. Service health and live state require separate observations |
| Dependency traversal | Explicit scoped hard-dependency edges | Contiguous directed edges of the same kind |
| Component membership | Reviewed scoped component edges with the membership facet | Generic ownership, access, citation, and loose relatedness do not compose |
| Numeric difference | Specified RAM capacity minus a reviewed reservation | RAM budget scope. Current physical free memory requires additional data |
| Comparison | Two specified RAM capacities | Binary unit conversion, exact ordering |
| Fit constraint | Reviewed reservation less than or equal to specified capacity | Only decides the represented budget condition |

Missing evidence leaves an open-world result. A false numeric comparison is distinct from a missing premise. A source revision mismatch reopens the premise. Unsupported grammar or inference can yield an abstention without activating optional generation. The request names the evidence relation in a controlled form, and arbitrary free-text condition extraction, rules inferred from prose, negation as failure, cross-scope joins, complex disjunctions, and unrestricted searches remain outside this milestone.

## Resource bounds

Guidance allows at most three Index calls for the grounded route. The third is reserved by the verified path for a complete reread. The reviewed locator limit is eight chunks and 64 KiB of decoded chunk text per call. Each request admits at most 16 candidate claims, five path edges, 192 proof-search visits, and the existing Thinking limit of 16 plan nodes, 14 Logic steps, and depth eight. The metadata scan is bounded to 320 candidate visits in the targeted phase. The existing Thinking execution tracks a 50 ms local computation window, and the evidence route checks a 1.5 s acquisition and publication window between backend calls. The Linux Index request has a 500 ms I/O deadline per call and the private MemoryDB client uses 100 ms socket timeouts. The host request has its outer Guidance cancellation deadline. Timing failures settle the working context and block publication of a verified result.

The default request ContextManager lease expires within the evidence window and releases its items on completion or failure. The proof holds references instead of entire chunk payloads. Graph verification rejects missing STM nodes even if a derived item's handle survives invalidation of an input. Resource measurement reports context logical bytes separately from Linux process residency.

## Procedures and Console

The Muscle registry can retain an inactive RAM-budget candidate with parameter slots and exact unit-specific arithmetic. The candidate contains a normalization factor, an arithmetic operation and postconditions. It contains no source values, memories, or reusable proof of a factual conclusion. The current qualification and enable path remains limited to the independent sequential-percentage family. Grounded reuse requires a future reviewed contract for reacquiring and rechecking the bound claims.

The Console negotiates an extended evidence frame. Existing clients receive the compatible Thinking activity frame or text with the explanation and citations. The expanded activity strip, also available with Ctrl+Shift+E, reveals evidence and verification alongside the transcript. The activity timeline reflects actual acquisition, planning, calculation, verification and settlement events. It reports no fabricated intermediate dialogue.
