#!/usr/bin/env python3
"""Measure settled Files states in alternating, disposable, matched guests."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import statistics
import struct
import subprocess
import time

from desktop_tty_ux_gate import Guest
from test_storage_dma_01a import prepare_image, verify_shutdown
from test_sunlight_files_ui_01 import Memory, partitioned_aux, screenshot_words, storage_files


def save(path, data):
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(data, indent=2) + "\n")
    temporary.replace(path)


def boot(guest):
    guest.wait("Login screen ready", timeout=180)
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
        rf"launch\[\d+\].* {re.escape(title)} phase=window_visible_on_screen timestamp_ms=(\d+)[^\n]* pid=(\d+)",
        offset, timeout=60)
    pid = int(visible[2])
    ready = guest.wait_match(
        rf"launch\[(\d+)\].* {re.escape(title)} phase=on_ready_done timestamp_ms=(\d+)"
        rf"(?: delta=(\d+)ms)? pid={pid}\b", offset)
    phases = {}
    for phase, elapsed in re.findall(
            rf"launch\[{ready[1]}\].*? phase=(\w+) timestamp_ms=\d+ delta=(\d+)ms",
            guest.read()[offset:]):
        phases[phase] = int(elapsed)
    if ready[3] is not None:
        phases["window_visible_on_screen"] = int(visible[1]) - (int(ready[2]) - int(ready[3]))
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


class Telemetry:
    """Read the published v6 snapshot, without a guest sampler process."""

    def __init__(self, guest, symbols):
        self.guest = guest
        self.address = int(next(row.split()[0] for row in subprocess.check_output(
            ["nm", symbols], text=True).splitlines() if row.endswith("telemetry9TELEMETRY")), 16)

    def sample(self):
        path = self.guest.out / "telemetry.scratch"
        for _ in range(8):
            self.guest.request("stop")
            try:
                self.guest.request("memsave", {"val": self.address, "size": 16232,
                                                "filename": str(path)})
                data = path.read_bytes()
            finally:
                self.guest.request("cont")
                path.unlink(missing_ok=True)
            magic, version, sequence = struct.unpack_from("<QII", data)
            assert magic == 0x53554E4C54494D45 and version == 6
            if sequence and sequence % 2 == 0:
                break
            time.sleep(.1)
        else:
            raise RuntimeError("No stable telemetry sample")
        uptime, count = struct.unpack_from("<QI", data, 80)
        core_count, = struct.unpack_from("<I", data, 3932)
        assert 0 < count <= 64 and 0 < core_count <= 64
        cores = {}
        tasks = {}
        for index in range(count):
            pid, parent, state, name, runtime, _, generation = struct.unpack_from(
                "<IIB3x32sQII", data, 92 + 60 * index)
            identity, private, shared, mapped = struct.unpack_from(
                "<32sQQQ", data, 12128 + 64 * index)
            decode = lambda field: field.split(b"\0", 1)[0].decode(errors="replace")
            key = f"{pid}:{generation}"
            assert pid and key not in tasks
            tasks[key] = {"pid": pid, "ppid": parent, "state": state,
                          "name": decode(name), "app": decode(identity), "cpu_ns": runtime,
                          "private_bytes": private, "shared_bytes": shared, "mapped_bytes": mapped}
        for index in range(core_count):
            core, timer, switches = struct.unpack_from("<B15xQQ", data, 3936 + index * 32)
            cores[core] = {"timer_ticks": timer, "context_switches": switches}
        return {"sample_ns": uptime, "tasks": tasks, "cores": cores}

    @staticmethod
    def delta(before, after):
        elapsed = after["sample_ns"] - before["sample_ns"]
        assert elapsed > 0
        tasks = {}
        for key, task in after["tasks"].items():
            prior = before["tasks"].get(key)
            if prior:
                delta = task["cpu_ns"] - prior["cpu_ns"]
                assert 0 <= delta <= elapsed
                tasks[key] = {"name": task["name"], "guest_cpu_ns": delta,
                              "guest_percent_one_core": 100 * delta / elapsed}
        return {"guest_published_elapsed_ns": elapsed, "guest_tasks": tasks,
                "guest_cores": {key: {metric: value - before["cores"][key][metric]
                                      for metric, value in core.items()}
                                for key, core in after["cores"].items()}}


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
    drives = storage_args(directory)
    if "mixed" in options.states:
        partitioned = partitioned_aux(directory)
        drives[5] = drives[5].replace(str(directory / "aux.raw"), str(partitioned))
    guest = Guest(iso, directory, accel="kvm", offline=True, ram=2048, cpus=2,
                  optical_firmware="", resolution=(1280, 720), q35_dvd=True,
                  extra_qemu_args=drives, exit_on_shutdown=True)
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
        before = telemetry.sample() if telemetry else None
        result = idle(guest, options.seconds)
        if telemetry:
            after = telemetry.sample()
            result["guest"] = Telemetry.delta(before, after)
            result["guest_snapshot"] = after
        result["memory"] = memory.sample(pid)
        results["windows"][state] = result
        record()

    try:
        memory = Memory(guest, iso.with_suffix(".sym"), 2048)
        telemetry = Telemetry(guest, iso.with_suffix(".sym")) if options.telemetry else None
        boot(guest)
        if "desktop" in options.states:
            measure("desktop")
        pid = open_files()
        if "visible" in options.states:
            assert "Places" in guest.capture("files-home")
            measure("visible_mounted_home", pid)
        if candidate and "mixed" in options.states:
            words = screenshot_words(guest, "mounted-before-mixed")
            label = min((word for word in words if word["text"] == "UIFIXTURE"),
                        key=lambda word: int(word["left"]))
            place = next(word for word in words if word["text"] == "Places")
            offset = len(guest.read())
            guest.click(int(place["left"]) - 13 + 190,
                        int(label["top"]) + int(label["height"]) // 2)
            guest.wait_match(r"process_mark_finished pid=\d+ name='storagectl'.*code=0", offset)
            guest.key("tab")
            guest.key("end")
            mixed = guest.capture("mixed-mounts")
            assert "Unmounted" in mixed and "Volume" in mixed, mixed
            measure("mixed_mounted_unmounted", pid)
        if candidate and "sidebar" in options.states:
            guest.key("ctrl", "b")
            assert "Drives" not in guest.capture("files-hidden")
            measure("sidebar_hidden", pid)
            guest.key("ctrl", "b")
            guest.key("tab")
            guest.key("home")
            guest.key("ret")
            guest.key("home")
            guest.key("down")
            guest.key("ret")
            words = screenshot_words(guest, "drives-collapsed")
            folders = next(word for word in words if word["text"] == "Folders")
            rail = [word for word in words if int(word["left"]) < int(folders["left"])
                    and int(folders["top"]) - 30 <= int(word["top"]) <= int(folders["top"]) + 280]
            assert not any(word["text"] in ("System", "UIFIXTURE", "Downloads") for word in rail)
            assert any(word["text"] == "Places" for word in rail)
            measure("drives_collapsed", pid)
        if "minimized" in options.states:
            words = screenshot_words(guest, "before-minimize")
            title = next(word for word in words if word["text"].rstrip("|") == "Files"
                         and 50 <= int(word["top"]) < 90)
            places = min((word for word in words if word["text"] == "Places"),
                         key=lambda word: int(word["left"]))
            guest.click(int(places["left"]) - 13 + 960 - 62,
                        int(title["top"]) + int(title["height"]) // 2)
            assert "Places" not in guest.capture("minimized"), "Files remained visible"
            measure("minimized", pid)
            guest.click(797, 689)
            assert "Places" in guest.capture("restored"), "Files did not restore"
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
        try:
            results["shutdown"] = verify_shutdown(Adapter(), guest.process, offset, 2)
        except (AssertionError, RuntimeError, subprocess.TimeoutExpired, OSError) as error:
            results["shutdown_failure"] = str(error) or type(error).__name__
    except Exception as error:
        results["error"] = str(error) or type(error).__name__
        raise
    finally:
        try:
            record()
        finally:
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
    parser.add_argument("--first-pair", type=int, default=1)
    parser.add_argument("--seconds", type=float, default=60)
    parser.add_argument("--settle", type=float, default=8)
    parser.add_argument("--cycles", type=int, default=2)
    parser.add_argument("--telemetry", action="store_true")
    parser.add_argument("--states", nargs="+", default=["desktop", "visible", "image", "closed"],
                        choices=("desktop", "visible", "image", "sidebar", "closed", "minimized", "mixed",
                                 "launch"))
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
    for number in range(options.first_pair, options.first_pair + options.pairs):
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
