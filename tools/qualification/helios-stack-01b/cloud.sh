#!/usr/bin/env bash
# Disposable, diskless native C control. Run from repository root.
set -euo pipefail
mkdir -p target
out=$(mktemp -d "$PWD/target/stack-b.XXXXXXXX")
echo "$out"
src=tools/helios-dynamic-elf/gnu
bash tools/build_native_c.sh
python3 tools/native-c/cc.py -O2 -DTHREADS "$src/stack.c" -o "$out/native"
python3 tools/native-c/cc.py -O2 "$src/stack.c" -o "$out/local"
python3 tools/native-c/cc.py -O2 "$src/lifecycle.c" -o "$out/syncnat"
python3 - "$out" <<'PY'
import json, sys
from pathlib import Path
out = Path(sys.argv[1])
rows = []
for name, arg, receipt in [
    ('local', 'L', 'stack 1536 KiB OK'),
    ('native', '1', 'stack threads OK'),
    ('native', '4', 'stack threads OK'),
    ('native', '8', 'stack threads OK'),
    ('syncnat', '8', None),
]:
    rows.append(dict(name=name + arg, elf=str(out/name), args=[arg], expected_exit=0))
    if receipt:
        rows[-1]['stdout'] = receipt + '\n'
(out/'cases.json').write_text(json.dumps(rows, indent=2))
PY
profile=(--isolated-release)
if [[ ${STACK_DEBUG:-0} == 1 ]]; then
    profile=()
fi
SUNLIGHT_HEAP_ATTRIBUTION=1 python3 tools/native-c/guest.py --cases "$out/cases.json" \
    "${profile[@]}" --ovmf-dir "${OVMF_DIR:-/usr/share/OVMF}" --out "$out/guest" --memory-mb 4096 --timeout 900
if [[ ${STACK_DEBUG:-0} == 1 ]]; then
    python3 tools/qualification/helios-stack-01b/frames.py "$out/guest/kernel.elf"
fi
python3 -B tools/qualification/helios-stack-01b/check_cloud.py "$out/guest/serial.log" | tee "$out/control.json"
