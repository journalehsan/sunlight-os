#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
export LC_ALL=C
src=$(cd "$(dirname "$0")" && pwd)
out=$PWD/target/gnu01
bundle=$out/GnuStart.sunapp
p=$bundle/Program
mkdir -p "$p"
cp "$src/Manifest.toml" "$bundle/"
cd "$src"
gcc -O2 measure.c -o "$out/measure"
cc=(gcc -march=x86-64 -O2 -Wl,-z,noexecstack)
"${cc[@]}" -static -no-pie main.c -o "$p/static"
"${cc[@]}" -fPIC -shared answer.c -o "$p/libanswer.so"
cc+=(-fPIE -pie -Wl,-rpath,'$ORIGIN')
"${cc[@]}" -nostdlib entry.S -o "$p/entry"
"${cc[@]}" main.c -o "$p/hello"
"${cc[@]}" main.c -Wl,-z,max-page-size=0x200000,-z,noseparate-code -o "$p/aligned"
for f in args tls bss; do
    "${cc[@]}" -D"${f^^}" main.c -o "$p/$f"
done
"${cc[@]}" -DSHARED main.c -L"$p" -lanswer -o "$p/shared"
for size in 4400000 4431872 91629552; do
    "${cc[@]}" -DLARGE=$size main.c -o "$out/data$size"
done
cd "$p"
cp -L /lib64/ld-linux-x86-64.so.2 /usr/lib/libc.so.6 .
sha256sum -c "$src/runtime.sha256"
