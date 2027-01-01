#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Run after stack.sh, using the same pinned runtime and native archive.
set -euo pipefail
src=tools/helios-dynamic-elf/gnu
out=target/stack01a
mkdir -p "$out"
gcc -march=x86-64 -O2 -Wl,-z,noexecstack -fPIE -pie -Wl,-rpath,'$ORIGIN' \
    -pthread "$src/lifecycle.c" -o "$out/syncgnu"
python3 tools/native-c/cc.py -O2 "$src/lifecycle.c" -o "$out/syncnat"
sha256sum "$out"/sync{gnu,nat}
