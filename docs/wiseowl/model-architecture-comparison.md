# Wise Owl model architecture comparison

This is a source-backed design study for OWL-INFERENCE-01. It records public
technical information only. A model having open weights does not by itself make
the training data, training code, serving stack, or all implementation details
open source.

## Comparison

| Family / model | Architecture and attention | Weights, license, and runtime facts | English / Persian and reasoning | Wise Owl assessment |
|---|---|---|---|---|
| **DeepSeek-V3** | Public technical report documents a 671B MoE model with 37B activated parameters and Multi-head Latent Attention (MLA), plus auxiliary-loss-free load balancing and multi-token prediction. | The report and public repository are available, but the full model is server-scale. Runtime support is generally through distributed serving stacks; local GGUF claims must be verified per revision. | Strong reasoning and multilingual behavior are reported by the project; no Persian qualification is inferred from benchmark claims. | Profile C research candidate only. KV-cache and total-weight cost rule it out for the first workstation path. |
| **DeepSeek-R1 / distilled checkpoints** | R1 is a reasoning-oriented post-training family. The paper describes reinforcement-learning-driven reasoning and public distilled checkpoints derived from open models. The exact transformer architecture depends on the base checkpoint. | Public weights and code are available for listed checkpoints, but every checkpoint license and redistribution condition must be checked independently. | Reasoning-oriented inference is distinct from ordinary instruction inference. Raw reasoning traces must not be presented in Wise Owl UI. Persian behavior is unqualified here. | Useful for future OWL-REASONING-01 experiments, not the default provider. |
| **GLM / Zhipu AI** | Public GLM releases vary. The exact architecture, expert count, context, and license must be read from the selected checkpoint card; family names are not sufficient evidence. | Some GLM checkpoints are open-weighted, but “GLM” does not imply one license or one runtime. No Wise Owl model is selected from this family in this milestone. | Public cards describe instruction and tool-use behavior for selected releases. Persian support and tokenizer details remain checkpoint-specific. | Keep as a registry extension point. Do not infer undisclosed internals or family-wide capabilities. |
| **Kimi / Moonshot AI** | Kimi releases vary substantially. The public Kimi K2 materials describe a large MoE model, but exact local deployment requirements and license must be tied to the selected revision. | Open-weight availability, license, and runtime support must be confirmed from the official checkpoint card before use. No Kimi weights are present locally. | Long-context and agentic claims are not a substitute for a local Persian or CPU benchmark. | Profile C candidate only; not appropriate for initial host qualification. |
| **Mistral Small 3.1 24B** | Dense 24B instruction model with a 128K context window. The model card identifies a Tekken tokenizer with 131K vocabulary and native function calling / JSON output. | Apache 2.0. The card states that quantized deployment fits a 32GB MacBook or a single RTX 4090, and lists vLLM and local deployment options. | The card explicitly lists Farsi among supported languages and describes reasoning and function calling. Persian quality still needs a Wise Owl workload. | Strong multilingual workstation candidate for a separately managed provider. |
| **Big Pickle** | No reliable public technical report or model card establishing architecture, weights, tokenizer, or training method was found in the sources used for this milestone. | No reproducible open-weight or redistribution basis is recorded here. | Do not infer identity, model family, or capability from product behavior. | Excluded from selection until authoritative public documentation exists. |

## Architectural implications

* **Model and weights:** remain external configuration. Brain stores an identity,
  revision, quantization label, license note, and resource estimate; it does not
  embed weights.
* **Tokenizer and prompt format:** belong to the provider adapter. The current
  HTTP adapter sends a standard chat-completions request and deliberately marks
  tokenizer-specific accounting as unknown.
* **KV cache:** is owned by the runtime process. Wise Owl only reserves an input
  and output budget and never assumes that a model's KV layout is portable.
* **Reasoning:** a model's thinking mode, token budget, and hidden intermediate
  channel are provider capabilities. Wise Owl may later orchestrate safe plans,
  but it must not fabricate reasoning traces or expose private traces.
* **Tool calls:** remain unknown unless the configured endpoint documents and
  actually returns a structured tool call. Model text never authorizes a
  privileged operation.

## Sources

* DeepSeek-V3 Technical Report: <https://arxiv.org/abs/2412.19437>
* DeepSeek-R1 paper: <https://arxiv.org/abs/2501.12948>
* Mistral Small 3.1 model card: <https://huggingface.co/mistralai/Mistral-Small-3.1-24B-Instruct-2503>
* llama.cpp repository and MIT license: <https://github.com/ggml-org/llama.cpp>
* Zhipu GLM official organization: <https://huggingface.co/zai-org>
* Moonshot official organization: <https://huggingface.co/moonshotai>

The two organization links above are discovery links only. A selected GLM or
Kimi checkpoint must cite its own official card and license before deployment.
