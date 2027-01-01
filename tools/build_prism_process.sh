#!/usr/bin/env bash
# Local, non-distributable computation fixtures.
set -euo pipefail
cd "$(dirname "$0")/.."
RUSTFLAGS="-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone" \
    cargo build --release -p compat-windows --features process-fixtures --bin windows-loader
cargo run --target x86_64-unknown-linux-gnu -p compat-windows --features process-fixtures --example process_fixtures
sha256sum target/prism-process-01/{Compute41,Compute43,Managed51,Managed53}.sunapp/{Manifest.toml,Program/*}
