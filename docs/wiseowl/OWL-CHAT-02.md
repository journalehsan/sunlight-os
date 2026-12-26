# OWL-CHAT-02: Grounded Conversation UI

**Date:** 2026-12-26  
**Status:** Arch host adapter implemented; Arch window rendered; manual UI smoke pending; native grounded UI pending

## Real entry point

The user-facing entry point is the `wiseowl-console` `ConversationPage`, opened
by the `wiseowl` executable. `NativeConversationTransport` sends the typed
`ConsoleUiRequestWire::SubmitTurn` request to `wiseowl-braind`. The brain owns
the session and constructs `GroundedChat<NativeIndexRetriever>`; the retriever
calls the existing `wiseowl-index.v1` service through a bounded detailed-search
IPC operation. The UI remains presentation-only: it keeps the transcript,
input, send state, pending state, and renders the assistant text returned by
the service.

## Changed files

- `wiseowl-brain/src/bin_parts/wiseowl-braind-host-body.rs` now accepts the
  existing `ConsoleUi` wire request on Linux and resolves turns through a
  socket-backed `GroundedChat` retriever that calls the real `wiseowl-indexd`.
- `wiseowl-console/src/main.rs` selects the shared `sunlight_ui::wayland::run`
  loop on Linux while retaining the native `Window::connect` entry point.
- `wiseowl-console/src/transport.rs` adds a narrow Linux Unix-socket transport;
  `wiseowl-console/src/conversation.rs` selects it without changing chat state
  or session semantics.
- `wiseowl-console/Cargo.toml` enables the existing Wayland keyboard adapter.
- `wiseowl-brain/Cargo.toml` enables the host Index protocol only on Linux.
- `wiseowl-brain/src/bin_parts/wiseowl-braind-native-body.rs` connects the
  console boundary to `GroundedChat`, keys one session by conversation and
  session IDs, and decodes bounded provenance-bearing index hits.
- `wiseowl-index/src/native_ipc.rs` adds the detailed lexical-search operation.
- `wiseowl-index/src/bin_parts/wiseowl-indexd-native-body.rs` serializes bounded
  document, source path, section, preview, score, and memory identity data for
  the brain retriever.
- `docs/wiseowl/OWL-CHAT-02.md` records the entry point, reproduction, and
  verification boundary.

No UI retrieval, follow-up, relevance, or clarification rules were added. The
existing `ConversationPage` already prevents overlapping submissions, shows
`Thinking…` while a turn is pending, and renders the returned citation line.
Action mode and persistent history remain disabled.

## Reproduction

Arch/Wayland host launch (with the real services):

```sh
export XDG_RUNTIME_DIR=/tmp/wiseowl-runtime-$USER
export XDG_STATE_HOME=/tmp/wiseowl-state-$USER
export XDG_CONFIG_HOME=/tmp/wiseowl-config-$USER
export XDG_CACHE_HOME=/tmp/wiseowl-cache-$USER
cargo build --target x86_64-unknown-linux-gnu \
  -p wiseowl-memorydb --bin wiseowl-memorydb --features host \
  -p wiseowl-index --bin wiseowl-indexd \
  -p wiseowl-brain --bin wiseowl-braind --features host \
  -p wiseowl-console --bin wiseowl
target/x86_64-unknown-linux-gnu/debug/wiseowl-memorydb &
target/x86_64-unknown-linux-gnu/debug/wiseowl-indexd &
target/x86_64-unknown-linux-gnu/debug/wiseowl-braind &
WISEOWL_INDEX_SOCKET="$XDG_RUNTIME_DIR/wiseowl/index.sock" \
  target/x86_64-unknown-linux-gnu/debug/wiseowl-indexctl add-root \
  "$PWD/docs/wiseowl/informations"
WISEOWL_INDEX_SOCKET="$XDG_RUNTIME_DIR/wiseowl/index.sock" \
  target/x86_64-unknown-linux-gnu/debug/wiseowl-indexctl scan --root 2
XDG_RUNTIME_DIR=/run/user/$(id -u) WAYLAND_DISPLAY=wayland-1 \
WISEOWL_BRAIN_SOCKET="$XDG_RUNTIME_DIR/wiseowl/brain.sock" \
WISEOWL_INDEX_SOCKET="$XDG_RUNTIME_DIR/wiseowl/index.sock" \
env -u DISPLAY target/x86_64-unknown-linux-gnu/debug/wiseowl
```

Host engine and corpus regression:

```sh
cargo test -p wiseowl-brain --target x86_64-unknown-linux-gnu --test owl_chat -- --nocapture
cargo test -p wiseowl-index --target x86_64-unknown-linux-gnu --test knowledge_evaluation
cargo test -p wiseowl-console --target x86_64-unknown-linux-gnu
```

Native payload deployment:

```sh
./tools/vm/dev.sh update --headless
./tools/vm/dev.sh version
```

In the installed `wiseowl` window, use the Conversation page and send:

1. `Rust ownership borrowing lifetimes`
2. `Can you say more about that?`

The first reply should cite `WOK-RUST-001` and its section. The second turn
uses the same conversation session and should cite a different grounded
section. Restarting `wiseowl` creates a fresh session; sending the follow-up
first should produce the clarification text. A query with no qualified hit
should show the no-source text, while an index failure should show the
retrieval-failure text and leave the composer usable for another turn.

## Observed results

### Arch/Wayland track

- Window creation: **PASS**. `hyprctl -j clients` reported the Wise Owl
  window with `xwayland: false`; the shared `sunlight_ui::wayland::run` path
  rendered the Conversation page.
- Current manual-run observation (2026-12-26): the documented host command
  launched `wiseowl` as PID `884409` with a visible `Wise Owl` client and
  `xwayland: false`, against the listening Brain and Index sockets under
  `/tmp/wiseowl-runtime-ehsantor/wiseowl/`. This terminal session had no human
  keyboard channel, so no message was entered or submitted from the window.
- Real service path: **PASS**. MemoryDB, Index and Brain were running on
  private Unix sockets. A ConsoleUi request over the same Brain wire used by
  the host transport returned the following transcript:

  ```text
  User: Rust ownership borrowing lifetimes
  Wise Owl: memory_id=562949953421541 kind=imported_record conf=5000
  Source: WOK-RUST-001 — Rust Ownership, Borrowing and Lifetimes/Main content

  User: Can you say more about that?
  Wise Owl: memory_id=562949953421545 kind=imported_record conf=5000
  Source: WOK-RUST-001 — Rust Ownership, Borrowing and Lifetimes/Source references

  Fresh conversation follow-up: What topic would you like me to explain?
  Unsupported question: I found no relevant qualified source for that question.
  ```

- Manual visible UI smoke: **PENDING**. A Wise Owl window was launched in the
  active Hyprland session with the real Brain/Index services running, but no
  human keyboard interaction was observed in this run. Therefore this record
  does not claim that requests originated from the window, reached the backend,
  or appeared in the visible transcript. Perform the manual sequence below in
  the focused window.
- Synthetic input automation: **NOT RUN**. No compositor shortcut injection,
  `/dev/uinput`, or other synthetic keyboard path was used to close this gap.
- The previously observed synthetic-input failure remains an automation
  limitation only; it is not evidence of a Wayland text-input or chat transport
  defect. No code fix was made.

#### Manual Arch/Wayland smoke sequence

With the launched **Wise Owl** window focused, click the message field, type
using the physical keyboard, and submit each turn with the visible Send action
or the field's normal submit key:

1. `Rust ownership borrowing lifetimes` — verify a grounded answer cites
   `WOK-RUST-001` and a section.
2. `Can you say more about that?` — verify the same session returns distinct
   grounded material and a different section citation.
3. Restart **Wise Owl**, then send `Can you say more about that?` first — verify
   the fresh-session clarification response.
4. Send an unsupported question such as `What is the capital of Mars?` —
   verify the no-result response and that the composer remains usable.

Record each user message and assistant response from the visible transcript.
The acceptance claim requires all four turns to be visibly rendered; service
socket readiness alone is not sufficient.

### Native SunlightOS track

- Native SunlightOS smoke: **PENDING**. It remains unobserved on the existing
  installed SunlightOS QEMU/KVM VM with KVM active, as required. No replacement
  VM or TCG run was used.

- `wiseowl-brain` OWL-CHAT-01 integration: **2 passed**; real qualified
  corpus retrieval, multi-turn follow-up, fresh-session clarification,
  no-result preservation, and retrieval-failure preservation all pass.
- `wiseowl-console` tests: **9 passed**; transcript, input, pending state,
  request correlation, duplicate-submit protection, and response rendering
  pass.
- Native payload identity: **generation 46 running**. `./tools/vm/dev.sh
  version` reports matching expected, installed, and running version
  `0.3.11539-alpha.3`, revision `90b3dc4989978d485f3e8727a3913303c3f57b6e`,
  and kernel/resource hashes.
- Native service readiness: **brain/index service registration observed**.
  The running serial log contains `registered wiseowl.brain.v1`,
  `registered wiseowl.index.v1`, and `discovered wiseowl.memorydb.v1`. This
  verifies the real service endpoints are present; it does not prove a chat
  request traversed them.
- Native grounded UI smoke: **blocked at UI startup**. After a normal reboot
  of the same generation-46 installation, the QMP screenshot remained on the
  `Loading system components...` boot splash. QMP keyboard input did not reach
  the login surface, no session activation marker appeared, and no
  `wiseowl` window or `NativeConversationTransport` request was observed.
  Therefore there is no native transcript to record: the three requested UI
  turns were not submitted, and native grounded UI smoke remains **not passed**.
- The first failing boundary is **UI startup**, after VM boot and native
  service registration. No concrete blocker in the chat transport or retrieval
  path was reached, so no source fix was made.
- The prior fake-transport graphical gate failure remains separate: that gate
  rebuilds unrelated dependencies, uses `FakeConversationTransport`, and
  exited 101 before a result. The pre-existing `wiseowl-platform` target-port
  errors (`libc::ucred`, `getsockopt`, and `Permissions::from_mode`) also remain
  separate from this VM observation.

The OWL-KNOWLEDGE-02 metric discrepancy remains out of scope.
