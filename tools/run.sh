#!/usr/bin/env bash
# Public runner. Managed VMware actions and legacy options share runs.sh.

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
exec "$SCRIPT_DIR/runs.sh" "$@"
