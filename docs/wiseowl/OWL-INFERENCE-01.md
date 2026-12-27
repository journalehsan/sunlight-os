# OWL-INFERENCE-01 · Open-weight inference foundation

## Status

**PARTIAL.** Wise Owl now has a provider-independent generative contract, an
OpenAI-compatible Linux adapter, bounded grounded prompt construction, and an
honest extractive fallback. Full milestone success remains **BLOCKED** because
no model weights or inference server were present and no substantial model
download was authorized.

## Existing architecture audit

* `wiseowl-brain/src/chat.rs` owns `GroundedChat`, lexical retrieval calls,
  provenance, follow-up state, and the extractive fallback.
* `wiseowl-brain/src/bin_parts/wiseowl-braind-host-body.rs` owns the Linux Brain
  UDS endpoint, peer UID check, per-conversation table, and host Index adapter.
* `wiseowl-index` owns qualified lexical evidence and source metadata.
* `wiseowl-memorydb` owns durable knowledge records and provenance; it is not
  replaced by a model store.
* `wiseowl-runtime` owns the shared Tokio runtime. The HTTP provider is a
  bounded blocking adapter invoked from the existing Brain worker path.
* `wiseowl-console` keeps the existing complete-response transport and 64 KiB
  response ceiling. Native bodies do not link the host HTTP adapter.

No parallel Brain, router, memory database, or native inference implementation
was added.

## Layer boundaries

| Layer | Wise Owl owner | Current result |
|---|---|---|
| Model architecture and weights | Operator/runtime | External, never bundled |
| Tokenizer and prompt format | Provider adapter | Chat-completions format; tokenizer counts remain unknown |
| Inference execution | External endpoint | OpenAI-compatible HTTP adapter |
| Context and memory | Brain + Index + MemoryDB | Bounded evidence list; existing memory unchanged |
| Retrieval and grounding | Index + `GroundedChat` | Existing qualified lexical path |
| Selection and routing | Future OWL-ROUTER extension | One configured provider, no adaptive routing |
| Tools | Brain policy/executor | Not enabled by model output |
| Reasoning orchestration | Future OWL-REASONING-01 | Capability flags only; no loop |
| Transport and presentation | Brain/Console | Existing complete response codec |

## Implemented contract

`wiseowl-brain/src/inference.rs` defines provider identity, model identity and
revision fields, availability, capabilities, context/output limits, resource
requirements, generation request/result, finish reason, usage metrics, timeout,
and error classification. `OpenAiCompatibleProvider` is configured only by
`WISEOWL_INFERENCE_*` variables. It caps request and response bodies, bounds
connect/read/write timeouts, does not log API keys or prompts, and marks
streaming, cancellation, quantization, tool calls, and resource size unknown
unless documented by configuration.

`GroundedChat::respond_with_inference` keeps greetings and clarification paths
local, retrieves at most three qualified passages, labels each passage with
document and section provenance, instructs the model that evidence is untrusted,
and falls back to the first extractive passage if the provider is unavailable,
times out, returns malformed JSON, or returns empty output. The structured
reference remains Brain-generated; model text cannot create a citation record.

## Model and runtime boundary

Model selection, model files, runtime startup, loading, unloading, and resource
measurements belong to the independent SunLLM service. Wise Owl records only the
configured provider identity and consumes its supported OpenAI-compatible API.
No model weights are embedded in Wise Owl or required for its extractive mode.

## Qualification evidence

| Check | Result | Evidence |
|---|---|---|
| Existing greeting fast path | PASS | Existing OWL-HOST-01 evidence; no provider call in `respond_with_inference` |
| Existing lexical retrieval | PASS | Existing OWL-HOST-01 corpus: 47 documents, 376 chunks, Recall@1 0.630, Recall@5 0.717, MRR 0.665 |
| Provider contract compiles on Linux | PASS | `cargo check -p wiseowl-brain --target x86_64-unknown-linux-gnu` |
| Native compile isolation | PASS | Host-only module and dependency are feature-gated; focused native check remains to be rerun before native qualification |
| Actual model execution | BLOCKED | No model files; Ollama installed but no running instance; no llama.cpp server |
| Grounded English generation | NOT_RUN | Requires approved configured model |
| Grounded Persian generation | NOT_RUN | Requires approved configured model and Persian workload |
| Streaming | NOT_RUN | Adapter intentionally reports unsupported |
| Cancellation | NOT_RUN | Adapter intentionally reports unsupported |
| Performance benchmark | NOT_RUN | No model/runtime available |
| UI model metadata | PARTIAL | Brain health reports configured provider/model; Console remains complete-response UI |

## Security and privacy

Local extraction remains the default. Remote inference is opt-in through an
explicit endpoint and is not used when the variable is absent. The current
adapter has no TLS implementation, so it rejects HTTPS and must be bound to a
trusted local endpoint or proxy. Private prompts, memory records, and retrieved
documents are sent only when the operator configures the endpoint; there is no
silent fallback to a remote service. Model output is ordinary text and cannot
authorize actions, bypass UAC, or mutate the filesystem.

## Recommendations

* **OWL-STREAM-01:** extend the response contract with typed incremental events
  only after a backend delivers verified deltas and cancellation semantics.
* **OWL-ROUTER:** add a registry keyed by provider/model/revision and route
  greetings, extractive questions, and generation requests separately. Preserve
  unknown capability values.
* **OWL-REASONING-01:** add bounded reasoning budgets and safe execution-event
  summaries. Do not expose hidden traces or implement self-dialogue loops.

## Limitations

This milestone does not select or download weights, prove model quality, prove
Persian performance, measure KV-cache memory, implement streaming, or qualify
native execution. The installed generation-58 incident VM and SUNSTATE volume
were not touched.
