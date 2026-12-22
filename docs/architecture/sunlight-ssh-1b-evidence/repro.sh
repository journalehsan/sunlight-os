set -eu
mount --make-rprivate /
output="$PWD/target/ssh-1a/guest/runner"
mount -t tmpfs -o size=64m tmpfs "$output"
linkdir="$output/release/build/libm-4195f3b9b939f4ce"
mkdir -p "$linkdir"
mount -t tmpfs -o size="$1" tmpfs "$linkdir"
df -B1 "$linkdir"
export SUNLIGHT_NATIVE_C_CASES="$PWD/target/ssh-1a/guest/cases.rs"
export CARGO_ENCODED_RUSTFLAGS=$'-C\x1flink-arg=-T'"$PWD/services/user-space.ld"$'\x1f-C\x1frelocation-model=static'
ulimit -c 0
set -x
cargo build --manifest-path tools/native-c/Cargo.toml --bin native-c-runner --features guest-runner --release --target x86_64-unknown-none --target-dir "$output" || status=$?
df -B1 "$linkdir"
sha256sum "$linkdir"/*.o "$output/x86_64-unknown-none/release/native-c-runner" || true
exit "${status:-0}"
