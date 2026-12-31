#!/usr/bin/env bash
set -euo pipefail
image=$(realpath "$1")
mode=${2:-}
case "$mode" in
    ''|allocation|desktop|posix|native3|native3a|native3b|contract|gui3a|writecopy|writecopy03b) ;;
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
format=raw
cache=${3:-}
case "$mode:$cache" in
    *:) ;;
    writecopy03b:directsync|writecopy03b:writeback) format=qcow2 ;;
    *) echo "cache comparison requires writecopy03b and directsync or writeback" >&2; exit 2 ;;
esac
if [[ $mode == writecopy || $mode == writecopy03b ]]; then
    disk="$d/linux-copy.img"
    if [[ $format == qcow2 ]]; then
        disk="$d/linux-copy.qcow2"
        qemu-img convert -f raw -O qcow2 "$image" "$disk"
        qemu-img check -f qcow2 "$disk"
        stat -f -c 'host filesystem %T' "$disk"
        qemu-system-x86_64 --version
    else
        cp --reflink=auto "$image" "$disk"
    fi
    readonly=off
    echo "Disposable Linux writer: $disk"
fi
guest=(qemu-system-x86_64 -machine accel=tcg -cpu max -m 256 -display none -nic none -no-reboot
 -kernel /boot/vmlinuz-6.18-x86_64 -initrd initrd -append "console=ttyS0 quiet panic=1 -- $mode"
 -drive "file=$disk,format=$format,if=virtio,readonly=$readonly${cache:+,cache=$cache}" -serial file:linux.log)
printf '%q ' "${guest[@]}"
echo
timeout 90 "${guest[@]}"
cat linux.log
grep -q MINIX_INTEROP_OK linux.log
if [[ $format == qcow2 ]]; then
    grep -q 'Power down' linux.log
    qemu-img check -f qcow2 "$disk"
    qemu-img convert -f qcow2 -O raw "$disk" "$d/readback.img"
    disk="$d/readback.img"
    sha256sum "$disk"
fi
fsck.minix -f "$disk"
sha256sum -c before
