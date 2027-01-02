#!/usr/bin/env python3
"""Hosted catalog proof and optional interactive installed DevVM qualification."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
from sunfs5b2_validate import QMP


def run(*args, env=None):
    subprocess.run(args, cwd=ROOT, check=True, env=env)


def devvm(directory, expected, deploy):
    if not directory.is_absolute():
        raise SystemExit("Require an absolute isolated SUNLIGHT_VM_DIR")
    guest = directory / "dev"
    if not all((guest / item).is_file() for item in ("disk.qcow2", "installation.json", "vm.json")):
        raise SystemExit("No installed DevVM here. No VM will be created.")
    if json.loads((guest / "vm.json").read_text())["uuid"] != expected:
        raise SystemExit("DevVM UUID mismatch")
    tool = ROOT / "tools/vm/dev.sh"
    run(tool, "status")
    if deploy:
        run(tool, "update")
    run(tool, "version")
    run(tool, "verify")
    return guest


def capture(guest, uuid, output):
    steps = [
        ("desktop", "Check existing shortcuts and Dock pins"),
        ("home", "Open Start and inspect pinned and recent entries"),
        ("all-1", "Open All Apps and inspect the first page"),
        ("all-2", "Inspect page two and any additional installed bundle pages"),
        ("search", "Search for cert and check Certificate Manager"),
        ("terminal", "Launch btop twice, inspect Terminal, then open Chronos"),
        ("group", "Open Files and two Calendar windows. Inspect Dock and Monitor"),
        ("refresh", "Focus desktop and press F5 twice. Check for duplicates"),
        ("theme", "Switch theme, check both pages, then restore original theme"),
        ("settled", "Close test windows normally. Check idle CPU, memory and processes"),
    ]
    for label, action in steps:
        input(action + ". Press Enter to capture the current guest screen. ")
        session = QMP(guest / "qmp.sock")
        try:
            if session.command("query-uuid")["return"]["UUID"] != uuid:
                raise SystemExit("Running VM identity mismatch")
            result = session.command("screendump", {"filename": str(output / (label + ".ppm"))})
            if "return" not in result:
                raise RuntimeError(result)
        finally:
            session.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--devvm", metavar="EXPECTED_UUID")
    parser.add_argument("--update", action="store_true", help="build and deploy to isolated DevVM")
    args = parser.parse_args()
    if args.update and not args.devvm:
        parser.error("--update requires --devvm")
    (ROOT / "target").mkdir(exist_ok=True)
    output = Path(tempfile.mkdtemp(dir=ROOT / "target", prefix="catalog-"))
    print("Evidence directory", output, flush=True)
    run(sys.executable, Path(__file__).with_name("check.py"), "--self-test", "--json",
        output / "inventory.json")
    run("cargo", "test", "--target", "x86_64-unknown-linux-gnu", "-p", "sunlight-vortex-shell",
        "--features", "native-svg", "--", "--test-threads=1", "--nocapture",
        env=dict(os.environ, SUNLIGHT_CATALOG_FRAMES=str(output)))
    if args.devvm:
        guest = devvm(Path(os.environ.get("SUNLIGHT_VM_DIR", "")), args.devvm, args.update)
        capture(guest, args.devvm, output)
    with (output / "SHA256SUMS").open("w") as sums:
        for path in sorted(output.iterdir()):
            if path.name != "SHA256SUMS":
                print(hashlib.sha256(path.read_bytes()).hexdigest(), " " + path.name, file=sums)


if __name__ == "__main__":
    main()
