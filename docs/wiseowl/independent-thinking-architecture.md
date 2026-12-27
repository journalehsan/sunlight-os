# Independent Thinking architecture

Thinking is a request-local Brain capability. Guidance selects it after direct Logic and reviewed Muscle Memory have had a chance to match. The existing Brain transport authenticates the principal and supplies the request, session, and conversation IDs. The original turn remains an input to Guidance. Thinking receives a normalized problem with exact values and semantic roles, a goal, input constraints, and typed relationships.

```mermaid
flowchart LR
    C[Console] --> B[Brain and Guidance]
    B --> L[Direct Logic]
    B --> M[Muscle Memory]
    B --> K[Qualified Index and Synthesis]
    B --> T[Thinking]
    T --> W[Request-local working values]
    T --> L
    T --> V[Goal and constraint verification]
    V --> R[Independent English realization]
    R --> C
    V --> P[Candidate abstraction]
    P --> D[Procedures in MemoryDB]
    D --> A[Operator validation and activation]
    A --> M
```

The reviewed Index and personal-memory inputs added by OWL-THINKING-02 use
this same executor. See the [multi-source reasoning contract](multi-source-reasoning-architecture.md)
for acquisition, proof verification, and supported grounded goals.

## Input and reasoning rules

| Goal | Accepted English | Constraints and scope |
| --- | --- | --- |
| Remaining memory capacity | `Remaining budget: 1 GiB total, 256 MiB used, increase by 50 percent` or `A process uses 320 MiB of memory. Its usage increases by 25 percent. How much remains from a 512 MiB budget?` | Nonnegative amounts and increase. Binary units are MiB and GiB. Output uses the budget’s unit. A projected shortfall is reported separately from a successful capacity answer. |
| Final amount | `Increase 80 by 50 percent then decrease by 30 percent` | Nonnegative initial amount and increase. Decrease must be between zero and 100 percent. The second change applies to the increased amount. |
| Equal share | `Share 50 equally among 6 recipients after reserving 9` | Nonnegative amounts and whole recipient count, exact fractional shares allowed. Zero recipients fail in Logic. A reserve larger than the total does not yield a successful answer. |
| Positive conclusion | `Given ready is true; ready implies admitted; admitted implies assigned; does assigned follow?` | Up to seven clauses and three implication hops. Subjects are explicit identifiers. Premises are scoped to this request. A unique chain must link the requested conclusion to a stated true premise. Explicit contradictions, branching ambiguity, absent support, and cycles have distinct outcomes. |

`Reason: …` explicitly requests this bounded grammar and reports an unsupported form if the parser cannot interpret the goal. Ordinary greetings, expressions, and reviewed procedures keep their existing routes. Support for user-supplied logical premises establishes a conditional conclusion. It conveys no independent confirmation that the premise describes the world. Qualified factual summaries and comparisons continue through the existing Synthesis and Index path. Thinking currently has no contract for turning an Index passage into an executable premise.

## Plan construction and execution

A problem is a small graph of facts and relationships. A fact carries a role, evidence ordinal, exact numeric or Boolean value, and unit. The English adapter describes percentage relationships, sums, differences, quotients, unit requirements, and explicitly stated implications. Planning starts at the requested output and recursively lowers dependencies into typed Logic operations. Shared dependencies are assigned once. Percentage calculation expands to an exact division by 100 and multiplication by the base. The 100 remains part of the rule. A recursion marker prevents cycles, and a typed reference can name only an input, literal, or already emitted intermediate.

The first candidate requires matching units. A unit mismatch can reject it during planning. The second candidate permits binary conversion. It uses the exact factor 1024 and records why it was chosen. Neither abandoned plan steps nor unrelated results are executed. Phase order is problem understood, plan prepared, input constraints checked, steps executed, result verified, answer ready, and completed. A justified revision is recorded before the accepted plan. Cancellation and failure terminate the lifecycle. The negotiated Console response carries only recorded public stages and elapsed times. The answer body can show results from actual operations.

The numeric verifier checks goal identity and output reference, verifies the final arithmetic operation with an inverse where applicable, and enforces the goal-specific bounds. Supported deduction is positive modus ponens over the stated, unambiguous chain. The conclusions carry the rule links and their premise ordinals. Logic owns evaluation and exact representation. Synthesis owns English realization. Brain’s short-term layer owns bounded intermediate slots. Brain commits eligible conversation context only after publishing the response, using the existing request and transport lifecycle. A previous scalar result can be used by Guidance’s existing explicit follow-up. Unit-bearing results do not become unitless follow-up values.

| Bound | Limit |
| --- | --- |
| Input | Existing Guidance ceiling of 4,096 bytes and the Console wire limit |
| Normalized graph and depth | 16 relations and depth 8 |
| Candidates and revisions | Two candidates, one permissible revision |
| Operations and intermediate slots | 14 plan steps and 14 fixed typed value slots, plus bounded constraints and verification |
| Deduction | Seven clauses and three implication hops |
| New lookups | Zero retrieval or persistent-memory reads during a Thinking plan |
| Learning | At most one proposal per verified run, one eligible schema |
| Execution clock | 50 ms for Planning, execution, verification, and abstraction, further limited by the turn deadline |
| Concurrency | Existing shared Tokio admission, four workers and one in-flight request per conversation |

There is no background reasoning worker. Checkpoints run before each operation and before result publication. Normalization is input-bounded and counted in Guidance selection time. Resource or execution failure returns a terminal result without a candidate.

## Candidate qualification

The compound percentage family abstracts only the three reviewed input roles. It compiles the verified operation order, dependency references, constants, constraints, and final inverse check into the existing Muscle Memory schema. The proposal contains the family and derivation policy, with no request text, input values, or conversation identity. The working values and plan live only for that turn.

Linux operators can configure an absolute private `WISEOWL_PROCEDURE_DIR`. The host Brain writes the candidate to a dedicated MemoryDB registry after a successful reply is written. Database reopening uses the existing record codec, WAL, revision and supersession contracts. An exclusive, nonblocking directory lock serializes access across Brain and Brainctl. The hosting process can still answer the calculation if candidate retention fails. It logs the retention outcome separately. Native Brain has no persistent procedure-directory adapter.

```sh
wiseowl-brainctl procedure status
wiseowl-brainctl procedure validate
wiseowl-brainctl procedure enable
```

Validation compares the candidate’s full structure with the reviewed pure schema and executes independent numeric and boundary checks in a private registry. The operator’s `enable` is separate from validation and publishes a new durable revision. `disable` returns the procedure to validated status. `retire` and `reject` publish terminal non-executable revisions. Brain loads and rechecks enabled procedures on restart. A running Brain uses its startup snapshot. Restart after any change in executable eligibility. Normal conversation requests have no operation that grants qualification or activation.
