#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
out=target/gnu01/evidence/tests.txt
rustc -Vv >"$out"
run_suite() {
    echo "$*" >>"$out"
    "$@" >target/gnu01/tests.log 2>&1 || { tail -60 target/gnu01/tests.log; exit 1; }
    grep -E '^ *((Running |test result:|test .* \.\.\. (ok|ignored)))' target/gnu01/tests.log >>"$out"
}
test_host=(cargo test --offline --target x86_64-unknown-linux-gnu --lib)
run_suite "${test_host[@]}" -p sunlight-elf -p sunlight-compat-linux -p sunlight-mm
run_suite "${test_host[@]}" -p sunlight-libc sun_exec
run_suite "${test_host[@]}" -p sunlight-utils sunpkg
run_suite "${test_host[@]}" -p sunlight-vfs-server --features vfs-c2e-candidate
run_suite "${test_host[@]}" --manifest-path tools/tests/fd-description/Cargo.toml
run_suite python3 tools/test_vfs_registration_host.py
python3 tools/helios-dynamic-elf/test_resolve_bundle.py -v >>"$out" 2>&1
