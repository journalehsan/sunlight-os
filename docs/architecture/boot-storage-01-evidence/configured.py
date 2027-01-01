"""Observe consecutive boots on the networkless installed storage qualification overlay."""
import argparse
import json
import os
from pathlib import Path
import fcntl
import shlex
import subprocess
import sys
import time

sys.path.insert(0, str(Path.cwd() / "tools"))
from test_run_dialog import Guest
from test_storage_dma_01a import login, command
import workloads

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
    if args.mode == "ring":
        from ring import RingGuest
        guest = RingGuest(args.dev)
    lock = (args.dev / "running.lock").open("a")
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    if guest.serial.exists():
        guest.serial.rename(folder / "previous")
    start = time.monotonic()
    times = {}
    log = ""
    expected_stop = False
    with (folder / "qemu.log").open("xb") as output:
        machine = subprocess.Popen(args.launch, cwd=args.dev, stdout=output, stderr=output,
                                   pass_fds=(lock.fileno(),))
    try:
        until = start + 120
        size = 0
        while time.monotonic() < until:
            if machine.poll() is not None:
                raise RuntimeError("Early QEMU exit")
            if args.mode == "ring":
                guest.drain()
            if guest.serial.exists() and guest.serial.stat().st_size != size:
                log = guest.log()
                size = len(log.encode())
                ms = round(1000 * (time.monotonic() - start))
                for key, marker in STAGES.items():
                    if marker in log:
                        times.setdefault(key, ms)
                if "session" in times or "ordinary service admission stopped" in log:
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
        if args.mode == "missing":
            assert "ordinary service admission stopped" in log and "REQUIRED FAILURE" in log
            assert "Resolve" in log or "Missing" in log
            assert "optional missing" in log and "cannot open /etc/fstab" not in log
            assert "boot apply complete" not in log and "ELIGIBLE_BUNDLES" not in log
            assert "root" in times and "open" in times and "failed" in times
            assert "[FSTAB] mounted" not in log and "post-release" not in log
            # This expected denial is before powerd. Stop only the isolated
            # negative-control instance, without claiming normal shutdown.
            expected_stop = True
        elif "failed" in times:
            raise RuntimeError("Required storage failure")
        if not expected_stop:
            assert set(STAGES) - times.keys() == {"failed"}, times
        assert "root stat reply validated=true errno=0" in log
        assert log.index(STAGES["fixture"]) < log.index(STAGES["scheduler"]) and "first OPEN expired" not in log
        assert "mounts=2 budget=3221215464" in log and "retired=10007" in log
        if not expected_stop and args.mode != "probe":
            login(guest, machine)
            guest.wait("shell cap lookup succeeded")
            times["shell"] = round(1000 * (time.monotonic() - start))
            if args.mode == "required":
                assert "[FSTAB] mounted" in log and "/mnt/fat runtime=4" in log
                assert "[FSTAB] optional missing" in log
                assert "device=4" in workloads.execute(guest, "storagectl mounts")
                assert "mount-id-fixture" in workloads.execute(guest, "cat /mnt/fat/keep.txt")
            elif args.mode == "warm":
                workloads.warm(guest, folder, 10)
            elif args.mode == "endurance":
                workloads.endurance(guest, folder)
            elif args.mode == "fat":
                workloads.fat(guest)
            else:
                workloads.readback(guest)
            if args.mode in ("desktop","required"):
                offset = len(guest.log())
                command(guest, "exit")
                time.sleep(.5)  # QMP input pacing while TTY repaints after exit
                login(guest, machine, console=False)
                times["component"] = round(1000 * (time.monotonic() - start))
                guest.wait(r"\[DISPLAY\] \[SESSION\] activated", offset)
                guest.wait("Vortex Shell phase=window_visible_on_screen", offset)
                guest.wait("Vortex Shell phase=on_ready_done", offset)
                times["desktop"] = round(1000 * (time.monotonic() - start))
        print(folder.name, times, flush=True)
    finally:
        (folder / "times.json").write_text(json.dumps(times))
        if machine.poll() is None:
            guest.qmp("quit" if expected_stop else "system_powerdown")
            if args.mode == "ring":
                guest.finish()
            try:
                deadline = time.monotonic() + 45
                retried = False
                while machine.poll() is None:
                    if time.monotonic() >= deadline:
                        raise TimeoutError("no ACPI S5")
                    if args.mode != "ring" and not retried and "application_drain_refused" in guest.log():
                        (folder / "retry").touch()
                        guest.qmp("system_powerdown")
                        retried = True
                    time.sleep(.1)
            finally:
                (folder / "serial").write_bytes(guest.serial.read_bytes())
    lock.close()
    log = (folder / "serial").read_text(errors="replace")
    if expected_stop:
        assert machine.returncode == 0 and "boot apply complete" not in log
        (folder / "expected-denial").touch()
        return
    assert machine.returncode == 0 and "[ACPI] Writing S5" in log
    assert "pre-S5 descriptions=0 refs=0" in log and "settlement confirmed before ACPI S5" in log
    assert "pending_blocks=0 transport_pending=false mapping_users=Some(0) flush_pending=false retained_data=0 unresolved=false" in log
    (folder / "pass").touch()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("installation")
    parser.add_argument("generation", type=int)
    parser.add_argument("mode", choices=["probe", "tty", "desktop", "warm", "fat", "endurance", "ring", "required", "missing"])
    parser.add_argument("count", type=int)
    parser.add_argument("launch", type=Path)
    args = parser.parse_args()
    args.dev = Path(os.environ["SUNLIGHT_VM_DIR"]).resolve() / "dev"
    assert args.dev.parent.name.startswith(".vfs-lifecycle-01.bootstorage")
    assert json.loads((args.dev / "installation.json").read_text())["installation_uuid"] == args.installation
    assert json.loads((args.dev / "vm.json").read_text())["network"] == "none"
    argv = shlex.split(args.launch.read_text())
    assert argv[:4] == ["flock", "-n", "running.lock", "qemu-system-x86_64"]
    assert argv[argv.index("-nic")+1] == "none"
    assert argv[argv.index("-uuid")+1] == json.loads((args.dev / "vm.json").read_text())["uuid"]
    args.launch = argv[3:]
    assert (args.dev / "disk.qcow2").is_file() and not (args.dev / "disk.qcow2").is_symlink()
    assert json.loads((args.dev / "installation.json").read_text())["generation"] == args.generation
    args.output.mkdir()
    for i in range(1, args.count + 1):
        run(args, args.output / str(i))
