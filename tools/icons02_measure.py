"""Matched optical-only Monitor measurements. Use a fresh output directory."""
import argparse
import json
from pathlib import Path
import time
from sunlight_monitor_gate import Guest, Memory, Telemetry, checkpoint, measure

parser = argparse.ArgumentParser()
parser.add_argument("iso", type=Path)
parser.add_argument("out", type=Path)
parser.add_argument("--comparison", action="store_true")
parser.add_argument("--cycles", type=int, default=30)
parser.add_argument("--seconds", type=int, default=30)
args = parser.parse_args()
args.out.mkdir(parents=True)
guest = Guest(args.iso, args.out, accel="kvm", ram=2048, cpus=4, resolution=(1280,800),
              q35_dvd=False, offline=True, optical_firmware="", exit_on_shutdown=True)

def launch():
    start = len(guest.read())
    guest.key("meta_l", "r")
    guest.visible_pid("Run", start)
    guest.type("sunlight-tasks" + (" tabler" if args.comparison else ""))
    before = time.monotonic()
    guest.key("ret")
    pid = guest.visible_pid("Sunlight System Monitor", start)
    with (args.out / "launch.jsonl").open("a") as stream:
        print(json.dumps(dict(pid=pid, seconds=time.monotonic()-before)), file=stream)
    return pid

def snapshot(name):
    time.sleep(2.2)
    tasks = guest.meter.sample()["tasks"]
    sample = {key: task for key, task in tasks.items() if task["name"] == "sunlight-tasks"}
    (args.out / (name + ".json")).write_text(json.dumps(sample))

try:
    guest.meter = Telemetry(guest, args.iso.with_suffix(".sym"))
    guest.memory = Memory(guest, args.iso.with_suffix(".sym"), 2048)
    guest.wait("[TTY]  Login screen ready", timeout=120)
    guest.wait("[SESSION-FOUNDATION] SERVICE_READY PASS")
    guest.key("ret")
    guest.type("root")
    guest.key("ret")
    guest.wait("[SESSION] switched to F2 GraphicalDesktop")
    welcome = guest.wait_match(r"Welcome to SunlightOS phase=window_visible_on_screen[^\r\n]* pid=(\d+)|\[SESSION-CONFIG\] welcome not in catalog")
    if welcome[1]:
        guest.key("alt", "f4")
        guest.wait_app_closed(int(welcome[1]))
    checkpoint(guest, 0, None)
    for cycle in range(1, args.cycles + 1):
        pid = launch()
        if cycle == 1:
            measure(guest, "overview", args.seconds)
            snapshot("single")
            other = launch()
            snapshot("pair")
            guest.key("ctrl", "q")
            guest.wait_app_closed(other)
        for key in ("1", "3", "4", "5"):
            guest.key("ctrl", key)
        guest.key("ctrl", "1")
        guest.key("ctrl", "q")
        guest.wait_app_closed(pid)
        checkpoint(guest, cycle, pid)
    guest.request("system_powerdown")
    guest.process.wait(timeout=50)
    if guest.process.returncode or "[SHUTDOWN] acpi_s5" not in guest.read():
        raise RuntimeError("Missing S5")
finally:
    guest.close()
