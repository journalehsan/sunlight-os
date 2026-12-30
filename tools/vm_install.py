"""Build inside a fresh private staging directory supplied by vm.py."""
import datetime
import hashlib
import json
import os
import shutil
import subprocess
import uuid
from pathlib import Path

TARGET = Path(__file__).resolve().parents[1] / "target"
LIMINE = TARGET / "limine/bin/limine"
ESP_START = 4096
ESP_SECTORS = 1024 * 1024


def run(*args, **kwargs):
    return subprocess.run(args, check=True, stdout=subprocess.PIPE, **kwargs).stdout


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def payload(stage, profile, identity):
    release = TARGET / ("sunlightos" if profile == "alpha" else "previous")
    if profile == "alpha" and os.environ.get("SUNLIGHT_VM_DIR"):
        release = Path(os.environ["SUNLIGHT_VM_DIR"]) / "staging"
    iso = release.with_suffix(".iso")
    tree = stage / "tree"
    files = {
        "boot/sunlight-kernel.elf": release.with_suffix(".elf"),
        "EFI/BOOT/BOOTX64.EFI": LIMINE.parent / "BOOTX64.EFI",
        "boot/limine/limine-bios.sys": LIMINE.parent / "limine-bios.sys",
    }
    config = "boot/limine/limine.conf"
    expected = (TARGET.parent / "limine.conf").read_text()
    if profile == "alpha":
        archive = release.with_suffix(".resources")
        with archive.open("rb") as stream:
            if stream.read(8) != b"SUNRES01":
                raise ValueError("invalid resource format")
        files["boot/sunlight-resources.bin"] = archive
        expected = expected.replace(".elf\n", ".elf\n    module_path: boot():/boot/sunlight-resources.bin\n")
    iso_hash = digest(iso)
    args = ["xorriso", "-osirrox", "on", "-indev", iso]
    for name in [*files, config]:
        (tree / name).parent.mkdir(parents=True, exist_ok=True)
        args.extend(["-extract", "/" + name, tree / name])
    run(*args, stderr=subprocess.PIPE)
    hashes = {name: digest(tree / name) for name in files}
    if digest(iso) != iso_hash or (tree / config).read_text() != expected:
        raise ValueError("release or boot configuration mismatch")
    for name, source in files.items():
        if hashes[name] != digest(source):
            raise ValueError(f"release mismatch: {name}")
    (tree / config).unlink()
    (tree / config).write_text(expected + f"    cmdline: sunlight_install={identity}\n")
    hashes[config] = digest(tree / config)
    manifest = dict(schema=1, layout=1, installation_uuid=identity,
                    installed_at=datetime.datetime.now(datetime.UTC).isoformat(),
                    profile=profile, build_iso_sha256=iso_hash, sha256=hashes,
                    bootloader=run(LIMINE, "--version").decode().splitlines()[0])
    record = stage / "installation.json"
    record.write_text(json.dumps(manifest, indent=2) + "\n")
    shutil.copyfile(record, tree / record.name)
    return tree


def install(stage, capacity, profile):
    identity = str(uuid.uuid4())
    tree = payload(stage, profile, identity)
    return assemble(stage, capacity, identity, tree)


def assemble_raw(stage, capacity, identity, tree):
    raw = stage / "disk.raw"
    with raw.open("xb") as stream:
        stream.truncate(capacity)
    layout = f"""label: gpt
label-id: {identity}
start=2048, size=2048, type=21686148-6449-6E6F-744E-656564454649
start={ESP_START}, size={ESP_SECTORS}, type=U
"""
    run("sfdisk", raw, input=layout.encode())
    run("mkfs.fat", "-F", "32", "-s", "8", "-n", "SUNLIGHT", "--offset", str(ESP_START),
        raw, str(ESP_SECTORS // 2))
    fat = f"{raw}@@{ESP_START * 512}"
    run("mcopy", "-i", fat, "-s", *tree.iterdir(), "::/")
    run(LIMINE, "bios-install", raw, "1")
    run("sfdisk", "--verify", raw)
    table = json.loads(run("sfdisk", "--json", raw))["partitiontable"]
    extents = [(part["start"], part["size"]) for part in table["partitions"]]
    if table["id"].lower() != identity or extents != [(2048, 2048), (ESP_START, ESP_SECTORS)]:
        raise ValueError("unexpected GPT layout")
    for path in tree.rglob("*"):
        if path.is_file():
            copy = stage / "readback"
            run("mcopy", "-i", fat, "::/" + str(path.relative_to(tree)), copy)
            if digest(copy) != digest(path):
                raise ValueError(f"failed ESP verification: {path.name}")
            copy.unlink()
    return raw


def assemble(stage, capacity, identity, tree):
    raw = assemble_raw(stage, capacity, identity, tree)
    disk = stage / "disk.qcow2"
    run("qemu-img", "convert", "-f", "raw", "-O", "qcow2", raw, disk)
    run("qemu-img", "check", "-f", "qcow2", disk)
    run("qemu-img", "compare", "-f", "raw", "-F", "qcow2", raw, disk)
    return disk


KERNEL = "boot/sunlight-kernel.elf"
RESOURCES = "boot/sunlight-resources.bin"
STAGED = {KERNEL: Path("../staging.elf"), RESOURCES: Path("../staging.resources")}
BUILD = Path("../staging.json")
RECOVERY = Path("previous.json")
RECOVERY_SNAPSHOT = Path("previous-snapshot.json")
PENDING = Path("deployment.pending")
TAG = "dev-previous"


def identity(version, revision, dirty, hashes, home=None, applications=None, *, profile="alpha-ssh"):
    if profile not in ("alpha-ssh", "alpha-minix"):
        raise ValueError("unknown development payload")
    value = dict(version=version, revision=revision, dirty=dirty, profile=profile,
                 sha256=hashes)
    if home:
        value["home"] = home
    if applications:
        value["applications"] = applications
    value["id"] = hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()
    return value


def staged():
    record = json.loads(BUILD.read_text())
    for name, magic in [(KERNEL, b"\x7fELF\x02\x01"), (RESOURCES, b"SUNRES01")]:
        with STAGED[name].open("rb") as stream:
            if stream.read(len(magic)) != magic:
                raise ValueError(f"invalid {name}")
    hashes = {name: digest(path) for name, path in STAGED.items()}
    if record != identity(record["version"], record["revision"], record["dirty"], hashes, record.get("home"), record.get("applications"),
                         profile=record["profile"]):
        raise ValueError("staging manifest mismatch")
    return record


def publish(path, data):
    temp = path.with_suffix(".new")
    with temp.open("wb") as stream:
        stream.write(data)
        stream.flush()
        os.fsync(stream.fileno())
    temp.replace(path)
    directory = os.open(path.parent, os.O_DIRECTORY)
    try:
        os.fsync(directory)
    finally:
        os.close(directory)


def extract(path, sector, count):
    opts = (f"driver=raw,offset={sector * 512},size={count * 512},file.driver=qcow2,"
            "file.file.driver=file,file.file.filename=disk.qcow2")
    run("qemu-img", "convert", "--image-opts", opts, "-O", "raw", path)


def layout(work, capacity, installed):
    header = work / "gpt"
    tail = work / "backup"
    extract(header, 0, 34)
    extract(tail, capacity // 512 - 33, 33)
    with header.open("r+b") as stream:
        stream.seek(capacity - tail.stat().st_size)
        stream.write(tail.read_bytes())
    run("sfdisk", "--verify", header)
    table = json.loads(run("sfdisk", "--json", header))["partitiontable"]
    parts = [(part["start"], part["size"], part["type"]) for part in table["partitions"]]
    if (table["label"] != "gpt" or table["id"].lower() != installed["installation_uuid"]
            or parts != [(2048, 2048, "21686148-6449-6E6F-744E-656564454649"),
                         (ESP_START, ESP_SECTORS, "C12A7328-F81F-11D2-BA4B-00A0C93EC93B")]
            or installed["layout"] != 1 or installed["schema"] != 1 or installed["profile"] != "alpha"):
        raise ValueError("incompatible installation")


def verify_esp(esp, record):
    run("fsck.fat", "-n", esp)
    if run("mtype", "-i", esp, "::/installation.json") != record:
        raise ValueError("installation record mismatch")
    hashes = json.loads(record)["sha256"]
    if set(hashes) != {*STAGED, "boot/limine/limine.conf", "boot/limine/limine-bios.sys",
                       "EFI/BOOT/BOOTX64.EFI"}:
        raise ValueError("incomplete installation")
    for name, expected in hashes.items():
        copy = esp.parent / "readback"
        run("mcopy", "-i", esp, "::/" + name, copy)
        if digest(copy) != expected:
            raise ValueError(f"ESP mismatch: {name}")
        copy.unlink()


def record_tag(record):
    if record.get("build", {}).get("home"):
        return "dev-home-previous"
    if Path("pre-home-recovery.json").exists() and record != json.loads(Path("pre-home-recovery.json").read_text()):
        return "dev-pre-home"
    return TAG


def retained_tag(record, snapshots, base=None):
    base = base or record_tag(record)
    names = {item["name"] for item in snapshots}
    if base not in names:
        return base
    generation = record.get("generation", 0)
    for attempt in range(1000):
        candidate = f"{base}-g{generation}" + (f"-{attempt}" if attempt else "")
        if candidate not in names:
            return candidate
    raise ValueError("no unused recovery snapshot tag")


def recovery_tag(record):
    if not RECOVERY_SNAPSHOT.exists():
        return record_tag(record)
    saved = json.loads(RECOVERY_SNAPSHOT.read_text())
    if (saved.get("generation") != record.get("generation")
            or saved.get("build_id") != record.get("build", {}).get("id")
            or not isinstance(saved.get("tag"), str)
            or not saved["tag"].startswith("dev-")
            or len(saved["tag"]) > 100
            or not all(char.isalnum() or char == "-" for char in saved["tag"])):
        raise ValueError("recovery snapshot identity mismatch")
    return saved["tag"]


def deploy(work, capacity, recover=False):
    disk = Path("disk.qcow2")
    manifest = Path("installation.json")
    before = (RECOVERY if recover else manifest).read_bytes()
    installed = json.loads(before)
    layout(work, capacity, installed)
    esp = work / "esp"
    if recover:
        publish(PENDING, before)
        run("qemu-img", "snapshot", "-a", recovery_tag(installed), disk)
        record = before
    else:
        build = staged()
        if build["profile"] == "alpha-minix":
            config = json.loads(Path("vm.json").read_text())
            if (config["network"] != "none" or build.get("home") or build.get("applications")
                    or installed["installation_uuid"] != os.environ.get("SUNLIGHT_MINIX_INSTALLATION")):
                raise ValueError("MINIX qualification requires the selected isolated installation")
        if shutil.disk_usage(work).free < 2 << 30:
            raise ValueError("need 2 GiB scratch and recovery space")
        extract(esp, ESP_START, ESP_SECTORS)
        verify_esp(esp, before)
        if installed.get("build") == build and all(
                installed["sha256"][key] == value for key, value in build["sha256"].items()):
            print("unchanged", build["id"])
            return
        changed = {name: path for name, path in STAGED.items()
                   if installed["sha256"][name] != build["sha256"][name]}
        installed.update(build=build, generation=installed.get("generation", 0) + 1,
                         build_iso_sha256=None)
        installed["sha256"].update(build["sha256"])
        record = (json.dumps(installed, indent=2) + "\n").encode()
        (work / manifest).write_bytes(record)
        original = work / "original"
        shutil.copyfile(esp, original)
        for name, path in {**changed, manifest.name: work / manifest}.items():
            run("mcopy", "-o", "-i", esp, path, "::/" + name)
        verify_esp(esp, record)
        snapshots = json.loads(run("qemu-img", "info", "--output=json", disk)).get("snapshots", [])
        tag = record_tag(json.loads(before))
        if build.get("home") and not json.loads(before).get("build", {}).get("home"):
            if RECOVERY.exists():
                publish(Path("pre-home-recovery.json"), RECOVERY.read_bytes())
            tag = "dev-pre-home"
        tag = retained_tag(json.loads(before), snapshots, tag)
        run("qemu-img", "snapshot", "-c", tag, disk)
        publish(RECOVERY, before)
        publish(RECOVERY_SNAPSHOT, (json.dumps({
            "tag": tag,
            "generation": json.loads(before).get("generation"),
            "build_id": json.loads(before).get("build", {}).get("id"),
        }, indent=2) + "\n").encode())
        publish(PENDING, before)
        commands = []
        with original.open("rb") as old, esp.open("rb") as new:
            while data := new.read(4 << 20):
                offset = ESP_START * 512 + old.tell()
                if old.read(len(data)) != data:
                    chunk = work / str(offset)
                    chunk.write_bytes(data)
                    commands.extend(["-c", f"write -q -s {chunk} {offset} {len(data)}"])
        run("qemu-io", "-f", "qcow2", *commands, "-c", "flush", disk)
    run("qemu-img", "check", disk)
    extract(esp, ESP_START, ESP_SECTORS)
    verify_esp(esp, record)
    publish(manifest, record)
    PENDING.unlink()
    print("verified generation", installed.get("generation", 0))
