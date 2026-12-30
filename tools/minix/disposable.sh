#!/usr/bin/env bash
# Create only new regular files. Never accept a device or existing output.
set -euo pipefail
cd "$(dirname "$0")/../.."
d=$(mktemp -d "$PWD/target/minix02.XXXXXXXX")
echo "$d"
cd "$d"
truncate -s 8M volume.img
mkfs.minix -3 -i 1024 volume.img
printf 'MINIX-02-DISPOSABLE-ONLY!' | dd of=volume.img conv=notrunc status=none
fsck.minix -f volume.img
# An empty Linux data extent keeps the first VirtIO slot out of boot FAT.
truncate -s 12M guard.raw
printf 'label: dos\nstart=2048,size=16384,type=83\n' | sfdisk guard.raw
truncate -s 12M test.raw
printf 'label: gpt\nstart=2048,size=16384,type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7\n' | sfdisk test.raw
dd if=volume.img of=test.raw bs=1M seek=1 conv=notrunc status=none
sha256sum guard.raw test.raw volume.img >before
cat before
