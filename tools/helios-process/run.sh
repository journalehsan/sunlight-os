#!/usr/bin/env bash
# Disposable TCG media only. Never invoke install, deploy or update.
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-3}
out=$PWD/target/helios-process
preflight() {
    for bin in gcc elfedit python3 cargo rustc qemu-system-x86_64 xorriso; do
        command -v "$bin"
    done
    rustc --version
    qemu-system-x86_64 --version
    git rev-parse HEAD
    df -h .
}
fixtures() {
    bash tools/helios-process/build.sh
    python3 tools/helios-process/reference.py
}
hosted() {
    cargo test --lib --target x86_64-unknown-linux-gnu -p sunlight-kernel \
        -p sunlight-compat-linux -p compat-windows -p sunlight-ipc \
        -p sunlight-elf -p sunlight-vfs-server
    cargo test --manifest-path tools/tests/fd-description/Cargo.toml \
        --target x86_64-unknown-linux-gnu -- --test-threads=1
    python3 tools/test_vfs_registration_host.py
    python3 tools/threading_t2_host.py
}
guest() {
    local cpus=$1
    shift
    local run
    run=$(mktemp -d "$out/run.XXXXXXXX")
    cp "$out"/{reference,cases}.json "$run/"
    python3 tools/native-c/guest.py --cases "$out/cases.json" --mixed-abi \
        --cpus "$cpus" --memory-mb 1024 --timeout 300 --kernel-cap-warnings --strip-debug --out "$run/guest" "$@"
    if [[ " $* " != *" --build-only "* ]]; then
        python3 tools/helios-process/receipts.py "$run/reference.json" "$run/guest/serial.log" | tee "$run/accounting.json"
    fi
}
case ${1:-dry-run} in
    preflight) preflight ;;
    dry-run|--dry-run)
        echo 'all runs preflight, Linux references, hosted tests, disposable 1 and 2 CPU guests and optimized guest.'
        echo 'Installed verification is separate. Endurance plan: 4096 and 1024 MiB for 1200s each, then 640 MiB refusal and recovery.'
        ;;
    fixtures) fixtures ;;
    hosted) hosted ;;
    build) fixtures; guest 1 --isolated-release --build-only ;;
    single) fixtures; guest 1 ;;
    multi) fixtures; guest 2 ;;
    optimized) fixtures; guest 1 --isolated-release ;;
    installed-verify)
        : "${SUNLIGHT_VM_DIR:?select the dedicated installed VM directory}"
        : "${LINUX_PROCESS_MANIFEST_SHA256:?supply the expected dedicated VM manifest SHA256}"
        : "${LINUX_PROCESS_MANIFEST:?supply its path relative to SUNLIGHT_VM_DIR}"
        root=$(realpath -e "$SUNLIGHT_VM_DIR")
        manifest=$(realpath -e "$root/$LINUX_PROCESS_MANIFEST")
        [[ $manifest == "$root/"* && -f $manifest && -f $root/dev/disk.qcow2 ]]
        [[ $(sha256sum "$manifest" | cut -d' ' -f1) == "$LINUX_PROCESS_MANIFEST_SHA256" ]]
        tools/vm/dev.sh version
        tools/vm/dev.sh verify
        ;;
    all)
        preflight
        fixtures
        hosted
        guest 1
        guest 2
        guest 1 --isolated-release
        echo 'Hosted and disposable QEMU stages passed. Installed workloads remain separate.'
        ;;
    *) echo 'Use dry-run, preflight, fixtures, hosted, build, single, multi, optimized, installed-verify or all' >&2; exit 2 ;;
esac
