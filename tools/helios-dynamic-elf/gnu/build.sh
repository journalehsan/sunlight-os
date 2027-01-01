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

cd "$src"
large=$out/GnuLarge.sunapp
mkdir -p "$large/Program"
sed -e 's/gnustart/gnularge/' -e 's/GNU Startup/GNU Large/' -e 's|Program/hello|Program/five|' Manifest.toml > "$large/Manifest.toml"
cp "$p"/{libc.so.6,ld-linux-x86-64.so.2} "$large/Program/"
p=$large/Program
for spec in five:5 medium:16 large:32; do
    "${cc[@]}" -DLARGE=$(( ${spec#*:} << 20 )) main.c -o "$p/${spec%:*}"
done
ln -f "$out/data91629552" "$p/worker"
gcc -march=x86-64 -O2 -Wl,-z,noexecstack -fPIC -shared biganswer.c -o "$p/libbiganswer.so"
"${cc[@]}" -DSHARED main.c -L"$p" -lbiganswer -o "$p/bigshared"
(cd "$p" && sha256sum -c "$src/runtime.sha256")

graph=$out/GnuGraph.sunapp
mkdir -p "$graph/Program"
sed -e 's/gnustart/gnugraph/' -e 's/GNU Startup/GNU Graph/' -e 's|Program/hello|Program/graph|' Manifest.toml > "$graph/Manifest.toml"
cp "$p"/{libc.so.6,ld-linux-x86-64.so.2,libbiganswer.so} "$graph/Program/"
p=$graph/Program
cp "$bundle/Program/libanswer.so" "$p/"
gcc -march=x86-64 -O2 -Wl,-z,noexecstack -fPIC -shared bridge.c -L"$p" -lanswer -Wl,-rpath,'$ORIGIN' -o "$p/libbridge.so"
"${cc[@]}" graph.c -L"$p" -lbridge -ldl -o "$p/graph"
(cd "$p" && sha256sum -c "$src/runtime.sha256")
