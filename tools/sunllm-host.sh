#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
model_path=${SUNLLM_MODEL_PATH:-$PWD/target/wiseowl-models/qwen3-4b-q4_k_m/Qwen3-4B-Q4_K_M.gguf}
model_name=${SUNLLM_MODEL:-qwen3-4b-q4km-local}
modelfile=${SUNLLM_MODELFILE:-${TMPDIR:-/tmp}/sunllm-Modelfile}
export SUNLLM_MODEL="$model_name"
case "${1:-start}" in
  prepare)
    [[ -f "$model_path" ]] || { echo "model not found: $model_path" >&2; exit 1; }
    cat >"$modelfile" <<EOF
FROM $model_path
PARAMETER num_ctx 4096
PARAMETER temperature 0.2
EOF
    ollama create "$model_name" -f "$modelfile"
    ;;
  build) cargo build --target x86_64-unknown-linux-gnu -p sun-llm ;;
  start) exec target/x86_64-unknown-linux-gnu/debug/sun-llmd ;;
  status|ready|models|load|unload) exec target/x86_64-unknown-linux-gnu/debug/sun-llmctl "$1" ;;
  test) curl --fail --silent http://127.0.0.1:8080/v1/chat/completions -H 'content-type: application/json' --data '{"model":"'"$model_name"'","messages":[{"role":"system","content":"Answer briefly."},{"role":"user","content":"Explain what a kernel is in one sentence."}],"max_tokens":64}' ;;
  *) echo "usage: $0 [prepare|build|start|status|ready|models|load|unload|test]" >&2; exit 2 ;;
esac
