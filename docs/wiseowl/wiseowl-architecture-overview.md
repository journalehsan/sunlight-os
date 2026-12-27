# Wise Owl independent architecture

Wise Owl's qualified Linux path is a bounded local system. Its reusable computation, verified reasoning and language realization operate within separate capability contracts. The optional inference provider is unconfigured in this baseline. [Canonical cognitive architecture](COGNITIVE-ARCHITECTURE.md)

```mermaid
flowchart LR
    Client[Wayland Console or Unix socket client] --> Brain
    Brain --> Guidance
    Guidance --> Logic
    Guidance --> Muscle[Muscle Memory]
    Guidance --> Thinking
    Guidance --> Synthesis
    Thinking --> STM[Scoped ContextManager]
    Thinking --> Logic
    Thinking --> Index
    Synthesis --> Index
    Brain -->|Explicit memory commands| DB[MemoryDB]
    Index -->|Qualified chunks and provenance| DB
    Memory[Memory daemon] -->|Separate bounded service| Consumers[Memory clients]
```

- **Host and platform.** `tools/wiseowl-host.sh` starts MemoryDB, Memory, Index and Brain in that order. The Linux transport uses private Unix sockets. Console is optional for headless operation. The four daemons were included in footprint measurements even when a particular operation involved only a subset. Host MTM uses an in-process SQLite adapter. The qualification stack required no separate KV, semantic, context or model process. [Host architecture](OWL-HOST-01.md) · [Resource ownership](cognitive-memory-resource-architecture.md)
- **Qualified knowledge.** Index discovers and admits reviewed Markdown, parses and chunks it, queries lexical postings and applies scoped aliases. MemoryDB owns durable chunks, provenance and generation changes. Brain uses reviewed locators and revision checks to compose language and build typed proof inputs. The corpus manifest hash and reviewed input digests provide the reproducible revision identifiers. [Corpus qualification](OWL-KNOWLEDGE-02.md) · [Ownership inventory](../architecture/ownership-boundaries.md)
- **Typed relationships and Thinking.** Brain's reviewed claim catalog carries typed relationships and rules. The grounded planner collects source-backed premises, evaluates bounded chains or numeric combinations, then checks the goal and its evidence. Stored or hypothetical premises remain conditional. The bounded proof is owned by the active request. The current persistent objects are documents, memory and procedure records. [Multi-source reasoning](multi-source-reasoning-architecture.md) · [Thinking architecture](independent-thinking-architecture.md)
- **Routing and reusable procedures.** Guidance selects deterministic conversation, compiled procedures, Logic, retrieval, synthesis or Thinking. A reviewed reusable procedure binds typed parameters and executes operations against current inputs. The learned pure-percentage procedure becomes executable through explicit validation and activation. Personal memory commands are handled on the Brain ingress path before general Guidance. [Guidance](OWL-GUIDANCE-01.md) · [Muscle Memory](OWL-MUSCLE-01.md)
- **Three-tier memory.** Local STM stores bounded typed request data, dependencies and pin leases. Scoped MTM stores selected state and preferences. MemoryDB stores durable LTM and qualified provenance. Explicit personal records use their dedicated class and trusted peer owner. Ordinary prose remains outside durable personal memory. [Three-tier design](three-tier-cognitive-memory.md) · [Personal memory](OWL-MEMORY-01.md)
- **Language and UI.** Synthesis uses reviewed claim selection, answer-shape planning and deterministic realization. Console displays mode, citations and recorded activity over the complete-response transport. The renderer supports Markdown structures within its existing bounds. [Synthesis architecture](independent-synthesis-architecture.md) · [Transport and presentation](OWL-UI-02A.md)

## Security and privacy evidence boundary

The host launcher uses single-owner socket and profile permissions. Brain and peer services inspect the connecting Unix credentials. The live second-UID test stopped at the socket permissions. Hosted tests exercised authorization decisions inside the memory and scope contracts. The Index qualifier excludes unreviewed paths and keeps personal records out of the sources used for citations. Retrieved content supplies evidence to deterministic route and proof contracts. The synthetic instruction-like source and following arithmetic query verified a limited instance of that boundary. [Host privacy](OWL-MEMORY-01.md) · [Policy engine](wiseowl-policy-engine-v1.md) · [Native delegated session contract](WISEOWL_DELEGATED_SESSION_LIFECYCLE_IPC_V1.md)

Native Console and Brain use the corresponding native IPC paths. Identity storage and storage admission are separate boot dependencies. Compilation covers feature branches independently of the installed runtime. [Native environment findings](OWL-QUALIFICATION-01.md#native-sunlightos)
