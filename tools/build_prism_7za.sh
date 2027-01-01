#!/usr/bin/env bash
# Build a local diagnostic bundle. Publication requires independent qualification.
set -euo pipefail
cd "$(dirname "$0")/.."
work=target/prism-core-02
mkdir -p "$work"
stage=$(mktemp -d "$work/stage.XXXXXXXX")
bundle="$stage/SevenZip.sunapp"
mkdir -p "$bundle"/{Program,Resources}
archive="$work/extra.7z"
if [[ ! -f $archive ]]; then
    curl -fsSL https://github.com/ip7z/7zip/releases/download/26.07/7z2607-extra.7z -o "$stage/extra.7z"
    archive="$stage/extra.7z"
fi
echo "085ccc68e773f0ab98de0cd67460f1cc942c43302182e1c03f2b909de7886f4b  $archive" | sha256sum -c -
7z e "$archive" x64/7za.exe -o"$bundle/Program"
7z e "$archive" License.txt readme.txt -o"$bundle/Resources"
echo "b23235958aa072e60e5d380c0f5bd695541dd9f22b822f7b4d33d4b290ba19cd  $bundle/Program/7za.exe" | sha256sum -c -
cargo run --quiet --target x86_64-unknown-linux-gnu -p compat-windows --example inspect -- "$bundle/Program/7za.exe" > "$stage/imports.json"
cmp "$stage/imports.json" docs/prism/PRISM-CORE-02A-imports.json
RUSTFLAGS="-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone" \
    cargo build --release -p compat-windows --bin windows-loader
install -m 755 target/x86_64-unknown-none/release/windows-loader "$bundle/Program/"
cp fixtures/windows/SevenZip.sunapp/Manifest.toml "$bundle/"
chmod 644 "$bundle/Program/7za.exe"
echo "$bundle"
