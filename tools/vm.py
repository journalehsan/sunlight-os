"""Manage private SunlightOS development images, never host devices."""
import argparse
import fcntl
import hashlib
import json
import mmap
import struct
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
import tomllib
import vm_install as dev
from pathlib import Path

from vm_install import TARGET, install, payload, run

DISK = Path("disk.qcow2")
HOME_DISK = Path("home.raw")
HOME_ID = Path("home.partuuid")
APPS_DISK = Path("applications.raw")
APPS_ID = Path("applications.partuuid")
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
    parser.add_argument("action", choices="create config install start stop restart status reinstall snapshot restore info build deploy recover version verify update rollback apps init-home init-applications".split())
    parser.add_argument("--app", choices=ALIASES)
    parser.add_argument("name")
    parser.add_argument("--yes", action="store_true", help="confirm replacement or restore")
    parser.add_argument("--headless", action="store_true")
    parser.add_argument("--ssh-port", type=int, help="private DevVM loopback SSH port (create only)")
    for key, choices in CHOICES.items():
        parser.add_argument("--" + key, choices=choices)
    parser.add_argument("--size", help="whole GiB, create only", type=lambda value: int(value.upper().removesuffix("G")))
    parser.add_argument("--memory", help="MiB or e.g. 4G", type=lambda value:
                        int(value[:-1]) * 1024 if value.upper().endswith("G") else int(value.upper().removesuffix("M")))
    parser.add_argument("--cpu", type=int, help="vCPU count")
    parser.add_argument("--resolution", help="auto or WIDTHxHEIGHT (VirtIO)")
    args = parser.parse_args()
    if args.app and args.action not in ("build", "deploy", "update", "version", "verify", "rollback"):
        parser.error("invalid application operation")
    if not args.app and args.action in ("update", "rollback"):
        parser.error("application required")
    if not re.fullmatch("[a-zA-Z0-9][a-zA-Z0-9_-]{0,31}", args.name):
        parser.error("invalid VM name")
    if args.ssh_port is not None and args.action != "create":
        parser.error("SSH port is fixed at creation to match the provisioned SSH config")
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
    port = config.get("ssh_port", 2020)
    if type(port) is not int or not 1 <= port <= 65535 or port == 8080:
        raise ValueError("invalid SSH port")
    if config["resolution"] != "auto":
        if config["gpu"] != "virtio" or not re.fullmatch(r"[0-9]{3,4}x[0-9]{3,4}", config["resolution"]):
            raise ValueError("use auto or WIDTHxHEIGHT with VirtIO")
        width, height = map(int, config["resolution"].split("x"))
        if not (800 <= width <= 3840 and 600 <= height <= 2160):
            raise ValueError("resolution outside 800x600..3840x2160")


def freshness(installed, profile):
    if "build" in installed:
        return versions(False)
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
    network = "user,id=net0"
    if os.environ.get("SUNLIGHT_VM_DIR"):
        private(Path("../ssh"))
        state = Path("../ssh/state.raw")
        if config["network"] != "user" or not stat.S_ISREG(state.lstat().st_mode):
            raise ValueError("development VM requires user networking and SUNSTATE")
        network += f",hostfwd=tcp:127.0.0.1:{config.get('ssh_port', 2020)}-:22022"
        args += ["-audiodev", "none,id=snd0", "-device", "intel-hda",
                 "-device", "hda-micro,audiodev=snd0"]
        if app_enabled():
            prepare_window()
            args += ["-object", f"memory-backend-file,id=apps,mem-path=apps.raw,size={window_size()},share=on,readonly=on,rom=on",
                     "-device", "ivshmem-plain,memdev=apps,addr=1e"]
        args += ["-drive", "id=state,file=../ssh/state.raw,if=none,format=raw",
                 "-device", "virtio-blk-pci,drive=state,disable-modern=on"]
        if json.loads(MANIFEST.read_text()).get("build", {}).get("home"):
            if home_uuid() != json.loads(MANIFEST.read_text())["build"]["home"]:
                raise ValueError("installed Home identity mismatch")
            args += ["-drive", "id=home,file=home.raw,if=none,format=raw",
                     "-device", "virtio-blk-pci,drive=home,disable-modern=on"]
        if json.loads(MANIFEST.read_text()).get("build", {}).get("applications"):
            if applications_uuid() != json.loads(MANIFEST.read_text())["build"]["applications"]:
                raise ValueError("installed Applications identity mismatch")
            args += ["-drive", "id=applications,file=applications.raw,if=none,format=raw",
                     "-device", "virtio-blk-pci,drive=applications,disable-modern=on"]
    if config["network"] == "user":
        args += ["-netdev", network, "-device", "virtio-net-pci,netdev=net0,disable-modern=on"]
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
    for log_path in (Path("serial.log"), Path("qemu.log")):
        if log_path.exists():
            log_path.replace(log_path.with_suffix(".log.old"))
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


def build_inputs(repo):
    inputs = hashlib.sha256()
    paths = run("git", "ls-files", "-co", "--exclude-standard", "-z", "--",
                ":!docs/audit", ":!.fastlane-evidence", ":!**/target/**", ":!.claude",
                ":!*.md", ":!docs/architecture/*-results.json", cwd=repo)
    corpus = repo / "docs/wiseowl/informations"
    corpus_paths = {os.fsencode(path.relative_to(repo)) for path in corpus.rglob("*.md")}
    for name in sorted(set(paths.split(b"\0")) | corpus_paths | {b"hello-linux/hello-linux.elf"}):
        path = repo / os.fsdecode(name)
        if path.is_file():
            inputs.update(name + b"\0" + dev.digest(path).encode())
    inputs.update(run("rustc", "-Vv", cwd=repo))
    inputs.update(run("git", "rev-parse", "HEAD", cwd=repo))
    inputs.update(bytes([bool(run("git", "status", "--porcelain", cwd=repo))]))
    for key, value in sorted(os.environ.items()):
        if key.startswith(("SUNLIGHT_", "RUST", "CARGO_", "DOCSERV_", "FPC_", "PPC8086")):
            inputs.update(os.fsencode(f"{key}={value}\0"))
    return inputs.hexdigest()


def home_uuid():
    if not HOME_ID.exists() and not HOME_DISK.exists():
        return None
    if not stat.S_ISREG(HOME_DISK.lstat().st_mode):
        raise ValueError("missing private Home disk")
    identity = str(uuid.UUID(HOME_ID.read_text().strip()))
    parts = json.loads(run("sfdisk", "--json", HOME_DISK))["partitiontable"]["partitions"]
    if len(parts) != 1 or parts[0]["uuid"].lower() != identity:
        raise ValueError("Home PARTUUID mismatch")
    return identity


def applications_uuid():
    if not APPS_ID.exists() and not APPS_DISK.exists():
        return None
    if not stat.S_ISREG(APPS_DISK.lstat().st_mode):
        raise ValueError("missing private Applications disk")
    identity = str(uuid.UUID(APPS_ID.read_text().strip()))
    parts = json.loads(run("sfdisk", "--json", APPS_DISK))["partitiontable"]["partitions"]
    if len(parts) != 1 or parts[0]["uuid"].lower() != identity:
        raise ValueError("Applications PARTUUID mismatch")
    return identity


def init_home():
    if (HOME_DISK.exists() or HOME_ID.exists() or not MANIFEST.exists()
            or json.loads(MANIFEST.read_text()).get("build", {}).get("home")):
        raise ValueError("requires installed VM without existing Home storage")
    identity = str(uuid.uuid4())
    with tempfile.TemporaryDirectory(dir=".") as directory:
        image = Path(directory) / "home"
        with image.open("xb") as stream:
            stream.truncate(256 << 20)
        layout = f"label: gpt\nstart=2048, size=520192, type=U, uuid={identity}\n"
        run("sfdisk", image, input=layout.encode())
        run("mkfs.fat", "-F", "32", "-s", "4", "-n", "SUNHOME",
            "--offset", "2048", image, "260096")
        volume = f"{image}@@1048576"
        for name in ("Desktop", "Documents", "Downloads", "Music", "Music/Recordings",
                     "Pictures", "Pictures/Sample Pictures", "Videos"):
            run("mmd", "-i", volume, "::/" + name)
        repo = TARGET.parent
        for name in ("Welcome to SunlightOS.txt", "SunlightOS_PDF_Reader_Test.pdf", "Why SunlightOS Exists.txt"):
            run("mcopy", "-i", volume, repo / "assets/documents" / name, "::/Documents/")
        for sample in sorted((repo / "docs/images/Samples").glob("0[1-8]_*.simg")):
            run("mcopy", "-i", volume, sample, "::/Pictures/Sample Pictures/")
        for source, name in (
            ("catch-the-sunlight-48k.ogg", "Catch the Sunlight.ogg"),
            ("the-living-sunlight-48k.wav", "The Living Sunlight.wav"),
            ("The Dawn We Made.mp3", "The Dawn We Made.mp3"),
            ("Leave a Little Sunlight On.mp3", "Leave a Little Sunlight On.mp3"),
            ("Music Credits.txt", "Music Credits.txt"),
        ):
            run("mcopy", "-i", volume, repo / "assets/sounds" / source, "::/Music/" + name)
        for source, name in (
            ("Blue World.avi", "Blue World.avi"),
            ("Aslan - The Keeper of Light.avi", "Aslan - The Keeper of Light.avi"),
        ):
            run("mcopy", "-i", volume, repo / "assets/video" / source, "::/Videos/" + name)
        run("sfdisk", "--verify", image)
        image.chmod(0o600)
        os.link(image, HOME_DISK)
        dev.publish(HOME_ID, identity.encode())
    print("Home PARTUUID", home_uuid())


def init_applications():
    if (APPS_DISK.exists() or APPS_ID.exists() or not MANIFEST.exists()
            or json.loads(MANIFEST.read_text()).get("build", {}).get("applications")):
        raise ValueError("requires installed VM without existing Applications storage")
    identity = str(uuid.uuid4())
    with tempfile.TemporaryDirectory(dir=".") as directory:
        image = Path(directory) / "applications"
        with image.open("xb") as stream:
            stream.truncate(512 << 20)
        layout = f"label: gpt\nstart=2048, size=1044480, type=U, uuid={identity}\n"
        run("sfdisk", image, input=layout.encode())
        run("mkfs.fat", "-F", "32", "-s", "4", "-n", "SUNAPPS",
            "--offset", "2048", image, "522240")
        run("sfdisk", "--verify", image)
        image.chmod(0o600)
        os.link(image, APPS_DISK)
        dev.publish(APPS_ID, identity.encode())
    print("Applications PARTUUID", applications_uuid())


def build():
    repo = TARGET.parent
    root = Path.cwd().parent
    identity = home_uuid()
    applications = applications_uuid()
    installed_home = json.loads(MANIFEST.read_text()).get("build", {}).get("home") if MANIFEST.exists() else None
    installed_apps = json.loads(MANIFEST.read_text()).get("build", {}).get("applications") if MANIFEST.exists() else None
    if installed_apps and applications != installed_apps:
        raise ValueError("installed Applications missing or changed")
    if installed_home and identity != installed_home:
        raise ValueError("installed Home missing or changed")
    os.environ.pop("SUNLIGHT_DEV_HOME", None)
    if identity:
        os.environ["SUNLIGHT_DEV_HOME"] = (repo / "sunlight-fs/etc/fstab").read_text() + (
            f"\nPARTUUID={identity} /home/user fat32 rw,user-data=1000\n")
    if applications:
        os.environ["SUNLIGHT_DEV_HOME"] = os.environ.get(
            "SUNLIGHT_DEV_HOME", (repo / "sunlight-fs/etc/fstab").read_text()
        ) + f"\nPARTUUID={applications} /Applications fat32 rw,system-data\n"
    inputs = build_inputs(repo)
    cache = root / "staging.inputs"
    try:
        previous = dev.staged()
        if cache.read_text() == inputs + previous["id"]:
            print("unchanged", previous["id"])
            return
    except (OSError, ValueError, KeyError):
        pass
    dev.BUILD.unlink(missing_ok=True)
    env = dict(os.environ, SUNLIGHT_PROFILE="alpha", SUNLIGHT_ARTIFACTS_ONLY="1",
               SUNLIGHT_DEV_INPUTS=inputs,
               SUNLIGHT_SSH_DEV_DIR=str(root / "ssh"), SUNLIGHT_SSH_DEV_ISO=str(root / "staging.iso"))
    subprocess.run(["bash", "tools/runs.sh", "--ssh", "--build-only", "--no-version-update"],
                   cwd=repo, env=env, check=True)
    if inputs != build_inputs(repo):
        raise ValueError("build inputs changed during compilation; rebuild")
    record_build(repo)
    dev.publish(cache, (inputs + dev.staged()["id"]).encode())


def record_build(repo):
    version = tomllib.loads((repo / "kernel/Cargo.toml").read_text())["package"]["version"]
    revision = run("git", "rev-parse", "HEAD", cwd=repo).decode().strip()
    dirty = bool(run("git", "status", "--porcelain", cwd=repo))
    record = dev.identity(
        version,
        revision,
        dirty,
        {k: dev.digest(v) for k, v in dev.STAGED.items()},
        home_uuid(),
        applications_uuid(),
    )
    dev.publish(dev.BUILD, json.dumps(record, indent=2).encode())
    recipe = dict(kernel=record["sha256"][dev.KERNEL], abi=abi(),
                  bases={app: dev.digest((SCRATCH / "terminal-font-pilot" if app == "sunlight-terminal"
                                          else TARGET) / arch / "release" / app)
                         for app, (_, _, arch, _) in APPS.items()},
                  flags=(SCRATCH / "service.flags").read_text())
    dev.publish(Path("../staging.apps"), json.dumps(recipe).encode())
    print("built", dev.staged()["id"])


BANK = 4 << 20
WINDOW = Path("apps.raw")
RECIPE = Path("apps.json")
HEADER = struct.Struct("<8s16sQ32s32s")
SCRATCH = TARGET / "embedded-build"
ARCH = "x86_64-unknown-none"
NATIVE = "x86_64-sunlightos"
APPS = {
    "sunlight-tasks": ("system-monitor", "services/sunlight-tasks", ARCH, []),
    "sunlight-files": ("files", "sunlight-files", NATIVE, []),
    "calculator": ("calculator", "sunlight-calculator", ARCH, []),
    "sunlight-edit": ("text-editor", "sunlight-edit", ARCH, []),
    "sunlight-calendar": ("calendar", "sunlight-calendar", ARCH, []),
    "sunlight-terminal": ("terminal", "services/sunlight-terminal", ARCH, ["default-fira", "default-symbols"]),
    "voice-recorder": ("voice-recorder", "sunlight-voice-recorder", ARCH, []),
}
ALIASES = {key: app for app, (alias, directory, _, _) in APPS.items()
           for key in (alias, app, Path(directory).name)}


def window_size():
    return (64 if "bases" in json.loads(RECIPE.read_text()) else 8) << 20


def app_recipe(app):
    recipe = json.loads(RECIPE.read_text())
    bases = recipe.get("bases", {"sunlight-tasks": recipe.get("base")})
    if app not in bases:
        raise ValueError("update the installed development loader first")
    return dict(recipe, base=bases[app], slot=list(APPS).index(app),
                tag=(app.removeprefix("sunlight-") if "bases" in recipe else app).encode())


def abi():
    repo = TARGET.parent
    digest = hashlib.sha256()
    for name in ("ipc", "sunlight-libc", "services/user-space.ld", "rust-toolchain.toml"):
        root = repo / name
        paths = sorted(root.rglob("*.rs")) + [root / "Cargo.toml"] if root.is_dir() else [root]
        for path in paths:
            digest.update(str(path.relative_to(repo)).encode() + bytes.fromhex(dev.digest(path)))
    return digest.hexdigest()


def app_enabled():
    return RECIPE.exists() and json.loads(RECIPE.read_text())["kernel"] == json.loads(
        MANIFEST.read_text())["sha256"][dev.KERNEL]


def prepare_window():
    if not WINDOW.exists():
        with WINDOW.open("xb") as stream:
            stream.truncate(window_size())
    if WINDOW.stat().st_size != window_size():
        raise ValueError("invalid application window")


def validate_elf(data):
    if not 64 <= len(data) <= BANK - 128 or data[:7] != b"\x7fELF\x02\x01\x01":
        raise ValueError("invalid application ELF")
    kind, machine, version, entry, offset = struct.unpack_from("<HHIQQ", data, 16)
    size, count = struct.unpack_from("<HH", data, 54)
    if (kind, machine, version, size) != (2, 62, 1, 56) or not 1 <= count <= 64 or offset + count * size > len(data):
        raise ValueError("incompatible native executable")
    executable = False
    for index in range(count):
        segment, flags, start, addr, _, length, memory, _ = struct.unpack_from(
            "<IIQQQQQQ", data, offset + size * index)
        if segment in (2, 3) or start + length > len(data):
            raise ValueError("dynamic or truncated application")
        if segment == 1:
            if length > memory or addr < 0x400000 or addr + memory > 0x80000000 or flags & 3 == 3:
                raise ValueError("invalid load segment")
            executable |= bool(flags & 1 and addr <= entry < addr + length)
    if not executable:
        raise ValueError("invalid native entry point")


def build_app(app, recipe):
    repo = TARGET.parent
    _, directory, arch, defaults = APPS[app]
    package = tomllib.loads((repo / directory / "Cargo.toml").read_text())["package"]
    if package["name"] != Path(directory).name or abi() != recipe["abi"]:
        raise ValueError("application ABI changed; run full update")
    provider = os.getenv("SUNLIGHT_ICON_PROVIDER", "tabler")
    if os.getenv("SUNLIGHT_ICON_VIEWER") == "1":
        provider = "viewer"
    features = ({"tabler": ["monitor-icons"], "legacy": [], "viewer": ["icon-viewer"]}[provider]
                if app == "sunlight-tasks" else defaults)
    if app == "sunlight-terminal" and os.getenv("SUNLIGHT_TERMINAL_VIEW_DEMO") == "1":
        features = [*features, "terminal-view-demo"]
    env = dict(os.environ, CARGO_TARGET_DIR=str(SCRATCH))
    env.pop("CARGO_ENCODED_RUSTFLAGS", None)
    if arch == NATIVE:
        command = ["bash", "tools/build_svg_apps.sh"]
    else:
        env["RUSTFLAGS"] = recipe["flags"]
        command = ["cargo", "build", "--release"]
    binary = app
    if app == "sunlight-terminal" and os.getenv("SUNLIGHT_CHRONOS_VIEW_DEMO") == "1":
        if Path.cwd().parent != repo / ".sunterm-01b-vm":
            raise ValueError("ChronosView demo requires the isolated SUNTERM-01B VM")
        package = tomllib.loads((repo / "sunlight-ui-chronos/Cargo.toml").read_text())["package"]
        binary, features = "chronos-view-demo", ["demo"]
    if features:
        command.extend(["--features", ",".join(features)])
    subprocess.run([*command, "--locked", "--package", package["name"], "--bin", binary],
                   cwd=repo, check=True, env=env)
    data = (SCRATCH / arch / "release" / binary).read_bytes()
    validate_elf(data)
    record = dict(app=app, arch=arch, kernel=recipe["kernel"], abi=recipe["abi"],
                  version=package["version"], features=features,
                  sha256=hashlib.sha256(data).hexdigest(), size=len(data))
    dev.publish(Path(app + ".elf"), data)
    dev.publish(Path(app + ".json"), json.dumps(record, indent=2).encode())
    dev.publish(Path(app + ".receipt"), hashlib.sha256(json.dumps(record, sort_keys=True).encode()).digest())
    print(json.dumps(record))


def bank_digest(window, bank, app, recipe):
    if bank == 0:
        return recipe["base"]
    if bank not in (1, 2):
        raise ValueError("invalid selector")
    start = (bank - 1) * BANK
    magic, name, length, kernel, digest = HEADER.unpack_from(window, start + 32)
    if (magic != b"DEVAPP01" or name != recipe["tag"].ljust(16, b"\0")
            or kernel.hex() != recipe["kernel"] or length > BANK - 128):
        raise ValueError("incompatible application bank")
    data = window[start + 128:start + 128 + length]
    validate_elf(data)
    if hashlib.sha256(data).digest() != digest:
        raise ValueError("bank checksum mismatch")
    return digest.hex()


def expected_app(app, recipe):
    record = json.loads(Path(app + ".json").read_text())
    data = Path(app + ".elf").read_bytes()
    validate_elf(data)
    if (record["app"], record["arch"], record["kernel"], record["abi"]) != (
            app, APPS[app][2], recipe["kernel"], recipe["abi"]):
        raise ValueError("incompatible application identity")
    digest = hashlib.sha256(data).digest()
    if len(data) != record["size"] or digest.hex() != record["sha256"]:
        raise ValueError("application size or checksum mismatch")
    if hashlib.sha256(json.dumps(record, sort_keys=True).encode()).digest() != Path(app + ".receipt").read_bytes():
        raise ValueError("artifact differs from the local build receipt")
    return data, digest


def activate(window, app, recipe, rollback):
    active = window[0]
    if rollback:
        if active not in (1, 2):
            raise ValueError("already at base")
        target = window[(active - 1) * BANK + 1]
    else:
        current = bank_digest(window, active, app, recipe)
        data, digest = expected_app(app, recipe)
        if current == digest.hex():
            return
        target = 1 if active != 1 else 2
        start = (target - 1) * BANK
        window[start + 1] = active
        HEADER.pack_into(window, start + 32, b"DEVAPP01", recipe["tag"], len(data),
                         bytes.fromhex(recipe["kernel"]), digest)
        window[start + 128:start + 128 + len(data)] = data
        window.flush()
    bank_digest(window, target, app, recipe)
    window[0] = target
    window.flush()


def application(action, app, running, config):
    if not app_enabled():
        raise ValueError("install the development loader with a full update first")
    recipe = app_recipe(app)
    if action in ("build", "update"):
        build_app(app, recipe)
        if action == "build":
            return
    live = {}
    if running:
        evidence(config)
        status = versions(True)
        log = Path("serial.log").read_text(errors="replace")
        if status["running"] != status["installed"] or f"[DEV-BASE] {app} {recipe['base']}" not in log:
            raise ValueError("running loader or system identity mismatch")
        for line in log.splitlines():
            name = r"sunlight-(?:edit|text)" if app == "sunlight-edit" else re.escape(app)
            match = re.fullmatch(r"\[DEV-APP\] /(?:usr/)?bin/" + name
                                 + r" pid=(\d+) sha256=([0-9a-f]{64})", line)
            if match:
                live[match[1]] = match[2]
            retired = re.search(r"process_(?:mark_finished|reaped) pid=(\d+) ", line)
            if retired:
                live.pop(retired[1], None)
    prepare_window()
    with WINDOW.open("r+b") as stream, mmap.mmap(stream.fileno(), 2 * BANK,
                                                 offset=recipe["slot"] * 2 * BANK) as window:
        if action in ("deploy", "rollback", "update"):
            activate(window, app, recipe, action == "rollback")
        deployed = bank_digest(window, window[0], app, recipe)
        expected = None
        try:
            expected = expected_app(app, recipe)[1].hex()
        except (OSError, KeyError, ValueError, TypeError):
            if action == "verify":
                raise
        print(json.dumps(dict(app=app, expected=expected, base=recipe["base"],
                              deployed=deployed, bank=window[0], running=live)))
        if action == "verify" and (not live or expected != deployed or set(live.values()) != {deployed}):
            raise ValueError("launch or reopen the expected application; check all instances")


def versions(running):
    installed = json.loads(MANIFEST.read_text())
    current = installed.get("build")
    result = dict(expected=None, installed=current or installed["sha256"],
                  generation=installed.get("generation", 0), running=None)
    try:
        result["expected"] = dev.staged()
    except (OSError, ValueError, KeyError) as error:
        result["staging_error"] = str(error)
    if running:
        log = Path("serial.log").read_text(errors="replace")
        kernel = re.search(r"\[DEV-BUILD\] (\S+) ([a-f0-9]{64})", log)
        module = re.search(r"\[DEV-RESOURCES\] ([a-f0-9]{64})", log)
        if kernel and module:
            hashes = {dev.KERNEL: kernel[2], dev.RESOURCES: module[1]}
            result["running"] = dict(version=kernel[1], sha256=hashes)
            if current and current["sha256"] == hashes and current["version"] == kernel[1]:
                result["running"] = current
    return result


def verify(config):
    import pexpect

    print("VM running", flush=True)
    start = time.monotonic()
    deadline = start + 30
    serial = Path("serial.log")
    while "[SSH2D-DEV] listening" not in serial.read_text(errors="replace"):
        if time.monotonic() >= deadline:
            raise ValueError("SSH listener deadline expired")
        time.sleep(.05)
    print(f"listener announced +{time.monotonic() - start:.2f}s", flush=True)
    boot = evidence(config)
    ids = versions(True)
    if not ids["expected"] or ids["expected"] != ids["installed"] or ids["running"] != ids["expected"]:
        raise ValueError("build mismatch; inspect dev.sh version")
    print(f"running generation {ids['generation']} matches staging", flush=True)
    history = serial.read_bytes()
    desktop = (b"[SESSION] switched to F2 GraphicalDesktop" in history
               and b"[VORTEX] wallpaper decode ok" in history)
    print(f"desktop ready before probe: {desktop}", flush=True)
    prior = len(history)
    child = pexpect.spawn("ssh", ["-F", "../ssh/config", "-oBatchMode=yes",
                          "-oConnectTimeout=8", "sunlight-dev"], encoding="utf8",
                          dimensions=(30, 100))
    try:
        child.expect_exact("user@sunlight:~$ ", timeout=max(0, deadline - time.monotonic()))
        print("SSH listener reachable; user prompt received", flush=True)
        session = serial.read_bytes()[prior:].decode(errors="replace")
        launches = re.findall(r"\[SSH2D\] launched pid=(\d+) .*uid=1000 gid=1000 ", session)
        if len(launches) != 1 or "[SSH2B] authenticated uid=1000 gid=1000" not in session:
            raise ValueError("missing or ambiguous non-root SSH launch")
        print("SSH authenticated uid=1000 gid=1000", flush=True)
        child.sendline("pwd")
        for part in ("/home/user", "user@sunlight:~$ "):
            child.expect_exact(part, timeout=max(0, deadline - time.monotonic()))
        print(f"authenticated shell +{time.monotonic() - start:.2f}s", flush=True)
        child.sendline("exit")
        child.expect(pexpect.EOF, timeout=max(0, deadline - time.monotonic()))
    except (pexpect.TIMEOUT, pexpect.EOF) as error:
        raise ValueError(f"SSH failed: {child.before}") from error
    finally:
        child.close()
    if child.exitstatus != 0:
        raise ValueError("SSH client exit failed")
    retired = f"[SSH2D] retired pid={launches[0]} status=0 sessions=".encode()
    while retired not in serial.read_bytes()[prior:]:
        if time.monotonic() >= deadline:
            raise ValueError("SSH shell retirement not confirmed")
        time.sleep(.05)
    if b"panicked at" in serial.read_bytes():
        raise ValueError("guest panic detected this boot")
    print(json.dumps(dict(boot=boot, generation=ids["generation"], build=ids["running"]["id"],
                          listener_reachable=True, authenticated=True, native_shell=True,
                          desktop_ready_at_probe=desktop, post_desktop_ssh=True if desktop else None)))


def manage(args, lease):
    action = args.action
    config = dict(DEFAULTS, uuid=str(uuid.uuid4())) if action == "create" else json.loads(CONFIG.read_text())
    config.setdefault("resolution", "auto")
    if args.ssh_port is not None:
        config["ssh_port"] = args.ssh_port
    updates = {key: getattr(args, key) for key in DEFAULTS if getattr(args, key) is not None}
    config.update(updates)
    validate(config)
    capacity = config["size"] << 30
    if action == "create":
        run("qemu-img", "create", "-f", "qcow2", DISK, str(capacity))
        save(config)
        return
    running = not locked(lease)
    if dev.PENDING.exists() and action not in ("recover", "status", "stop"):
        raise ValueError("interrupted deployment; run dev.sh recover")
    if args.app or action in ("apps", "build", "deploy", "recover", "verify", "version", "init-home", "init-applications"):
        if not os.environ.get("SUNLIGHT_VM_DIR") or config["profile"] != "alpha":
            raise ValueError("use dev.sh with an Alpha installation")
        if action == "init-home":
            return init_home()
        if action == "init-applications":
            if running:
                raise ValueError("stop the VM before initializing Applications storage")
            return init_applications()
        if action == "apps":
            rows = []
            for app, (alias, directory, _, _) in APPS.items():
                supported = False
                override = None
                if app_enabled() and (app == "sunlight-tasks" or window_size() > 2 * BANK):
                    recipe = app_recipe(app)
                    supported = True
                    if WINDOW.exists():
                        with WINDOW.open("rb") as stream, mmap.mmap(
                                stream.fileno(), 2 * BANK, access=mmap.ACCESS_READ,
                                offset=recipe["slot"] * 2 * BANK) as window:
                            if window[0]:
                                override = bank_digest(window, window[0], app, recipe)
                rows.append(dict(id=alias, executable=app, package=Path(directory).name,
                                 build=supported, deploy=supported, override=override))
            print(json.dumps(rows, indent=2))
            return
        if args.app:
            return application(action, ALIASES[args.app], running, config)
        if action == "build":
            return build()
        if action == "version":
            print(json.dumps(versions(running), indent=2))
            return
        if action == "verify":
            if not running:
                raise ValueError("VM stopped")
            return verify(config)
        if running:
            raise ValueError("VM busy")
        check_disk(capacity)
        if action == "deploy":
            selected = home_uuid()
            installed_home = json.loads(MANIFEST.read_text()).get("build", {}).get("home")
            if dev.staged().get("home") != selected or (installed_home and installed_home != selected):
                raise ValueError("Home configuration differs from installed or staged identity")
            selected_apps = applications_uuid()
            installed_apps = json.loads(MANIFEST.read_text()).get("build", {}).get("applications")
            if dev.staged().get("applications") != selected_apps or (
                installed_apps and installed_apps != selected_apps
            ):
                raise ValueError("Applications configuration differs from installed or staged identity")
        with tempfile.TemporaryDirectory(dir="..") as directory:
            dev.deploy(Path(directory), capacity, action == "recover")
        if action == "deploy" and Path("../staging.apps").exists():
            recipe = Path("../staging.apps").read_bytes()
            if not RECIPE.exists() or recipe != RECIPE.read_bytes():
                WINDOW.unlink(missing_ok=True)
                dev.publish(RECIPE, recipe)
        return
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
    if os.environ.get("SUNLIGHT_VM_DIR"):
        root = Path(os.environ["SUNLIGHT_VM_DIR"]).resolve()
        if root.is_relative_to(TARGET) or args.name != "dev":
            raise ValueError("use dev outside Cargo target")
        os.environ["SUNLIGHT_VM_DIR"] = str(root)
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
