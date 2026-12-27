#!/usr/bin/env bash
# Launch a dedicated nested compositor. The only capture target is that workspace.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
bin=$(realpath -e "${1:?release executable directory required}")
out=${2:?new absolute evidence directory required}
parent=${3:-${WAYLAND_DISPLAY:?Wayland display required}}
[[ $parent = /* ]] || parent="${XDG_RUNTIME_DIR:?Wayland runtime required}/$parent"
[[ -S $parent && $out = /* && ! -e $out ]]
export XDG_RUNTIME_DIR=$(mktemp -d /tmp/owlc02.XXXXXXXX)
export XDG_CONFIG_HOME=$(mktemp -d /tmp/owlc02-config.XXXXXXXX)
export XDG_CACHE_HOME="$XDG_CONFIG_HOME/cache" XDG_STATE_HOME="$XDG_CONFIG_HOME/state"
export WAYLAND_DISPLAY="$parent"
unset DISPLAY HYPRLAND_INSTANCE_SIGNATURE DBUS_SESSION_BUS_ADDRESS
export HYPRLAND_NO_SD_VARS=1 HYPRLAND_NO_SD_TARGET=1 HYPRLAND_NO_SD_NOTIFY=1
mkdir -p "$XDG_CACHE_HOME" "$XDG_STATE_HOME"
runtime=$XDG_RUNTIME_DIR
config=$XDG_CONFIG_HOME
launcher_pid=
cleanup() {
    if [[ -n $launcher_pid ]]; then
        kill -TERM "$launcher_pid" 2>/dev/null || true
        wait "$launcher_pid" || true
    fi
    rm -rf -- "$runtime" "$config"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
Hyprland --config "$root/tools/wiseowl-qualification-01/hyprland.lua" > "$out.compositor.log" 2>&1 &
launcher_pid=$!
private_display=
for ((attempt=0; attempt<100; attempt++)); do
    kill -0 "$launcher_pid" 2>/dev/null || { tail -30 "$out.compositor.log"; exit 1; }
    for path in "$runtime"/wayland-*; do
        if [[ -S $path ]]; then private_display=${path##*/}; break; fi
    done
    [[ -n $private_display ]] && break
    sleep 0.1
done
[[ -n $private_display ]] || { tail -30 "$out.compositor.log"; exit 1; }
export WAYLAND_DISPLAY="$private_display"
export PYTHONDONTWRITEBYTECODE=1
if [[ ${4:-history} == controls ]]; then
    python3 "$root/tools/wiseowl-qualification-01/visual-check.py" --bin "$bin" --out "$out"
    exit
fi
python3 "$root/tools/wiseowl-context-02/bench.py" --bin "$bin" --out "$out" \
    --only-gui --hyprland-gui --interval-ms 25
