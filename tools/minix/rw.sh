#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${MINIX_FIXTURES:?Set to the absolute fixture directory from tools/minix/fixtures.sh}"
MINIX_OUTPUT=$(mktemp -d "$PWD/target/minix-rw.XXXXXXXX")
export MINIX_OUTPUT
echo "$MINIX_OUTPUT"
(cd "$MINIX_FIXTURES" && sha256sum -c before)
mkfs.minix --version
fsck.minix --version
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-fs -p sunlight-ipc -p sunlight-vfs-server --lib
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-vfs-server --lib open::minix_tests -- --ignored
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-fs --test minix --test minix_rw -- --include-ignored --nocapture --test-threads=1
cargo test --offline --target x86_64-unknown-linux-gnu -p sunlight-fs --test minix_heap -- --ignored --nocapture --test-threads=1
bash tools/minix/verify.sh "$MINIX_OUTPUT/interop.img"
(cd "$MINIX_FIXTURES" && sha256sum -c before)
