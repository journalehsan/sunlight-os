# Wise Owl inference runtime roadmap

Inference is an optional capability under the canonical architecture in
[`COGNITIVE-ARCHITECTURE.md`](COGNITIVE-ARCHITECTURE.md). SunLLM does not own
Wise Owl memory, knowledge, identity, guidance, thinking, tools, or synthesis.

## Runtime comparison

| Runtime | Model support | CPU / GPU and quantization | Streaming / cancellation | Rust and deployment fit | Decision |
|---|---|---|---|---|---|
| **llama.cpp server** | Broad GGUF support across model families. | CPU, CUDA, Metal, Vulkan and other backends depend on the build. GGUF quantization is a practical local format. | Server APIs support incremental modes, but Wise Owl must verify event delivery before claiming it. Cancellation is endpoint-specific. | Small external process, OpenAI-compatible HTTP surface, easy to isolate from Brain. Native SunlightOS portability is unproven. | External runtime owned by SunLLM. |
| **Ollama** | Convenient local packaging for many open-weight models. | Uses a managed local runtime and model store; CPU/GPU behavior depends on the installed build. | Documents an OpenAI-compatible API, but streaming and cancellation must be checked per endpoint. | Easy Linux operator workflow, larger operational surface and less direct control over model files. | Supported as a compatible endpoint, not a Brain dependency. |
| **Candle** | Rust-native transformer implementations for selected families. | CPU and selected GPU backends; quantization and model coverage are implementation-specific. | A Rust API can expose cancellation and events, but each model integration needs qualification. | Better long-term native story, materially larger dependency and maintenance surface. | Research path after the external-provider baseline. |
| **vLLM / SGLang** | Strong server support for modern large and MoE models. | GPU-oriented, with continuous batching and high throughput. | Streaming is documented by the servers; cancellation and concurrency are operational features. | Best for Profile C, excessive for the lightweight workstation and unsuitable for native SunlightOS. | Dedicated inference server only. |
| **OpenAI-compatible remote API** | Provider-dependent. | Resource costs are remote and must be disclosed to the operator. | Streaming and cancellation are unknown until the configured API is tested. | Minimal local footprint, highest privacy and availability risk. | Optional explicit remote adapter; local remains default. |

## Selected initial integration

The first implementation uses a typed `InferenceProvider` contract and an
OpenAI-compatible HTTP adapter in `wiseowl-brain/src/inference.rs`. It accepts a
local endpoint such as llama.cpp or Ollama, but does not start a runtime, fetch
weights, or read unrelated credentials. The adapter is disabled when
`WISEOWL_INFERENCE_URL` is absent. It sends complete responses only and reports
streaming and cancellation as unsupported.

Configuration is intentionally explicit:

```text
WISEOWL_INFERENCE_URL=http://127.0.0.1:8080
WISEOWL_INFERENCE_MODEL=<operator-selected-model>
WISEOWL_INFERENCE_API_KEY=<optional local endpoint key>
WISEOWL_INFERENCE_TIMEOUT_MS=30000
WISEOWL_INFERENCE_CONTEXT_TOKENS=<documented limit>
WISEOWL_INFERENCE_MAX_OUTPUT_TOKENS=512
```

The adapter rejects `https://` until a TLS-capable, auditable client is added.
Remote use therefore requires an explicitly authorized local proxy or a trusted
network boundary. Secrets are not logged and prompts are not persisted by the
adapter.

## Resource profiles

| Profile | Policy | Initial runtime |
|---|---|---|
| A · SunlightOS client | Extractive retrieval and deterministic greetings remain complete without a model. Remote generation is optional and authorized. | No model loaded. Native build keeps the inference module out of the target. |
| B · Linux workstation | Quantized small or medium model, bounded context, one request at a time until measured concurrency exists. | SunLLM endpoint with a selected local backend. |
| C · Dedicated server | Larger dense or MoE models, multiple instances and concurrent requests only after resource measurements. | vLLM, SGLang, or llama.cpp server selected per hardware. |

## Qualification gates

1. Approve a specific model, revision, license, download size, and path.
2. Install or start the runtime outside the repository and record its version.
3. Verify model identity from the runtime, not from an environment label.
4. Run the OWL-INFERENCE-01 workload in an isolated Linux profile.
5. Record startup, load, RSS/VRAM, first-token, throughput, latency, timeout,
   restart, and extractive fallback measurements.
6. Only then enable model selection in OWL-ROUTER and any future stream events.

No model weights were downloaded during this milestone. The host has 16 logical
CPUs and 31 GiB RAM; those are measured host facts, not a promise that a model
will fit or perform acceptably.
