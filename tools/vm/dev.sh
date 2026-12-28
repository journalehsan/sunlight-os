#!/usr/bin/env bash
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd -P)
export SUNLIGHT_VM_DIR="${SUNLIGHT_VM_DIR:-$repo/vm}"
action=${1:-}
if [[ $# -ge 2 && $2 != -* && $action =~ ^(build|deploy|update|rollback|version|verify)$ ]]; then
    [[ $# == 2 ]] || exit 2
    exec "$repo/tools/vm.sh" "$action" dev --app "$2"
fi
if [[ $action == update && $# -gt 1 && $2 != --headless ]]; then
    echo "unsupported application" >&2
    exit 2
fi
case "$action" in
    ssh) exec ssh -F "$SUNLIGHT_VM_DIR/ssh/config" sunlight-dev ;;
    reboot) action=restart ;;
    update)
        "$0" build
        "$0" stop
        "$0" deploy
        "$0" start "${@:2}"
        exec "$0" verify ;;
    apps|start|stop|info|status|build|deploy|recover|verify|version|init-home|init-applications) ;;
    *) echo "usage: $0 {status|start|ssh|stop|reboot|info|init-home|init-applications|build|deploy|recover|update|version|verify}" >&2; exit 2 ;;
esac
shift
exec "$repo/tools/vm.sh" "$action" dev "$@"
