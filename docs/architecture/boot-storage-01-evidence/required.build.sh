export SUNLIGHT_VFS_MOUNT_ID_TEST=1
set -eu
export SUNLIGHT_MINIX_RW=1 SUNLIGHT_VFS_LIFECYCLE_TEST=1 SUNLIGHT_STORAGE_TRACE=1
export SUNLIGHT_DEV_HOME="$(cat sunlight-fs/etc/fstab)

PARTUUID=87F4AE80-8AA5-4F51-894F-8EA307C48902 /mnt/minix-test minix3 rw,noauto,user-data=0
PARTUUID=6B2415AF-29BE-4CC1-82F1-1429296FB033 /mnt/fat fat32 rw
PARTUUID=33322DA4-9377-4AEF-A40A-660C2230977D /mnt/b fat32 rw,nofail
"
git rev-parse HEAD
git status --porcelain --untracked-files=all
git diff --stat 5099e71cc
rustc -Vv
cargo -V
strip --version
sha256sum Cargo.lock rust-toolchain.toml .cargo/config.toml tools/alpha-release.sh
env |grep -E '^(SUNLIGHT_|CARGO_NET_OFFLINE|RUSTFLAGS|DOCSERV_BACKEND|RUSTUP_TOOLCHAIN)'
printf '%s\n' "$SUNLIGHT_DEV_HOME"
cargo tree --locked --offline -p sunlight-kernel --target x86_64-unknown-none --features boot_resources,demand_main_stack,alpha_display,alpha_top,alpha_font,alpha_icons,alpha_prompt,native_document_viewer --prefix none |sort -u
python3 tools/minix/stage.py --clean-build
