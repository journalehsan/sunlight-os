"""Build inside a fresh private staging directory supplied by vm.py."""
import datetime
import hashlib
import json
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


def assemble(stage, capacity, identity, tree):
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
    disk = stage / "disk.qcow2"
    run("qemu-img", "convert", "-f", "raw", "-O", "qcow2", raw, disk)
    run("qemu-img", "check", "-f", "qcow2", disk)
    run("qemu-img", "compare", "-f", "raw", "-F", "qcow2", raw, disk)
    return disk
