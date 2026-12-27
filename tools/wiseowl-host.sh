#!/usr/bin/env bash
# Private Linux development stack. Keep the Wayland runtime of the caller.
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-gnu
bin="${CARGO_TARGET_DIR:-$PWD/target}/$target/debug"
mode=${1:-run}
case "$mode" in
    build)
        cargo build --target "$target" -p wiseowl-memory -p wiseowl-memorydb -p wiseowl-index -p wiseowl-brain
        cargo build --target "$target" -p wiseowl-console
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
    run|check) ;;
    *) echo "usage: $0 [build|run|check|desktop]" >&2; exit 2 ;;
esac
umask 077
profile=$PWD/target/wiseowl-host-01
mkdir -p "$profile"
exec 9>"$profile/lock"
flock -n 9 || { echo "Development profile already running" >&2; exit 1; }
runtime=$(mktemp -d "${XDG_RUNTIME_DIR:?Wayland runtime required}/owl-dev.XXXXXXXX")
export XDG_STATE_HOME="$profile/state" XDG_CONFIG_HOME="$profile/config" XDG_CACHE_HOME="$profile/cache"
export WISEOWL_MEMORYDB_SOCKET="$runtime/memorydb.sock" WISEOWL_INDEX_SOCKET="$runtime/index.sock"
export WISEOWL_MEMORY_SOCKET="$runtime/memory.sock" WISEOWL_BRAIN_SOCKET="$runtime/brain.sock"
export WISEOWL_QUALIFIED_ROOT="$PWD/docs/wiseowl/informations" WISEOWL_TOKIO_WORKERS=2
unset WISEOWL_MEMORY_SPILL WISEOWL_MEMORYDB_DIR WISEOWL_INDEX_DIR WISEOWL_ADMIN_UID
children=()
cleanup() {
    for ((i=${#children[@]}-1;i>=0;i--)); do
        kill -TERM "${children[i]}" 2>/dev/null || true
        wait "${children[i]}" || true
    done
    rmdir "$runtime/wiseowl" "$runtime"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
start_service() {
    local service=$1 socket=$2 ctl=$3 cmd=$4 expected=$5 start=$EPOCHREALTIME
    local -a options=()
    # Existing diagnostics and full chunk reads need service-level capabilities.
    if [[ $service == memoryd || $service == memorydb ]]; then
        options=(WISEOWL_ADMIN_UID="$UID")
    fi
    env XDG_RUNTIME_DIR="$runtime" "${options[@]}" "$bin/wiseowl-$service" 9>&- &
    local pid=$!
    children+=("$pid")
    for ((i=0;i<300;i++)); do
        kill -0 "$pid" || return 1
        if [[ -S $socket ]] && timeout 3 "$bin/wiseowl-$ctl" "$cmd" | grep -F "$expected"; then
            awk -v t="$start" -v end="$EPOCHREALTIME" -v name="$service" 'BEGIN {printf "%s ready in %.2f ms\n",name,(end-t)*1000}'
            return
        fi
        sleep 0.05
    done
    echo "$service did not become ready" >&2
    return 1
}
start_service memorydb "$WISEOWL_MEMORYDB_SOCKET" memorydbctl health ready=true
start_service memoryd "$WISEOWL_MEMORY_SOCKET" memoryctl status 'status: ok'
start_service indexd "$WISEOWL_INDEX_SOCKET" indexctl health 'ready=true state=ready memorydb=Ready'
start_service braind "$WISEOWL_BRAIN_SOCKET" brainctl health 'message: Health'
if [[ $mode == check ]]; then
    cargo test --target "$target" -p wiseowl-index --test knowledge_evaluation live_linux_index -- --ignored --nocapture
    cargo test --target "$target" -p wiseowl-console live_linux_chat -- --ignored --nocapture
else
    "$bin/wiseowl" 9>&- &
    children+=("$!")
    wait "$!"
    unset 'children[-1]'
fi
