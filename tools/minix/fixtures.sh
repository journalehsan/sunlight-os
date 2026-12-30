#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
d=$(mktemp -d "$PWD/target/minix.XXXXXXXX")
echo "$d"
cc -static -O2 tools/minix/populate.c -o "$d/init"
cd "$d"
mkdir dev mnt
zstd -dc /lib/modules/6.18.70-1-MANJARO/kernel/fs/minix/minix.ko.zst > minix.ko
printf '%s\n' init minix.ko dev mnt | cpio -o -H newc > initrd
truncate -s 8M empty.img
mkfs.minix --version
mkfs.minix -3 -i 1024 empty.img
# Normalize mkfs root timestamps before copying.
printf '\000\361\123\145%.0s' 1 2 3 | dd of=empty.img bs=1 seek=4108 conv=notrunc status=none
cp empty.img reference.img
timeout 90 qemu-system-x86_64 -machine accel=tcg -cpu max -m 256 -display none -nic none -no-reboot \
 -kernel /boot/vmlinuz-6.18-x86_64 -initrd initrd -append 'console=ttyS0 quiet panic=1' \
 -drive file=reference.img,format=raw,if=virtio -serial file:linux.log
grep MINIX_FIXTURE_OK linux.log
tr -d '\r' < linux.log | grep '^entry ' > entries
sha256sum *.img > before
fsck.minix -f reference.img
sha256sum -c before
