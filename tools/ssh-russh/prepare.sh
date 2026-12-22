#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
patches="$root/tools/ssh-russh/patches"
vendor="$root/target/ssh1f/vendor"
cache="${CARGO_HOME:-$HOME/.cargo}/registry/cache"
mkdir -p "$vendor"
exec 9>"$vendor/.prepare.lock"
flock -x 9
stage="$(mktemp -d "$vendor/.stage.XXXXXXXX")"
trap 'rm -rf -- "$stage"' EXIT

prepare() {
    local package="$1" checksum="$2" archive fingerprint
    fingerprint="$(sha256sum < "$patches/$package.patch")"
    fingerprint="$checksum ${fingerprint%% *}"
    if [[ -f "$vendor/$package/.sunlight-patch" ]] &&
        [[ "$(cat "$vendor/$package/.sunlight-patch")" == "$fingerprint" ]]; then
        return
    fi
    archive="$(find "$cache" -maxdepth 2 -type f -name "$package.crate" -print -quit)"
    if [[ -z "$archive" ]]; then
        printf 'Missing %s.crate; fetch the pinned SSH-1E graph first.\n' "$package" >&2
        return 1
    fi
    printf '%s  %s\n' "$checksum" "$archive" | sha256sum -c -
    tar -xzf "$archive" -C "$stage"
    patch --batch --forward -d "$stage/$package" -p1 < "$patches/$package.patch"
    printf '%s\n' "$fingerprint" > "$stage/$package/.sunlight-patch"
    rm -rf -- "$vendor/$package"
    mv "$stage/$package" "$vendor/$package"
}

prepare ring-0.17.14 a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7
prepare russh-cryptovec-0.66.2 d5f36f9894959e0e6a49b09c20acbb77edcf651d34640925c934bd21ff1b13d6
