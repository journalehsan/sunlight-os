#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
src=$(cd "$(dirname "$0")" && pwd)
cargo build --offline -p sunlight-elf --target x86_64-unknown-linux-gnu
t=target/x86_64-unknown-linux-gnu/debug
rustc -C panic=abort --edition 2021 "$src/plan.rs" --extern sunlight_elf="$t/libsunlight_elf.rlib" -o target/gnu01/plan
cd target/gnu01
./plan GnuGraph.sunapp/Program/graph GnuLarge.sunapp/Program/{five,medium,large,worker,bigshared} GnuStart.sunapp/Program/{static,entry,hello,aligned,args,bss,shared,tls,ld-linux-x86-64.so.2} data[0-9]* >evidence/plans.txt
