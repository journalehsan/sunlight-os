#!/usr/bin/env bash
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd -P)
export SUNLIGHT_VM_DIR="${SUNLIGHT_VM_DIR:-$repo/vm}"
action=${1:-}
case "$action" in
    ssh) exec ssh -F "$SUNLIGHT_VM_DIR/ssh/config" sunlight-dev ;;
    reboot) action=restart ;;
    update)
        "$0" build
        "$0" stop
        "$0" deploy
        "$0" start "${@:2}"
        exec "$0" verify ;;
    start|stop|info|status|build|deploy|recover|verify|version) ;;
    *) echo "usage: $0 {status|start|ssh|stop|reboot|info|build|deploy|recover|update|version|verify}" >&2; exit 2 ;;
esac
shift
exec "$repo/tools/vm.sh" "$action" dev "$@"
