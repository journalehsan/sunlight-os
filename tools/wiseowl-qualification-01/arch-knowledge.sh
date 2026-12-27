#!/usr/bin/env bash
# Qualify a distinct Unix principal against the private Arch fixture stack.
set -euo pipefail
tool_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
image=${1:?Arch image required}
bin=$(realpath -e "${2:?release binary directory required}")
evidence=$(realpath -e "${3:?evidence directory required}")
destination=${4:-arch-knowledge}
test_dir=${5:-test-bins}
[[ $destination =~ ^[a-zA-Z0-9._-]+$ && $test_dir =~ ^[a-zA-Z0-9._-]+$ ]]
[[ $destination != . && $destination != .. && ! -e $evidence/$destination ]]
export OWL_QUAL_CIDFILE="$evidence/$destination.cid"
"$tool_dir/arch-run.sh" "$image" "$bin" "$evidence" python \
    tools/wiseowl-qualification-01/knowledge.py --bin /build --out "/evidence/$destination" \
    --test-dir "/evidence/$test_dir" --access-probe &
runner=$!
trap 'if [[ -s $OWL_QUAL_CIDFILE ]]; then docker stop -t 10 "$(cat "$OWL_QUAL_CIDFILE")" >/dev/null 2>&1 || true; fi' INT TERM
manifest="$evidence/$destination/socket-paths.json"
for ((attempt=0; attempt<250; attempt++)); do
    [[ -s $manifest ]] && break
    kill -0 "$runner" 2>/dev/null || { wait "$runner"; exit 1; }
    sleep 0.1
done
paths=$(cat "$manifest")
peer=65534
if (( UID == peer )); then peer=65533; fi
docker exec --user "$peer:$peer" "$(cat "$OWL_QUAL_CIDFILE")" python -c '
import errno, json, os, socket, sys
fixture = json.loads(sys.argv[1])
assert fixture["owner_uid"] != os.getuid()
observations = {}
for name, path in fixture["sockets"].items():
    try:
        with socket.socket(socket.AF_UNIX) as stream:
            stream.settimeout(1)
            stream.connect(path)
        observations[name] = {"connected": True}
    except OSError as error:
        observations[name] = {"connected": False, "errno": error.errno,
                              "permission_denied": error.errno in (errno.EACCES, errno.EPERM)}
print(json.dumps({"uid": os.getuid(), "owner_uid": fixture["owner_uid"], "sockets": observations}))
' "$paths" > "$evidence/$destination/unauthorized-peer.tmp"
mv "$evidence/$destination/unauthorized-peer.tmp" "$evidence/$destination/unauthorized-peer.json"
wait "$runner"
