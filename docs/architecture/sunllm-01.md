# SUNLLM-01 · Independent local inference service

## Result

**PARTIAL PASS.** SunLLM is an independent Linux host service which exposes a
bounded OpenAI-compatible complete-response API and supervises/adapts the
already-installed Ollama/llama.cpp runtime. The existing Qwen3-4B Q4_K_M model
loaded and produced genuine English answers through SunLLM. Wise Owl reached
the service through its existing `WISEOWL_INFERENCE_*` provider and returned a
grounded generated answer. The long Wise Owl live matrix timed out on later
CPU generations, so full UI qualification remains partial.

## Root cause of the previous blocker

OWL-INFERENCE-01 implemented only a provider-side HTTP client. There was no
local model server, no registered Qwen model endpoint, and no independent
model lifecycle. The first direct request also exposed a Qwen3/Ollama detail:
Qwen3 can place thinking output in a separate field while ordinary
`message.content` is empty. SunLLM now appends Qwen's documented `/no_think`
control to the final user message for its complete-response path. It does not
copy or expose the hidden thinking field.

## Architecture

`sun-llmd` is a host-only Rust service using the standard library and
`serde_json`. It binds to `127.0.0.1:8080` by default, checks or starts the
configured `ollama serve` process, and forwards complete chat requests to
Ollama's local `/api/chat` endpoint. Ollama uses its llama.cpp runner. SunLLM
owns configuration, readiness, model selection, one active inference slot,
request/body limits, error translation, and an unload call (`keep_alive=0`).
It does not access Wise Owl memory, retrieval, identity, policy, or tools.

The backend remains replaceable: the consumer-facing contract is SunLLM's
HTTP API, while the initial backend is explicitly a supervised/adapted Ollama
process. Model loading is request-driven; the service does not preload a model
at login or SunlightOS boot.

## Model identity and integrity

* Registered model: `qwen3-4b-q4km-local:latest`.
* Source GGUF: `target/wiseowl-models/qwen3-4b-q4_k_m/Qwen3-4B-Q4_K_M.gguf`.
* File size: `2,497,280,256` bytes (2.50 GB decimal).
* SHA-256: `7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5`.
* Ollama registry size: `2.5 GB`; `ollama show` maps the model to the same
  SHA-256 blob.
* Runtime: Ollama `0.40.25`, `llamacpp` runner, CPU-only, context 4096.

No model or dataset was downloaded during this milestone. The existing
registered model was reused.

## API

Supported endpoints are intentionally a subset:

* `GET /healthz` — process health.
* `GET /readyz` — backend reachability and active-request count.
* `GET /v1/models` — models visible from the local backend.
* `POST /v1/chat/completions` — complete responses only; `model`, `messages`,
  `max_tokens`, and `temperature` are supported. `stream` is ignored/rejected
  as a streaming capability; no fake token stream is emitted.
* `POST /admin/load` — ensure the backend is ready.
* `POST /admin/unload` — request Ollama `keep_alive=0` for the selected model.

Example:

```sh
./tools/sunllm-host.sh build
SUNLLM_AUTOSTART_OLLAMA=0 ./target/x86_64-unknown-linux-gnu/debug/sun-llmd
curl http://127.0.0.1:8080/v1/chat/completions \
  -H 'content-type: application/json' \
  -d '{"model":"qwen3-4b-q4km-local","messages":[{"role":"user","content":"Explain virtual memory in two sentences."}],"max_tokens":64}'
```

The launcher supports `prepare`, `build`, `start`, `status`, `ready`,
`models`, `load`, `unload`, and `test`. `prepare` is optional and only creates
an Ollama model from the existing GGUF path; it was not needed because the
model was already registered.

## Qualification evidence

| Check | Result | Evidence |
|---|---|---|
| GGUF exists and hash matches sidecar | PASS | 2,497,280,256 bytes; SHA-256 above |
| Health and readiness | PASS | `/healthz` and `/readyz` returned 200 |
| Model listing | PASS | `qwen3-4b-q4km-local:latest` visible |
| Simple English generation | PASS | Qwen returned “Hello! How can I assist you today?” |
| Technical English generation | PASS | Two-sentence virtual-memory explanation returned |
| System/user formatting | PASS | System and user messages accepted in direct request |
| Sequential requests | PASS | Multiple complete responses returned |
| Bounded output | PASS | `max_tokens` clamped to configured 512 |
| Invalid model | PASS | HTTP 400 with explicit error |
| Malformed request | PASS | HTTP 400 with explicit JSON parse error |
| Backend unavailable | NOT_RUN | Endpoint behavior is implemented; destructive backend stop was avoided |
| Timeout/cancellation | PARTIAL | Socket timeouts exist; cancellation is not exposed by Ollama adapter |
| Unload/reload | PASS | `/admin/unload` removed `ollama ps` row; next request reloaded it |
| Clean SunLLM shutdown | PASS | SIGINT terminated the service; supervised child cleanup is implemented |
| Wise Owl provider integration | PARTIAL PASS | Grounded Rust-memory answer returned through existing transport; full long matrix timed out |
| Extractive fallback | PASS by existing OWL-INFERENCE-01 path | Provider remains optional and fallback code is unchanged |
| Native SunlightOS inference | NOT_RUN | Linux-only dependency is intentionally isolated |
| Genuine UI screenshot | NOT_RUN | No graphical Wise Owl session was available in this qualification run |

Measured on the Arch host: 12th Gen Intel Core i7-1260P, 16 logical CPUs,
31 GiB RAM. `sun-llmd` RSS was about 2.9 MiB idle; the Ollama supervisor was
about 39 MiB RSS. With the model active, `ollama ps` reported 3.2 GB, 100% CPU,
context 4096, runner `llamacpp`. A short English request took about 1.19 s
end-to-end; the technical request took about 3.30 s. These are single samples,
not a throughput benchmark. VRAM was not used.

## Wise Owl boundary and limitations

Wise Owl continues to own conversation identity, retrieval, grounded evidence,
memory, response mode, and extractive fallback. SunLLM receives only the
provider request and never opens Wise Owl databases. Stopping SunLLM therefore
leaves Wise Owl's local greeting, retrieval, and extractive paths available.

The current service has one inference slot, no genuine streaming, no exposed
request cancellation, and no remote bind/authentication. It should remain
localhost-only. The `/v1/models` response lists backend-visible models rather
than pretending to be a full model registry. The long live Wise Owl test needs
a larger per-turn timeout or a faster backend before it can be called a full
integration pass.

## Next steps

1. Add a measured cancellation path if the selected backend exposes one.
2. Run a bounded Wise Owl generation test with a 60-second turn budget and
   capture a real graphical screenshot.
3. Add process metrics and a small persistent status record for `sun-llmctl`.
4. Keep a future native SunBus/FastLane backend behind the same provider API;
   do not add inference dependencies to the native image now.
