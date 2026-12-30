#!/usr/bin/env bash
# Reproduce pending qcow2 mapping publication independently of any installed disk.
# No disk arguments, repair or guest writes. Retain the observations.
set -euo pipefail
if [[ $# -gt 1 || ( $# -eq 1 && $1 != --abort-probe && $1 != --inflight-probe ) ]]; then
    echo "usage: $0 [--abort-probe | --inflight-probe]" >&2
    exit 2
fi
cd "$(dirname "$0")/../.."
mkdir -p target
cd "$(mktemp -d "$PWD/target/qcow-probe.XXXXXXXX")"
pwd
qemu-img --version
findmnt -no FSTYPE -T .
if [[ ${1:-} == --inflight-probe ]]; then
    # Kill the disposable writer after the explicit flush has entered
    # the block-layer coroutine. Check the stack before using the result.
    for cache in writeback directsync; do
        image=$cache-inflight.qcow2
        qemu-img create -q -f qcow2 "$image" 4M
        qemu-io -f qcow2 -c 'write -P 42 0 512' "$image"
        qemu-img snapshot -c base "$image"
        status=0
        timeout 30 gdb -nx -batch -iex 'set debuginfod enabled off' \
            -ex 'set confirm off' -ex 'set disable-randomization off' \
            -ex 'tbreak blk_flush' -ex run -ex 'bt 4' \
            -ex 'tbreak bdrv_co_flush' -ex continue -ex 'bt 8' -ex kill \
            --args qemu-io -f qcow2 -t "$cache" -c 'write -P 43 0 512' -c flush "$image" \
            >"$cache.stack" 2>&1 || status=$?
        cat "$cache.stack"
        test "$status" = 0
        grep -Eq '^#0 .*in blk_flush ' "$cache.stack"
        grep -Eq '^#0 .*in bdrv_co_flush ' "$cache.stack"
        status=0
        qemu-img check "$image" || status=$?
        echo "$cache inflight check_status=$status"
        for pattern in 42 43; do
            status=0
            qemu-io -r -f qcow2 -c "read -P $pattern 0 512" "$image" || status=$?
            echo "read_pattern=$pattern status=$status"
        done
    done
    exit 0
fi
if [[ ${1:-} == --abort-probe ]]; then
    # qemu-io abort simulates a host process exit without image close. Place
    # it between acknowledged commands to distinguish completed boundaries.
    ulimit -c 0
    for cache in writeback directsync; do
        for boundary in before-explicit-flush after-explicit-flush; do
            image=$cache-$boundary.qcow2
            qemu-img create -q -f qcow2 "$image" 4M
            qemu-io -f qcow2 -c 'write -P 42 0 512' "$image"
            qemu-img snapshot -c base "$image"
            commands=(-c 'write -P 43 0 512')
            if [[ $boundary == after-explicit-flush ]]; then
                commands+=(-c flush)
            fi
            status=0
            stdbuf -oL qemu-io -f qcow2 -t "$cache" "${commands[@]}" -c abort "$image" || status=$?
            echo "$cache $boundary writer_status=$status"
            test "$status" = 134
            status=0
            qemu-img check "$image" || status=$?
            echo "check_status=$status"
            qemu-img map --output=json "$image"
            for pattern in 42 43; do
                status=0
                qemu-io -r -f qcow2 -c "read -P $pattern 0 512" "$image" || status=$?
                echo "read_pattern=$pattern status=$status"
            done
        done
    done
    exit 0
fi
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
