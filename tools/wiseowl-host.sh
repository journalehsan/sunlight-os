#!/usr/bin/env bash
# Private Linux development stack. Keep the Wayland runtime of the caller.
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-gnu
target_dir=${CARGO_TARGET_DIR:-$PWD/target}
[[ $target_dir = /* ]] || target_dir="$PWD/$target_dir"
bin="$target_dir/$target/debug"
mode=${1:-run}
cargo_profile=()
isolated=0
if [[ $mode == synthesis-* || $mode == refinement-check || $mode == guidance-check || $mode == thinking-check || $mode == thinking-evidence-check || $mode == context-bench* ]]; then
    isolated=1
    cargo_profile=(--release --offline)
    bin="$target_dir/$target/release"
fi
build() {
    cargo build "${cargo_profile[@]}" --target "$target" -p wiseowl-memory -p wiseowl-memorydb -p wiseowl-index -p wiseowl-brain -p wiseowl-console
}
case "$mode" in
    build)
        build
        exit ;;
    desktop)
        mkdir -p target/wiseowl-host-01
        cat >target/wiseowl-host-01/org.sunlightos.WiseOwl.desktop <<ENTRY
[Desktop Entry]
Type=Application
Name=Wise Owl (development)
Exec="$PWD/tools/wiseowl-host.sh" run
Icon=$PWD/docs/icons/SunlightOS/apps/scalable/wise-owl.svg
Categories=Utility;
Terminal=false
ENTRY
        exit ;;
    run|check|synthesis-check|synthesis-ui|refinement-check|guidance-check|thinking-check|thinking-evidence-check|context-bench|context-bench-ui) ;;
    *) echo "usage: $0 [build|run|check|synthesis-check|synthesis-ui|refinement-check|guidance-check|thinking-check|thinking-evidence-check|context-bench|context-bench-ui|desktop]" >&2; exit 2 ;;
esac
if [[ $mode == run || $mode == synthesis-ui || $mode == context-bench-ui ]]; then
    : "${XDG_RUNTIME_DIR:?XDG_RUNTIME_DIR is required; run from your Wayland session}"
    : "${WAYLAND_DISPLAY:?WAYLAND_DISPLAY is required; run from your Wayland session}"
fi
if [[ -n ${WISEOWL_HOST_PREBUILT_BIN:-} ]]; then
    bin=${WISEOWL_HOST_PREBUILT_BIN:?}
else
    build
fi
umask 077
profile=$PWD/target/wiseowl-host-01
if (( isolated )); then
    mkdir -p "$target_dir"
    if [[ $mode == context-bench* ]]; then
        profile=${WISEOWL_BENCH_PROFILE:?private benchmark profile required}
        [[ $profile == /* && -O $profile && $(stat -c %a "$profile") == 700 && -f $profile/.owl-context-02 ]] ||
            { echo "Invalid context benchmark profile" >&2; exit 2; }
        for setting in ${!WISEOWL_INFERENCE_@}; do unset "$setting"; done
        export WISEOWL_INDEPENDENT_SYNTHESIS=1 WISEOWL_LOCAL_ONLY=1 WISEOWL_GUIDANCE_TRACE=1
        export WISEOWL_PROCEDURE_DIR="$profile/procedures"
        unset WISEOWL_SYNTHESIS_TRACE
    else
        profile=$(mktemp -d "$target_dir/wiseowl-synthesis.XXXXXXXX")
    fi
    if [[ ( $mode == synthesis-ui || $mode == context-bench-ui ) && $WAYLAND_DISPLAY != /* ]]; then
        export WAYLAND_DISPLAY="$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
    fi
    export XDG_RUNTIME_DIR=$(mktemp -d /tmp/owl.XXXXXXXX)
    unset WISEOWL_INFERENCE_API_KEY
    if [[ $mode != guidance-check || ${WISEOWL_GUIDANCE_REAL_PROVIDER:-0} != 1 ]]; then
        unset WISEOWL_INFERENCE_URL
    fi
    if [[ $mode == synthesis-ui || $mode == thinking-check || $mode == thinking-evidence-check || $mode == context-bench* ]]; then
        export WISEOWL_INDEPENDENT_SYNTHESIS=1
    elif [[ ${WISEOWL_SYNTHESIS_STUB:-0} == 1 ]]; then
        export WISEOWL_INFERENCE_URL=http://127.0.0.1:19087/v1/chat/completions
        if [[ $mode == guidance-check ]]; then
            unset WISEOWL_INFERENCE_CONTEXT_TOKENS WISEOWL_INFERENCE_MAX_OUTPUT_TOKENS WISEOWL_INFERENCE_MODE
            export WISEOWL_INFERENCE_MODEL=guidance-fixture WISEOWL_INFERENCE_TIMEOUT_MS=250
        fi
    fi
    echo "Synthesis qualification profile $profile"
fi
mkdir -p "$profile"
exec 9>"$profile/lock"
flock -n 9 || { echo "Development profile already running" >&2; exit 1; }
runtime=$(mktemp -d "${XDG_RUNTIME_DIR:?Wayland runtime required}/owl-dev.XXXXXXXX")
export XDG_STATE_HOME="$profile/state" XDG_CONFIG_HOME="$profile/config" XDG_CACHE_HOME="$profile/cache"
if [[ $mode == context-bench* ]]; then
    export XDG_DATA_HOME="$profile/data"
fi
export WISEOWL_MEMORYDB_SOCKET="$runtime/memorydb.sock" WISEOWL_INDEX_SOCKET="$runtime/index.sock"
export WISEOWL_MEMORY_SOCKET="$runtime/memory.sock" WISEOWL_BRAIN_SOCKET="$runtime/brain.sock"
export WISEOWL_QUALIFIED_ROOT="${WISEOWL_QUALIFICATION_CORPUS:-$PWD/docs/wiseowl/informations}" WISEOWL_TOKIO_WORKERS=2
if [[ $mode == thinking-evidence-check ]]; then
    cp -R "$WISEOWL_QUALIFIED_ROOT" "$profile/corpus"
    export WISEOWL_QUALIFIED_ROOT="$profile/corpus"
fi
unset WISEOWL_MEMORY_SPILL WISEOWL_MEMORYDB_DIR WISEOWL_INDEX_DIR WISEOWL_ADMIN_UID
children=()
stop_services() {
    local i
    local -a running=("${children[@]}")
    for ((i=${#running[@]}-1;i>=0;i--)); do
        if [[ $mode == guidance-check && ${WISEOWL_GUIDANCE_LIFECYCLE:-0} == 1 ]]; then
            kill -CONT "${running[i]}" 2>/dev/null || true
        fi
        kill -TERM "${running[i]}" 2>/dev/null || true
        wait "${running[i]}" || true
    done
    children=()
}
cleanup() {
    stop_services
    rmdir "$runtime/wiseowl" "$runtime" 2>/dev/null || true
    if (( isolated )); then rmdir "$XDG_RUNTIME_DIR" 2>/dev/null || true; fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM
exec_service() {
    if [[ $mode == context-bench* && -n ${WISEOWL_BENCH_CGROUP:-} ]]; then
        printf '%s\n' "$BASHPID" >"$WISEOWL_BENCH_CGROUP/cgroup.procs"
    fi
    exec "$@"
}
start_service() {
    local service=$1 socket=$2 ctl=$3 cmd=$4 expected=$5 start=$EPOCHREALTIME
    local -a options=()
    # Existing diagnostics and full chunk reads need service-level capabilities.
    if [[ $service == memoryd || $service == memorydb ]]; then
        options=(WISEOWL_ADMIN_UID="$UID")
    fi
    exec_service env XDG_RUNTIME_DIR="$runtime" "${options[@]}" "$bin/wiseowl-$service" 9>&- &
    local pid=$!
    children+=("$pid")
    if [[ $mode == context-bench* ]]; then
        printf '%s\t%s\t%s\n' "$service" "$pid" "$socket" >>"$WISEOWL_BENCH_EVENTS"
    fi
    for ((i=0;i<300;i++)); do
        if ! kill -0 "$pid" 2>/dev/null; then
            echo "$service exited before becoming ready" >&2
            return 1
        fi
        if [[ -S $socket ]] && timeout 3 "$bin/wiseowl-$ctl" "$cmd" | grep -F "$expected"; then
            awk -v t="$start" -v end="$EPOCHREALTIME" -v name="$service" 'BEGIN {printf "%s ready in %.2f ms\n",name,(end-t)*1000}'
            return
        fi
        sleep 0.05
    done
    echo "$service did not become ready" >&2
    return 1
}
start_stack() {
    start_service memorydb "$WISEOWL_MEMORYDB_SOCKET" memorydbctl health ready=true
    start_service memoryd "$WISEOWL_MEMORY_SOCKET" memoryctl status 'status: ok'
    start_service indexd "$WISEOWL_INDEX_SOCKET" indexctl health 'ready=true state=ready memorydb=Ready'
    start_service braind "$WISEOWL_BRAIN_SOCKET" brainctl health 'message: Health'
}
if [[ $mode == thinking-check || $mode == thinking-evidence-check ]]; then
    start_service memorydb "$WISEOWL_MEMORYDB_SOCKET" memorydbctl health ready=true
    start_service memoryd "$WISEOWL_MEMORY_SOCKET" memoryctl status 'status: ok'
    start_service indexd "$WISEOWL_INDEX_SOCKET" indexctl health 'ready=true state=ready memorydb=Ready'
    test_case=live_linux
    if [[ $mode == thinking-evidence-check ]]; then
        test_case=live_grounded_thinking
    fi
    WISEOWL_THINKING_INDEX_PID="${children[2]}" WISEOWL_THINKING_DB_PID="${children[0]}" \
        WISEOWL_THINKING_MEMORY_PID="${children[1]}" WISEOWL_THINKING_BIN="$bin" \
        cargo test "${cargo_profile[@]}" --target "$target" \
        -p wiseowl-brain --test owl_thinking "$test_case" -- --ignored --nocapture
    exit
fi
start_stack
if [[ $mode == context-bench* ]]; then
    if [[ $mode == context-bench-ui ]]; then
        exec_service "$bin/wiseowl" 9>&- &
        children+=("$!")
        printf 'console\t%s\t-\n' "${children[-1]}" >>"$WISEOWL_BENCH_EVENTS"
    fi
    printf 'ready\n' >>"$WISEOWL_BENCH_EVENTS"
    if [[ $mode == context-bench-ui ]]; then
        wait "${children[-1]}"
        unset 'children[-1]'
    else
        # A closed controller pipe also stops the private services.
        read -r _ || true
    fi
elif [[ $mode == synthesis-check || $mode == refinement-check || $mode == guidance-check ]]; then
    snapshot() {
        local phase=$1 i pid
        echo "resource sample $phase"
        for i in "${!children[@]}"; do
            pid=${children[i]}
            awk -v pid="$pid" '/^Pss:|^Private_Clean:|^Private_Dirty:|^Private_Hugetlb:/ {print pid, $0}' "/proc/$pid/smaps_rollup"
            awk '{print $1, $2, "user_ticks=" $14, "system_ticks=" $15}' "/proc/$pid/stat"
            awk '/^VmHWM:/ {print $0}' "/proc/$pid/status"
        done
    }
    snapshot before
    if [[ $mode == refinement-check ]]; then
        sleep 10
        snapshot idle
        cargo test "${cargo_profile[@]}" --target "$target" -p wiseowl-index --test knowledge_evaluation live_ -- --ignored --nocapture
        cargo test "${cargo_profile[@]}" --target "$target" -p wiseowl-console live_refinement_conversation -- --ignored --nocapture
    fi
    if [[ $mode == guidance-check ]]; then
        sleep 10
        snapshot idle
        if [[ ${WISEOWL_GUIDANCE_REAL_PROVIDER:-0} == 1 ]]; then
            cargo test "${cargo_profile[@]}" --target "$target" -p wiseowl-console live_guidance_real_provider -- --ignored --nocapture
        elif [[ ${WISEOWL_GUIDANCE_PROVIDER_ONLY:-0} == 1 ]]; then
            cargo test "${cargo_profile[@]}" --target "$target" -p wiseowl-console live_guidance_provider -- --ignored --nocapture
        else
            cargo test "${cargo_profile[@]}" --target "$target" -p wiseowl-console live_guidance_held_out -- --ignored --nocapture
        fi
    else
        cargo test "${cargo_profile[@]}" --target "$target" -p wiseowl-console live_synthesis_workload -- --ignored --nocapture
    fi
    snapshot after
    sleep 10
    snapshot settled
    if [[ $mode == guidance-check && ${WISEOWL_GUIDANCE_LIFECYCLE:-0} == 1 ]]; then
        WISEOWL_GUIDANCE_INDEX_PID="${children[2]}" cargo test "${cargo_profile[@]}" --target "$target" -p wiseowl-console live_guidance_lifecycle -- --ignored --nocapture
    fi
    if [[ ${WISEOWL_SYNTHESIS_REOPEN:-0} == 1 ]]; then
        stop_services
        start_stack
        WISEOWL_SYNTHESIS_REPEATS=1 cargo test "${cargo_profile[@]}" --target "$target" -p wiseowl-console live_synthesis_workload -- --ignored --nocapture
    fi
    if [[ ${WISEOWL_SYNTHESIS_FAULT:-0} == 1 ]]; then
        kill -TERM "${children[2]}"
        wait "${children[2]}"
        unset 'children[2]'
        cargo test "${cargo_profile[@]}" --target "$target" -p wiseowl-console live_synthesis_missing_index -- --ignored --nocapture
    fi
elif [[ $mode == check ]]; then
    cargo test --target "$target" -p wiseowl-index --test knowledge_evaluation live_linux_index -- --ignored --nocapture
    cargo test --target "$target" -p wiseowl-console live_linux_chat -- --ignored --nocapture
else
    "$bin/wiseowl" 9>&- &
    children+=("$!")
    wait "$!"
    unset 'children[-1]'
fi
