#!/usr/bin/env bash
# Continue a separate Stage B only after the recorded Stage A passes.
set -euo pipefail
tool_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
image=${1:?Arch image required}
bin=$(realpath -e "${2:?release binaries required}")
evidence=$(realpath -e "${3:?evidence directory required}")
prior="$evidence/arch-endurance-a/endurance.json"
[[ ! -e $evidence/arch-endurance-b ]]
deadline=$((SECONDS + 45 * 60))
while (( SECONDS < deadline )); do
    if [[ -s $prior ]]; then
        state=$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["status"])' "$prior")
        case $state in
            PASS)
                exec "$tool_dir/arch-run.sh" "$image" "$bin" "$evidence" python \
                    tools/wiseowl-qualification-01/qualify.py --bin /build --out /evidence/arch-endurance-b \
                    --stage B --previous /evidence/arch-endurance-a/endurance.json
                ;;
            FAIL|BLOCKED|NOT_RUN)
                echo "Stage A ended as $state. Stage B is not eligible." >&2
                exit 1
                ;;
        esac
    fi
    sleep 10
done
echo 'The Stage A completion deadline elapsed before a passing result was recorded.' >&2
exit 1
