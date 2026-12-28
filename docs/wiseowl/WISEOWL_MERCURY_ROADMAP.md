# WiseOwl Mercury Roadmap

The product roadmap follows the canonical hybrid cognitive architecture in
[`COGNITIVE-ARCHITECTURE.md`](COGNITIVE-ARCHITECTURE.md) and milestone ordering
in [`COGNITIVE-ROADMAP.md`](COGNITIVE-ROADMAP.md). Mercury prioritizes useful,
reliable independent capabilities; optional models remain capability-specific
and are not mandatory release blockers.

Status: planning document, based on a source audit of `HEAD` on 2026-12-29.
The month ranges are approximate sequencing windows measured from the start of
this roadmap; they are not delivery commitments.

## Mercury objective

Mercury is a local WiseOwl instance for SunlightOS with:

- a small, versioned foundational knowledge set included in the image;
- a persistent installation identity that is independent for every fresh
  installation;
- user preferences and validated procedures stored persistently for that
  installation;
- live-state answers grounded in a fresh read of the owning service;
- local procedures for familiar tasks, with a model queried only when the
  local path cannot answer the request; and
- optional model connectivity and narrowly scoped Codex delegation.

WiseOwl is not a replacement for a general-purpose model. It is the local
brain and system guide for SunlightOS. It should prefer deterministic,
capability-bounded local procedures and should make uncertainty explicit.

The data role and data lifespan are separate decisions:

| Data role | Required semantics | Possible physical storage |
| --- | --- | --- |
| Foundation knowledge | Small, versioned, shipped with the image; immutable for that image | Embedded image resource |
| Runtime context | Fresh facts about the current boot and live services | RAM or a bounded temporary store |
| Conversation working state | Scoped to a validated session and conversation; disposable | RAM or temporary disk |
| Identity and preferences | Installation-specific and persistent across restart/upgrade | Persistent state volume |
| Learned procedures | Validated, versioned, disableable instructions for checking or performing a task | Persistent state volume |

Updating the base knowledge package must not replace the installation identity,
preferences, or learned data. Supplementary knowledge packages may be fetched
during installation or later, but installation and basic local functionality
must work without a network connection.

## Status vocabulary and evidence rule

This roadmap uses four separate dimensions instead of treating source code as
runtime proof:

- **Designed/documented** — the contract or architecture is written down, but
  the implementation may not exist.
- **Implemented, not workflow-integrated** — code exists and may have host
  tests, but the normal SunlightOS user path does not invoke it.
- **Integrated into the user workflow** — the normal console/service path
  reaches the implementation in source and build configuration.
- **Verified** — a named test has executed the behavior. The test type is
  stated as host, QEMU, or actual installation.

Where this document says **unverified**, the source audit did not execute the
required runtime test. A feature-gated QEMU case or an expected serial marker
is evidence that a gate was designed; it is not evidence that the branch passed
in this audit.

### Platform ownership constraint

Mercury must use the existing ownership boundary. WiseOwl and its state
consumers are Ring 3 clients of the existing services. The Ring 3 VFS service
owns pathname resolution, FAT interpretation, namespace mutation, open
descriptions and filesystem policy. Ring 0 still owns syscall and IPC routing,
caller identity, capability and descriptor enforcement, lifecycle checks,
block transport, boot fstab/PARTUUID and extent/lease admission, page-table
mapping, immutable bootstrap loading and compatibility views such as synthetic
procfs. A VFS ownership-inventory PASS is not evidence that these Ring 0
mechanisms have been removed or that production integration is qualified.

## Current HEAD audit

### Existing documentation

The current documentation establishes a useful foundation:

- `docs/wiseowl/WISE_OWL_BRAIN_FOUNDATION.md` defines the bounded local brain,
  the Foundation/STM/MTM/LTM model, the local provider, and non-goals such as
  a full LLM runtime and autonomous execution.
- `docs/wiseowl/WISE_OWL_BRAIN_PHASE4B_NATIVE.md` records native service
  integration, server-side identity, bounded context adapters, and the
  optional nature of MemoryDB and Index dependencies.
- `docs/wiseowl/WISEOWL_GRAPHICAL_CONSOLE_V1.md` and
  `docs/wiseowl/WISEOWL_GUI_CONVERSATION_V1.md` define the graphical console as
  a presentation client using native IPC rather than linking MemoryDB directly.
- `docs/wiseowl/WISEOWL_BOUNDED_ACTION_PLANNER_V1.md` defines an untrusted,
  bounded proposal path. It does not authorize or execute actions.
- `docs/wiseowl/WISE_OWL_MEMORY_FOUNDATION.md`,
  `docs/wiseowl/WISE_OWL_LONG_TERM_MEMORY.md`, and
  `docs/wiseowl/WISE_OWL_DOCUMENT_INGESTION.md` describe the memory and
  ingestion boundaries.
- `docs/wiseowl/identity-phase-a.md` through `identity-phase-d.md` and
  `docs/wiseowl/wise-owl-persistent-identity-design.md` describe persistent
  identity continuity and restart/upgrade concerns.

### Verified source path for `SubmitTurn`

The previous audit's path is still present in `HEAD`:

```text
wiseowl-console ConversationPage::submit_input
  -> NativeConversationTransport::wire_request
  -> NativeConversationTransport::send
  -> wiseowl-braind handle_console_ui
  -> attest_console_request
  -> sessiond SessionAuthorityProof
  -> session_id equality check
  -> local_console_reply
```

The important source locations are:

1. `wiseowl-console/src/conversation.rs::ConversationPage::submit_input`
   creates `WiseOwlConversationUiRequest::SubmitTurn` using the page's
   `conversation_id` and `session_id`.
2. `wiseowl-console/src/transport.rs::NativeConversationTransport::wire_request`
   converts it to `ConsoleUiCommandWire::SubmitTurn`; `send` performs the
   native Brain IPC call and validates the reply request ID.
3. `wiseowl-brain/src/bin_parts/wiseowl-braind-native-body.rs::handle_console_ui`
   decodes the request, rejects an unauthorized caller, and calls
   `attest_console_request` before accepting a turn.
4. `attest_console_request` obtains a delegated caller record, calls
   `sunlight-sessiond`, decodes `SessionAuthorityProof`, and materializes it
   through `wiseowl_brain::trusted_session_readiness::materialize_kernel_session_proof`.
5. `handle_console_ui` rejects the request unless
   `request.session_id == verified_session.session_id().0`.
6. For `SubmitTurn`, the current response is produced by
   `local_console_reply`, which only recognizes `hello`, `hi`, `سلام`,
   `status`, `health`, and `وضعیت`. It does not query MemoryDB and does not
   maintain a subject across turns.

The path is therefore **implemented and integrated in source**, but the
conversation response is still a keyword-based local placeholder. An actual
QEMU `SubmitTurn` through `Console → Brain → MemoryDB` has **not been verified
in this audit**.

### Session identity risk

`wiseowl-console/src/conversation.rs::ConversationPage::new_with_transport`
currently initializes `session_id` to `Some(SessionId(1))`. The delegated
lifecycle fixture in `wiseowl-console/src/main.rs` also uses `SessionId(1)`.
By contrast, sessiond creates its identity from the accepted session reference
in `services/sunlight-sessiond/src/main.rs` and allocates identities through
`services/sunlight-sessiond/src/lib.rs::allocate_session_identity`.

This is a potential mismatch, not a confirmed bug. The Brain does not trust the
console's value: `handle_console_ui` compares it with the session ID returned
by attestation. The first actionable V0 task is to capture a real QEMU turn and
compare both values in serial evidence. Until that is done, the statement
“`SessionId(1)` is the active session validated by sessiond” is **unverified**.

If the QEMU capture shows a mismatch, the repair must obtain the session
identity through the existing authenticated session/console registration path
or return it from the trusted gateway. It must not weaken attestation or accept
a client-selected session ID as proof.

### Current implementation and verification matrix

| Feature | Current status | Source evidence | Verification status at roadmap creation |
| --- | --- | --- | --- |
| Embedded foundational knowledge | Implemented and integrated into `CognitivePipeline::new` | `wiseowl-brain/src/foundation.rs::FoundationMemory::load_embedded`; `wiseowl-brain/src/pipeline.rs::CognitivePipeline::new`; `wiseowl-brain/foundation/foundation_v1.txt` | Host foundation tests exist; QEMU execution is **unverified** |
| Local bounded provider | Implemented and integrated into the Brain greeting path | `wiseowl-brain/src/provider.rs::LocalBoundedProvider`; `CognitivePipeline::handle_request_grounded` | Host tests `local_provider_always_available` and `local_provider_returns_valid_greeting`; QEMU `wiseowl-phase4b` execution is **unverified** |
| Console wire contract | Implemented and used by the console transport | `wiseowl-brain/src/protocol.rs::ConsoleUiRequestWire`; `wiseowl-console/src/transport.rs::NativeConversationTransport` | Host tests `console_ui_submit_roundtrips_utf8`, `console_ui_response_roundtrips`, `console_ui_rejects_invalid_utf8`, and `caller_owned_reply_buffer_requires_matching_request_id`; actual QEMU turn is **unverified** |
| Session attestation | Implemented and integrated before `SubmitTurn` handling | `wiseowl-braind-native-body.rs::attest_console_request`; `wiseowl-brain/src/trusted_session_readiness.rs` | Host tests include `session_logout_gui_exit_and_authority_restart_revoke_attestations`; QEMU gate `wiseowl-trusted-session-readiness-v1` is defined, but execution is **unverified** |
| `SubmitTurn` response | Implemented and integrated, but only as keyword-based local reply | `wiseowl-braind-native-body.rs::local_console_reply` | No test found in `HEAD` that proves a real Console → Brain → MemoryDB turn; **unverified** |
| MemoryDB status adapter | Implemented and integrated into native greeting/health context, not into `SubmitTurn` | `wiseowl-brain/src/adapters.rs::WiseOwlStatusContextSource::query_native` | No direct host test was found for the full adapter failure matrix; QEMU use in the console path is **unverified** |
| MemoryDB native service and stats protocol | Implemented as an independent service | `wiseowl-memorydb/src/native_ipc.rs::MemoryDbOp::{GetStats,GetHealth,GetIdentityStatus}`; `wiseowl-memorydb-native-body.rs` dispatch; `wiseowl-memorydb/src/stats.rs::DbStats` | Host and process tests exist, including `separate_memorydb_processes_contend_and_dead_owner_can_be_replaced`; actual installation behavior is **unverified** |
| Persistent identity | Implemented and integrated with MemoryDB status consumers | `wiseowl-memorydb/src/identity.rs`; `wiseowl-memorydb/src/identity_status.rs`; `wiseowl-brain/src/identity_binding.rs` | Host tests include `restart_and_reboot_keep_one_identity_and_genesis`, `four_services_bind_reconnect_and_reject_wrong_identity`, and identity-binding restart tests; QEMU identity gates are defined, execution is **unverified** |
| OpenAI/OpenRouter profiles | Designed as a future provider boundary only | `wiseowl-brain/src/provider.rs::FutureOnlineProvider` is unavailable and returns `ProviderUnavailable` | Host test `future_provider_not_available`; no provider implementation or QEMU workflow, so **not implemented** |
| Learned procedures | Documented direction, no Mercury procedure-learning workflow | Memory-layer and ingestion documentation; no validated procedure lifecycle in the current console path | **Not implemented; unverified** |
| Codex task delegation | Session/lifecycle foundations exist, but no Mercury Codex workspace task path | `wiseowl-brain/src/delegated_session_lifecycle.rs` and related documentation are not a Codex task runner | Existing lifecycle gates do not prove Codex task execution, reporting, or cancellation; **unverified** |
| Read-only MCP and Skills | Product direction only | No current Brain-integrated provider/MCP/Skill execution path was verified | **Designed/documented only** |

## Critical path: Local V0

V0 must improve the existing path in place. It must not introduce a new
service/daemon, an agent coordinator, or a new memory subsystem. Codex-port
experimentation may proceed in parallel, but it is not a V0 dependency.

### V0.1 — QEMU session and end-to-end baseline

Record one real `SubmitTurn` on a SunlightOS instance running in QEMU:

```text
WiseOwl Console
  -> NativeConversationTransport
  -> wiseowl-braind
  -> sessiond attestation
  -> MemoryDB status source
  -> Brain response
```

The evidence must include the submitted `conversation_id`, request/session
fields, the sessiond-issued `SessionAuthorityProof` or an equivalent redacted
serial marker, the accepted session ID, the MemoryDB endpoint generation, and
the response. It must answer whether `SessionId(1)` is the ID validated by
sessiond. It must also submit an invalid session ID and prove rejection.

Acceptance criteria:

- a valid session is accepted;
- an invalid, stale, or cross-session ID is rejected;
- the request is accepted only after the existing attestation path succeeds;
- no fake MemoryDB transport is linked into the QEMU gateway;
- the serial trace proves `Console → Brain → MemoryDB`; and
- the trace contains zero model invocations.

Until this run exists, no Console-to-MemoryDB branch is marked confirmed.

### V0.2 — Scoped conversation subject

The Brain should maintain subject matter in a bounded map keyed by the
validated session and conversation:

```text
(verified SessionId, conversation_id) -> bounded subject/context record
```

The client-provided IDs select a request, but the validated session remains the
authority. A subject record may contain a bounded subject label, the last
validated question class, the last fresh status observation, and a request
correlation ID. It must not become an unbounded transcript, a hidden model
memory, or an authorization cache.

The minimum workflow is:

1. `What is the status of MemoryDB?`
2. `And now?`

Both turns must resolve to the same subject only when they use the same
validated session and conversation ID. A different conversation ID, a revoked
session, or a changed session generation starts a new scope or is rejected.

### V0.3 — Fresh status semantics

Every status turn must perform a fresh read from
`WiseOwlStatusContextSource`. The adapter must distinguish:

- **Healthy** — the current health, identity status, and stats read all satisfy
  the contract;
- **Confirmed issue** — the fresh read explicitly reports a service problem;
- **Insufficient data** — the endpoint, health, identity, or stats read failed,
  timed out, or could not be decoded.

The current code needs a repair before V0 can claim this contract. In
`WiseOwlStatusContextSource::query_native`, a successful health/identity phase
is followed by `GetStats`, but a failed `GetStats` leaves `generation` and
`record_count` at their default zero values. That is not equivalent to zero
records. The adapter must return a typed incomplete/unverified observation or
an error state. It must never reuse stale figures or old recommendations for a
fresh read that did not produce valid data.

The recommendation rule is deliberately concise and definitive:

| Fresh observation | Recommendation |
| --- | --- |
| Healthy | `No action required.` |
| Confirmed issue | `Check the service.` |
| Insufficient data | `Current status cannot be verified.` |

A change in record count alone must not change the recommendation. An
unchanged fresh result is still a fresh observation and is distinct from “no
new data received.”

### V0 test plan

Host-side tests should exercise the status decision logic in isolation. They
must cover:

- healthy health + identity + stats;
- explicit unhealthy/degraded health;
- missing endpoint;
- failed or malformed health;
- failed or malformed identity status;
- failed or malformed `GetStats`;
- zero records as a valid successful observation;
- unchanged record count after a fresh successful read;
- changed record count without a recommendation change; and
- stale status not reused after a failed fresh read.

The QEMU gateway must exercise the actual native path with a real MemoryDB
service, not a fake transport. It must run at least the two-turn subject
scenario and the valid/invalid session cases. Model invocation count must be
zero. The QEMU acceptance log should use explicit markers for session
attestation, fresh MemoryDB read, subject reuse, recommendation, and model
invocations.

## Phases toward Mercury

### Months 0–2 — Local V0 and installation identity

**Deliverables**

- Complete V0.1–V0.3 on the existing Console → Brain path.
- Resolve the `SessionId(1)` risk if the QEMU evidence shows a mismatch, while
  retaining kernel/sessiond attestation.
- Add scoped conversation subject state keyed by verified session and
  conversation ID.
- Add fresh-read and insufficient-data semantics to the MemoryDB status
  adapter.
- Validate identity persistence, preference retention, restart behavior, and
  upgrade behavior on an actual SunlightOS installation.
- Prove that a fresh installation derived from the same image receives an
  independent identity.

**Dependencies**

- Existing `wiseowl-braind`, `wiseowl-console`, sessiond, MemoryDB, VFS, and
  persistent state-volume paths.
- Existing identity and session-attestation contracts.
- The existing Ring 0/Ring 3 VFS contract described in
  [`ownership-boundaries.md`](../architecture/ownership-boundaries.md); Mercury
  storage work must extend the service owner and preserve kernel transport and
  enforcement boundaries.

**Testable exit criteria**

- Host tests cover all V0 status and subject-state branches.
- A QEMU run records a real `SubmitTurn`, valid/invalid session behavior, the
  two-turn MemoryDB subject scenario, fresh reads, and zero model calls.
- An actual-installation test demonstrates restart and upgrade persistence of
  identity and preferences.
- A separate fresh installation has a different installation identity while
  retaining the same image foundation knowledge.

**Explicitly out of scope**

- New daemons, agent coordinators, or memory subsystems.
- OpenAI, OpenRouter, Codex, MCP, Skills, or model training.
- General chat, autonomous execution, and open-ended agent communication.

### Months 2–6 — Provider profiles and limited Codex delegation

**Deliverables**

- Implement OpenAI and OpenRouter as two profiles over one
  OpenAI-compatible adapter.
- Keep user-provided keys in separate credential records and separate
  provider profiles; do not copy credentials into prompts, logs, foundation
  data, or learned procedures.
- Define two different contracts:
  - **Query the model:** one bounded request, one bounded response, explicit
    provider/profile, timeout, provenance, and invocation metric.
  - **Delegate a task to an agent:** a scoped workspace, explicit task,
    result report, lifecycle state, cancellation, and authority boundary.
- Begin early native Codex-port testing. Use Codex for one bounded workspace
  task with result reporting and cancellation.
- Expose Codex through the officially supported Codex path. An installed SSH
  instance may be used for development and testing, but SSH is not a runtime
  dependency for WiseOwl's normal Codex operation.

**Dependencies**

- Local V0 session and identity boundaries.
- A credential-management path owned by the installation, with no ambient
  provider secret access.
- A supported Codex access path and a workspace lifecycle that can cancel
  safely.

**Testable exit criteria**

- Host tests distinguish model query requests from agent delegation requests,
  reject cross-profile credential use, and verify bounded timeouts.
- QEMU tests prove that the local path still works offline and that provider
  use is optional. Provider execution is not called confirmed until a real
  QEMU path with the configured test credential is executed.
- A QEMU or actual-installation test runs one scoped Codex task, records the
  result, cancels a second task, and proves that cancellation prevents a late
  result from being applied.
- SSH is absent from the normal operation dependency graph.

**Explicitly out of scope**

- A general agent coordinator.
- Multiple agents, open-ended agent-to-agent messaging, or automatic task
  decomposition.
- An extension marketplace or shared gateway.
- Treating model output as trusted knowledge or a validated procedure.

### Months 6–12 — Versioned knowledge and the first learned procedure

**Deliverables**

- Define a versioned base knowledge package format and include the initial
  package in the SunlightOS image.
- Define supplementary package installation and update rules that preserve
  installation identity, preferences, and learned data.
- Implement the first learned procedure as a bounded “how to check state”
  procedure. It should describe the check and its preconditions, not store a
  frozen answer such as the last record count.
- Treat model output as a candidate only. A procedure may be learned only with
  recorded origin, validation result, user confirmation, and a version and
  precondition binding.
- Allow a procedure to be disabled when the relevant software version or
  preconditions change.
- Prove that the same procedure executes locally on a later invocation without
  invoking a model.

**Dependencies**

- Persistent identity and installation data from Months 0–2.
- Fresh live-state reads from V0.
- The provider query contract from Months 2–6, if a model proposes a
  candidate procedure.

**Testable exit criteria**

- Host tests reject procedures without origin, validation, confirmation,
  version binding, or precondition binding.
- QEMU proves the full first-learning example: candidate origin, validation,
  user confirmation, execution, repeat execution without a model call, and
  disablement after a version/precondition change.
- An offline installation can answer from the embedded base package and run
  the first local procedure.
- Package update preserves installation identity and learned data byte-for-byte
  or through an equivalent semantic migration proof.

**Explicitly out of scope**

- Training model weights.
- Unbounded conversation memory.
- Automatically promoting model output to authoritative knowledge.
- Procedures that write system state without the existing authorization and
  confirmation boundaries.

### Months 12–18 — Custom providers, read-only MCP, and Skills

**Deliverables**

- Add custom provider profiles without changing the local-first default.
- Add read-only MCPs for versioned knowledge and live state, routed through
  existing Brain pathways and capability checks.
- Define a Skill as bounded guidance that explains to Codex or another agent
  how to use an allowed tool. A Skill is not authority, a secret, or an
  unbounded agent prompt.
- Record operational metrics: model invocation count, response latency,
  local-path wakeups, provider failures, and cancellation latency. Report
  these as performance/operational metrics, never as “energy consumption.”

**Dependencies**

- Versioned knowledge and procedure lifecycle.
- Read-only service contracts for live state.
- The separate model-query and agent-delegation contracts.

**Testable exit criteria**

- Host tests enforce read-only MCP behavior, bounded tool schemas, versioned
  package selection, and Skill scope.
- QEMU proves that a live-state MCP reads the current service rather than a
  cached answer, and that unauthorized or mutating calls are rejected.
- Metrics are emitted without exposing credentials, prompts beyond the
  configured privacy policy, or hidden reasoning.

**Explicitly out of scope**

- A shared WiseOwl gateway.
- An extension marketplace.
- Open-ended inter-agent communication.
- Arbitrary MCP write access or autonomous tool selection without policy.

### Months 18–24 — Offline, upgrade, and cancellation release qualification

**Deliverables**

- Qualify installation without a network connection.
- Qualify upgrades with persistent identity, preferences, procedures, and
  supplementary knowledge preserved.
- Qualify network disconnection during optional provider use and during local
  operation.
- Qualify agent task cancellation, late-result rejection, workspace cleanup,
  and restart recovery.
- Publish a release matrix separating core Mercury requirements from optional
  and experimental features.

**Dependencies**

- All prior phase exit criteria.
- A repeatable actual-installation harness and disposable state volumes.
- A clear supported Codex path and cancellation contract.

**Testable exit criteria**

- A disconnected installation completes setup and provides base knowledge,
  identity, preferences, status checks, and the first local procedure.
- An upgrade preserves the installation identity and learned data while
  updating the base package through an explicit version migration.
- Provider loss degrades to a local answer or the definitive insufficient-data
  message; it does not fabricate current state.
- A cancelled agent task cannot mutate the workspace after cancellation and
  its late result is rejected.
- The release checklist contains actual-installation evidence, not only host
  or feature-gated QEMU definitions.

**Explicitly out of scope**

- New platform services introduced solely for Mercury.
- Marketplace distribution, shared gateway operation, or additional agents as
  core requirements.
- General autonomous operation or unrestricted inter-agent communication.

## Mercury release scope

### Core release requirements

- Local WiseOwl brain with the embedded foundational knowledge package.
- Persistent, installation-specific identity.
- Persistent user preferences and validated, versioned procedures where the
  procedure milestone is included in the release build.
- Current-state answers based on fresh service reads, with explicit
  insufficient-data behavior.
- Offline installation and basic operation.
- Upgrade behavior that preserves identity and learned data.
- Session-bound and conversation-bound state with attestation preserved.
- No model or network dependency for local procedures and basic functionality.

### Optional or experimental at Mercury

- Personal-key OpenAI and OpenRouter profiles.
- Limited Codex delegation through the officially supported path.
- Native Codex-port experiments.
- Custom providers, read-only MCPs, Skills, and expanded operational metrics
  if they have not completed the release qualification matrix.

Optional features must fail closed and must not change the local answer path or
the integrity of installation identity and learned data.

### Deferred beyond the initial release

- Sunlight Shared Gateway.
- Extension marketplace.
- Additional agents beyond the first limited Codex integration.
- Open-ended inter-agent communication.
- A general agent coordinator or autonomous multi-step delegation system.

## First implementation queue

The next work items are intentionally small and ordered by risk:

1. Add a QEMU gateway case that submits a real `SubmitTurn`, records the
   attested session ID from sessiond, and proves valid acceptance plus invalid
   rejection.
2. Replace the hardcoded `SessionId(1)` initialization only if that evidence
   demonstrates a mismatch; use the existing trusted session registration or
   attestation result, never a caller-provided authority value.
3. Add a host-testable subject scope keyed by `(verified_session_id,
   conversation_id)`.
4. Refactor `WiseOwlStatusContextSource` to return a typed fresh observation
   in which `GetStats` failure is insufficient data, not zero records.
5. Add host tests for the three recommendation strings and all fresh-read
   failure/unchanged-result cases.
6. Add the real QEMU `Console → Brain → MemoryDB` two-turn gate with zero model
   invocations.

No item in this queue authorizes a new daemon, coordinator, or memory
subsystem.

## SunFS storage dependency

The proposed SunFS roadmap is tracked in
[`docs/filesystems/sunfs/ROADMAP.md`](../filesystems/sunfs/ROADMAP.md). Mercury
may use SunFS for persistent State only after its read/write, recovery,
migration, and rollback gates qualify that volume role. Mercury identity,
preferences, and learned procedures must remain independent from base knowledge
and system-generation replacement. Mercury continues to use the authoritative
VFS; it must not depend on SunFS internals or treat filesystem metadata as
authorization. SunFS is not a prerequisite for Mercury's initial local
capabilities, and this dependency does not authorize SUNFS-01 or change the
current State backend.
