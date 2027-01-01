#!/usr/bin/env bash
# Build deterministic test data and a reference manifest outside the tree.
set -euo pipefail
export LC_ALL=C
mkdir "$1"
cd "$1"
mkdir -p input/nested/deep
printf 'SunlightOS\n' >input/small.txt
: >input/empty
printf 'Persian\n' >input/nested/سلام.txt
printf 'Unicode\n' >input/nested/deep/資料.txt
printf '\000\377\200\001' >input/binary
head -c 4194304 /dev/zero >input/zeros
# A fixed non-secret stream for incompressible test data.
openssl enc -aes-256-ctr -nosalt -K "$(printf '%064d' 0)" -iv "$(printf '%032d' 0)" \
    -in input/zeros -out input/noise
find input -type f -print0 | sort -z | xargs -0 sha256sum > files.sha256
