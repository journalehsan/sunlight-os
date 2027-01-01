#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
export LC_ALL=C
src=$(cd "$(dirname "$0")" && pwd)
cd target/gnu01
mkdir -p evidence
e=$PWD/evidence
{
    uname -srmo
    cat /etc/os-release
    cat /etc/manjaro-release || true
    pacman -Q gcc glibc binutils
    pacman -Qi glibc | grep Licenses
    gcc --version
    ld --version
    /lib64/ld-linux-x86-64.so.2 --version
    sha256sum /lib64/ld-linux-x86-64.so.2 /usr/lib/libc.so.6
    df -h .
    qemu-system-x86_64 --version
} > "$e/host.txt"
(cd GnuStart.sunapp/Program && sha256sum -c "$src/runtime.sha256")
sha256sum GnuGraph.sunapp/{Manifest.toml,Program/*} GnuLarge.sunapp/{Manifest.toml,Program/*} GnuStart.sunapp/{Manifest.toml,Program/*} data[0-9]* > "$e/fixtures.sha256"
: > "$e/linux.txt"
: > "$e/headers.txt"
for f in GnuLarge.sunapp/Program/* GnuStart.sunapp/Program/* data[0-9]*; do
    { stat -c '%n %s' "$f"; readelf -WhldV "$f"; } >> "$e/headers.txt"
    case "$f" in *.so*) continue;; esac
    args=()
    if [[ $f == */args ]]; then args=(alpha); fi
    env -i PROBE=beta ./measure "./$f" "${args[@]}" >output 2>> "$e/linux.txt"
    cat output >> "$e/linux.txt"
    printf 'GNU startup OK\n' | cmp output -
done
(cd GnuGraph.sunapp/Program
 for f in *; do { stat -c "%n %s" "$f"; readelf -WhldV "$f"; } >> "$e/headers.txt"; done
 for i in 1 2 3; do
    env -i ../../measure ./graph >../../output 2>> "$e/linux.txt"
    cat ../../output >> "$e/linux.txt"
    printf "%s\nGNU graph OK\nGNU reload OK\n" "$PWD" | cmp ../../output -
 done)
sha256sum -c "$e/fixtures.sha256"
