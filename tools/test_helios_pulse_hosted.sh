#!/usr/bin/env bash
# Qualify the protocol using the upstream binaries and paced hosted PCM sink.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${HELIOS_PULSE_OUT:-"$PWD/target/helios-pulse-01"}
clients=${HELIOS_PULSE_CLIENTS:-"$out/upstream-build/src/utils"}
cycles=${HELIOS_PULSE_CYCLES:-50}
[[ $cycles =~ ^[1-9][0-9]*$ ]]

cargo test --locked --offline --target x86_64-unknown-linux-gnu -p sunlight-pulse --features hosted
cargo build --locked --offline --release --target x86_64-unknown-linux-gnu -p sunlight-pulse --features hosted
binary=$PWD/target/x86_64-unknown-linux-gnu/release/sunlight-pulse-host
runtime=$(mktemp -d /tmp/helios-pulse-host.XXXXXXXX)
trap 'if [[ -n ${gateway:-} ]]; then kill "$gateway" 2>/dev/null || true; wait "$gateway" 2>/dev/null || true; fi; rm -f "$runtime"/{native,cookie,bad-cookie}; rmdir "$runtime"' EXIT
(
    umask 077
    head -c 256 /dev/urandom > "$runtime/cookie"
    head -c 256 /dev/zero > "$runtime/bad-cookie"
)
export PULSE_SERVER="unix:$runtime/native" PULSE_COOKIE="$runtime/cookie"
ffmpeg -nostdin -loglevel error -f lavfi -i 'sine=frequency=997:sample_rate=48000:duration=2' \
    -ac 2 -c:a pcm_s16le -bitexact -y "$out/fixture.wav"
sha256sum "$out/fixture.wav"
pcm_digest=$(ffmpeg -nostdin -loglevel error -i "$out/fixture.wav" -f s16le - | sha256sum | cut -d' ' -f1)
"$binary" "$runtime" > "$out/host-matrix-gateway.log" 2>&1 &
gateway=$!
for ((attempt=0; attempt<100; attempt++)); do
    kill -0 "$gateway"
    [[ -S $runtime/native ]] && break
    sleep 0.02
done
[[ -S $runtime/native ]]

sample() {
    printf '\n%s\n' "$1"
    date +%s.%N
    awk '{print "user_ticks=" $14, "system_ticks=" $15, "threads=" $20}' "/proc/$gateway/stat"
    awk '/^(Private_(Clean|Dirty)|Shared_(Clean|Dirty)|Rss):/' "/proc/$gateway/smaps_rollup"
    printf 'fd_count='
    ls "/proc/$gateway/fd" | wc -l
}

run_status() {
    local expected=$1 status=0
    shift
    printf '\n%s\n' "$*"
    timeout 10 "$@" || status=$?
    printf 'exit=%s\n' "$status"
    [[ $status == "$expected" ]]
}

"$clients/pactl" --version
"$clients/paplay" --version
run_status 0 "$clients/pactl" info
run_status 0 "$clients/pactl" list short sinks
run_status 0 "$clients/pactl" list short sources
run_status 0 "$clients/pactl" list short sink-inputs
run_status 1 env PULSE_COOKIE="$runtime/bad-cookie" "$clients/pactl" info
run_status 1 "$clients/pactl" exit
run_status 1 "$clients/paplay" --raw --rate=44100 "$out/fixture.wav"

getconf CLK_TCK
sample idle-before
sleep 2
sample idle-after
"$clients/paplay" "$out/fixture.wav" &
playback=$!
sleep 0.3
sample active
run_status 0 "$clients/pactl" list short sink-inputs
run_status 1 "$clients/paplay" "$out/fixture.wav"
kill -KILL "$playback"
status=0
wait "$playback" || status=$?
printf 'abrupt_client_exit=%s\n' "$status"
[[ $status == 137 ]]

sample stress-before
for ((cycle=1; cycle<=cycles; cycle++)); do
    printf 'cycle=%s\n' "$cycle"
    run_status 0 "$clients/paplay" "$out/fixture.wav"
done
sample stress-after
matches=$(rg -c "received_frames=96000 consumed_frames=96000 residue_bytes=0 .*consumed_sha256=$pcm_digest" "$out/host-matrix-gateway.log")
[[ $matches == "$cycles" ]]
run_status 0 "$clients/pactl" list short sink-inputs
sha256sum "$binary"
printf 'verified_cycles=%s pcm_sha256=%s\n' "$matches" "$pcm_digest"
