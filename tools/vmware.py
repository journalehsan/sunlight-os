"""Managed Workstation backend of tools/run.sh. Never imports QEMU VM state."""
import argparse
import datetime
import fcntl
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import time
import uuid

import vm_install as installer

ROOT = installer.TARGET.parent
ISO = installer.TARGET / "sunlightos.iso"
ACTIONS = "create live install finalize disk status verify stop restart list snapshot restore add-disk attach-disk detach-disk ssh-check".split()
DEFAULT = "sunlight-vmware-dev"
LIVE = "sunlight-vmware-live"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def label(value):
    if not re.fullmatch(r"[a-z][a-z0-9-]{0,47}", value):
        raise argparse.ArgumentTypeError("use lowercase letters, digits and hyphens")
    return value


def parse(argv):
    p = argparse.ArgumentParser(prog="./tools/run.sh --vmware", allow_abbrev=False,
        description="Workstation DevVM. Create, preview ISO (--install), shut down, "
        "install offline (--finalize), then --disk and --verify. Live has no disks.",
        epilog="Examples: --live --headless | --create --cpu 4 --ram 2048 --size 8G | "
        "--add-disk --disk-name minix-test --size 2G | --snapshot clean | "
        "--restore clean --confirm VM-UUID. See docs/architecture/DEVVM-VMWARE-01.md")
    p.add_argument("--vmware", required=True, action="store_true", help=argparse.SUPPRESS)
    group = p.add_mutually_exclusive_group(required=True)
    for action in ACTIONS:
        if action in ("snapshot", "restore"):
            group.add_argument("--" + action, type=label, metavar="TAG")
        else:
            group.add_argument("--" + action, dest="action", action="store_const", const=action)
    p.add_argument("--name", type=label, help=f"default {DEFAULT}, Live uses {LIVE}")
    p.add_argument("--cpu", type=int)
    p.add_argument("--ram", type=int, help="MiB, multiple of 4")
    p.add_argument("--size", help="integer GiB, e.g. 8G")
    p.add_argument("--nic", choices=["vmxnet3", "e1000", "none"])
    p.add_argument("--firmware", choices=["efi", "bios"])
    p.add_argument("--resolution", help="SVGA maximum e.g. 1920x1080")
    p.add_argument("--3d", dest="accelerate", action="store_true")
    p.add_argument("--headless", action="store_true")
    p.add_argument("-b", "--build", action="store_true")
    p.add_argument("--iso", type=Path, help="custom Live ISO")
    p.add_argument("--force", action="store_true", help="diskless Live only")
    p.add_argument("--disk-name", type=label)
    p.add_argument("--confirm", help="restore discards current data, supply full VM UUID")
    flags = [opt.split("=")[0] for opt in argv if opt.startswith("-")]
    if len(flags) != len(set(flags)):
        p.error("duplicate option")
    a = p.parse_args(argv)
    if a.snapshot or a.restore:
        a.action = "snapshot" if a.snapshot else "restore"
    allowed = {
        "create": "cpu ram nic firmware resolution accelerate size",
        "live": "cpu ram nic firmware resolution accelerate headless iso build",
        "install": "headless build", "disk": "headless", "restart": "headless",
        "stop": "force", "restore": "confirm restore", "snapshot": "snapshot",
        "add-disk": "disk_name size", "attach-disk": "disk_name", "detach-disk": "disk_name",
    }
    for k, v in vars(a).items():
        if v is not None and v is not False and k not in ("action", "vmware", "name"):
            if k not in allowed.get(a.action, "").split():
                p.error(f"{k} incompatible with --{a.action}")
    if a.action.endswith("-disk") and (not a.disk_name or a.disk_name == "system"):
        p.error("specify --disk-name other than system")
    if (a.iso and a.build) or (a.action == "list" and a.name):
        p.error("ambiguous options")
    a.name = a.name or (LIVE if a.action == "live" else DEFAULT)
    if a.size is not None and not re.fullmatch(r"[1-9][0-9]{0,2}G", a.size):
        p.error("size must be 1G..999G")
    if a.cpu is not None and not 1 <= a.cpu <= 32:
        p.error("expected 1..32 CPUs")
    if a.ram is not None and (not 512 <= a.ram <= 65536 or a.ram % 4):
        p.error("expected 512..65536 MiB, multiple of 4")
    if a.resolution is not None and not re.fullmatch(r"[1-9]\d{2,3}x[1-9]\d{2,3}", a.resolution):
        p.error("expected WIDTHxHEIGHT")
    return a


def call(*args, timeout=120):
    require(shutil.which(args[0]), f"missing tool: {args[0]}")
    result = subprocess.run(args, stdout=subprocess.PIPE, text=True, timeout=timeout)
    require(result.returncode == 0, f"{args[0]} failed ({result.returncode}): {result.stdout.strip()}")
    return result.stdout


def vmrun(*args):
    return call("vmrun", "-T", "ws", *args)


def running():
    lines = vmrun("list").splitlines()
    require(lines and lines[0] == f"Total running VMs: {len(lines)-1}", "unknown vmrun inventory")
    return {Path(line).resolve() for line in lines[1:]}


def private(path):
    require(not path.is_symlink() and path.is_dir() and path.stat().st_uid == os.getuid()
            and not path.stat().st_mode & 0o077, f"expected private owned directory: {path}")


def regular(path):
    require(not path.is_symlink() and path.is_file() and path.stat().st_nlink == 1
            and path.stat().st_uid == os.getuid(), f"missing or unsafe file: {path}")
    return path.stat().st_ino


def publish(path, data):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False, mode="w") as f:
        f.write(data)
        f.flush()
        os.fsync(f.fileno())
    os.replace(f.name, path)


def descriptor(path, capacity):
    regular(path)
    with path.open("rb") as stream:
        require(stream.read(4) == b"KDMV", "expected sparse VMDK")
        stream.seek(512)
        data = stream.read(10240).split(b"\0", 1)[0].decode()
    extents = [line for line in data.splitlines() if line.startswith(("RW ", "RDONLY ", "NOACCESS "))]
    require(extents == [f'RW {capacity // 512} SPARSE "{path.name}"']
            and 'createType="monolithicSparse"' in data, "unexpected VMDK extent")
    return data


def disk_uuid(path, capacity):
    data = descriptor(path, capacity)
    match = re.search(r'ddb.uuid\s*=\s*"([^"]+)"', data)
    require(match and "parentFileNameHint" not in data, "invalid base disk")
    return str(uuid.UUID(match[1].replace(" ", "")))


def disk(directory, name, size, slot):
    path = directory / (name + ".vmdk")
    capacity = int(size[:-1]) << 30
    require(not os.path.lexists(path), f"refusing existing disk {path}")
    require(shutil.disk_usage(directory).free >= capacity + (1 << 30), "insufficient space")
    call("vmware-vdiskmanager", "-c", "-s", size + "B", "-a", "lsilogic", "-t", "0", path)
    return dict(name=name, id=disk_uuid(path, capacity), inode=regular(path), capacity=capacity,
                slot=slot, attached=True, active=path.name)


def hardware(a):
    mac = "00:50:56:" + ":".join(f"{secrets.randbelow(n):02x}" for n in (64, 256, 256))
    return dict(cpu=a.cpu or 4, ram=a.ram or 2048, firmware=a.firmware or "efi",
                nic=a.nic or "vmxnet3", mac=mac, connection="nat",
                resolution=a.resolution or "1920x1080", accelerate=a.accelerate)


def fields(m):
    h = m["hardware"]
    w, height = h["resolution"].split("x")
    uid = uuid.UUID(m["uuid"]).bytes
    bios = uid[:8].hex(" ") + "-" + uid[8:].hex(" ")
    values = {".encoding": "UTF-8", "config.version": "8", "virtualHW.version": "19",
              "displayName": m["name"], "guestOS": "other-64", "uuid.bios": bios,
              "firmware": h["firmware"], "rtc.diffFromUTC": "0",
              "numvcpus": h["cpu"], "memsize": h["ram"], "mks.enable3d": h["accelerate"],
              "svga.present": True, "svga.autodetect": False, "svga.maxWidth": w,
              "svga.maxHeight": height, "svga.vramSize": 67108864,
              "serial0.present": True, "serial0.fileType": "file",
              "serial0.fileName": m["serial"], "serial0.yieldOnMsrRead": True,
              "ethernet0.present": h["nic"] != "none", "sata0.present": True,
              "bios.bootOrder": "cdrom,hdd" if m["iso"] else "hdd",
              "sata0:1.present": bool(m["iso"])}
    values["pciBridge0.present"] = True
    for bus in range(4, 8):
        values[f"pciBridge{bus}.present"] = True
        values[f"pciBridge{bus}.virtualDev"] = "pcieRootPort"
        values[f"pciBridge{bus}.functions"] = 8
    if h["nic"] != "none":
        values.update({"ethernet0.virtualDev": h["nic"], "ethernet0.connectionType": "nat",
                       "ethernet0.startConnected": True, "ethernet0.addressType": "static",
                       "ethernet0.address": h["mac"]})
    if m["iso"]:
        values.update({"sata0:1.deviceType": "cdrom-image", "sata0:1.fileName": m["iso"],
                       "sata0:1.startConnected": True})
    for d in m["disks"]:
        if d["attached"]:
            key = f"sata0:{d['slot']}."
            values[key + "present"] = True
            values[key + "fileName"] = d["active"]
    return {k.lower(): str(v).upper() if isinstance(v, bool) else str(v) for k, v in values.items()}


def quote(value):
    require(not re.search(r'[|"\x00-\x1f\\]', value), "unsafe VMX value")
    return '"' + value + '"'


def read_vmx(path):
    regular(path)
    values = {}
    for line in path.read_text().splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        match = re.fullmatch(r'\s*([\w.:-]+)\s*=\s*"([^"]*)"\s*', line)
        require(match and match[1].lower() not in values, f"unexpected VMX line {line!r}")
        values[match[1].lower()] = match[2]
    return values


def validate(directory, m):
    path = directory / (directory.name + ".vmx")
    require(m["schema"] == 1 and m["name"] == directory.name and m["vmx"] == str(path)
            and m["directory_inode"] == directory.stat().st_ino, "VM identity mismatch")
    require(m["live"] == (not m["disks"]) and (m["live"] or
            (m["disks"][0]["name"] == "system" and m["disks"][0]["attached"])) and
            len({disk["name"] for disk in m["disks"]}) == len(m["disks"]),
            "invalid disk inventory")
    for index, d in enumerate(m["disks"]):
        require(d["slot"] == (index + 1 if index else 0), "unexpected SATA slot")
        base = directory / (label(d["name"]) + ".vmdk")
        require(regular(base) == d["inode"], f"disk replaced: {base}")
        require(re.fullmatch(d["name"] + r"(-\d{6})?\.vmdk", d["active"]), "invalid active disk")
        require(disk_uuid(base, d["capacity"]) == d["id"], "VMDK UUID changed")
        active = d["active"]
        seen = set()
        while active != base.name:
            require(active not in seen and re.fullmatch(d["name"] + r"-\d{6}\.vmdk", active),
                    "foreign snapshot chain")
            seen.add(active)
            data = descriptor(directory / active, d["capacity"])
            parent = re.search(r'parentFileNameHint\s*=\s*"([^"]+)"', data)
            require(parent, "missing snapshot parent")
            active = parent[1]
    private(directory / "logs")
    require(re.fullmatch(r"logs/[a-z0-9-]+\.log", m["serial"]), "unsafe serial log")
    actual = read_vmx(path)
    expected = fields(m)
    for key, value in expected.items():
        require(actual.get(key) == value, f"VMX changed: {key} expected {value}, got {actual.get(key)}")
    for key, value in actual.items():
        if key not in expected and (value.lower().endswith(".vmdk") or
                re.match(r"(ide|scsi|nvme|sata)\d+:\d+\.(filename|present)$", key) and value != "FALSE"):
            raise ValueError(f"unmanaged storage: {key}")
    return actual


def save(directory, m, old=None):
    if old is not None:
        path = Path(m["vmx"])
        if old:
            stopped(directory, m)
            previous = json.loads((directory / "vm-identity.json").read_text())
            validate(directory, previous)
            require(old == fields(previous), "VM metadata changed during operation")
        else:
            require(not os.path.lexists(path), "VMX already exists")
        lines = path.read_text().splitlines() if old else []
        new = fields(m)
        changed = {key for key in old.keys() | new.keys() if old.get(key) != new.get(key)}
        lines = [line for line in lines if line.partition("=")[0].strip().lower() not in changed]
        lines.extend(f"{k} = {quote(v)}" for k, v in new.items() if k in changed)
        publish(path, "\n".join(lines) + "\n")
    publish(directory / "vm-identity.json", json.dumps(m, indent=2) + "\n")


def stopped(directory, m):
    require(Path(m["vmx"]) not in running(), "VM already running")
    require(not any(directory.glob("*.lck")) and not any(directory.glob("*.vmss")),
            "VM locked or suspended; close Workstation guest first")


def create(directory, a, iso):
    live = a.action == "live"
    path = directory / (a.name + ".vmx")
    quote(str(path))
    require(path not in running(), "already running")
    if not live:
        require(shutil.which("vmware-vdiskmanager"), "missing vmware-vdiskmanager")
    directory.mkdir()
    (directory / "logs").mkdir()
    (directory / "evidence").mkdir()
    m = dict(schema=1, name=a.name, uuid=str(uuid.UUID(bytes=b"\x56\x4d" + secrets.token_bytes(14))),
             vmx=str(path), directory_inode=directory.stat().st_ino, hardware=hardware(a),
             created=datetime.datetime.now(datetime.UTC).isoformat(), live=live, snapshots={},
             disks=[] if live else [disk(directory, "system", a.size or "8G", 0)],
             serial="logs/initial.log", iso=str(iso) if live else None,
             state="live" if live else "created", generation=None, installation=None)
    save(directory, m, {})
    return m


def finalize(directory, m):
    require(m["state"] == "pending" and m["iso"] == str(ISO), "use --install first")
    preview = directory / m["serial"]
    regular(preview)
    require("[BOOT-SOURCE] media=1 installation=none" in preview.read_text(errors="replace"),
            "ISO boot unconfirmed, retry --install")
    require(installer.digest(ISO) == m["iso_sha256"], "release changed since --install")
    require(m["profile"] == "alpha", "installed workflow requires Alpha, use Live for other profiles")
    require(not os.environ.get("SUNLIGHT_VM_DIR"), "unset SUNLIGHT_VM_DIR to use release files")
    capacity = m["disks"][0]["capacity"]
    target = directory / "system.vmdk"
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        stage = Path(tmp)
        identity = str(uuid.uuid4())
        tree = installer.payload(stage, m["profile"], identity)
        raw = installer.assemble_raw(stage, capacity, identity, tree)
        record = json.loads((stage / "installation.json").read_text())
        require(record["build_iso_sha256"] == m["iso_sha256"], "release changed")
        blank = stage / "blank"
        with blank.open("xb") as f:
            f.truncate(capacity)
        stopped(directory, m)
        validate(directory, m)
        compare = ["qemu-img", "compare", "-f", "raw", "-F", "vmdk"]
        print("Checking blank disk. Any nonzero guest data prevents installation.", flush=True)
        call(*compare, blank, target)
        call("qemu-img", "convert", "-n", "--target-is-zero", "-f", "raw", "-O", "vmdk", raw, target)
        call(*compare, raw, target)
    old = fields(m)
    m.update(state="completed", generation=0, installation=record, iso=None)
    save(directory, m, old)


def snapshot(directory, m, a):
    require(m["installation"], "install before snapshots")
    tags = m["snapshots"]
    path = m["vmx"]
    inventory = vmrun("listSnapshots", path).splitlines()
    require(inventory and inventory[0] == f"Total snapshots: {len(tags)}"
            and set(inventory[1:]) == set(tags), "snapshot inventory changed")
    if a.restore:
        require(a.confirm == m["uuid"] and a.restore in tags,
                "restore discards current data; supply managed tag and --confirm VM-UUID")
        vmrun("revertToSnapshot", path, a.restore)
        m["serial"] = tags[a.restore]["serial"]
    else:
        require(a.snapshot not in tags, "tag exists")
        vmrun("snapshot", path, a.snapshot)
        tags[a.snapshot] = dict(generation=m["generation"], serial=m["serial"])
    stopped(directory, m)
    actual = read_vmx(Path(path))
    for d in m["disks"]:
        if d["attached"]:
            d["active"] = actual[f"sata0:{d['slot']}.filename"]
    validate(directory, m)
    m.update(state="completed", ssh=None)
    save(directory, m)


def stop(directory, m, force):
    require(not force or m["live"], "--force restricted to diskless Live")
    if Path(m["vmx"]) in running():
        if m.get("ssh") and not force:
            check_ssh(directory, m, shutdown=True)
            for _ in range(30):
                if Path(m["vmx"]) not in running():
                    return
                time.sleep(1)
            raise ValueError("SSH shutdown unconfirmed, check guest console")
        try:
            call("vmrun", "-T", "ws", "stop", m["vmx"], "hard" if force else "soft", timeout=30)
            for _ in range(30):
                if Path(m["vmx"]) not in running():
                    break
                time.sleep(1)
            stopped(directory, m)
        except (ValueError, subprocess.SubprocessError) as error:
            raise ValueError("stop unconfirmed, use guest Shutdown and recheck --status") from error


def check_ssh(directory, m, shutdown=False):
    # No guest tools, only a pinned, independently provisioned development key.
    import ipaddress
    ip = ipaddress.IPv4Address(m["ssh"]["ip"] if shutdown else os.environ.get("SUNLIGHT_VMWARE_IP", ""))
    require(ip.is_private and not ip.is_loopback and not ip.is_unspecified, "expected private NAT IP")
    ssh = directory / "ssh"
    private(ssh)
    for name in ("known_hosts", "id_ed25519"):
        regular(ssh / name)
    leases = Path("/etc/vmware/vmnet8/dhcpd/dhcpd.leases").read_text()
    entries = re.findall(r"lease " + re.escape(str(ip)) + r"\s*\{([^}]*)\}", leases)
    require(entries and f"hardware ethernet {m['hardware']['mac']};" in entries[-1],
            "no matching vmnet8 lease")
    end = re.search(r"ends \d ([^;]+);", entries[-1])
    require(end and end[1] > datetime.datetime.now(datetime.UTC).strftime("%Y/%m/%d %H:%M:%S"),
            "expired vmnet8 lease")
    try:
        import pexpect
    except ImportError as exc:
        raise ValueError("SSH check requires Python pexpect") from exc
    args = ["-F", "/dev/null", "-oStrictHostKeyChecking=yes", "-oGlobalKnownHostsFile=none",
            "-oUserKnownHostsFile=known_hosts", "-oBatchMode=yes", "-oIdentitiesOnly=yes",
            "-oUpdateHostKeys=no", "-oIdentityAgent=none", "-i", "id_ed25519",
            "-p", "22022", f"user@{ip}"]
    child = pexpect.spawn("ssh", args, cwd=str(ssh), encoding="utf8", timeout=15)
    try:
        child.expect_exact("user@sunlight:~$ ")
        child.sendline("pwd")
        child.expect_exact("/home/user")
        child.expect_exact("user@sunlight:~$ ")
        child.sendline("shutdown" if shutdown else "exit")
        child.expect(pexpect.EOF)
    except (pexpect.TIMEOUT, pexpect.EOF) as exc:
        raise ValueError("pinned SSH PTY check failed") from exc
    finally:
        child.close()
    if shutdown:
        return
    require(child.exitstatus == 0, "SSH failed")
    m["ssh"] = dict(ip=str(ip), checked=datetime.datetime.now(datetime.UTC).isoformat())
    save(directory, m)


def operate(directory, m, a):
    action = a.action
    path = Path(m["vmx"])
    validate(directory, m)
    old = fields(m)
    if action in ("create", "status"):
        print(json.dumps(dict(m, running=path in running()), indent=2))
        return
    if action == "restart" and m["iso"]:
        require(Path(m["iso"]).is_file(), "missing ISO")
        if not m["live"]:
            require(installer.digest(Path(m["iso"])) == m["iso_sha256"], "release changed")
    if action in ("stop", "restart"):
        stop(directory, m, a.force)
        if action == "stop":
            return
    if action in ("verify", "ssh-check"):
        require(m["installation"] and not m["iso"] and path in running(), "start --disk first")
        log = directory / m["serial"]
        regular(log)
        marker = "[BOOT-SOURCE] media=0 installation=" + m["installation"]["installation_uuid"]
        require(marker in log.read_text(errors="replace"), "installed boot source unconfirmed")
        m["state"] = "verified"
        save(directory, m)
        if action == "ssh-check":
            check_ssh(directory, m)
        print(marker)
        return
    stopped(directory, m)
    if action in ("snapshot", "restore"):
        return snapshot(directory, m, a)
    if action.endswith("-disk"):
        require(not m["live"] and not m["snapshots"], "test disks require persistent VM without snapshots")
        match = next((d for d in m["disks"] if d["name"] == a.disk_name), None)
        if action == "add-disk":
            require(not match and len(m["disks"]) < 29, "duplicate disk or no slot")
            m["disks"].append(disk(directory, a.disk_name, a.size or "2G", len(m["disks"]) + 1))
        else:
            require(match, "unknown test disk")
            match["attached"] = action == "attach-disk"
        return save(directory, m, old)
    if action == "finalize":
        return finalize(directory, m)
    if action == "install":
        require(m["state"] in ("created", "pending"), "requires a new blank managed VM")
        m.update(state="pending", iso=str(ISO), iso_sha256=installer.digest(ISO),
                 profile=os.environ.get("SUNLIGHT_PROFILE", "alpha"))
    elif action == "live":
        require(m["live"], "Live cannot select persistent VM")
        m["iso"] = str(a.iso or ISO)
    elif action == "disk":
        require(m["installation"] and not m["iso"], "use --create, --install and --finalize first")
    else:
        require(m["installation"] or m["iso"], "no boot source")
    if m["installation"]:
        m["state"] = "completed"
    m.update(serial=f"logs/{uuid.uuid4()}.log", ssh=None)
    m["launch_utc"] = datetime.datetime.now(datetime.UTC).isoformat()
    m["headless"] = a.headless
    save(directory, m, old)
    validate(directory, m)
    vmrun("start", path, "nogui" if a.headless else "gui")
    require(path in running(), "Workstation did not keep VM running; check vmware.log")
    print(f"Running {path}; guest boot unverified, see {m['serial']}")


def main(argv):
    a = parse(argv)
    os.umask(0o077)
    root = Path(os.getenv("SUNLIGHT_VMWARE_DIR", ROOT / "vm/vmware"))
    require(root.is_absolute() and root.resolve() == root, "use absolute non-symlink root")
    root.mkdir(parents=True, exist_ok=True)
    private(root)
    if a.action == "list":
        for path in sorted(root.glob("*/vm-identity.json")):
            private(path.parent)
            regular(path)
            m = json.loads(path.read_text())
            validate(path.parent, m)
            print(m["name"], m["uuid"], m["state"], m["vmx"])
        return
    directory = root / a.name
    with os.fdopen(os.open(root / ("." + a.name + ".lock"),
                           os.O_WRONLY | os.O_CREAT | os.O_NOFOLLOW, 0o600), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        exists = os.path.lexists(directory)
        if a.action == "create":
            require(not exists, "directory exists, use --status")
        elif exists:
            private(directory)
            path = directory / "vm-identity.json"
            regular(path)
            m = json.loads(path.read_text())
            validate(directory, m)
            if a.action == "live":
                require(m["live"], "Live requires a separate name")
                require(not any([a.cpu, a.ram, a.nic, a.firmware, a.resolution, a.accelerate]),
                        "hardware fixed at creation; choose a fresh Live name")
        else:
            require(a.action == "live", "unknown VM; use --create first")
        if a.action in ("live", "install"):
            if exists:
                stopped(directory, m)
            if a.action == "install":
                require(m["state"] in ("created", "pending"), "requires blank VM")
                require(os.environ.get("SUNLIGHT_PROFILE", "alpha") == "alpha",
                        "installed workflow requires Alpha")
            if a.build:
                subprocess.run(["bash", ROOT / "tools/alpha-release.sh", ISO.with_suffix("")], check=True)
            iso = (a.iso or ISO).resolve(strict=True) if (a.iso or ISO).is_file() else None
            require(iso, "missing ISO; use --build")
            quote(str(iso))
            a.iso = iso
        if not exists:
            m = create(directory, a, a.iso)
        operate(directory, m, a)


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (ValueError, OSError, KeyError, subprocess.SubprocessError, argparse.ArgumentTypeError) as exc:
        sys.exit(f"VMware: {exc}")
