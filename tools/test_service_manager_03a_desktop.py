#!/usr/bin/env python3
"""Verify ordinary service inspection in a non-root desktop session."""

import argparse
from pathlib import Path
import re
import secrets
import subprocess
import time

from test_storage_dma_01a import boot_ready, command, image_digest, launch, prepare_image, shutdown, wait, write_json
from test_uac_gui import disposable_iso


def capture_until(guest, tag, expected):
    for attempt in range(4):
        suffix = f"{tag}-{attempt}"
        guest.shot(suffix)
        text = subprocess.check_output(["tesseract", guest.directory / (suffix + ".png"),
                                        "stdout", "--psm", "11"], stderr=subprocess.DEVNULL).decode()
        (guest.directory / (suffix + ".txt")).write_text(text)
        if all(re.search(pattern, text, re.I) for pattern in expected):
            return text
        time.sleep(0.5)
    raise AssertionError(f"Missing visible {expected}: {text!r}")


def show(guest, machine, name, title):
    mark = len(guest.log())
    guest.key("meta_l-r")
    wait(guest, machine, r"Run phase=window_visible_on_screen", mark)
    command(guest, name)
    return int(wait(guest, machine, rf"{title} phase=window_visible_on_screen[^\n]*pid=(\d+)\n", mark)[1])


def close(guest, machine, pid):
    mark = len(guest.log())
    guest.key("alt-f4")
    wait(guest, machine, rf"app_window_detached pid={pid} win_id=\d+ remaining=0\b", mark)
    wait(guest, machine, rf"process_reaped pid={pid}\b", mark)


def run(stem, work):
    work.mkdir()
    login_secret, admin_secret = (secrets.token_hex(6) for _ in range(2))
    image = disposable_iso(stem, work, login_secret, admin_secret)
    state = work / "state.raw"
    prepare_image(state, "SUNSTATE")
    result = {"status": "FAIL", "iso_sha256": image_digest(image), "checks": []}
    with (work / "qemu.log").open("wb") as trace:
        guest, machine = launch(work, image, None, state, None, 1, 2048, "kvm", trace)
        with machine:
            try:
                boot_ready(guest, machine, 1)
                guest.key("tab")
                guest.key("tab")
                guest.type("reviewer")
                guest.key("ret")
                guest.type(login_secret)
                guest.key("ret")
                wait(guest, machine, r"\[VORTEX\].*session component ready")
                terminal = show(guest, machine, "terminal", "Sunlight Terminal")
                time.sleep(1)
                command(guest, "sunlightctl status timezone_service")
                capture_until(guest, "reviewer-status", (r"o[wu]ner\W+sunlightd", r"generation\W+\d+", r"state\W+ready"))
                result["checks"].append("non-root status rendered in Terminal")
                mark = len(guest.log())
                command(guest, "sunlightctl restart timezone_service")
                capture_until(guest, "reviewer-restart-denied", (r"error", r"restart"))
                assert "timezone reaped" not in guest.log()[mark:]
                result["checks"].append("non-root restart refused; no reap")
                mark = len(guest.log())
                command(guest, "runas --vfs-work create a denied gui")
                wait(guest, machine, r"process_mark_finished .*name='runas' reason=exit code=1", mark)
                assert "[UAC-GUI-01]" not in guest.log()[mark:]
                result["checks"].append("ordinary graphical consent remains disabled")
                close(guest, machine, terminal)
                files = show(guest, machine, "sunlight-files", "Sunlight Files")
                guest.shot("files")
                close(guest, machine, files)
                result["checks"].append("Terminal and Files detached and reaped")
                result["shutdown"] = shutdown(guest, machine, True, 1)
                result["status"] = "PASS"
            except Exception as error:
                result["error"] = repr(error)
                raise
            finally:
                if machine.poll() is None:
                    machine.terminate()
                write_json(work / "result.json", result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stem", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    run(args.stem.resolve(), args.work.resolve())
