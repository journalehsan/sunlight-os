#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
case ${SUNLIGHT_PROFILE:-alpha} in
    alpha) enabled=1 ;;
    compatibility) enabled=0 ;;
    *) echo "Expected alpha or compatibility" >&2; exit 2 ;;
esac
out=${1:-target/sunlightos}
mkdir -p "$(dirname "$out")"
features=()
resource_features=boot-resources
kernel_flags=(-C strip=none)
select_feature() {
    case ${!1:-$enabled} in
        1) features+=(--features "$2") ;;
        0) ;;
        *) echo "$1 must be 0 or 1" >&2; exit 2 ;;
    esac
}
select_feature SUNLIGHT_MODULE boot_resources
select_feature SUNLIGHT_DEMAND_STACK demand_main_stack
select_feature SUNLIGHT_ADAPTIVE_DISPLAY alpha_display
select_feature SUNLIGHT_MODERN_TOP alpha_top
select_feature SUNLIGHT_FIRA alpha_font
select_feature SUNLIGHT_ICONS alpha_icons
select_feature SUNLIGHT_SUNRISE alpha_prompt
# Development-only SSH desktop mode (tools/runs.sh --ssh). Never set for
# production images; it enables the kernel SSH admission path and trusts the
# dedicated SUNSTATE development volume as /state.
if [[ "${SUNLIGHT_SSH_DEV:-0}" == 1 ]]; then
    features+=(--features ssh_dev)
    export SUNLIGHT_TRUST_LEGACY_STATE=1
fi
if [[ ${SUNLIGHT_CLICK_FORM:-0} == 1 ]]; then
    [[ ${SUNLIGHT_SSH_DEV:-0} == 1 ]] || { echo "click-form requires a development guest" >&2; exit 2; }
    bash tools/build_native_std.sh build --locked --release -p solar-basic --features gui-demo --example click-form
    features+=(--features solar_basic_demo)
    resource_features+=,solar-basic-demo
fi
case ${SUNLIGHT_TIMEZONE_RECOVERY:-0} in
    1)
        features+=(--features timezone_recovery)
        case ${SUNLIGHT_TIMEZONE_RESTART:-on-failure} in
            no|on-failure|always) ;;
            *) echo "Expected no, on-failure, or always for SUNLIGHT_TIMEZONE_RESTART" >&2; exit 2 ;;
        esac
        ;;
    0) ;;
    *) echo "SUNLIGHT_TIMEZONE_RECOVERY must be 0 or 1" >&2; exit 2 ;;
esac
case ${SUNLIGHT_RECOVERY_CENSUS:-0} in
    1)
        features+=(--features cpu_accounting_diag)
        kernel_flags+=(-Zprint-type-sizes)
        ;;
    0) ;;
    *) echo "SUNLIGHT_RECOVERY_CENSUS must be 0 or 1" >&2; exit 2 ;;
esac
case ${SUNLIGHT_RECOVERY_DEPENDENCY_FIXTURES:-0} in
    1)
        [[ ${SUNLIGHT_TIMEZONE_RECOVERY:-0} == 1 ]] || exit 2
        features+=(--features recovery_dependency_fixtures)
        ;;
    0) ;;
    *) echo "SUNLIGHT_RECOVERY_DEPENDENCY_FIXTURES must be 0 or 1" >&2; exit 2 ;;
esac
case ${SUNLIGHT_RUNAS_QUALIFICATION:-0} in
    1) features+=(--features native_runas) ;;
    0) ;;
    *) echo "SUNLIGHT_RUNAS_QUALIFICATION must be 0 or 1" >&2; exit 2 ;;
esac
case ${SUNLIGHT_VFS_CONSENT_QUALIFICATION:-0} in
    1) features+=(--features native_vfs_consent) ;;
    0) ;;
    *) echo "SUNLIGHT_VFS_CONSENT_QUALIFICATION must be 0 or 1" >&2; exit 2 ;;
esac
case ${SUNLIGHT_UAC_GUI_QUALIFICATION:-0} in
    1) features+=(--features native_uac_gui) ;;
    0) ;;
    *) echo "SUNLIGHT_UAC_GUI_QUALIFICATION must be 0 or 1" >&2; exit 2 ;;
esac
unset SUNLIGHT_BOOT_RESOURCE_MODULE SUNLIGHT_TERMINAL_FONT_PILOT
# The kernel embeds this ELF directly. Always select the production binary,
# including after a conversation fixture build, in both release profiles.
RUSTFLAGS="-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone" \
    cargo build --release -p wiseowl-console --bin wiseowl
RUSTFLAGS="-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C target-cpu=x86-64-v2 -C no-redzone" \
    cargo build --release -p wiseowl-index -p wiseowl-memorydb --no-default-features \
        --features wiseowl-index/sunlightos,wiseowl-memorydb/sunlightos,sunlight-libc/adaptive-heap,sunlight-libc/dynamic-heap-8m \
        --bin wiseowl-indexd --bin wiseowl-indexctl --bin wiseowl-memorydb --bin wiseowl-memorydbctl
if [[ ${SUNLIGHT_UAC_GUI_LIFECYCLE_TEST:-0} == 1 ]]; then
    [[ ${SUNLIGHT_UAC_GUI_QUALIFICATION:-0} == 1 ]] || exit 2
    features+=(--features uac_gui_lifecycle_test)
fi
if [[ ${SUNLIGHT_MODULE:-$enabled} == 1 ]]; then
    export SUNLIGHT_BOOT_RESOURCE_MODULE="$out.resources"
    cargo run --release -p sunlight-fs --example pack_boot_resources --features "$resource_features" \
        --target x86_64-unknown-linux-gnu -- "$SUNLIGHT_BOOT_RESOURCE_MODULE"
fi

document_features=()
if [[ "${SUNLIGHT_DOCUMENT_VIEWER:-1}" != 0 ]]; then
    bash tools/build_docserv.sh
    case "${DOCSERV_BACKEND:-hayro}" in
        hayro) document_features+=(--features native_document_viewer) ;;
        mupdf-legacy) document_features+=(--features document_viewer) ;;
        *) echo "unknown DOCSERV_BACKEND: ${DOCSERV_BACKEND}" >&2; exit 1 ;;
    esac
fi

printf 'Release features: %s\n' "${features[*]}"
printf 'Document features: %s\n' "${document_features[*]}"
cargo rustc --release -p sunlight-kernel --bin sunlight-kernel \
    "${features[@]}" "${document_features[@]}" -- "${kernel_flags[@]}"
if [[ ${SUNLIGHT_ARTIFACTS_ONLY:-0} == 1 ]]; then
    strip -o "$out.elf" target/x86_64-unknown-none/release/sunlight-kernel
    sha256sum "$out.elf" "$out.resources"
    exit 0
fi
cp target/x86_64-unknown-none/release/sunlight-kernel "$out.sym"
strip -o "$out.elf" "$out.sym"
bash tools/make_hybrid_iso.sh "$out.elf" "$out.iso"
sha256sum "$out.elf" "$out.iso"
