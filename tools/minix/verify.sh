#!/usr/bin/env bash
set -euo pipefail
image=$(realpath "$1")
mode=${2:-}
case "$mode" in
    ''|allocation|desktop|posix|native3|native3a|native3b|gui3a|writecopy|writecopy03b) ;;
    *) echo "unknown MINIX verification mode" >&2; exit 2 ;;
esac
[[ -f $image && $image != *,* ]]
cd "$(dirname "$0")/../.."
d=$(mktemp -d "$PWD/target/minix-linux.XXXXXXXX")
cc -static -O2 tools/minix/verify.c -o "$d/init"
cd "$d"
mkdir dev mnt
zstd -dc /lib/modules/6.18.70-1-MANJARO/kernel/fs/minix/minix.ko.zst > minix.ko
printf '%s\n' init minix.ko dev mnt | cpio -o -H newc > initrd
sha256sum "$image" >before
disk=$image
readonly=on
if [[ $mode == writecopy || $mode == writecopy03b ]]; then
    disk="$d/linux-copy.img"
    cp --reflink=auto "$image" "$disk"
    readonly=off
    echo "Disposable Linux writer: $disk"
fi
timeout 90 qemu-system-x86_64 -machine accel=tcg -cpu max -m 256 -display none -nic none -no-reboot \
 -kernel /boot/vmlinuz-6.18-x86_64 -initrd initrd -append "console=ttyS0 quiet panic=1 -- $mode" \
 -drive file="$disk",format=raw,if=virtio,readonly=$readonly -serial file:linux.log
cat linux.log
grep -q MINIX_INTEROP_OK linux.log
fsck.minix -f "$disk"
sha256sum -c before
