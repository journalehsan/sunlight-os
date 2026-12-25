#!/usr/bin/env bash
# Theme SVG consumers use the same native std platform as Hayro.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
selected=0
for arg in "$@"; do
    if [[ "$arg" == -p || "$arg" == --package || "$arg" == --package=* ]]; then selected=1; fi
done
if [[ "$selected" == 0 ]]; then
    bash "$0" -p sunlight-control-panel "$@"
    set -- -p sunlight-vortex-shell -p sunlight-files -p sunlight-dialogd "$@"
fi
if [[ " $* " =~ [[:space:]](-p|--package)[[:space:]]sunlight-files[[:space:]] && ${SUNLIGHT_ICON_PROVIDER:-tabler} != legacy ]]; then
    set -- "$@" --features sunlight-files/files-icons
    if [[ ${SUNLIGHT_FILES_ICON_BENCH:-0} == 1 ]]; then
        set -- "$@" --features sunlight-files/icon-bench
    fi
fi
bash tools/build_native_std.sh build "$@" --features native-svg --release
