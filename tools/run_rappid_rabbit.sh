#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

target="${RABBIT_LINUX_TARGET:-x86_64-unknown-linux-gnu}"
profile="${RABBIT_LINUX_PROFILE:-debug}"
build=false
trace=false

usage() {
    cat <<'EOF'
Usage: tools/run_rappid_rabbit.sh [options] [Rabbit arguments]

Build and run Rappid Rabbit on the current Linux Wayland session.

Options:
  --release       Build and run the release binary
  --debug         Build and run the debug binary (default)
  --build         Rebuild before launching
  --no-build      Reuse the existing binary
  --trace         Enable Wayland protocol and Rabbit document tracing
  -h, --help      Show this help

Examples:
  tools/run_rappid_rabbit.sh
  tools/run_rappid_rabbit.sh --release https://example.com
  tools/run_rappid_rabbit.sh --trace http://127.0.0.1:8765/
EOF
}

rabbit_args=()
while (($#)); do
    case "$1" in
        --release)
            profile=release
            ;;
        --debug)
            profile=debug
            ;;
        --build)
            build=true
            ;;
        --no-build)
            build=false
            ;;
        --trace)
            trace=true
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        --)
            shift
            rabbit_args+=("$@")
            break
            ;;
        *)
            rabbit_args+=("$1")
            ;;
    esac
    shift
done

if [[ -z "${WAYLAND_DISPLAY:-}" || -z "${XDG_RUNTIME_DIR:-}" ]]; then
    echo "Rappid Rabbit needs a running Wayland session (WAYLAND_DISPLAY and XDG_RUNTIME_DIR)." >&2
    exit 2
fi

cargo_args=(--target "$target")
binary="target/$target/$profile/rappid-rabbit"
if [[ "$profile" == release ]]; then
    cargo_args+=(--release)
fi

if [[ "$build" == true || ! -x "$binary" ]]; then
    echo "[rabbit] building $profile host binary for $target"
    cargo build --locked -p rappid-rabbit --bin rappid-rabbit "${cargo_args[@]}"
fi

if [[ ! -x "$binary" ]]; then
    echo "Rappid Rabbit binary not found: $binary" >&2
    exit 1
fi

if [[ "$trace" == true ]]; then
    export WAYLAND_DEBUG=1
    if ! printf '%s\n' "${rabbit_args[@]}" | grep -Fxq -- '--trace-document'; then
        rabbit_args=(--trace-document "${rabbit_args[@]}")
    fi
fi

echo "[rabbit] launching $binary"
exec env -u DISPLAY "$binary" "${rabbit_args[@]}"
