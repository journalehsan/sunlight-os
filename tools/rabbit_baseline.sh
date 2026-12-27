#!/usr/bin/env bash
set -euo pipefail

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_root"

target="${RABBIT_BASELINE_TARGET:-x86_64-unknown-linux-gnu}"
profile="${RABBIT_BASELINE_PROFILE:-release}"
case "$profile" in
  release) cargo_args=(--release) ;;
  debug) cargo_args=() ;;
  *) echo "unsupported RABBIT_BASELINE_PROFILE=$profile" >&2; exit 2 ;;
esac

echo "[baseline] host=$(rustc -vV | sed -n 's/^host: //p') target=$target profile=$profile"
echo "[baseline] revision=$(git rev-parse HEAD)"
echo "[baseline] declared distro=${RABBIT_BASELINE_DISTRO:-Manjaro (Arch-based)}"
echo "[baseline] observed os-release=$(sed -n 's/^PRETTY_NAME=//p' /etc/os-release | head -1)"

cargo test --locked --target "$target" -p golden-fish --lib
cargo test --locked --target "$target" -p rappid-rabbit --lib
cargo build --locked --target "$target" "${cargo_args[@]}" -p rappid-rabbit --bin rappid-rabbit

binary="target/$target/$profile/rappid-rabbit"
test -x "$binary"
sha256sum "$binary"
echo "[baseline] binary=$binary"
echo "[baseline] wayland=${WAYLAND_DISPLAY:-unset} runtime=${XDG_RUNTIME_DIR:-unset}"
echo "[baseline] fixtures=rappid-rabbit/fixtures/rr-gf-baseline"
