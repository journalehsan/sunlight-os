#!/bin/bash
set -eu
cd "$(dirname "$0")"
out=../../target/helios-process
mkdir -p "$out"
for name in child launcher worker batch failure; do
    gcc -Os -nostdlib -static -fno-stack-protector "$name.c" -o "$out/$name"
    elfedit --output-osabi GNU "$out/$name"
done
gcc -O2 -Wall -pthread threads.c -o "$out/threads"
gcc -nostdlib -static -x assembler thread.S -o "$out/thread"
elfedit --output-osabi GNU "$out/thread"
