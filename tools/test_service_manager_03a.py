#!/usr/bin/env python3
"""Matched release and exact-reap timezone pilot on disposable QEMU guests."""

import argparse
from collections import Counter
import mmap
from pathlib import Path
import re
import struct
import subprocess
import time

from storage_dma_01a_census import Census
from test_storage_dma_01a import (boot_ready, command, image_digest, launch, login,
                                 prepare_image, shutdown, wait, write_json)
from test_uac_gui import disposable_disk


class LifecycleCensus(Census):
    def __init__(self, guest, symbols, layout):
        super().__init__(guest, symbols, layout)
        symbol = subprocess.check_output(["nm", "-n", symbols], text=True)
        self.frame_owner = int(re.search(r"(?m)^([0-9a-f]+) d .*pmm11FRAME_OWNER$", symbol)[1], 16)

    def snapshot(self, ram_file):
        self.guest.qmp("stop")
        try:
            tasks = self.tasks()
            result = self.telemetry()
            result["host_monotonic_ns"] = time.monotonic_ns()
            result["resources"] = self.resources()
            page_size = 4096
            with ram_file.open("rb") as stream, mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as ram:
                def translate(address):
                    response = self.guest.qmp("human-monitor-command",
                                              **{"command-line": f"gva2gpa {address:#x}"})
                    return int(response.strip().split()[-1], 16)

                owners = translate(self.frame_owner)
                last = (len(ram) // page_size - 1) * 4
                assert translate(self.frame_owner + last) == owners + last

                def walk(page, level):
                    high = 256 if level == 3 else 512
                    for entry in struct.unpack_from("<512Q", ram, page)[:high]:
                        if entry & 5 != 5:
                            continue
                        physical = entry & 0x000ffffffffff000
                        if level and not entry & 128:
                            yield from walk(physical, level - 1)
                        else:
                            yield from range(physical, physical + (1 << (12 + level * 9)), page_size)

                spaces = {root: set(walk(root, 3)) for root in {
                    task["address_space_root"] for task in tasks.values()}}
                references = Counter(frame for pages in spaces.values() for frame in pages)
                selected = ("init", "sunlightd", "timezone_service", "audiod")
                for pid, task in tasks.items():
                    if task["name"] not in selected:
                        continue
                    frames = spaces[task["address_space_root"]]
                    task["private_physical_kib"] = 4 * sum(
                        references[frame] == 1 and frame < len(ram)
                        and struct.unpack_from("<I", ram, owners + frame // 1024)[0] == (7 << 24) + pid
                        for frame in frames)
                    task["cross_space_shared_kib"] = 4 * sum(references[frame] > 1 for frame in frames)
                    task["mapped_kib"] = 4 * len(frames)
            result["address_spaces"] = len(spaces)
            result["process_count"] = len(tasks)
            result["distinct_user_frames"] = len(references)
            result["tasks"] = {pid: task for pid, task in tasks.items() if task["name"] in selected}
            return result
        finally:
            self.guest.qmp("cont")


def boot_timing(guest, machine, started):
    markers = {
        "init": r"init process started",
        "manager_register": r"Registered as 'sunlightd'",
        "timezone_spawn": r"spawned timezone_service pid=",
        "timezone_register": r"Registered as 'tz'",
        "memorydb_register": r"registered wiseowl.memorydb.v1",
        "autostart_drained": r"Autostart queue drained",
        "login_screen": r"Login screen ready",
    }
    result = {}
    while time.monotonic() - started < 120:
        log = guest.log()
        tick = round((time.monotonic() - started) * 1000)
        for key, pattern in markers.items():
            if key not in result and re.search(pattern, log):
                result[key] = tick
        if len(result) == len(markers) or "KERNEL PANIC" in log or machine.poll() is not None:
            break
        time.sleep(0.015)
    return result


def pilot(guest, machine, cycles):
    offset = len(guest.log())
    command(guest, f"/mnt/SM03A.ELF {cycles}")
    marker = wait(guest, machine, r"SM03A (?:PILOT PASS|FAIL \d+)", offset, timeout=150)
    assert marker[0] == "SM03A PILOT PASS", marker[0]
    wait(guest, machine, r"process_reaped pid=\d+ name='SM03A.ELF'", offset)
    log = guest.log()
    delta = log[offset:]
    assert delta.count("SM03A RESTART PASS") == cycles
    spawned = list(re.finditer(r"\[SUNLIGHTD\] spawned timezone_service pid=(\d+)", log))
    ready = list(re.finditer(r"timezone ready pid=(\d+) generation=(\d+) ready_ms=(\d+)", log))
    reaped = list(re.finditer(r"timezone reaped pid=(\d+) generation=(\d+) private_frames=(\d+) page_tables=(\d+) exit=(\d+)", log))
    assert len(spawned) == len(ready) == cycles + 1 and len(reaped) == cycles
    assert len({match[1] for match in spawned}) == cycles + 1
    for before, dead, replacement in zip(ready, reaped, spawned[1:]):
        assert before.groups()[:2] == dead.groups()[:2]
        assert before.start() < dead.start() < replacement.start()
    assert all(spawn.groups()[0] == reported.groups()[0] for spawn, reported in zip(spawned, ready))
    return {
        "cycles": cycles,
        "ready": [list(map(int, match.groups())) for match in ready],
        "reaped": [list(map(int, match.groups())) for match in reaped],
    }


def manager_loss(guest, machine):
    boot = guest.log()
    pid = int(re.search(r"\[SUNLIGHTD\] Starting[^\n]*\n\[CAP\] Created endpoint \d+ for pid=(\d+)", boot)[1])
    mark = len(boot)
    command(guest, f"kill -9 {pid}")
    wait(guest, machine, rf"process_reaped pid={pid} name='sunlightd'", mark)
    wait(guest, machine, r"sunlightd recovery blocked; reconcile survivors before restart", mark)
    command(guest, "date")
    date = wait(guest, machine, r"\[TTY\]  cmd: date -> (?![^\n]* UTC )[^\n]+", mark)
    time.sleep(5)
    log = guest.log()[mark:]
    assert "for path=/sbin/sunlightd" not in log
    assert "spawned timezone_service" not in log and "name='timezone_service'" not in log
    return {"manager_pid": pid, "survivor_reply": date[0], "successor_launches": 0}


def run(args):
    work = args.work
    work.mkdir()
    state, aux = work / "state.raw", work / "aux.raw"
    ram = work / "memory"
    result = {"status": "FAIL", "boot": args.source, "memory_mib": args.memory, "vcpus": args.cpus,
              "accelerator": args.accelerator, "iso_sha256": image_digest(args.iso)}
    try:
        disk, install = disposable_disk(args.iso, work) if args.source == "disk" else (None, "none")
        prepare_image(state, "SUNSTATE")
        prepare_image(aux, "SUNAUX")
        if args.cycles:
            subprocess.run(["mcopy", "-i", aux, args.probe, "::/SM03A.ELF"], check=True)
        with (work / "qemu.log").open("wb") as trace:
            start = time.monotonic()
            guest, machine = launch(work, args.iso, disk, state, aux, args.cpus, args.memory,
                                    args.accelerator, trace, fixture_ram=ram if args.symbols else None)
            with machine:
                try:
                    result["boot_markers_host_ms"] = boot_timing(guest, machine, start)
                    boot_ready(guest, machine, args.cpus)
                    assert f"[BOOT-SOURCE] media={int(disk is None)} installation={install}" in guest.log()
                    login(guest, machine)
                    census = LifecycleCensus(guest, args.symbols, args.layout) if args.symbols else None
                    if census:
                        time.sleep(args.settle)
                        result["idle_start"] = census.snapshot(ram)
                        time.sleep(args.interval)
                        result["idle_end"] = census.snapshot(ram)
                    if args.cycles:
                        result["pilot"] = pilot(guest, machine, args.cycles)
                    if args.manager_loss:
                        result["manager_loss"] = manager_loss(guest, machine)
                    if census and args.cycles:
                        result["settled"] = census.snapshot(ram)
                        before, after = result["idle_end"], result["settled"]
                        assert sum(task["name"] == "timezone_service" for task in after["tasks"].values()) == 1
                        for key in ("endpoints", "capabilities", "shared_regions", "vfs_caps",
                                    "auth_session_grants", "account_grants"):
                            assert before["resources"]["broker_entries"][key] == after["resources"]["broker_entries"][key], key
                    result["shutdown"] = shutdown(guest, machine, True, 2)
                    result["status"] = "PASS"
                finally:
                    if machine.poll() is None:
                        machine.terminate()
                        try:
                            machine.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            machine.kill()
    except Exception as error:
        result["error"] = repr(error)
        raise
    finally:
        ram.unlink(missing_ok=True)
        write_json(work / "result.json", result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--source", choices=("live", "disk"), default="live")
    parser.add_argument("--accelerator", choices=("kvm", "tcg"), default="kvm")
    parser.add_argument("--cpus", type=int, choices=(1, 4), default=1)
    parser.add_argument("--memory", type=int, choices=(512, 2048), default=2048)
    parser.add_argument("--cycles", type=int, choices=range(51), default=0)
    parser.add_argument("--manager-loss", action="store_true")
    parser.add_argument("--probe", type=Path)
    parser.add_argument("--symbols", type=Path)
    parser.add_argument("--layout", type=Path)
    parser.add_argument("--interval", type=float, default=15)
    parser.add_argument("--settle", type=float, default=3)
    args = parser.parse_args()
    if (args.cycles and not args.probe) or bool(args.symbols) != bool(args.layout):
        parser.error("cycles require --probe; --symbols and --layout must be paired")
    args.iso, args.work = args.iso.resolve(), args.work.resolve()
    run(args)
