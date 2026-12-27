#!/usr/bin/env bash
# Run prebuilt release artifacts in a private, disconnected Arch userspace.
set -euo pipefail
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
if (( $# < 4 )); then
    echo "Usage: $0 IMAGE BIN_DIR EXISTING_EVIDENCE_DIR COMMAND [ARGUMENTS...]" >&2
    exit 2
fi
image=$1
bin=$(realpath -e "$2")
evidence=$(realpath -e "$3")
shift 3
[[ -d $bin && -d $evidence && -O $evidence && $(stat -c %a "$evidence") == 700 ]]
options=()
if [[ ${OWL_QUAL_WAYLAND:-0} == 1 ]]; then
    parent=${WAYLAND_DISPLAY:?Wayland display required}
    [[ $parent = /* ]] || parent="${XDG_RUNTIME_DIR:?Wayland runtime required}/$parent"
    [[ -S $parent ]]
    options+=(--mount "type=bind,src=$parent,dst=/parent-wayland,readonly")
    if [[ -c /dev/dri/renderD128 ]]; then
        options+=(--device /dev/dri/renderD128)
    fi
fi
if [[ ${OWL_QUAL_SOURCE_PATH:-0} == 1 && $root != /repo ]]; then
    # Some prebuilt Rust tests read fixture paths compiled on the build host.
    options+=(--mount "type=bind,src=$root,dst=$root,readonly")
fi
if [[ -n ${OWL_QUAL_CIDFILE:-} ]]; then
    [[ $OWL_QUAL_CIDFILE == "$evidence/"* && ! -e $OWL_QUAL_CIDFILE ]]
    options+=(--cidfile "$OWL_QUAL_CIDFILE")
fi
exec docker run "${options[@]}" --rm --pull never --network none --read-only --cap-drop ALL \
    --security-opt no-new-privileges --pids-limit 128 --memory 768m \
    --tmpfs /tmp:rw,nosuid,nodev,size=192m,mode=1777 \
    --user "$(id -u):$(id -g)" --env HOME=/tmp --env PYTHONDONTWRITEBYTECODE=1 --env OWL_QUAL_ISOLATED_CONTAINER=1 \
    --mount "type=bind,src=$root,dst=/repo,readonly" \
    --mount "type=bind,src=$bin,dst=/build,readonly" \
    --mount "type=bind,src=$evidence,dst=/evidence" --workdir /repo \
    --init "$image" "$@"
