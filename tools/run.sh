#!/usr/bin/env bash
# Public runner. Managed VMware actions and legacy options share runs.sh.

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ ${1:-} == --linux-process-01 ]]; then
    shift
    exec bash "$SCRIPT_DIR/helios-process/run.sh" "$@"
fi
exec "$SCRIPT_DIR/runs.sh" "$@"
