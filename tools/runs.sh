#!/usr/bin/env bash
# Unified script to run SunlightOS in QEMU with various display options.

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
ISO_PATH="$PROJECT_ROOT/target/sunlightos.iso"

# shellcheck source=tools/vm_display_policy.sh
source "$SCRIPT_DIR/vm_display_policy.sh"

GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
RED='\033[0;31m'
NC='\033[0m'

# Keep the original existing-VM shortcut and QEMU --disk PATH parser.
managed=false
vmware_requested=false
for option in "$@"; do
    case "$option" in
        --vmware|--vmware-vm) vmware_requested=true ;;
        --live|--create|--install|--finalize|--disk|--status|--stop|--restart|--list|--verify|--add-disk|--detach-disk|--attach-disk|--snapshot|--restore|--name|--headless|--ssh-check|--force|--help|-h)
            managed=true ;;
    esac
done
if "$vmware_requested" && "$managed"; then
    exec python3 -B "$SCRIPT_DIR/vmware.py" "$@"
fi

show_usage() {
    cat <<USAGE
${GREEN}SunlightOS Runner${NC}

Usage: $0 [OPTIONS]

Build Options:
  -b, --build           Build and launch the Alpha release (BIOS+UEFI)
                        Set SUNLIGHT_PROFILE=compatibility for previous defaults
  --debug-build         Use the previous development kernel build instead

  --build-only          Build the hybrid ISO without launching a VM
  --no-version-update   Keep the current embedded version

Firmware (QEMU only):
  (default)             Legacy BIOS / SeaBIOS
  --uefi                Boot with OVMF (x86_64 UEFI). Paths via
                        SUNLIGHT_OVMF_CODE / SUNLIGHT_OVMF_VARS or common
                        distro locations; writable VARS at target/ovmf_vars.fd

Hypervisor:
  (default)             QEMU/KVM (all options below apply)
  --vmware --live       Boot isolated Live ISO (optional --build, --headless)
  --vmware --create     Create sunlight-vmware-dev (optional --name NAME)
  --vmware --install    Preview release ISO with new disk, then shut down
  --vmware --finalize   Install offline to blank VMDK through DevVM installer
  --vmware --disk       Boot installed VMDK. See --vmware --live --help
  --vmware              Start existing VMware VM (no ISO needed; uses vmrun)
                        Default VM path: ~/vmware/SunlightOS/SunlightOS.vmx
                        Override: --vmware-vm /path/to/vm.vmx
                            or set SUNLIGHT_VMWARE_VM env var
  --vmware-vm PATH      Path to .vmx file (implies --vmware)
  --vbox                Boot ISO in VirtualBox (creates/reuses VM 'SunlightOS')
                        Override VM name: --vbox-vm NAME

Display Options (QEMU only):
  --display MODE        Select display mode: gtk, sdl, vnc, curses, none
  -g, --gui             Launch with GTK window (default, requires X11/Wayland)
  -s, --sdl             Launch with SDL window
  -v, --vnc             Launch with VNC server on :0 (port 5900)
  -c, --curses          Launch with text-mode curses interface
  -n, --no-display      Launch without display (serial only)
  --screenshot          Capture screenshot and exit
  --dual-gpu            Use VGA std + explicit virtio-gpu-pci, like the old
                        hardware-cursor runner with a separate GPU output/tab
  --limine-only         Use only standard VGA; no VirtIO GPU is presented, so
                        the display backend must remain the Limine framebuffer
  --resolution WxH      Request an explicit QEMU desktop resolution. When unset,
                        SunlightOS prefers 1366x768, then 1280x800, 1280x720,
                        then 1024x768 if the QEMU video device exposes xres/yres

QEMU Options:
  -m, --memory MB       Set RAM size (default: 4096)
  --cpus N              Set virtual CPU count (default: 12)
  --cpu MODEL           Set QEMU CPU model. Use x86_64-v3 to map to Haswell-v1
  --accel MODE          QEMU accelerator: auto, kvm, or tcg (default: auto)
  --disk PATH           Disk image to attach (default: ~/vmware/sunlight.qcow2,
                        auto-created as 10G qcow2 if missing)
  --no-disk             Don't attach a disk
  --no-net              Disable NAT networking (virtio-net + user-mode NAT)
  --no-audio            Disable audio (intel-hda)
  --debug               Enable QEMU debug output
  --gdb                 Wait for GDB connection on port 1234

SSH Development Mode (QEMU only, default on):
  --ssh                 Enable the development-only SSH desktop worker
  --no-ssh              Disable development SSH (ordinary desktop image)
  --ssh-port PORT       Host IPv4 loopback port for SSH (default: 2020)
                        Alternate ports use target/ssh-dev-PORT and its own
                        default disk, and omit the host HTTP forward on 8080.
  --ssh-config PATH     Dedicated local SSH config path (default:
                        ssh_config in the SSH state dir; never edits ~/.ssh/config)

Other:
  -h, --help            Show this help message

Examples:
  $0 --build
  $0 --build --uefi --no-display
  $0 --uefi --sdl
  $0 --vmware
  $0 --vmware --build
  $0 --vmware-vm ~/vms/SunlightOS.vmx
  $0 --vbox
  $0 --vbox --build
  $0 --display vnc
  $0 --dual-gpu --gui
  $0 --screenshot

USAGE
}

DISPLAY_TYPE="gtk"
MEMORY="4096"
CPU_COUNT="12"
CPU_MODEL=""
ACCEL_MODE="auto"
DISK_PATH="$HOME/vmware/sunlight.qcow2"
DISK_PATH_EXPLICIT=false
DISK_SIZE="10G"
USE_DISK=true
USE_NET=true
USE_AUDIO=true
DEBUG_MODE=false
GDB_MODE=false
SCREENSHOT_MODE=false
BUILD_FIRST=false
BUILD_ONLY=false
DEBUG_BUILD=false
UPDATE_VERSION=true
DUAL_GPU_MODE=false
LIMINE_ONLY_MODE=false
QEMU_RESOLUTION_OVERRIDE="${SUNLIGHT_QEMU_RESOLUTION:-}"
QEMU_RESOLUTION_REQUESTED=false
if [[ -n "$QEMU_RESOLUTION_OVERRIDE" ]]; then
    QEMU_RESOLUTION_REQUESTED=true
fi
VMWARE_MODE=false
VMWARE_VM_PATH="${SUNLIGHT_VMWARE_VM:-$HOME/vmware/SunlightOS/SunlightOS.vmx}"
VBOX_MODE=false
VBOX_VM_NAME="SunlightOS"
UEFI_MODE=false
SSH_ENABLED=true
SSH_PORT="2020"
SSH_CONFIG_PATH=""
SSH_DEV_DIR="${SUNLIGHT_SSH_DEV_DIR:-}"
HTTP_FORWARD=true

while [[ $# -gt 0 ]]; do
    case $1 in
        --build-only)
            BUILD_FIRST=true
            BUILD_ONLY=true
            shift
            ;;
        --no-version-update)
            UPDATE_VERSION=false
            shift
            ;;
        -b|--build)
            BUILD_FIRST=true
            shift
            ;;
        --debug-build)
            BUILD_FIRST=true
            DEBUG_BUILD=true
            shift
            ;;
        --uefi)
            UEFI_MODE=true
            shift
            ;;
        --vmware)
            VMWARE_MODE=true
            shift
            ;;
        --vmware-vm)
            VMWARE_MODE=true
            VMWARE_VM_PATH="$2"
            shift 2
            ;;
        --vbox)
            VBOX_MODE=true
            shift
            ;;
        --vbox-vm)
            VBOX_MODE=true
            VBOX_VM_NAME="$2"
            shift 2
            ;;
        --display)
            case "${2:-}" in
                gtk|sdl|vnc|curses|none)
                    DISPLAY_TYPE="$2"
                    ;;
                *)
                    echo -e "${RED}Error: invalid display mode '${2:-}'${NC}"
                    show_usage
                    exit 1
                    ;;
            esac
            shift 2
            ;;
        -g|--gui)
            DISPLAY_TYPE="gtk"
            shift
            ;;
        -s|--sdl)
            DISPLAY_TYPE="sdl"
            shift
            ;;
        -v|--vnc)
            DISPLAY_TYPE="vnc"
            shift
            ;;
        -c|--curses)
            DISPLAY_TYPE="curses"
            shift
            ;;
        -n|--no-display)
            DISPLAY_TYPE="none"
            shift
            ;;
        --screenshot)
            SCREENSHOT_MODE=true
            shift
            ;;
        --dual-gpu)
            DUAL_GPU_MODE=true
            shift
            ;;
        --limine-only)
            LIMINE_ONLY_MODE=true
            shift
            ;;
        --resolution)
            QEMU_RESOLUTION_OVERRIDE="$2"
            QEMU_RESOLUTION_REQUESTED=true
            shift 2
            ;;
        -m|--memory)
            MEMORY="$2"
            shift 2
            ;;
        --cpus)
            CPU_COUNT="$2"
            shift 2
            ;;
        --cpu)
            CPU_MODEL="$2"
            shift 2
            ;;
        --accel)
            case "${2:-}" in
                auto|kvm|tcg)
                    ACCEL_MODE="$2"
                    ;;
                *)
                    echo -e "${RED}Error: invalid accelerator '${2:-}' (expected auto, kvm, or tcg)${NC}"
                    exit 1
                    ;;
            esac
            shift 2
            ;;
        --disk)
            DISK_PATH="$2"
            DISK_PATH_EXPLICIT=true
            shift 2
            ;;
        --no-disk)
            USE_DISK=false
            shift
            ;;
        --no-net)
            USE_NET=false
            shift
            ;;
        --no-audio)
            USE_AUDIO=false
            shift
            ;;
        --debug)
            DEBUG_MODE=true
            shift
            ;;
        --gdb)
            GDB_MODE=true
            shift
            ;;
        --ssh)
            SSH_ENABLED=true
            shift
            ;;
        --no-ssh)
            SSH_ENABLED=false
            shift
            ;;
        --ssh-port)
            [[ -n "${2:-}" ]] || { echo "--ssh-port requires a port" >&2; exit 2; }
            SSH_PORT="$2"
            shift 2
            ;;
        --ssh-config)
            [[ -n "${2:-}" ]] || { echo "--ssh-config requires a path" >&2; exit 2; }
            SSH_CONFIG_PATH="$2"
            shift 2
            ;;
        -h|--help)
            show_usage
            exit 0
            ;;
        *)
            echo -e "${RED}Error: Unknown option: $1${NC}"
            show_usage
            exit 1
            ;;
    esac
done

if [[ "$VMWARE_MODE" == true && "$VBOX_MODE" == true ]]; then
    echo "Select only one hypervisor" >&2
    exit 2
fi
if [[ "$BUILD_ONLY" == false && ( "$DISPLAY_TYPE" == "gtk" || "$DISPLAY_TYPE" == "sdl" ) ]]; then
    if [[ "${EUID:-$(id -u)}" -eq 0 ]]; then
        echo -e "${RED}✗ Error: graphical QEMU should not be run as root${NC}"
        echo -e "${YELLOW}  The GUI needs your user display session; running via sudo loses X11/Wayland auth and XDG_RUNTIME_DIR.${NC}"
        echo -e "${YELLOW}  Run as your normal user: ./tools/runs.sh${NC}"
        echo -e "${YELLOW}  For root/headless runs, use: ./tools/runs.sh --vnc  or  ./tools/runs.sh --no-display${NC}"
        exit 1
    fi

    if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
        echo -e "${RED}✗ Error: no graphical display session detected${NC}"
        echo -e "${YELLOW}  Set DISPLAY/WAYLAND_DISPLAY or use --vnc/--no-display.${NC}"
        exit 1
    fi

    if [[ -z "${XDG_RUNTIME_DIR:-}" ]]; then
        echo -e "${RED}✗ Error: XDG_RUNTIME_DIR is not set${NC}"
        echo -e "${YELLOW}  Launch from your desktop user session or use --vnc/--no-display.${NC}"
        exit 1
    fi
fi

if { [ "$VMWARE_MODE" = true ] || [ "$VBOX_MODE" = true ]; } \
    && [ "$QEMU_RESOLUTION_REQUESTED" = true ]; then
    echo -e "${YELLOW}Warning:${NC} --resolution / SUNLIGHT_QEMU_RESOLUTION is QEMU-only and will be ignored for this hypervisor"
fi

# ── Development SSH validation and provisioning ──────────────────────────────
SSH_HOST_FINGERPRINT=""
if [[ "$DEBUG_BUILD" == true || "$SCREENSHOT_MODE" == true || "$USE_NET" == false ]]; then
    SSH_ENABLED=false
fi
if [[ "$SSH_ENABLED" == true ]]; then
    if ! [[ "$SSH_PORT" =~ ^[1-9][0-9]{0,4}$ ]] || (( SSH_PORT > 65535 || SSH_PORT == 8080 )); then
        echo -e "${RED}✗ Error: invalid --ssh-port '$SSH_PORT' (expected 1-65535; 8080 reserved for HTTP)${NC}"
        exit 1
    fi
    if [[ "$VMWARE_MODE" == true || "$VBOX_MODE" == true ]]; then
        echo -e "${YELLOW}Warning:${NC} development SSH is QEMU-only and is disabled for this hypervisor"
        SSH_ENABLED=false
    fi
fi

if [[ "$SSH_ENABLED" == true ]]; then
    if [[ "$SSH_PORT" != 2020 ]]; then
        SSH_DEV_DIR="${SSH_DEV_DIR:-$PROJECT_ROOT/target/ssh-dev-$SSH_PORT}"
        if [[ "$DISK_PATH_EXPLICIT" == false ]]; then
            DISK_PATH="$SSH_DEV_DIR/disk.qcow2"
        fi
        HTTP_FORWARD=false
    fi
    SSH_DEV_DIR="${SSH_DEV_DIR:-$PROJECT_ROOT/target/ssh-dev}"
    ISO_PATH="${SUNLIGHT_SSH_DEV_ISO:-$SSH_DEV_DIR/desktop.iso}"
    mkdir -p -m 700 "$SSH_DEV_DIR"
    exec 9>"$SSH_DEV_DIR/run.lock"
    flock -n 9 || { echo "Development SSH state already in use; stop the running VM or use --no-ssh." >&2; exit 1; }
    if [[ "$SSH_CONFIG_PATH" == "" ]]; then
        SSH_CONFIG_PATH="$SSH_DEV_DIR/ssh_config"
    fi
    SSH_CONFIG_PATH="$(realpath -m "$SSH_CONFIG_PATH")"
    if [[ "$BUILD_ONLY" == false && "$SCREENSHOT_MODE" == false ]]; then
        if ! python3 - "$SSH_PORT" <<'PY'
import socket, sys
port = int(sys.argv[1])
sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
try:
    sock.bind(("127.0.0.1", port))
except OSError:
    sys.exit(1)
finally:
    sock.close()
PY
        then
            echo -e "${RED}✗ Error: host SSH port 127.0.0.1:${SSH_PORT} is already in use${NC}"
            echo -e "${YELLOW}  Stop the process using it (ss -ltnp | grep :${SSH_PORT}) or choose another port:${NC}"
            echo -e "${YELLOW}    ./tools/run.sh --ssh-port $((SSH_PORT == 2021 ? 2022 : 2021)) ...${NC}"
            exit 1
        fi
    fi
    if [[ ${SUNLIGHT_ARTIFACTS_ONLY:-0} != 1 || $BUILD_ONLY != true ]]; then
        SSH_PROVISION_OUTPUT="$(python3 "$SCRIPT_DIR/ssh-dev/provision.py" \
            --dir "$SSH_DEV_DIR" --port "$SSH_PORT" --ssh-config "$SSH_CONFIG_PATH")"
        SSH_HOST_FINGERPRINT="$(sed -n 's/^dev_host_fingerprint=//p' <<< "$SSH_PROVISION_OUTPUT")"
    fi
fi

echo -e "${GREEN}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"
echo -e "${GREEN}  SunlightOS — QEMU Runner${NC}"
echo -e "${GREEN}━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━${NC}"

if [ "$BUILD_FIRST" = true ]; then
    cd "$PROJECT_ROOT"
    if [[ "$UPDATE_VERSION" == true ]]; then
        echo -e "${YELLOW}Updating version...${NC}"
        python3 "$SCRIPT_DIR/version_manager.py" "$PROJECT_ROOT"
    fi

    if [[ -n "${PPC8086:-}" && -n "${FPC_I8086_RTL:-}" ]]; then
        echo -e "${YELLOW}Rebuilding Chronos DOS shell guest...${NC}"
        PPC8086="$PPC8086" FPC_I8086_RTL="$FPC_I8086_RTL" \
            "$PROJECT_ROOT/guest/sunshell/build.sh"
    else
        echo -e "${YELLOW}Chronos DOS shell:${NC} using checked-in SUNSH.EXE (set PPC8086 and FPC_I8086_RTL to rebuild)"
    fi

    if [[ "$DEBUG_BUILD" == false ]]; then
        if [[ "$SSH_ENABLED" == true ]]; then
            echo -e "${YELLOW}Building development SSH worker...${NC}"
            export SUNLIGHT_SSH_DEV=1
            bash "$SCRIPT_DIR/ssh-russh/prepare.sh"
            SUNLIGHT_NATIVE_GETRANDOM_BACKEND=custom \
                bash "$SCRIPT_DIR/build_native_std.sh" build --release --offline \
                --manifest-path "$PROJECT_ROOT/tools/ssh-russh/Cargo.toml" \
                --target-dir "$PROJECT_ROOT/target/ssh2b/app" \
                --bin ssh-dev-worker
            mkdir -p "$PROJECT_ROOT/target/x86_64-unknown-none/release"
            worker="$PROJECT_ROOT/target/ssh2b/app/x86_64-sunlightos/release/ssh-dev-worker"
            embedded="$PROJECT_ROOT/target/x86_64-unknown-none/release/ssh-dev-worker"
            cmp -s "$worker" "$embedded" || cp "$worker" "$embedded"
        else
            unset SUNLIGHT_SSH_DEV
        fi
        bash "$SCRIPT_DIR/alpha-release.sh" "${ISO_PATH%.iso}"
    fi
fi

if [[ "$DEBUG_BUILD" == true ]]; then
    echo -e "${YELLOW}Rebuilding kernel and services...${NC}"
    SERVICE_RUSTFLAGS="-C link-arg=-Tservices/user-space.ld -C relocation-model=static -C no-redzone"
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-init --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-timer-server --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-swapd --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-kbd --package sunbus --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-mouse --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-usb-mouse --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-deviced --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-networkd --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-resolved --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-powerd --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-thermald --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-audiod --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-vfs-server --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-tty-server --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package pty_server --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-net-server --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package timezone_service --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-timed --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-tz --features tzutils --bin tzutils --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package rand_service --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlightd --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-niced --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-gcd --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlightctl --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-uac --release
    # Desktop session manager + CLI (login handoff after UAC). Must use SERVICE_RUSTFLAGS.
    # Missing from this list → stale/missing include_bytes! ELFs; login auth succeeds but
    # create_desktop_session fails (session manager unavailable / policy errors).
    # Note: SESSION_CREATE also needs a multi-second timeout — sessiond spawns Vortex
    # synchronously; a 100 ms deadline fails on VMware even when binaries are present.
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-sessiond --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-sessionctl --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-sm --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-solar --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-kv --features sunlightos --no-default-features --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-tls --features sunlightos --no-default-features --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS --cfg curve25519_dalek_backend=\"serial\"" cargo build --package sunlight-utils --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-net-utils --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-top --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package memoryctl --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-fetch --features sunlightos --no-default-features --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-display --release
    # Session lock policy (init-launched) + recovery CLI. Must use SERVICE_RUSTFLAGS
    # (userspace linker); a kernel-linked mezzo fails spawn with SegmentOutOfRange
    # and blocks desktop session establish after login.
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package mezzo --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package mezzoctl --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package eyes --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-runner --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sun-exec --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sun-open --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-terminal --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-chronos --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-tasks --release
    bash tools/build_svg_apps.sh -p sunlight-vortex-shell
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-bench --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-calculator --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-widget-gallery --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-silicon-echoes --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-empires --features native --release
    bash tools/build_svg_apps.sh -p sunlight-files
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-light-lens --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package melody-mina --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-voice-recorder --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-edit --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-writer --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-calendar --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-clock --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-reminders --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-devices --release
    bash tools/build_rappid_rabbit.sh
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-api-lab --release
    bash tools/build_svg_apps.sh -p sunlight-dialogd
    echo -e "${YELLOW}Building Control Panel (includes generated monochrome PNG icon assets)...${NC}"
    bash tools/build_svg_apps.sh -p sunlight-control-panel
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-thumbd --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-clipd --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-clipman --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package wiseowl-memory --bin wiseowl-memoryd --bin wiseowl-memoryctl --features sunlightos --no-default-features --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package wiseowl-memorydb --bin wiseowl-memorydb --bin wiseowl-memorydbctl --features sunlightos,sunlight-libc/adaptive-heap,sunlight-libc/dynamic-heap-8m --no-default-features --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package wiseowl-index --bin wiseowl-indexd --bin wiseowl-indexctl --features sunlightos,sunlight-libc/adaptive-heap,sunlight-libc/dynamic-heap-8m --no-default-features --release
    bash tools/build_wiseowl_brain.sh
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package wiseowl-console --bin wiseowl --release
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlight-emoji-picker --release
    # sunshell (includes localectl builtin + pulls in support libs e.g. sunlight-locale, sunlight-tz)
    RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunshell --release --features sunlight --no-default-features --target x86_64-unknown-none
    RUSTFLAGS="-C relocation-model=static -C target-feature=+crt-static -C link-arg=-no-pie" cargo build --package helios-note --release --target x86_64-unknown-linux-musl
    "$SCRIPT_DIR/stamp_helios_elf.sh" \
        "$PROJECT_ROOT/target/x86_64-unknown-linux-musl/release/helios-note"
    "$SCRIPT_DIR/stamp_helios_elf.sh" "$PROJECT_ROOT/hello-linux/hello-linux.elf"
    document_kernel_features=()
    # The native renderer is part of the default image: without it the viewer
    # launches, creates its window, then fails every open with
    # "[DOCVIEW] render failed: docserv is unavailable". Set
    # SUNLIGHT_DOCUMENT_VIEWER=0 to build a smaller image that omits documents.
    if [[ "${SUNLIGHT_DOCUMENT_VIEWER:-1}" != 0 ]]; then
        bash "$SCRIPT_DIR/build_docserv.sh"
        document_kernel_features=(--features document_viewer)
        if [[ "${DOCSERV_BACKEND:-hayro}" == hayro ]]; then
            document_kernel_features=(--features native_document_viewer)
        fi
        if [[ "${DOCSERV_BACKEND:-hayro}" == mupdf-legacy && -n "${DOCSERV_GS_SOURCE:-}" ]]; then
            bash "$SCRIPT_DIR/build_docserv_ghostscript.sh"
        fi
        if [[ "${DOCSERV_BACKEND:-hayro}" == mupdf-legacy && -f "$PROJECT_ROOT/target/docserv-gs" ]]; then
            document_kernel_features=(--features document_viewer,document_postscript)
        fi
        RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlightd --release --features document-service
    else
        echo -e "${YELLOW}Document rendering disabled${NC} (SUNLIGHT_DOCUMENT_VIEWER=0; legacy rollback also sets DOCSERV_BACKEND=mupdf-legacy and a musl C/C++ toolchain)"
        RUSTFLAGS="$SERVICE_RUSTFLAGS" cargo build --package sunlightd --release --no-default-features
    fi
    # The kernel embeds the freshly built service ELFs with include_bytes!.
    # Force rustc to refresh those bytes even when Cargo misses artifact mtimes.
    # Also force sunlightd rebuild so new service units are baked in.
    touch "$PROJECT_ROOT/kernel/src/main.rs"
    touch "$PROJECT_ROOT/services/sunlightd/src/main.rs"
    cargo build --package sunlight-kernel "${document_kernel_features[@]}"

    KERNEL_ELF="$PROJECT_ROOT/target/x86_64-unknown-none/debug/sunlight-kernel"
    LIMINE_DIR="$PROJECT_ROOT/target/limine"
    echo -e "${YELLOW}Building hybrid ISO (BIOS + UEFI)...${NC}"
    LIMINE_BRANCH=v8.x "$SCRIPT_DIR/make_hybrid_iso.sh" \
        "$KERNEL_ELF" "$ISO_PATH" "$LIMINE_DIR" "$PROJECT_ROOT"
    echo -e "${GREEN}✓${NC} Build complete (hybrid BIOS+UEFI ISO)"
fi

if [[ "$BUILD_ONLY" == true ]]; then
    exit 0
fi

# ── VMware ────────────────────────────────────────────────────────────────────
if [ "$VMWARE_MODE" = true ]; then
    if ! command -v vmrun &>/dev/null; then
        echo -e "${RED}✗ vmrun not found${NC}"
        echo -e "${YELLOW}  Install VMware Workstation or Fusion and ensure vmrun is on PATH.${NC}"
        exit 1
    fi
    if [ ! -f "$VMWARE_VM_PATH" ]; then
        echo -e "${RED}✗ VMware VM not found: $VMWARE_VM_PATH${NC}"
        echo -e "${YELLOW}  Set SUNLIGHT_VMWARE_VM, use --vmware-vm /path/to/vm.vmx,${NC}"
        echo -e "${YELLOW}  or place your VM at the default path above.${NC}"
        exit 1
    fi
    if ! rg -iq '^[[:space:]]*rtc\.diffFromUTC[[:space:]]*=[[:space:]]*"?0"?[[:space:]]*$' "$VMWARE_VM_PATH"; then
        echo -e "${RED}✗ VMware RTC is not explicitly configured as UTC${NC}"
        echo -e "${YELLOW}  Power off the VM and add this to its .vmx file:${NC}"
        echo -e "${YELLOW}  rtc.diffFromUTC = \"0\"${NC}"
        echo -e "${YELLOW}  SunlightOS keeps kernel wall time in UTC and applies timezone once.${NC}"
        exit 1
    fi
    echo -e "${BLUE}Hypervisor:${NC} VMware"
    echo -e "${BLUE}VM:${NC}         $VMWARE_VM_PATH"
    echo ""
    echo -e "${YELLOW}Starting VMware VM...${NC}"
    exec vmrun start "$VMWARE_VM_PATH" gui
fi

if [ ! -f "$ISO_PATH" ]; then
    echo -e "${RED}✗ Error: ISO not found${NC}"
    echo -e "${YELLOW}  Run './tools/run.sh --build' first${NC}"
    exit 1
fi

echo -e "${GREEN}✓${NC} ISO: $ISO_PATH"

if ! command -v qemu-system-x86_64 &>/dev/null; then
    echo -e "${RED}✗ Error: qemu-system-x86_64 not found${NC}"
    exit 1
fi

echo -e "${GREEN}✓${NC} QEMU: $(qemu-system-x86_64 --version | head -1)"
echo ""

KVM_USABLE="no"
if [[ -r /dev/kvm && -w /dev/kvm ]] \
    && qemu-system-x86_64 -accel help 2>/dev/null | sunlight_qemu_advertises_kvm; then
    KVM_USABLE="yes"
fi
if ! SELECTED_ACCEL="$(sunlight_select_qemu_accel "$ACCEL_MODE" "$KVM_USABLE")"; then
    echo -e "${RED}✗ Error: KVM was requested but /dev/kvm is unavailable or inaccessible${NC}"
    echo -e "${YELLOW}  Check that virtualization is enabled and your user can access /dev/kvm, or use --accel tcg.${NC}"
    exit 1
fi

case "$CPU_MODEL" in
    x86_64-v3|x86-64-v3)
        CPU_MODEL="Haswell-v1"
        CPU_MODEL_LABEL="Haswell-v1 (x86-64-v3 class)"
        ;;
    "")
        if [[ "$SELECTED_ACCEL" == "kvm" ]]; then
            CPU_MODEL="host"
            CPU_MODEL_LABEL="host"
        else
            CPU_MODEL_LABEL="QEMU default (TCG)"
        fi
        ;;
    *)
        CPU_MODEL_LABEL="$CPU_MODEL"
        ;;
esac

CPU_ARGS=()
if [ -n "$CPU_MODEL" ]; then
    CPU_ARGS=(-cpu "$CPU_MODEL")
fi

if [[ "$SELECTED_ACCEL" == "kvm" ]]; then
    ACCEL_ARGS=(-accel kvm)
    ACCEL_LABEL="KVM hardware virtualization"
else
    ACCEL_ARGS=(-accel tcg,thread=multi)
    ACCEL_LABEL="TCG software emulation (multi-threaded)"
fi
if [[ "$ACCEL_MODE" == "auto" && "$SELECTED_ACCEL" == "tcg" ]]; then
    echo -e "${YELLOW}Warning:${NC} KVM is unavailable; QEMU will use slower TCG software emulation"
fi

if [ "$USE_DISK" = true ] && [ ! -f "$DISK_PATH" ]; then
    echo -e "${YELLOW}Disk image not found, creating ${DISK_SIZE} qcow2 at $DISK_PATH${NC}"
    mkdir -p "$(dirname "$DISK_PATH")"
    qemu-img create -f qcow2 "$DISK_PATH" "$DISK_SIZE"
fi

VIDEO_DEVICE="virtio-vga"
if [ "$DUAL_GPU_MODE" = true ]; then
    VIDEO_DEVICE="virtio-gpu-pci"
elif [ "$LIMINE_ONLY_MODE" = true ]; then
    VIDEO_DEVICE="std"
fi

QEMU_RESOLUTION=""
QEMU_RESOLUTION_SOURCE="backend-default"
if sunlight_qemu_device_supports_resolution "$VIDEO_DEVICE"; then
    if [[ -n "$QEMU_RESOLUTION_OVERRIDE" ]]; then
        if sunlight_parse_resolution "$QEMU_RESOLUTION_OVERRIDE" >/dev/null; then
            QEMU_RESOLUTION="$QEMU_RESOLUTION_OVERRIDE"
            QEMU_RESOLUTION_SOURCE="override"
        else
            echo -e "${YELLOW}Warning:${NC} ignoring invalid resolution '$QEMU_RESOLUTION_OVERRIDE'"
        fi
    fi

    if [[ -z "$QEMU_RESOLUTION" ]]; then
        QEMU_RESOLUTION="$(sunlight_resolve_vm_display_mode \
            "" \
            "qemu" \
            "" \
            "${SUNLIGHT_VM_PREFERRED_MODES[@]}")"
        if [[ -n "$QEMU_RESOLUTION" ]]; then
            QEMU_RESOLUTION_SOURCE="vm-policy"
        fi
    fi
elif [ "$QEMU_RESOLUTION_REQUESTED" = true ]; then
    echo -e "${YELLOW}Warning:${NC} selected QEMU video device '$VIDEO_DEVICE' does not expose xres/yres; keeping backend default resolution"
fi

QEMU_RESOLUTION_X=""
QEMU_RESOLUTION_Y=""
if [[ -n "$QEMU_RESOLUTION" ]]; then
    read -r QEMU_RESOLUTION_X QEMU_RESOLUTION_Y \
        <<<"$(sunlight_parse_resolution "$QEMU_RESOLUTION")"
fi

resolve_ovmf_firmware() {
    # Prefer explicit env overrides, then common distro layouts.
    local code_candidates=(
        "${SUNLIGHT_OVMF_CODE:-}"
        /usr/share/OVMF/OVMF_CODE.fd
        /usr/share/OVMF/OVMF_CODE_4M.fd
        /usr/share/OVMF/x64/OVMF_CODE.4m.fd
        /usr/share/edk2/x64/OVMF_CODE.4m.fd
        /usr/share/edk2-ovmf/x64/OVMF_CODE.fd
        /usr/share/edk2-ovmf/OVMF_CODE.fd
        /usr/share/qemu/OVMF_CODE.fd
    )
    local vars_candidates=(
        "${SUNLIGHT_OVMF_VARS:-}"
        /usr/share/OVMF/OVMF_VARS.fd
        /usr/share/OVMF/OVMF_VARS_4M.fd
        /usr/share/OVMF/x64/OVMF_VARS.4m.fd
        /usr/share/edk2/x64/OVMF_VARS.4m.fd
        /usr/share/edk2-ovmf/x64/OVMF_VARS.fd
        /usr/share/edk2-ovmf/OVMF_VARS.fd
        /usr/share/qemu/OVMF_VARS.fd
    )
    local c v
    OVMF_CODE=""
    OVMF_VARS=""
    for c in "${code_candidates[@]}"; do
        [[ -n "$c" && -f "$c" ]] && OVMF_CODE="$c" && break
    done
    for v in "${vars_candidates[@]}"; do
        [[ -n "$v" && -f "$v" ]] && OVMF_VARS="$v" && break
    done
    if [[ -z "$OVMF_CODE" || -z "$OVMF_VARS" ]]; then
        echo -e "${RED}✗ Error: OVMF firmware not found for --uefi${NC}"
        echo -e "${YELLOW}  Install OVMF/edk2 firmware, or set:${NC}"
        echo -e "${YELLOW}    SUNLIGHT_OVMF_CODE=/path/to/OVMF_CODE.fd${NC}"
        echo -e "${YELLOW}    SUNLIGHT_OVMF_VARS=/path/to/OVMF_VARS.fd${NC}"
        echo -e "${YELLOW}  Searched under /usr/share/OVMF, /usr/share/edk2, /usr/share/edk2-ovmf, /usr/share/qemu${NC}"
        exit 1
    fi
}

if { [ "$VMWARE_MODE" = true ] || [ "$VBOX_MODE" = true ]; } && [ "$UEFI_MODE" = true ]; then
    echo -e "${YELLOW}Warning:${NC} --uefi is QEMU-only and is ignored for VMware/VirtualBox"
    UEFI_MODE=false
fi

QEMU_CMD=(
    qemu-system-x86_64
    -cdrom "$ISO_PATH"
    -m "${MEMORY}M"
    -smp "$CPU_COUNT"
    "${ACCEL_ARGS[@]}"
    "${CPU_ARGS[@]}"
    -serial stdio
    -no-reboot
    -device virtio-rng-pci,disable-modern=on
    -device qemu-xhci,id=xhci
    -device usb-mouse,bus=xhci.0
)

if [[ -n "${SUNLIGHT_QEMU_QMP_SOCKET:-}" ]]; then
    QEMU_CMD+=(-qmp "unix:$SUNLIGHT_QEMU_QMP_SOCKET,server=on,wait=off")
fi
if [ "$UEFI_MODE" = true ]; then
    resolve_ovmf_firmware
    OVMF_VARS_WORK="$(dirname "$ISO_PATH")/ovmf_vars.fd"
    # Writable private VARS store; never write the system OVMF VARS image.
    if [[ ! -f "$OVMF_VARS_WORK" ]] || [[ "$OVMF_VARS" -nt "$OVMF_VARS_WORK" ]]; then
        cp "$OVMF_VARS" "$OVMF_VARS_WORK"
    fi
    QEMU_CMD+=(
        -drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE"
        -drive "if=pflash,format=raw,file=$OVMF_VARS_WORK"
    )
    echo -e "${BLUE}Firmware:${NC} UEFI (OVMF)"
    echo -e "${BLUE}  CODE:${NC}  $OVMF_CODE"
    echo -e "${BLUE}  VARS:${NC}  $OVMF_VARS_WORK (writable copy of $OVMF_VARS)"
else
    echo -e "${BLUE}Firmware:${NC} Legacy BIOS (SeaBIOS)"
fi

if [ "$LIMINE_ONLY_MODE" = true ]; then
    QEMU_CMD+=(-vga std)
elif [ "$DUAL_GPU_MODE" = true ]; then
    if [[ -n "$QEMU_RESOLUTION" ]]; then
        VIDEO_SPEC="$(sunlight_qemu_video_device_spec \
            virtio-gpu-pci "$QEMU_RESOLUTION_X" "$QEMU_RESOLUTION_Y" \
            "$([[ "$QEMU_RESOLUTION_SOURCE" == "override" ]] && printf yes || printf no)" \
            "$([[ "$SELECTED_ACCEL" == "kvm" ]] && printf yes || printf no)")"
        QEMU_CMD+=(
            -vga std
            -device "$VIDEO_SPEC"
        )
    else
        QEMU_CMD+=(
            -vga std
            -device virtio-gpu-pci
        )
    fi
else
    if [[ -n "$QEMU_RESOLUTION" ]]; then
        VIDEO_SPEC="$(sunlight_qemu_video_device_spec \
            virtio-vga "$QEMU_RESOLUTION_X" "$QEMU_RESOLUTION_Y" \
            "$([[ "$QEMU_RESOLUTION_SOURCE" == "override" ]] && printf yes || printf no)" \
            "$([[ "$SELECTED_ACCEL" == "kvm" ]] && printf yes || printf no)")"
        QEMU_CMD+=(
            -vga none
            -device "$VIDEO_SPEC"
        )
    else
        QEMU_CMD+=(-vga virtio)
    fi
fi

if [ "$SSH_ENABLED" = true ]; then
    QEMU_CMD+=(
        -drive "id=state,file=$SSH_DEV_DIR/state.raw,if=none,format=raw"
        -device "virtio-blk-pci,disable-modern=on,drive=state"
    )
    echo -e "${BLUE}State:${NC}   $SSH_DEV_DIR/state.raw (development /state, SUNSTATE)"
fi

if [ "$USE_DISK" = true ]; then
    DISK_OPTIONS=""
    if [[ "$SSH_ENABLED" == true ]]; then
        DISK_OPTIONS=",snapshot=on"
    fi
    QEMU_CMD+=(
        -drive "id=hd0,file=$DISK_PATH,if=none,format=qcow2$DISK_OPTIONS"
        -device "virtio-blk-pci,disable-modern=on,drive=hd0"
    )
    echo -e "${BLUE}Disk:${NC}    $DISK_PATH $DISK_OPTIONS"
fi

if [ "$USE_NET" = true ]; then
    NETDEV="user,id=net0"
    NETWORK_SUMMARY="NAT"
    if [ "$SSH_ENABLED" = true ]; then
        NETDEV+=",hostfwd=tcp:127.0.0.1:${SSH_PORT}-10.0.2.15:22022"
        NETWORK_SUMMARY+=", host 127.0.0.1:${SSH_PORT} -> guest 22022 SSH"
    fi
    if [ "$HTTP_FORWARD" = true ]; then
        NETDEV+=",hostfwd=tcp:127.0.0.1:8080-10.0.2.15:80"
        NETWORK_SUMMARY+=", host 127.0.0.1:8080 -> guest 80"
    fi
    QEMU_CMD+=(
        -netdev "$NETDEV"
        -device "virtio-net-pci,disable-modern=on,netdev=net0"
    )
    echo -e "${BLUE}Network:${NC} $NETWORK_SUMMARY"
fi

if [ "$USE_AUDIO" = true ]; then
    QEMU_CMD+=(
        -audiodev "pa,id=snd0"
        -device intel-hda
        -device "hda-micro,audiodev=snd0"
    )
    echo -e "${BLUE}Audio:${NC}   intel-hda"
fi

case $DISPLAY_TYPE in
    gtk)
        QEMU_CMD+=(-display gtk)
        echo -e "${BLUE}Display:${NC} GTK window"
        ;;
    sdl)
        QEMU_CMD+=(-display sdl)
        echo -e "${BLUE}Display:${NC} SDL window"
        ;;
    vnc)
        QEMU_CMD+=(-vnc 127.0.0.1:0)
        echo -e "${BLUE}Display:${NC} VNC on localhost:5900"
        echo -e "${YELLOW}Connect with:${NC} vncviewer localhost:5900"
        ;;
    curses)
        QEMU_CMD+=(-display curses)
        echo -e "${BLUE}Display:${NC} Text-mode curses"
        ;;
    none)
        QEMU_CMD+=(-display none)
        echo -e "${BLUE}Display:${NC} None (serial only)"
        ;;
esac

echo -e "${BLUE}Memory:${NC}  ${MEMORY} MiB"
echo -e "${BLUE}vCPUs:${NC}   ${CPU_COUNT}"
echo -e "${BLUE}Accel:${NC}   ${ACCEL_LABEL}"
echo -e "${BLUE}CPU:${NC}     ${CPU_MODEL_LABEL}"
if [ "$LIMINE_ONLY_MODE" = true ]; then
    echo -e "${BLUE}Video:${NC}   standard VGA (Limine-only backend)"
elif [ "$DUAL_GPU_MODE" = true ]; then
    echo -e "${BLUE}Video:${NC}   VGA std + virtio-gpu-pci"
    echo -e "${YELLOW}Note:${NC}    Switch to the virtio-gpu tab/output in QEMU for the desktop view"
else
    echo -e "${BLUE}Video:${NC}   virtio VGA"
fi
if [[ -n "$QEMU_RESOLUTION" ]]; then
    echo -e "${BLUE}Resolution:${NC} ${QEMU_RESOLUTION} (${QEMU_RESOLUTION_SOURCE})"
    if [[ "$QEMU_RESOLUTION_SOURCE" == "override" ]]; then
        echo -e "${BLUE}Resize:${NC}  pinned (VirtIO EDID disabled)"
    fi
else
    echo -e "${BLUE}Resolution:${NC} backend default"
fi

if [ "$DEBUG_MODE" = true ]; then
    QEMU_CMD+=(-d int,cpu_reset)
    echo -e "${BLUE}Debug:${NC}   Enabled"
fi

if [ "$GDB_MODE" = true ]; then
    QEMU_CMD+=(-s -S)
    echo -e "${BLUE}GDB:${NC}     Waiting on port 1234"
fi

echo ""

if [ "$SCREENSHOT_MODE" = true ]; then
    SCREENSHOT_PATH="$PROJECT_ROOT/target/boot_screenshot.ppm"
    echo -e "${YELLOW}Screenshot mode - capturing display after 4s...${NC}"

    timeout 8 qemu-system-x86_64 \
        -cdrom "$ISO_PATH" \
        -m "${MEMORY}M" \
        -smp "$CPU_COUNT" \
        "${CPU_ARGS[@]}" \
        -vga vmvga \
        -display none \
        -serial stdio \
        -monitor telnet:127.0.0.1:55555,server,nowait \
        2>&1 &

    QEMU_PID=$!
    sleep 4

    (echo "screendump $SCREENSHOT_PATH"; sleep 1) | nc localhost 55555 2>/dev/null || true
    sleep 1
    kill $QEMU_PID 2>/dev/null || true
    wait $QEMU_PID 2>/dev/null || true

    if [ -f "$SCREENSHOT_PATH" ]; then
        echo -e "${GREEN}✓ Screenshot saved:${NC} $SCREENSHOT_PATH"

        if command -v convert &>/dev/null; then
            PNG_PATH="${SCREENSHOT_PATH%.ppm}.png"
            convert "$SCREENSHOT_PATH" "$PNG_PATH" 2>/dev/null && \
                echo -e "${GREEN}✓ PNG version:${NC} $PNG_PATH"
        fi
    else
        echo -e "${RED}✗ Screenshot capture failed${NC}"
    fi
    exit 0
fi


# ── VirtualBox ─────────────────────────────────────────────────────────────────
if [ "$VBOX_MODE" = true ]; then
    if ! command -v VBoxManage &>/dev/null; then
        echo -e "${RED}✗ VBoxManage not found${NC}"
        echo -e "${YELLOW}  Install VirtualBox and ensure VBoxManage is on PATH.${NC}"
        exit 1
    fi
    echo -e "${BLUE}Hypervisor:${NC} VirtualBox"
    echo -e "${BLUE}VM name:${NC}    $VBOX_VM_NAME"
    echo -e "${BLUE}ISO:${NC}        $ISO_PATH"
    echo ""

    if VBoxManage showvminfo "$VBOX_VM_NAME" &>/dev/null 2>&1; then
        echo -e "${YELLOW}Updating ISO on existing VM '$VBOX_VM_NAME'...${NC}"
        # Detach old medium (ignore errors if none attached)
        VBoxManage storageattach "$VBOX_VM_NAME" \
            --storagectl "IDE Controller" --port 0 --device 0 \
            --type dvddrive --medium emptydrive 2>/dev/null || true
        VBoxManage storageattach "$VBOX_VM_NAME" \
            --storagectl "IDE Controller" --port 0 --device 0 \
            --type dvddrive --medium "$ISO_PATH"
    else
        echo -e "${YELLOW}Creating VirtualBox VM '$VBOX_VM_NAME'...${NC}"
        VBoxManage createvm --name "$VBOX_VM_NAME" --register --ostype Linux_64
        VBoxManage modifyvm "$VBOX_VM_NAME" \
            --memory "$MEMORY" \
            --cpus "$CPU_COUNT" \
            --vram 128 \
            --graphicscontroller vmsvga \
            --audio-driver null \
            --boot1 dvd --boot2 disk --boot3 none
        VBoxManage storagectl "$VBOX_VM_NAME" --name "IDE Controller" --add ide
        VBoxManage storageattach "$VBOX_VM_NAME" \
            --storagectl "IDE Controller" --port 0 --device 0 \
            --type dvddrive --medium "$ISO_PATH"
        echo -e "${GREEN}✓${NC} VM created"
    fi

    echo -e "${YELLOW}Starting VirtualBox VM...${NC}"
    exec VBoxManage startvm "$VBOX_VM_NAME" --type gui
fi

# ── QEMU ───────────────────────────────────────────────────────────────────────
echo -e "${YELLOW}Starting QEMU...${NC}"
echo ""
if [[ "$SSH_ENABLED" == true ]]; then
    exec > >(python3 -u "$SCRIPT_DIR/ssh-dev/console.py" "$SSH_PORT" "$SSH_HOST_FINGERPRINT" "$SSH_CONFIG_PATH")
fi
exec "${QEMU_CMD[@]}"
