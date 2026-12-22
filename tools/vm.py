"""Manage private SunlightOS development images, never host devices."""
import argparse
import fcntl
import json
import os
import re
import shutil
import socket
import stat
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

from vm_install import TARGET, install, payload, run

DISK = Path("disk.qcow2")
VARS = Path("vars.fd")
MANIFEST = Path("installation.json")
CONFIG = Path("vm.json")
SOCK = Path("qmp.sock")
DEFAULTS = dict(memory=1024, cpu=2, firmware="uefi", gpu="virtio", network="none",
                resolution="auto", size=16, profile="alpha",
                accel="kvm" if os.access("/dev/kvm", os.W_OK) else "tcg")
CHOICES = dict(firmware=["uefi", "bios"], gpu=["virtio", "std"],
               network=["none", "user"], profile=["alpha", "compatibility"], accel=["kvm", "tcg"])


def options():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices="create config install start stop restart status reinstall snapshot restore info".split())
    parser.add_argument("name")
    parser.add_argument("--yes", action="store_true", help="confirm replacement or restore")
    parser.add_argument("--headless", action="store_true")
    for key, choices in CHOICES.items():
        parser.add_argument("--" + key, choices=choices)
    parser.add_argument("--size", help="whole GiB, create only", type=lambda value: int(value.upper().removesuffix("G")))
    parser.add_argument("--memory", help="MiB or e.g. 4G", type=lambda value:
                        int(value[:-1]) * 1024 if value.upper().endswith("G") else int(value.upper().removesuffix("M")))
    parser.add_argument("--cpu", type=int, help="vCPU count")
    parser.add_argument("--resolution", help="auto or WIDTHxHEIGHT (VirtIO)")
    args = parser.parse_args()
    if not re.fullmatch("[a-zA-Z0-9][a-zA-Z0-9_-]{0,31}", args.name):
        parser.error("invalid VM name")
    if args.size is not None and args.action != "create":
        parser.error("size is fixed at creation")
    if args.profile and args.action not in ("create", "config", "install", "reinstall"):
        parser.error("profile is an installation option")
    if args.action not in ("create", "config", "start", "restart"):
        for key in DEFAULTS:
            if key != "profile" and getattr(args, key) is not None:
                parser.error(f"--{key} requires create, config, start or restart")
    return args


def validate(config):
    for key, choices in CHOICES.items():
        if config[key] not in choices:
            raise ValueError(key)
    for key, low, high in [("memory", 512, 65536), ("cpu", 1, 64), ("size", 1, 1024)]:
        if type(config[key]) is not int or not low <= config[key] <= high:
            raise ValueError(f"{key} must be {low}..{high}")
    uuid.UUID(config["uuid"])
    if config["resolution"] != "auto":
        if config["gpu"] != "virtio" or not re.fullmatch(r"[0-9]{3,4}x[0-9]{3,4}", config["resolution"]):
            raise ValueError("use auto or WIDTHxHEIGHT with VirtIO")
        width, height = map(int, config["resolution"].split("x"))
        if not (800 <= width <= 3840 and 600 <= height <= 2160):
            raise ValueError("resolution outside 800x600..3840x2160")


def freshness(installed, profile):
    result = dict(installed=installed["build_iso_sha256"], available=None,
                  profile=profile, recommendation="unknown")
    try:
        with tempfile.TemporaryDirectory() as directory:
            stage = Path(directory)
            payload(stage, profile, installed["installation_uuid"])
            available = json.loads((stage / MANIFEST).read_text())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        return dict(result, error=str(error))
    before, after = installed["sha256"], available["sha256"]
    changed = sorted(key for key in before.keys() | after.keys() if before.get(key) != after.get(key))
    return dict(result, available=available["build_iso_sha256"], changed=changed,
                kernel_changed="boot/sunlight-kernel.elf" in changed,
                resources_changed="boot/sunlight-resources.bin" in changed,
                bootloader_changed=any("limine" in key or key.startswith("EFI/") for key in changed),
                recommendation="manual reinstall" if changed or installed["profile"] != profile else "keep")


def private(path):
    metadata = path.lstat()
    if metadata.st_uid != os.getuid() or metadata.st_mode & 0o077 or not stat.S_ISDIR(metadata.st_mode):
        raise ValueError(f"unsafe VM directory: {path}")


def inspect_files():
    for path in Path.cwd().iterdir():
        metadata = path.lstat()
        if path.name == SOCK.name and stat.S_ISSOCK(metadata.st_mode):
            continue
        if not stat.S_ISREG(metadata.st_mode) or metadata.st_nlink != 1 or metadata.st_uid != os.getuid():
            raise ValueError(f"unsafe entry or interrupted operation: {path}")


def check_disk(capacity):
    with DISK.open("rb") as stream:
        header = stream.read(104)
    if (header[:8] != b"QFI\xfb\0\0\0\3" or any(header[8:20]) or
            int.from_bytes(header[24:32], "big") != capacity or any(header[72:80])):
        raise ValueError("expected standalone clean managed qcow2")
    run("qemu-img", "check", "-f", "qcow2", DISK)


def require_empty():
    extents = json.loads(run("qemu-img", "map", "-f", "qcow2", "--output=json", DISK))
    if MANIFEST.exists() or not extents or any(not extent["zero"] or extent["data"] for extent in extents):
        raise ValueError("not an empty VM; use reinstall --yes")


def save(config):
    temp = Path("vm.tmp")
    temp.write_text(json.dumps(config, indent=2) + "\n")
    temp.replace(CONFIG)


def evidence(config):
    launch = json.loads(Path("launch.json").read_text())
    argv = Path(f"/proc/{int(launch['pid'])}/cmdline").read_bytes().decode().rstrip("\0").split("\0")
    if argv != launch["argv"] or set(argv).intersection({"-kernel", "-initrd", "-cdrom"}):
        raise ValueError("unexpected QEMU launch")
    devices = qmp(config, "query-block")
    images = [entry["inserted"]["image"] for entry in devices if "inserted" in entry]
    disks = [image for image in images if image["format"] == "qcow2"]
    if len(disks) != 1 or disks[0]["filename"] != str(DISK):
        raise ValueError("unexpected boot disk")
    if any(image["filename"].lower().endswith(".iso") for image in images):
        raise ValueError("unexpected ISO")
    identity = json.loads(MANIFEST.read_text())["installation_uuid"]
    marker = f"[BOOT-SOURCE] media=0 installation={identity}"
    if marker not in Path("serial.log").read_text(errors="replace").splitlines():
        raise ValueError("guest boot source not yet confirmed")
    return dict(pid=launch["pid"], source=marker, images=[image["filename"] for image in images],
                kvm=qmp(config, "query-kvm")["enabled"])


def locked(handle):
    try:
        fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        return True
    except BlockingIOError:
        return False


def qmp(config, command):
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(3)
        client.connect(str(SOCK))
        stream = client.makefile("rb")
        if "QMP" not in json.loads(stream.readline()):
            raise ValueError("not QMP")
        for operation in ["qmp_capabilities", "query-uuid", command]:
            client.sendall(json.dumps({"execute": operation}).encode() + b"\n")
            while True:
                reply = json.loads(stream.readline())
                if "event" not in reply:
                    break
            result = reply["return"]
            if operation == "query-uuid" and result["UUID"] != config["uuid"]:
                raise ValueError("VM identity mismatch")
        return result


def firmware():
    for directory, suffix in [("/usr/share/edk2/x64", ".4m"), ("/usr/share/OVMF", "_4M"),
                              ("/usr/share/OVMF", ""), ("/usr/share/edk2/ovmf", "")]:
        code, template = [Path(directory) / f"OVMF_{part}{suffix}.fd" for part in ("CODE", "VARS")]
        if code.is_file() and template.is_file():
            return code, template
    raise ValueError("missing OVMF code/vars pair")


def launch(config, lease, headless):
    if not MANIFEST.exists():
        raise ValueError("install first")
    accel = config["accel"]
    args = ["qemu-system-x86_64", "-name", Path.cwd().name, "-uuid", config["uuid"],
            "-add-fd", f"fd={lease.fileno()},set=1", "-machine", "q35", "-accel", accel,
            "-cpu", "host,migratable=off,+invtsc" if accel == "kvm" else "max",
            "-m", str(config["memory"]), "-smp", str(config["cpu"]), "-no-reboot",
            "-boot", "order=c,strict=on", "-serial", "file:serial.log",
            "-qmp", "unix:qmp.sock,server=on,wait=off", "-monitor", "none",
            "-drive", "file=disk.qcow2,if=none,id=os,format=qcow2",
            "-device", "ide-hd,bus=ide.0,drive=os",
            "-device", "virtio-rng-pci,disable-modern=on",
            "-device", "qemu-xhci,id=xhci", "-device", "usb-mouse,bus=xhci.0"]
    if config["gpu"] == "virtio":
        mode = config["resolution"] if config["resolution"] != "auto" else "1280x800"
        width, height = mode.split("x")
        args += ["-device", f"virtio-gpu-pci,id=scene,xres={width},yres={height}"]
    else:
        args += ["-vga", "std"]
    if config["network"] == "user":
        args += ["-netdev", "user,id=net0", "-device", "virtio-net-pci,netdev=net0,disable-modern=on"]
    else:
        args += ["-nic", "none"]
    if config["firmware"] == "uefi":
        code, template = firmware()
        if not VARS.exists():
            shutil.copyfile(template, VARS)
        if VARS.stat().st_size != template.stat().st_size:
            raise ValueError("OVMF variable storage mismatch")
        args += ["-drive", f"if=pflash,format=raw,readonly=on,file={code}",
                 "-drive", "if=pflash,format=raw,file=vars.fd"]
    if headless:
        args += ["-display", "none"]
    SOCK.unlink(missing_ok=True)
    with open("qemu.log", "w") as log:
        child = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                                 pass_fds=[lease.fileno()], start_new_session=True)
    for _ in range(150):
        if child.poll() is not None:
            raise ValueError(Path("qemu.log").read_text())
        try:
            if qmp(config, "query-status")["running"]:
                print(f"running pid={child.pid}")
                Path("launch.json").write_text(json.dumps(dict(pid=child.pid, argv=args)))
                return
        except (ConnectionError, FileNotFoundError):
            pass
        time.sleep(.1)
    raise ValueError("QEMU readiness timeout; inspect qemu.log and status")


def snapshot(restore, confirmed):
    tag = "installed"
    listing = run("qemu-img", "snapshot", "-l", DISK).decode()
    exists = any(tag in line.split() for line in listing.splitlines())
    backup = Path("snapshot.fd")
    if restore:
        if not exists or not confirmed:
            raise ValueError("restore requires a snapshot and --yes")
        run("qemu-img", "snapshot", "-a", tag, DISK)
        if backup.exists():
            shutil.copyfile(backup, VARS)
        else:
            VARS.unlink(missing_ok=True)
    else:
        if exists:
            if not confirmed:
                raise ValueError("snapshot replacement requires --yes")
            run("qemu-img", "snapshot", "-d", tag, DISK)
        if VARS.exists():
            shutil.copyfile(VARS, backup)
        else:
            backup.unlink(missing_ok=True)
        run("qemu-img", "snapshot", "-c", tag, DISK)


def manage(args, lease):
    action = args.action
    config = dict(DEFAULTS, uuid=str(uuid.uuid4())) if action == "create" else json.loads(CONFIG.read_text())
    config.setdefault("resolution", "auto")
    updates = {key: getattr(args, key) for key in DEFAULTS if getattr(args, key) is not None}
    config.update(updates)
    validate(config)
    capacity = config["size"] << 30
    if action == "create":
        run("qemu-img", "create", "-f", "qcow2", DISK, str(capacity))
        save(config)
        return
    running = not locked(lease)
    if action == "config":
        if updates:
            if running:
                raise ValueError("stop before editing configuration")
            save(config)
        print(json.dumps(config, indent=2))
        return
    if action in ("start", "restart"):
        if config["accel"] == "kvm" and not os.access("/dev/kvm", os.R_OK | os.W_OK):
            raise ValueError("KVM unavailable; select --accel tcg")
        if config["firmware"] == "uefi":
            firmware()
    if action in ("info", "status"):
        state = qmp(config, "query-status")["status"] if running else "stopped"
        installed = json.loads(MANIFEST.read_text()) if MANIFEST.exists() else None
        print(json.dumps(dict(state=state, config=config, virtual_bytes=capacity,
                              boot=evidence(config) if running and action == "info" else None,
                              allocated_bytes=DISK.stat().st_blocks * 512,
                              freshness=freshness(installed, config["profile"]) if installed and action == "info" else None,
                              installation=installed), indent=2))
        return
    if running and action in ("stop", "restart"):
        qmp(config, "system_powerdown")
        for _ in range(150):
            if locked(lease):
                running = False
                break
            time.sleep(.1)
        if running:
            raise ValueError("ACPI request timed out; use shutdown in guest Terminal")
    if running:
        raise ValueError("VM busy")
    if action == "stop":
        return
    check_disk(capacity)
    if action in ("start", "restart"):
        launch(config, lease, args.headless)
        save(config)
    elif action in ("install", "reinstall"):
        if action == "install":
            require_empty()
        elif not args.yes:
            raise ValueError("reinstall discards disk, snapshot and firmware variables; specify --yes")
        with tempfile.TemporaryDirectory(dir=Path.cwd()) as directory:
            stage = Path(directory)
            install(stage, capacity, config["profile"])
            MANIFEST.unlink(missing_ok=True)
            (stage / DISK).replace(DISK)
            VARS.unlink(missing_ok=True)
            Path("snapshot.fd").unlink(missing_ok=True)
            save(config)
            (stage / MANIFEST).replace(MANIFEST)
    else:
        if not MANIFEST.exists():
            raise ValueError("install first")
        snapshot(action == "restore", args.yes)


def main():
    args = options()
    os.umask(0o077)
    if os.getuid() == 0 or TARGET.resolve() != TARGET:
        raise ValueError("use an unprivileged workspace with a local target directory")
    root = TARGET / "vms"
    root.mkdir(parents=True, exist_ok=True)
    private(root)
    directory = root / args.name
    if args.action == "create":
        directory.mkdir()
    private(directory)
    os.chdir(directory)
    inspect_files()
    with open("control.lock", "a", opener=no_follow) as control:
        if not locked(control):
            raise ValueError("another operation in progress")
        inspect_files()
        with open("running.lock", "a", opener=no_follow) as lease:
            manage(args, lease)


def no_follow(path, flags):
    return os.open(path, flags | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"vm: {error}")
