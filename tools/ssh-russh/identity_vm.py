"""Isolated SSH-2A development guest. No system or developer disk."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import uuid


def provision(disk):
    subprocess.run(["mkfs.fat", "-F", "32", "-n", "SUNSTATE", "-C", disk, "65536"],
                   check=True, stdout=subprocess.DEVNULL)
    subprocess.run(["mcopy", "-i", disk, "-", "::SSHKEY.BIN"], input=bytes(512), check=True)


def boot(build, output, disk, binding, pin, readonly=False):
    output.mkdir()
    config = Path("limine.conf").read_text() + f"    cmdline: ssh_owner={binding}:{pin}\n"
    (output / "limine.conf").write_text(config)
    iso = output / "guest.iso"
    with (output / "iso.log").open("wb") as log:
        subprocess.run(["bash", "tools/make_hybrid_iso.sh", build / "kernel.elf", iso,
                        "target/limine", output], check=True, stdout=log, stderr=log)
    serial = output / "serial.log"
    args = ["qemu-system-x86_64", "-accel", "kvm", "-cpu", "host", "-m", "2048M",
            "-smp", "1", "-cdrom", iso, "-boot", "d", "-display", "none", "-monitor", "none",
            "-serial", f"file:{serial}", "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04",
            "-no-reboot", "-device", "virtio-rng-pci,disable-modern=on",
            "-netdev", "user,id=net0,restrict=on",
            "-device", "virtio-net-pci,netdev=net0,disable-modern=on"]
    if disk:
        args += ["-drive", f"file={disk},format=raw,if=none,id=state,cache=writeback"
                 + (",readonly=on" if readonly else ""),
                 "-device", "virtio-blk-pci,drive=state,disable-modern=on,addr=0xa"]
    with (output / "qemu.log").open("wb") as log:
        status = subprocess.run(args, timeout=90, stdout=log, stderr=log).returncode
    data = serial.read_text(errors="replace")
    results = re.findall(r"\[SSH2A\] (.*)", data)
    print(output.name, status, results, flush=True)
    if status != 33 or "[NATIVE-C-DONE] cases=3" not in data:
        raise RuntimeError(f"guest failed: {serial}")
    if len(re.findall(r"NATIVE-C-INET\] before=0 after=0", data)) != 3:
        raise RuntimeError("socket settlement")
    exits = re.findall(r"NATIVE-C-RESULT\] case=\d+ exit=(\d+) .*?clean=1", data)
    if exits != ["23" if line.startswith("refused ") else "0" for line in results]:
        raise RuntimeError("unexpected owner exit or cleanup failure")
    if pin != "initialize" and any(line.startswith("verified ") for line in results):
        for case in (1, 2):
            stdout = b"".join(bytes.fromhex(chunk) for chunk in re.findall(
                rf"\[NATIVE-C-STREAM\] case={case} fd=1 hex=([a-f0-9]+)", data))
            if b"[SSH1G] protocol lifecycle PASS" not in stdout:
                raise RuntimeError("incomplete protocol lifecycle")
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    args.output.mkdir(parents=True)
    with tempfile.TemporaryDirectory(prefix="ssh2a-") as temp:
        pins = []
        for name in ("first", "second"):
            disk = Path(temp) / name
            provision(disk)
            binding = uuid.uuid4().hex + uuid.uuid4().hex
            def run(label, pin, instance=binding):
                return boot(args.build, args.output / (name + label), disk, instance, pin)
            created = run("-init", "initialize")
            if len(created) != 3 or created[0] != "denied" or created[2] != "refused Occupied":
                raise RuntimeError("initialization or exclusive publication")
            pin = created[1].removeprefix("verified ")
            if not re.fullmatch(r"SHA256:[A-Za-z0-9+/]{43}", pin) or pin in pins:
                raise RuntimeError("fingerprint")
            pins.append(pin)
            for number in range(5 if name == "first" else 1):
                if run(f"-boot-{number}", pin) != ["denied", "verified " + pin, "verified " + pin]:
                    raise RuntimeError("continuity")
            if run("-clone", pin, uuid.uuid4().hex * 2) != ["denied"] + ["refused Binding"] * 2:
                raise RuntimeError("clone accepted")
        (args.output / "results.json").write_text(json.dumps(dict(
            fingerprints=pins, kernel=hashlib.sha256((args.build / "kernel.elf").read_bytes()).hexdigest()
        ), indent=2) + "\n")


if __name__ == "__main__":
    main()
