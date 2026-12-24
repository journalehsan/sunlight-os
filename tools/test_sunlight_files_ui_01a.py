#!/usr/bin/env python3
"""Measure settled Files states in alternating, disposable, matched guests."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import statistics
import time

from desktop_tty_ux_gate import Guest
from test_storage_dma_01a import prepare_image, verify_shutdown
from test_sunlight_files_ui_01 import Memory, screenshot_words, storage_files


def save(path, data):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(data, indent=2) + "\n")
    temporary.replace(path)


def boot(guest):
    guest.wait("Login screen ready", timeout=180)
    guest.wait("SERVICE_READY PASS")
    guest.key("ret")
    guest.type("root")
    guest.key("ret")
    guest.wait("[SESSION] switched to F2 GraphicalDesktop")
    welcome = guest.wait_match(
        r"Welcome to SunlightOS phase=window_visible_on_screen[^\r\n]* pid=(\d+)"
        r"|\[SESSION-CONFIG\] welcome not in catalog")
    if welcome[1]:
        guest.key("alt", "f4")
        guest.wait_reaped(int(welcome[1]))
    guest.wait_match(r"wallpaper decode ok|WALLPAPER.*swap_ms=")


def launch(guest, command="sunlight-files", title="Sunlight Files"):
    offset = len(guest.read())
    guest.key("meta_l", "r")
    guest.visible_pid("Run", offset)
    time.sleep(.45)
    guest.type(command)
    guest.key("ret")
    visible = guest.wait_match(
        rf"launch\[(\d+)\].* {re.escape(title)} phase=window_visible_on_screen[^\n]* pid=(\d+)",
        offset, timeout=60)
    pid = int(visible[2])
    guest.wait_match(rf"launch\[{visible[1]}\].* phase=on_ready_done[^\n]* pid={pid}\b", offset)
    phases = {}
    for phase, elapsed in re.findall(
            rf"launch\[{visible[1]}\].*? phase=(\w+) timestamp_ms=\d+ delta=(\d+)ms",
            guest.read()[offset:]):
        phases[phase] = int(elapsed)
    return pid, phases


def close(guest, pid):
    guest.key("ctrl", "q")
    guest.wait_app_closed(pid)


def storage_args(directory, names=("state", "aux")):
    result = []
    for slot, name in enumerate(names, start=10):
        result.extend(["-drive", f"file={directory / (name + '.raw')},format=raw,if=none,id={name}",
                       "-device", f"virtio-blk-pci,drive={name},disable-modern=on,addr={slot:#x}"])
    return result


def idle(guest, seconds):
    def counters():
        now = time.monotonic_ns()
        stat = Path(f"/proc/{guest.process.pid}/stat").read_text().rsplit(") ", 1)[1].split()
        return now, int(stat[11]) + int(stat[12])

    start, before = counters()
    time.sleep(seconds)
    end, after = counters()
    elapsed = (end - start) / 1e9
    return {"wall_seconds": elapsed, "qemu_cpu_seconds": (after - before) / os.sysconf("SC_CLK_TCK"),
            "host_percent_one_core": 100 * (after - before) / (elapsed * os.sysconf("SC_CLK_TCK"))}


def click_word(guest, capture, label):
    word = next(word for word in screenshot_words(guest, capture)
                if re.fullmatch(label, word["text"], re.I))
    guest.click(int(word["left"]) + int(word["width"]) // 2,
                int(word["top"]) + int(word["height"]) // 2)


def run(iso, directory, candidate, options):
    directory.mkdir()
    for name, label in [("state", "SUNSTATE"), ("aux", "UIFIXTURE")]:
        prepare_image(directory / f"{name}.raw", label)
    storage_files(directory)
    guest = Guest(iso, directory, accel="kvm", offline=True, ram=2048, cpus=2,
                  optical_firmware="", resolution=(1280, 720), q35_dvd=True,
                  extra_qemu_args=storage_args(directory), exit_on_shutdown=True)
    results = {"candidate": candidate, "iso": str(iso), "windows": {}, "launches": []}

    def record():
        save(directory / "checks.json", results)

    def open_files(command="sunlight-files"):
        pid, phases = launch(guest, command)
        results["launches"].append({"pid": pid, "command": command, "phases_ms": phases})
        record()
        return pid

    def measure(state, pid=0):
        time.sleep(options.settle)
        results["windows"][state] = {**idle(guest, options.seconds),
                                      "memory": memory.sample(pid)}
        record()

    try:
        memory = Memory(guest, iso.with_suffix(".sym"), 2048)
        boot(guest)
        if "desktop" in options.states:
            measure("desktop")
        pid = open_files()
        if "visible" in options.states:
            assert "Places" in guest.capture("files-home")
            measure("visible_mounted_home", pid)
        if candidate and "sidebar" in options.states:
            guest.key("ctrl", "b")
            assert "Places" not in guest.capture("files-hidden")
            measure("sidebar_hidden", pid)
            guest.key("ctrl", "b")
            guest.key("tab")
            guest.key("end")
            guest.key("home")
            if "Places" in guest.capture("places-before-collapse"):
                guest.key("ret")
            guest.key("home")
            guest.key("down")
            guest.key("ret")
            collapsed = guest.capture("drives-collapsed")
            assert "Drives" in collapsed, collapsed
            measure("drives_collapsed", pid)
        close(guest, pid)
        if "image" in options.states:
            pid = open_files("sunlight-files /mnt")
            click_word(guest, "image-directory", r"IMAGE\.PNG[.]?")
            assert "PNG" in guest.capture("image-preview")
            measure("image_directory_preview", pid)
            close(guest, pid)
        for _ in range(options.cycles):
            close(guest, open_files())
        if "closed" in options.states:
            measure("closed_after_cycles")
        offset = len(guest.read())
        guest.request("system_powerdown")
        class Adapter:
            log = guest.read
        results["shutdown"] = verify_shutdown(Adapter(), guest.process, offset, 2)
    except Exception as error:
        results["error"] = str(error) or type(error).__name__
        raise
    finally:
        record()
        guest.close()


def summary(out, pairs):
    def stats(values):
        return {"n": len(values), "median": statistics.median(values),
                "range": [min(values), max(values)], "stdev": statistics.stdev(values)
                if len(values) > 1 else None, "samples": values}

    samples = {}
    for pair in pairs:
        for state in set(pair["baseline"]["windows"]) | set(pair["candidate"]["windows"]):
            for key, row in pair.items():
                window = row["windows"].get(state)
                if window is not None:
                    samples.setdefault(state, {}).setdefault(key, []).append(
                        window["host_percent_one_core"])
            before = pair["baseline"]["windows"].get(state)
            after = pair["candidate"]["windows"].get(state)
            if before is not None and after is not None:
                samples[state].setdefault("paired_delta", []).append(
                    after["host_percent_one_core"] - before["host_percent_one_core"])
    save(out / "summary.json", {state: {key: stats(values) for key, values in data.items()}
                                for state, data in samples.items()})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--pairs", type=int, default=5)
    parser.add_argument("--seconds", type=float, default=60)
    parser.add_argument("--settle", type=float, default=8)
    parser.add_argument("--cycles", type=int, default=2)
    parser.add_argument("--states", nargs="+", default=["desktop", "visible", "image", "closed"],
                        choices=("desktop", "visible", "image", "sidebar", "closed"))
    options = parser.parse_args()
    out = options.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    images = {"baseline": options.baseline.resolve(), "candidate": options.candidate.resolve()}
    save(out / "configuration.json", {
        "options": vars(options) | {key: str(getattr(options, key))
                                    for key in ("baseline", "candidate", "out")},
        "images": {key: hashlib.file_digest(path.open("rb"), "sha256").hexdigest()
                   for key, path in images.items()}})
    pairs = []
    for number in range(1, options.pairs + 1):
        order = list(images) if number % 2 else list(reversed(images))
        pair = {}
        for key in order:
            directory = out / f"{number:02d}-{key}"
            print(f"Pair {number}: {key}", flush=True)
            run(images[key], directory, key == "candidate", options)
            pair[key] = json.loads((directory / "checks.json").read_text())
        pairs.append(pair)
        summary(out, pairs)


if __name__ == "__main__":
    main()
