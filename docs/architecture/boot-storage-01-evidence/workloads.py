"""Workloads for the installed storage lab, after authenticated TTY admission."""
import json
import os
from pathlib import Path
import re
import time

from test_storage_dma_01a import command

CLEAN = "service_rows=0 refs=0 stat_slots=0 file_slots=0 detached=0 closes=0"


def execute(guest, line, timeout=60):
    offset = len(guest.log())
    command(guest, line)
    status = guest.wait(re.escape("[TTY]  exit: " + line + " -> ") + r"(\d+)", offset, timeout)
    assert status[1] == "0", line
    return guest.log()[offset:]


def fat(guest):
    execute(guest, "storagectl mount 4 /mnt/fat")
    mounts = execute(guest, "storagectl mounts")
    mid = re.search(r"mount=(\d+) device=4 protected=0 /mnt/fat", mounts)[1]
    assert "mount-id-fixture" in execute(guest, "cat /mnt/fat/keep.txt")
    execute(guest, "storagectl unmount " + mid)
    assert "storagectl mounts -> <empty>" in execute(guest, "storagectl mounts")


def readback(guest, work=()):
    execute(guest, "storagectl mount 4 /mnt/minix-test")
    for mode in work:
        execute(guest, "storagectl minix 4 " + mode, 240)
    assert "verified keep bytes=18" in execute(guest, "storagectl minix 4 check")
    detach = execute(guest, "storagectl minix 4 detach")
    assert "mount_handles: 0, inode_references: 0" in detach and "fenced: false" in detach
    inventory = execute(guest, "storagectl mounts")
    assert CLEAN in inventory and "storagectl mounts -> <empty>" in inventory
    return int(re.search(r"post-release id=\d+ shutdown=false global_handles=\d+ heap=(\d+)", detach)[1])


def endurance(guest, folder):
    pid = int((guest.directory / "qemu.pid").read_text())
    stat = Path("/proc") / str(pid) / "stat"
    start = time.monotonic()

    def sample(heap):
        fields = stat.read_text().rsplit(")", 1)[1].split()
        elapsed = time.monotonic() - start
        row = dict(seconds=elapsed, ticks=sum(map(int, fields[11:13])), hz=os.sysconf("SC_CLK_TCK"),
                   heap=heap, pid=pid, serial_bytes=guest.serial.stat().st_size)
        with (folder / "monitor.jsonl").open("a") as out:
            print(json.dumps(row), file=out)
        return elapsed

    sample(None)
    elapsed = sample(readback(guest, ["contract", "overlap"]))
    while elapsed < 900:
        elapsed = sample(readback(guest, ["overlap"]))


def warm(guest, folder, count):
    # QEMU keeps the same serial file across guest ACPI resets. Never use
    # a previous boot's markers as proof of the next generation or readiness.
    markers = [line for line in guest.log().splitlines()
               if line.startswith(("[BOOT-SOURCE]", "[DEV-BUILD]", "[DEV-RESOURCES]"))]
    assert len(markers) == 3
    for i in range(count):
        heap = readback(guest)
        offset = len(guest.log())
        start = time.monotonic()
        command(guest, "reboot")
        guest.wait("Attempting system reboot", offset, 15)
        guest.wait("ELIGIBLE_BUNDLES PASS", offset, 120)
        log = guest.log()[offset:]
        assert all(m in log for m in markers + ["Login screen ready", "boot apply complete",
                   "VFS namespace ready before service spawn", "retained parent=3", "retired=10007"])
        assert "REQUIRED FAILURE" not in log
        guest.key("ret")
        guest.type("root")
        guest.key("tab")
        guest.key("spc")
        guest.key("ret")
        guest.wait("shell cap lookup succeeded", offset, 60)
        with (folder / "warm.jsonl").open("a") as out:
            print(json.dumps(dict(cycle=i+1, previous_heap=heap, seconds=time.monotonic()-start)), file=out)
    readback(guest)
