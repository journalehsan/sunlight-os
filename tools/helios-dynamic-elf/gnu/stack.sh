#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
src=tools/helios-dynamic-elf/gnu
out=target/stack01
bundle=$out/Stack.sunapp
p=$bundle/Program
mkdir -p "$p"
sed -e 's/gnustart/stack/' -e 's/GNU Startup/Stack/' -e 's|Program/hello|Program/stack|' "$src/Manifest.toml" > "$bundle/Manifest.toml"
cp -L /lib64/ld-linux-x86-64.so.2 /usr/lib/libc.so.6 "$p"
(cd "$p" && sha256sum -c "$OLDPWD/$src/runtime.sha256")
cc=(gcc -march=x86-64 -O2 -Wl,-z,noexecstack -fPIE -pie -Wl,-rpath,'$ORIGIN')
"${cc[@]}" "$src/stack.c" -o "$p/stack"
"${cc[@]}" -DTHREADS -pthread "$src/stack.c" -o "$p/threads"
bash tools/build_native_c.sh
python3 tools/native-c/cc.py -O2 -DTHREADS "$src/stack.c" -o "$p/native"
python3 tools/native-c/cc.py -O2 "$src/stack.c" -o "$p/local"
python3 tools/native-c/cc.py -O2 "$src/overlap.c" -o "$p/overlap"
gcc -O2 "$src/measure.c" -o "$out/measure"
(cd "$out" && sha256sum Stack.sunapp/{Manifest.toml,Program/*} >stack.sha256)
cd "$p"
../../measure ./stack
../../measure ./stack L
../../measure ./threads 4
