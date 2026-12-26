# OWL-REFLEX-01: Greeting-only Wise Owl fast path

**Date:** 2026-12-26  
**Status:** host engine and regression tests passed; Arch visible transcript pending; native SunlightOS smoke not run

## Implementation

`wiseowl_brain::chat::GroundedChat::respond` now recognizes only standalone
`hi`, `hello`, and `hey`, with ordinary ASCII casing, surrounding whitespace,
and simple trailing punctuation. It returns:

```text
Hi! I’m Wise Owl. What would you like to know?
```

The check runs before follow-up handling and retrieval. It returns a dedicated
`ChatOutcome::Greeting`, does not update `ChatSession::latest_grounded`, and
does not produce a citation. Mixed messages such as `Hi, what is swap?` and
non-greetings such as `history` continue through retrieval.

## Changed files

- `wiseowl-brain/src/chat.rs` — shared greeting classifier, fast path, and
  unit coverage.
- `wiseowl-brain/tests/owl_chat.rs` — retrieval bypass, mixed-input, topic
  preservation, and fresh-session integration coverage.
- `docs/wiseowl/OWL-REFLEX-01.md` — this verification record.

## Commands and observed results

Focused formatting and Brain chat regression:

```sh
rustfmt --edition 2021 wiseowl-brain/src/chat.rs wiseowl-brain/tests/owl_chat.rs
cargo test -p wiseowl-brain --target x86_64-unknown-linux-gnu --test owl_chat -- --nocapture
```

Observed: **6 passed**. This includes greeting variants with a failing
retriever, mixed greeting/question and `history` retrieval, a grounded answer
then `hi` then a distinct grounded follow-up, and fresh-session clarification.

Console UI regression:

```sh
cargo test -p wiseowl-console --target x86_64-unknown-linux-gnu
```

Observed: **8 passed**. Existing transcript, input, pending, correlation, and
response-rendering tests pass.

The workspace-wide check was attempted with:

```sh
cargo fmt --all -- --check
```

It is red on pre-existing formatting differences outside this milestone; the
two changed Rust files were formatted directly.

## Arch/Wayland grounded UI smoke

MemoryDB, Index, and Brain were already running on:

```text
/tmp/wiseowl-runtime-ehsantor/wiseowl/{memorydb, index, brain}.sock
```

The documented real window command was launched against those sockets:

```sh
XDG_RUNTIME_DIR=/run/user/$(id -u) WAYLAND_DISPLAY=wayland-1 \
WISEOWL_BRAIN_SOCKET=/tmp/wiseowl-runtime-$USER/wiseowl/brain.sock \
WISEOWL_INDEX_SOCKET=/tmp/wiseowl-runtime-$USER/wiseowl/index.sock \
env -u DISPLAY target/x86_64-unknown-linux-gnu/debug/wiseowl
```

Observed: the `Wise Owl` client opened under Wayland with `xwayland: false`.
No human keyboard channel was available in this run, so no `hi`, grounded
question, or follow-up was entered from the visible window. The Arch visible
transcript smoke is therefore **PENDING**; this record makes no transcript
claim.

To complete it manually in that focused window, enter and submit these turns,
recording the visible transcript after each:

1. `hi` — verify the exact greeting and no citation.
2. `Rust ownership borrowing lifetimes` — verify a `WOK-RUST-001` citation.
3. `Can you say more about that?` — verify distinct grounded material from
   the same session.

## Native SunlightOS smoke

Native VM work was intentionally not run for this milestone. Native SunlightOS
smoke is **NOT RUN** and has no visible transcript evidence.
