#!/bin/sh
set -eu
cd "$(dirname "$0")/../sunlight-downloads"
exec cargo run --release --target x86_64-unknown-linux-gnu --bin sunlight-downloads -- "$@"
