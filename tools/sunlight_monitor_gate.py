"""Capture native scanout and matched host CPU samples on a disposable desktop."""
import argparse
import json
import os
from pathlib import Path
import time
from desktop_tty_ux_gate import Guest
from test_sunlight_files_ui_01 import Memory
from test_sunlight_files_ui_01a import Telemetry


def measure(guest, label, duration):
    def ticks():
        fields = Path(f"/proc/{guest.process.pid}/stat").read_text().split()
        return int(fields[13]) + int(fields[14])
    if guest.meter:
        time.sleep(2.1)
        initial_guest = guest.meter.sample()
    start = time.monotonic()
    initial = ticks()
    time.sleep(duration)
    elapsed = time.monotonic() - start
    percent = 100 * (ticks() - initial) / os.sysconf("SC_CLK_TCK") / elapsed
    sample = dict(page=label, seconds=elapsed, host_cpu=percent)
    if guest.meter:
        final = guest.meter.sample()
        sample["tasks"] = len(final["tasks"])
        sample["tracked_mib"] = guest.memory.sample()["tracked_mib"]
        for key, task in final["tasks"].items():
            if task["name"] == "sunlight-tasks" and key in initial_guest["tasks"]:
                interval = final["sample_ns"] - initial_guest["sample_ns"]
                runtime = task["cpu_ns"] - initial_guest["tasks"][key]["cpu_ns"]
                if interval > 0 and runtime >= 0:
                    sample.update(guest_percent_one_core=100*runtime/interval, guest_ns=interval,
                                  private_mib=task["private_bytes"]/1048576, identity=key)
    with (guest.out / "samples.jsonl").open("a") as output:
        print(json.dumps(sample), file=output)
    guest.capture(label)


def launch(guest, title, command="sunlight-tasks"):
    start = len(guest.read())
    guest.key("meta_l", "r")
    guest.visible_pid("Run", start)
    guest.type(command)
    guest.key("ret")
    return guest.visible_pid(title, start)


def checkpoint(guest, cycle, pid):
    if not guest.meter:
        return
    time.sleep(2.1)
    tasks = guest.meter.sample()["tasks"]
    if any(task["name"] == "sunlight-tasks" for task in tasks.values()):
        raise RuntimeError(f"Monitor still present after cycle {cycle}")
    sample = dict(cycle=cycle, pid=pid, tasks=len(tasks),
                  tracked_mib=guest.memory.sample()["tracked_mib"])
    with (guest.out / "settlement.jsonl").open("a") as output:
        print(json.dumps(sample), file=output)


def run(guest, args):
    guest.wait("[TTY]  Login screen ready", timeout=120)
    guest.wait("[SESSION-FOUNDATION] SERVICE_READY PASS")
    guest.key("ret")
    guest.type("root")
    guest.key("ret")
    guest.wait("[SESSION] switched to F2 GraphicalDesktop")
    welcome = guest.wait_match(
        r"Welcome to SunlightOS phase=window_visible_on_screen[^\r\n]* pid=(\d+)"
        r"|\[SESSION-CONFIG\] welcome not in catalog")
    if welcome[1]:
        guest.key("alt", "f4")
        guest.wait_app_closed(int(welcome[1]))
    measure(guest, "desktop", args.seconds)
    title = "Tasks Monitor" if args.baseline else "Sunlight System Monitor"
    if args.menu:
        start = len(guest.read())
        guest.click(*guest.launcher())
        guest.type("system monitor")
        guest.capture("start-menu")
        guest.key("ret")
        pid = guest.visible_pid(title, start)
    else:
        pid = launch(guest, title)
    measure(guest, "original" if args.baseline else "overview", args.seconds)
    if args.resize:
        guest.click(1210, 72)
        guest.capture("maximized")
        guest.key("ctrl", "4")
        if "paused" in guest.capture("maximized-cpu").lower():
            raise RuntimeError("Maximize clicked through to the pause control")
        guest.click(1200, 96)
        if "paused" not in guest.capture("maximized-paused").lower():
            raise RuntimeError("Maximized pause control did not respond")
        guest.click(1200, 96)
        if "paused" in guest.capture("maximized-resumed").lower():
            raise RuntimeError("Maximized resume control did not respond")
    if args.minimize:
        guest.click(1186, 72)
        measure(guest, "minimized", args.seconds)
        if args.minimize == "shutdown":
            guest.request("system_powerdown")
            guest.process.wait(timeout=55)
            return
        guest.click(797, 771)
        assert "system monitor" in guest.capture("restored").lower()
    if args.workload:
        guest.key("ctrl", "5")
        guest.key("ctrl", "f")
        guest.type("wiseowl-memoryd")
        guest.key("right")
        guest.capture("filtered-dependencies")
        guest.key("esc")
        guest.key("ctrl", "4")
        guest.capture("before-launch")
        files = launch(guest, "Sunlight Files", "sunlight-files")
        guest.capture("files-running")
        guest.key("alt", "tab")
        guest.capture("cpu-launch")
        guest.key("ctrl", "1")
        guest.capture("overview-launch")
        guest.key("ctrl", "2")
        guest.capture("applications-launch")
        guest.key("alt", "tab")
        guest.key("alt", "f4")
        guest.wait_app_closed(files)
        guest.key("ctrl", "4")
        guest.capture("after-launch")
    if args.tour:
        for name, key in [("applications", "2"), ("processes", "3"), ("cpu", "4"),
                          ("memory", "right"), ("network", "right"), ("services", "5"),
                          ("dependencies", "right"), ("system", "6"), ("settings", "7"),
                          ("light", "t"), ("paused", "p")]:
            if key == "right":
                guest.key(key)
            else:
                guest.key("ctrl", key)
            if name == "light":
                guest.key("ctrl", "1")
            measure(guest, name, args.seconds if name not in
                    ("system", "settings", "light", "dependencies", "network") else 1)
            if name == "processes":
                guest.key("down")
                guest.key("ret")
                guest.capture("properties")
                guest.key("esc")
            if name == "services":
                guest.key("down")
                guest.capture("selected")
        guest.key("ctrl", "p")
        guest.key("ctrl", "t")
        guest.key("ctrl", "minus")
        guest.key("ctrl", "4")
        guest.capture("resumed")
    if args.shutdown:
        guest.key("ctrl", {"overview": "1", "performance": "4", "services": "5", "paused": "p"}[args.shutdown])
        guest.capture("shutdown-" + args.shutdown)
        guest.request("system_powerdown")
        guest.process.wait(timeout=55)
        return
    guest.key("ctrl", "q")
    guest.wait_app_closed(pid)
    if args.cycles > 1:
        checkpoint(guest, 1, pid)
    for index in range(1, args.cycles):
        pid = launch(guest, title)
        if index == 1:
            guest.capture("reopened")
        if not args.baseline:
            for page in ("1", "3", "4", "5"):
                guest.key("ctrl", page)
        time.sleep(1.2)
        if index in (1, 9, 19, 29):
            guest.capture(f"cycle-{index+1}")
        guest.key("ctrl", "q")
        guest.wait_app_closed(pid)
        checkpoint(guest, index + 1, pid)
        print("settled", index+1, pid, flush=True)
    measure(guest, "closed", args.seconds)
    guest.request("system_powerdown")
    guest.process.wait(timeout=50)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("iso", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--bios", action="store_true")
    parser.add_argument("--tour", action="store_true")
    parser.add_argument("--cycles", type=int, default=1)
    parser.add_argument("--shutdown", choices=["overview", "performance", "services", "paused"])
    parser.add_argument("--resolution", default="1280x800")
    parser.add_argument("--network", action="store_true")
    parser.add_argument("--measure", action="store_true")
    parser.add_argument("--workload", action="store_true")
    parser.add_argument("--menu", action="store_true")
    parser.add_argument("--resize", action="store_true", help="Exercise maximize at 1280x800 via Run")
    parser.add_argument("--minimize", choices=["shutdown", "restore"])
    parser.add_argument("--accel", default="kvm")
    parser.add_argument("--seconds", type=int, default=30)
    parser.add_argument("--cpus", type=int, default=4)
    parser.add_argument("--ram", type=int, default=2048)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    guest = Guest(args.iso, args.out, accel=args.accel, ram=args.ram, cpus=args.cpus,
                  resolution=tuple(map(int, args.resolution.split("x"))), q35_dvd=not args.bios,
                  extra_qemu_args=("-netdev", "user,id=mon,restrict=on", "-device",
                                   "virtio-net-pci,netdev=mon,disable-modern=on") if args.network else (),
                  offline=not args.network, optical_firmware="" if args.bios else None, exit_on_shutdown=True)
    try:
        guest.meter = Telemetry(guest, args.iso.with_suffix(".sym")) if args.measure else None
        if args.measure:
            guest.memory = Memory(guest, args.iso.with_suffix(".sym"), args.ram)
        run(guest, args)
        if guest.process.returncode != 0 or "[SHUTDOWN] acpi_s5" not in guest.read():
            raise RuntimeError("Guest did not complete ACPI S5")
    finally:
        guest.close()
