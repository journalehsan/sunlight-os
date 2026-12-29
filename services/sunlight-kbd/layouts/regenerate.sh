#!/bin/sh
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cc -Wall -O2 export.c -lxkbcommon -o "$tmp/export"
for id in us gb de fr ir ara ru dvorak colemak; do
    case "$id" in
        dvorak|colemak) "$tmp/export" us "$id" ;;
        *) "$tmp/export" "$id" '' ;;
    esac > "$tmp/$id.skm"
done
cp "$tmp"/*.skm .
