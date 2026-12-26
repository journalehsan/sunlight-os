# OWL-ASK-01: User-approved external help

**Date:** 2026-12-26
**Status:** draft-and-copy implemented; interactive provider unavailable; Arch/Wayland manual smoke pending

## Result

Wise Owl now exposes an **Ask an external assistant (draft and copy)** card only
after the real Brain chat returns `ChatOutcome::NoResult`. Greetings, grounded
answers, supported follow-ups, unresolved follow-ups that need clarification,
follow-up no-information answers, and retrieval failures keep their existing
local behavior.

The card shows the destination state, the exact editable prompt, **Copy prompt**,
and **Cancel**. Opening, editing, copying, or cancelling never sends a provider
request. This milestone has no Send control because no suitable text-only
Codex or Gap Code integration is available in this environment.

The generated prompt contains only the standalone question and this instruction:

```text
Question: <user question>

Answer the question directly and state uncertainty when you are unsure.
```

No conversation history, profile, memory, local paths, file contents, or
diagnostics are added.

## Provider boundary

The installed interfaces were inspected on Arch:

- Codex `0.177.1` exposes `exec` and an experimental `app-server`. These are
  agent interfaces with repository/tool execution capability, so they do not
  satisfy the required text-only boundary even if a prompt asks the agent not
  to use tools.
- GapCode `0.164.3` exposes the corresponding `exec`, `app-server`, and
  `exec-server` interfaces with the same agent/tool boundary.
- No separate supported text-only provider endpoint or API credential is
  configured for Wise Owl.

Wise Owl therefore ships **draft-and-copy**, accurately reporting that no
interactive provider is configured. No provider authentication, UI scraping,
session credential extraction, or undocumented endpoint is used.

## Implementation

- `wiseowl-brain/src/chat.rs` adds the standalone-question prompt builder and
  keeps eligibility separate from the no-result outcome.
- `wiseowl-brain/src/protocol.rs` adds a typed `NoRelevantSource` response so
  the UI cannot infer eligibility from display text.
- `wiseowl-brain/src/bin_parts/wiseowl-braind-host-body.rs` and
  `wiseowl-brain/src/bin_parts/wiseowl-braind-native-body.rs` emit that typed
  response only for `ChatOutcome::NoResult`.
- `wiseowl-console/src/transport.rs` carries the typed outcome through both
  transports and the deterministic fake transport.
- `wiseowl-console/src/conversation.rs` renders the editable draft, copy and
  cancel actions, and keeps the draft outside grounded session state.

The draft is local UI state. It is not submitted to Brain, MemoryDB, Index, or
the knowledge-ingestion pipeline, and it cannot affect normal follow-up
resolution.

## Verification

Commands run:

```sh
cargo check -p wiseowl-brain -p wiseowl-console --target x86_64-unknown-linux-gnu
cargo test -p wiseowl-brain --target x86_64-unknown-linux-gnu chat::tests::external_prompt_is_only_for_standalone_questions -- --nocapture
cargo test -p wiseowl-brain --target x86_64-unknown-linux-gnu protocol::console_ui_tests -- --nocapture
cargo test -p wiseowl-brain --target x86_64-unknown-linux-gnu --test owl_chat -- --nocapture
cargo test -p wiseowl-index --target x86_64-unknown-linux-gnu --test knowledge_evaluation
cargo test -p wiseowl-console --target x86_64-unknown-linux-gnu -- --nocapture
```

Observed host results:

- Brain prompt eligibility and protocol tests pass.
- Eligibility is covered separately for no-result, clarification, greeting, and
  retrieval-failure paths; only the genuine no-result path opens the draft.
- The real OWL-CHAT-01 Brain/Index regression passes, including the known
  `WOK-RUST-001` grounded question, fresh-session clarification, no-result
  preservation, and retrieval-failure preservation.
- Index knowledge evaluation passes.
- Console regression passes with 9 tests, including the new no-result draft,
  edit, and cancel test.
- The fake console transport is used only for deterministic UI regression; it
  does not qualify an external provider.

Arch/Wayland manual smoke remains **PENDING** because this run has no human
keyboard channel. With the documented real Brain/Index host services running,
launch `wiseowl`, focus the Conversation page, and perform:

1. Ask an unsupported standalone question such as `What is the capital of
   Mars?`; verify the local no-source reply and the draft card.
2. Edit the visible prompt; verify the exact edited text remains in the card.
3. Press **Cancel**; verify the card closes, nothing leaves the machine, and a
   fresh conversation still has no learned external answer.
4. Press **Copy prompt** in a separate run; verify the edited text is in the
   clipboard and no provider or Brain request is made.

No native VM was rerun for this milestone. There is no provider approval,
external reply, provider failure, recovery, or external-answer UI result to
qualify; those checks remain out of scope until a supported text-only provider
is configured.
