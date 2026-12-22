#!/usr/bin/env python3
"""Replay a hashed SSH-1D ISO without attaching disks or forwarding ports."""

import argparse
import hashlib
import json
import re
import shlex
import subprocess
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path, help="guest.py output directory")
    parser.add_argument("output", type=Path)
    parser.add_argument("--accel", choices=("kvm", "tcg"), default="kvm")
    parser.add_argument("--cpus", type=int, choices=(1, 4), required=True)
    parser.add_argument("--memory", type=int, choices=(512, 2048), required=True)
    parser.add_argument("--timeout", type=int, default=180)
    network = parser.add_mutually_exclusive_group()
    network.add_argument("--restrict-net", action="store_true")
    network.add_argument("--no-network", action="store_true")
    parser.add_argument("--expect-exits", type=int, nargs="+", default=[0])
    parser.add_argument("--marker", default="[SSH1D] PASS")
    args = parser.parse_args()
    iso = (args.build / "guest.iso").resolve()
    with iso.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    expected = (args.build / "iso-sha256.log").read_text().strip()
    if digest != expected:
        parser.error("ISO digest differs from build evidence")
    args.output.mkdir(parents=True, exist_ok=False)
    serial = args.output / "serial.log"
    argv = [
        "qemu-system-x86_64", "-accel", args.accel, "-cpu", "host" if args.accel == "kvm" else "max",
        "-m", f"{args.memory}M", "-smp", str(args.cpus), "-cdrom", str(iso),
        "-boot", "d", "-display", "none", "-monitor", "none", "-serial", f"file:{serial}",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-no-reboot",
        "-device", "virtio-rng-pci,disable-modern=on",
    ]
    if args.no_network:
        argv += ["-nic", "none"]
    else:
        netdev = "user,id=net0" + (",restrict=on" if args.restrict_net else "")
        argv += ["-netdev", netdev, "-device", "virtio-net-pci,netdev=net0,disable-modern=on"]
    with (args.output / "qemu.log").open("w") as log:
        log.write(f"$ {shlex.join(argv)}\niso_sha256={digest}\n")
        log.flush()
        try:
            exit_code = subprocess.run(argv, stdout=log, stderr=log, timeout=args.timeout).returncode
        except subprocess.TimeoutExpired:
            exit_code = None
    output = serial.read_text(errors="replace") if serial.exists() else ""
    stdout = {}
    for case, chunk in re.findall(r"\[NATIVE-C-STREAM\] case=(\d+) fd=1 hex=([a-f0-9]+)", output):
        if len(chunk) % 2 == 0:
            stdout.setdefault(case, bytearray()).extend(bytes.fromhex(chunk))
    cases = re.findall(r"\[NATIVE-C-RESULT\] case=(\d+) exit=(\d+).*?clean=(\d+)", output)
    observed = [(int(index), int(code), clean) for index, code, clean in cases]
    expected_cases = [(index, code, "1") for index, code in enumerate(args.expect_exits)]
    passed = (
        exit_code == 33 and observed == expected_cases
        and f"[NATIVE-C-DONE] cases={len(expected_cases)}" in output
        and (args.marker in output or any(args.marker.encode() in data for data in stdout.values()))
        and not re.search(r"KERNEL[ _]PANIC|\[EXCEPTION\]|\[FAULT\]", output, re.I)
    )
    result = {"pass": passed, "qemu_exit": exit_code, "cases": cases, "sha256": digest}
    (args.output / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result))
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
