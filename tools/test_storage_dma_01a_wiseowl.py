#!/usr/bin/env python3
"""Capture rendered replies from the real Wise Owl window on disposable media."""

import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import time

from PIL import Image

from test_storage_dma_01a import (
    boot_ready, command, launch, login, prepare_image, shutdown, wait, write_json,
)
from storage_dma_01a_census import Census


def open_console(guest, machine):
    offset = len(guest.log())
    guest.key("meta_l-r")
    wait(guest, machine, "Run phase=window_visible_on_screen", offset)
    command(guest, "/bin/wiseowl")
    visible = wait(guest, machine, r"Wise Owl phase=window_registered [^\n]*pid=(\d+)", offset)
    wait(guest, machine, r"\[WISEOWL-GUI\] WINDOW_CREATED PASS", offset)
    return int(visible[1])


def focus_input(guest, tag):
    guest.shot(f"{tag}-before-focus")
    try:
        guest.click(600, 695, (1280, 800))
    except RuntimeError as error:
        if str(error) != "The native pointer sprite was not found":
            raise
        pointer = guest.directory / "pointer-sample.png"
        pointer.rename(guest.directory / f"{tag}-ibeam.png")
        for button in (1, 0):
            guest.qmp("human-monitor-command", **{"command-line": f"mouse_button {button}"})
            time.sleep(0.18)


def rendered_reply(guest, turn, prompt, expected):
    guest.type(prompt)
    guest.key("ret")
    path = guest.directory / f"turn-{turn:02}.png"
    crop = guest.directory / "conversation-crop.png"
    deadline = time.monotonic() + 12
    text = ""
    while time.monotonic() < deadline:
        guest.shot(path.stem)
        with Image.open(path) as image:
            panel = image.crop((440, 100, 900, 677)).convert("L")
            panel.point(lambda pixel: 0 if pixel >= 115 else 255).resize((1380, 1731)).save(crop)
        text = subprocess.check_output(
            ["tesseract", crop, "stdout", "--psm", "6"], stderr=subprocess.DEVNULL,
        ).decode()
        compact = " ".join(text.lower().split())
        if prompt in compact and re.search(expected, compact.rsplit(prompt, 1)[1]):
            break
    else:
        raise RuntimeError(f"Turn {turn}: could not verify {prompt!r} and new reply; OCR: {text}")
    return {"turn": turn, "prompt": prompt, "rendered_ocr": text,
            "png": path.name, "sha256": hashlib.sha256(path.read_bytes()).hexdigest()}


def close_console(guest, machine, pid):
    offset = len(guest.log())
    guest.key("alt-f4")
    detached = wait(guest, machine, rf"app_window_detached pid={pid} [^\n]*remaining=0", offset)
    reaped = wait(guest, machine, rf"process_reaped pid={pid} [^\n]*", offset)
    return [detached[0], reaped[0]]


def run(iso, work, symbols=None, layout=None):
    work.mkdir()
    state = work / "state.raw"
    prepare_image(state, "SUNSTATE")
    result = {"status": "FAILED", "boots": []}
    try:
        for boot in range(2):
            folder = work / f"boot-{boot}"
            folder.mkdir()
            entry = {"turns": [], "lifecycle": []}
            result["boots"].append(entry)
            with (folder / "device.trace").open("wb") as trace:
                guest, machine = launch(folder, iso, None, state, None, 1, 2048, "kvm", trace)
                with machine:
                    try:
                        boot_ready(guest, machine, 1)
                        login(guest, machine, False)
                        entry["identity"] = re.search(
                            r"identity status Ready fingerprint=(\w+)", guest.log(),
                        )[1]
                        pid = open_console(guest, machine)
                        focus_input(guest, "open")
                        tags = ("apple", "river", "moon", "stone", "forest", "cloud", "garden",
                                "oak", "mountain", "snow", "wind", "water", "spring", "leaf",
                                "robin", "lake", "flower", "ocean", "island", "sun")
                        for turn, tag in enumerate(tags if boot == 0 else ("maple",), 1):
                            if turn % 2:
                                prompt = f"hello turn {tag}"
                                expected = r"hello[,.]? wise owl local conversation"
                            else:
                                prompt = f"status turn {tag}"
                                expected = r"wise owl is online"
                            entry["turns"].append(rendered_reply(guest, turn, prompt, expected))
                            write_json(work / "result.json", result)
                        entry["lifecycle"].append(close_console(guest, machine, pid))
                        if boot == 0:
                            if symbols:
                                census = Census(guest, symbols, layout)
                                first = census.sample(tasks=True)
                                time.sleep(30)
                                last = census.sample(tasks=True)
                                elapsed = last["host_monotonic_ns"] - first["host_monotonic_ns"]
                                brain = next(pid for pid, task in last["tasks"].items()
                                             if task["name"] == "wiseowl-braind")
                                delta = (last["tasks"][brain]["cpu_runtime_ns"]
                                         - first["tasks"][brain]["cpu_runtime_ns"])
                                entry["brain_post_close_idle"] = {
                                    "duration_ns": elapsed, "cpu_delta_ns": delta,
                                    "percent_one_core": 100 * delta / elapsed,
                                }
                            new_pid = open_console(guest, machine)
                            assert new_pid != pid
                            guest.shot("reopened")
                            entry["lifecycle"].append(close_console(guest, machine, new_pid))
                        entry["shutdown_inventory"] = shutdown(guest, machine, True, 1)
                    finally:
                        if machine.poll() is None:
                            machine.terminate()
            with (folder / "fat.log").open("wb") as output:
                subprocess.run(["fsck.fat", "-n", state], stdout=output, stderr=subprocess.STDOUT,
                               check=True)
            entry["identity_sha256"] = {
                name: hashlib.sha256(subprocess.check_output(
                    ["mtype", "-i", state, f"::/wiseowl-memorydb/identity/{name}"],
                )).hexdigest() for name in ("root", "head", "lineage")
            }
        first, second = result["boots"]
        assert first["identity"] == second["identity"]
        assert first["identity_sha256"] == second["identity_sha256"]
        result["status"] = "PASS"
    except Exception as error:
        result["failure"] = str(error)
        result["retired"] = True
        raise
    finally:
        write_json(work / "result.json", result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--symbols", type=Path)
    parser.add_argument("--layout", type=Path)
    options = parser.parse_args()
    if bool(options.symbols) != bool(options.layout):
        parser.error("post-close accounting requires both --symbols and --layout")
    run(options.iso.resolve(), options.work, options.symbols, options.layout)
