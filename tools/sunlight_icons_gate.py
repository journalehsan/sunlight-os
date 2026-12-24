"""Run against a disposable Alpha ISO built with SUNLIGHT_ICON_VIEWER=1."""
import argparse
import json
import time
from pathlib import Path
from sunlight_monitor_gate import Guest, Memory, Telemetry, measure, checkpoint

def launch(title, command):
    start = len(guest.read())
    guest.key("meta_l", "r")
    guest.visible_pid("Run", start)
    guest.type(command)
    before = time.monotonic()
    guest.key("ret")
    pid = guest.visible_pid(title, start)
    with (args.out / "launch.jsonl").open("a") as stream:
        print(json.dumps(dict(command=command, pid=pid, seconds=time.monotonic()-before)), file=stream)
    return pid

def close(pid):
    guest.key("alt", "f4")
    guest.wait_app_closed(pid)

def run():
    guest.wait("[TTY]  Login screen ready", timeout=120)
    guest.wait("[SESSION-FOUNDATION] SERVICE_READY PASS")
    guest.key("ret")
    guest.type("root")
    guest.key("ret")
    guest.wait("[SESSION] switched to F2 GraphicalDesktop")
    welcome = guest.wait_match(r"Welcome to SunlightOS phase=window_visible_on_screen[^\r\n]* pid=(\d+)|\[SESSION-CONFIG\] welcome not in catalog")
    if welcome[1]:
        close(int(welcome[1]))
    if args.tour:
        measure(guest, "desktop", 5)
    pid = launch("Sunlight Icon Viewer", "sunlight-tasks icons")
    guest.move(30, 100)
    guest.capture("home")
    if args.tour:
        measure(guest, "viewer", 5)
        if args.inspect:
            for key, name in [("c", "id"), ("n", "name"), ("u", "usage")]:
                guest.key("ctrl", key)
                guest.capture("copy-" + name)
            for start, end, name in [(313, 352, "sidebar"), (985, 918, "inspector")]:
                guest.move(start, 375)
                guest.request("human-monitor-command", {"command-line": "mouse_button 1"})
                time.sleep(.2)
                guest.move(end, 375)
                guest.request("human-monitor-command", {"command-line": "mouse_button 0"})
                guest.capture("drag-" + name)
            guest.key("f7")
            for size in [16, 18, 20, 24]:
                guest.capture("pack-" + str(size))
                guest.key("f5")
            guest.key("ctrl", "2")
            guest.key("ctrl", "f")
            guest.type("save")
            guest.key("right")
            for size in [16, 18, 20, 24]:
                guest.capture("save-" + str(size))
                guest.key("f5")
            guest.key("esc")
            for _ in range(7):
                guest.key("f5")
            for _ in range(2):
                guest.key("f2")
        for index, name in enumerate(["symbolic", "color", "applications", "places", "devices", "mime"], 2):
            guest.key("ctrl", str(index))
            guest.capture(name)
        guest.key("ctrl", "2")
        guest.key("ctrl", "f")
        guest.type("save")
        guest.key("right")
        guest.capture("search")
        guest.key("esc")
        for name in ["outlined", "tabler", "native", "regular"]:
            guest.key("f2")
            guest.capture("gallery-" + name)
        guest.key("ctrl", "i")
        guest.key("ctrl", "b")
        guest.key("f6")
        guest.capture("list")
        guest.key("f6")
    guest.key("f3")
    guest.capture("compare-24")
    if args.tour:
        for size in [32, 48, 12, 14, 16, 18, 20]:
            guest.key("f5")
            guest.capture(f"compare-{size}")
        guest.key("f4")
        guest.capture("light-20")
        for _ in range(4):
            guest.key("pgdn")
        guest.capture("scrolled")
    close(pid)
    if args.tour:
        checkpoint(guest, 1, pid)
        pid = launch("Sunlight Icon Viewer", "sunlight-tasks icons")
        close(pid)
        checkpoint(guest, 2, pid)
        for name in ["regular", "outlined", "tabler"]:
            pid = launch("Sunlight System Monitor", "sunlight-tasks " + name)
            measure(guest, name, 5)
            for key, page in [("3", "processes"), ("5", "services")]:
                guest.key("ctrl", key)
                guest.capture(name + "-" + page)
            guest.key("ctrl", "1")
            close(pid)
            checkpoint(guest, name, pid)
        pid = launch("Sunlight Terminal", "terminal")
        guest.type("ls\n")
        guest.capture("terminal")
        close(pid)
        measure(guest, "closed", 5)
    guest.request("system_powerdown")
    guest.process.wait(timeout=50)
    if guest.process.returncode or "[SHUTDOWN] acpi_s5" not in guest.read():
        raise RuntimeError("Missing S5")

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("iso", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--tour", action="store_true")
    parser.add_argument("--inspect", action="store_true")
    parser.add_argument("--ovmf", action="store_true")
    parser.add_argument("--resolution", default="1280x800")
    parser.add_argument("--ram", type=int, default=2048)
    parser.add_argument("--cpus", type=int, default=4)
    parser.add_argument("--accel", default="kvm")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=False)
    guest = Guest(args.iso, args.out, accel=args.accel, ram=args.ram, cpus=args.cpus,
                  resolution=tuple(map(int, args.resolution.split("x"))), q35_dvd=args.ovmf,
                  offline=True, optical_firmware=None if args.ovmf else "", exit_on_shutdown=True)
    try:
        guest.meter = Telemetry(guest, args.iso.with_suffix(".sym")) if args.tour else None
        if args.tour:
            guest.memory = Memory(guest, args.iso.with_suffix(".sym"), args.ram)
        run()
    finally:
        guest.close()
