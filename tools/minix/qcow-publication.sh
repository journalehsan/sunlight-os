#!/usr/bin/env bash
# Reproduce pending qcow2 mapping publication independently of any installed disk.
# No disk arguments, signals, repair or guest writes. Retain both observations.
set -euo pipefail
cd "$(dirname "$0")/../.."
mkdir -p target
cd "$(mktemp -d "$PWD/target/qcow-probe.XXXXXXXX")"
pwd
qemu-img --version
for cache in writeback directsync; do
    echo "$cache"
    image=$cache.qcow2
    sample=pending-$image
    qemu-img create -q -f qcow2 "$image" 4M
    qemu-io -f qcow2 -c 'write -P 42 0 512' "$image"
    qemu-img snapshot -c base "$image"
    # Wait for the synchronous write response. The writer then waits for stdin.
    coproc WRITER { stdbuf -oL qemu-io -f qcow2 -t "$cache" "$image"; }
    pid=$WRITER_PID
    printf 'write -P 42 0 512\n' >&"${WRITER[1]}"
    read -r -t 10 reply <&"${WRITER[0]}"
    echo "$reply"
    [[ $reply == *'wrote 512/512 bytes at offset 0'* ]]
    cp "$image" "$sample"
    input=${WRITER[1]}
    printf 'flush\n' >&"$input"
    exec {input}>&-
    wait "$pid"
    rc=0
    qemu-img check "$sample" >"$cache.check" 2>&1 || rc=$?
    cat "$cache.check"
    if [[ $cache == writeback && $rc == 3 ]]; then
        grep -Eq '^1 leaked clusters ' "$cache.check"
        grep -Eq '^Leaked cluster [0-9]+ refcount=1 reference=0$' "$cache.check"
    else
        # A future QEMU may publish eagerly even in writeback mode.
        test "$rc" = 0
    fi
    qemu-img check "$image"
    qemu-img compare "$image" "$sample"
    for file in "$sample" "$image"; do
        qemu-img map --output=json "$file" | sed -n '1p'
    done
done
