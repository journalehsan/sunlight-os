#!/usr/bin/env bash
# Build with the pinned native std overlay. Does not modify the rustup sysroot.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
python3 tools/native-std/prepare.py
extra_flags=""
if [[ "${SUNLIGHT_NATIVE_GETRANDOM_BACKEND:-}" == "custom" ]]; then
    extra_flags=' --cfg getrandom_backend="custom"'
fi
env -u CARGO_ENCODED_RUSTFLAGS \
    RUSTC="$root/target/native-std/rustc" \
    RUSTFLAGS="-C link-arg=-T$root/services/user-space.ld --check-cfg=cfg(target_os,values(\"sunlightos\"))$extra_flags" \
    cargo "$@" --target "$root/tools/targets/x86_64-sunlightos.json" \
    -Z build-std=std,panic_abort -Z build-std-features= -Z json-target-spec
