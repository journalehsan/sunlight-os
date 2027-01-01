"""Observe consecutive boots on the networkless installed storage qualification overlay."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

sys.path.insert(0, str(Path.cwd() / "tools"))
from test_run_dialog import Guest
from test_storage_dma_01a import login, command

STAGES = {
    "first": "[CPU-ID] logical=0",
    "kernel": "[BOOT] entering common kernel initialization",
    "storage": "retained parent=3 queue=",
    "scheduler": "[PROC] Entering scheduler",
    "tty": "Login screen ready",
    "registered": "Registered as 'vfs'",
    "root": "VFS namespace ready before service spawn",
    "fixture": "[VFS-LIFECYCLE] isolated channel",
    "open": "[SE] begin 1 ",
    "fstab": "[FSTAB] boot apply complete",
    "failed": "[FSTAB] REQUIRED FAILURE",
    "session": "[SESSION-CONFIG] ELIGIBLE_BUNDLES PASS",
}


def run(args, folder):
    folder.mkdir()
    guest = Guest(args.dev)
    if guest.serial.exists():
        guest.serial.rename(folder / "previous")
    start = time.monotonic()
    times = {}
    log = ""
    with (folder / "qemu.log").open("xb") as output:
        machine = subprocess.Popen(args.launch, cwd=args.dev, stdout=output, stderr=output)
    try:
        until = start + 120
        size = 0
        while time.monotonic() < until:
            if machine.poll() is not None:
                raise RuntimeError("Early QEMU exit")
            if guest.serial.exists() and guest.serial.stat().st_size != size:
                log = guest.log()
                size = guest.serial.stat().st_size
                ms = round(1000 * (time.monotonic() - start))
                for key, marker in STAGES.items():
                    if marker in log:
                        times.setdefault(key, ms)
                if "session" in times or "failed" in times:
                    break
            time.sleep(.025)
        (folder / "times.json").write_text(json.dumps(times))
        blocks = guest.qmp("query-block")
        (folder / "blocks.json").write_text(json.dumps(blocks))
        version = subprocess.check_output(["./tools/vm/dev.sh", "version"])
        (folder / "version.json").write_bytes(version)
        v = json.loads(version)
        assert v["generation"] == args.generation
        assert v["running"] == v["expected"] == v["installed"] and not v["running"]["dirty"]
        assert f"media=0 installation={args.installation}" in log
        if "failed" in times:
            raise RuntimeError("Required storage failure")
        assert set(STAGES) - times.keys() == {"failed"}, times
        assert "root stat reply validated=true errno=0" in log
        assert times["fixture"] <= times["scheduler"] and "first OPEN expired" not in log
        assert "mounts=2 budget=3221215464" in log and "retired=10007" in log
        if args.mode != "probe":
            login(guest, machine)
            guest.wait("shell cap lookup succeeded")
            times["shell"] = round(1000 * (time.monotonic() - start))
            for line in ["storagectl mount 4 /mnt/minix-test", "storagectl minix 4 check",
                         "storagectl minix 4 detach", "storagectl mounts"]:
                offset = len(guest.log())
                command(guest, line)
                guest.wait(re.escape("[TTY]  exit: " + line + " -> 0"), offset, 40)
            assert "verified keep bytes=18" in guest.log()
            assert "service_rows=0 refs=0 stat_slots=0 file_slots=0 detached=0 closes=0" in guest.log()[offset:]
            assert "mount_handles: 0, inode_references: 0" in guest.log()
            assert "storagectl mounts -> <empty>" in guest.log()
            if args.mode == "desktop":
                offset = len(guest.log())
                command(guest, "exit")
                time.sleep(.5)  # QMP input pacing while TTY repaints after exit
                login(guest, machine, console=False)
                times["desktop"] = round(1000 * (time.monotonic() - start))
        print(folder.name, times, flush=True)
    finally:
        (folder / "times.json").write_text(json.dumps(times))
        if machine.poll() is None:
            guest.qmp("system_powerdown")
            try:
                machine.wait(timeout=45)
            finally:
                (folder / "serial").write_bytes(guest.serial.read_bytes())
    log = guest.log()
    assert machine.returncode == 0 and "[ACPI] Writing S5" in log
    assert "pre-S5 descriptions=0 refs=0" in log and "settlement confirmed before ACPI S5" in log
    assert "pending_blocks=0 transport_pending=false mapping_users=Some(0) flush_pending=false retained_data=0 unresolved=false" in log
    (folder / "pass").touch()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("installation")
    parser.add_argument("generation", type=int)
    parser.add_argument("mode", choices=["probe", "tty", "desktop"])
    parser.add_argument("count", type=int)
    parser.add_argument("launch", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    args.dev = Path(os.environ["SUNLIGHT_VM_DIR"]).resolve() / "dev"
    assert args.dev.parent.name.startswith(".vfs-lifecycle-01.bootstorage")
    assert json.loads((args.dev / "installation.json").read_text())["installation_uuid"] == args.installation
    assert json.loads((args.dev / "vm.json").read_text())["network"] == "none"
    args.output.mkdir()
    for i in range(1, args.count + 1):
        run(args, args.output / str(i))
