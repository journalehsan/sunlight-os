#!/usr/bin/env python3
"""Drive native transfer controls with QMP, using only fresh disposable fixtures."""

import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess
import time

from desktop_tty_ux_gate import Guest
from test_storage_dma_01a import prepare_image, verify_shutdown
from test_sunlight_files_ui_01 import Memory, screenshot_words
from test_sunlight_files_ui_01a import Telemetry, boot, launch, save, storage_args


def cpu_ticks(guest):
    fields = Path(f"/proc/{guest.process.pid}/stat").read_text().rsplit(") ", 1)[1].split()
    return int(fields[11]) + int(fields[12])


def fixture(out, mib, unicode_names=False):
    prepare_image(out / "state.raw", "SUNSTATE")
    subprocess.run(["mkfs.fat", "-F", "32", "-n", "FILEOPS", "-C",
                    out / "aux.raw", str(max(65536, (mib + 64) * 1024))], check=True)
    seed = out / "transfer.bin"
    block = hashlib.shake_128(b"Sunlight FILES-OPS-01 disposable fixture").digest(1024 * 1024)
    with seed.open("xb") as stream:
        for index in range(mib):
            stream.write(index.to_bytes(4, "little"))
            stream.write(block[4:])
    seed_small = out / "seed.txt"
    seed_small.write_bytes(b"Sunlight native transfer fixture\n")
    empty = out / "empty"
    empty.touch(exist_ok=False)
    for source, name in [(seed, "LARGE.BIN"), (seed_small, "SEED.TXT"), (empty, "EMPTY.TXT")]:
        subprocess.run(["mcopy", "-i", out / "aux.raw", source, "::/" + name], check=True)
    subprocess.run(["mmd", "-i", out / "aux.raw", "::/TREE", "::/TREE/SUB", "::/TREE/EMPTY"], check=True)
    subprocess.run(["mcopy", "-i", out / "aux.raw", seed_small, "::/TREE/SUB/NOTE.TXT"], check=True)
    if unicode_names:
        path = "TREE/SUB/café-東京.txt"
        script = out / "verify.sh"
        script.write_text(f"cmp /mnt/{path} /root/Desktop/{path}\n", encoding="utf-8")
        for source, target in [(seed_small, path), (script, "TREE/VERIFY.SH")]:
            subprocess.run(["mcopy", "-i", out / "aux.raw", source, "::/" + target], check=True)


def click_word(guest, capture, pattern):
    words = screenshot_words(guest, capture)
    box = next((word for word in words if re.fullmatch(pattern, word["text"], re.I)), None)
    assert box, (pattern, [word["text"] for word in words])
    guest.click(int(box["left"]) + int(box["width"]) // 2,
                int(box["top"]) + int(box["height"]) // 2)


def terminal_command(guest, line, expected=None):
    offset = len(guest.read())
    guest.type(line + "\n")
    if expected:
        return guest.wait_match(expected, offset, timeout=240)
    return None


def cmp(guest, source, destination):
    terminal_command(guest, f"cmp {source} {destination}",
                     r"process_mark_finished pid=\d+ name='cmp' reason=exit code=0")


def shutdown(guest):
    offset = len(guest.read())
    guest.request("system_powerdown")

    class Serial:
        log = guest.read

    return verify_shutdown(Serial(), guest.process, offset, 2)


def result(guest, offset, state="Completed", timeout=240):
    match = guest.wait_match(
        rf"\[FILE-OPS\] id=(\d+) state={state} bytes=(\d+) items=(\d+) failed=(\d+) "
        r"skipped=(\d+) active_ns=(\d+) paused_ns=(\d+)", offset, timeout=timeout)
    return dict(zip(("id", "bytes", "items", "failed", "skipped", "active_ns", "paused_ns"),
                    map(int, match.groups())))


def transfer(guest, vertex, args, checks):
    def memory_at(label, owner=0):
        if args.symbols and args.visual:
            sample = Memory(guest, args.symbols, args.ram).sample(owner)
            sample["task_count"] = len(Telemetry(guest, args.symbols).sample()["tasks"])
            checks.setdefault("visual_memory_samples", {})[label] = sample

    source_pid, _ = launch(guest, "sunlight-files /mnt")
    click_word(guest, "source-large", r"LARGE[.]BIN")
    if args.multiple:
        guest.key("ctrl", "a")
    guest.key("ctrl", "c")
    guest.key("ctrl", "q")
    guest.wait_app_closed(source_pid)
    destination = "/root/Desktop"
    if vertex:
        left, top = 150, min(410, args.resolution[1] - 240)
        guest.move(left, top)
        for buttons in [2, 0]:
            guest.request("human-monitor-command", {"command-line": f"mouse_button {buttons}"})
            time.sleep(.6)
        offset = len(guest.read())
        qemu_cpu_start = cpu_ticks(guest)
        wall_start = time.monotonic_ns()
        guest.capture("vertex-menu")
        guest.click(left + 56, top + 15)
    else:
        owner = 0
        if args.light:
            launch(guest, "terminal", "Sunlight Terminal")
            time.sleep(1)
            for part in ("export SUNLIGHT", "_", "THEME", "=", "light\n"):
                if part == "_":
                    guest.key("shift", "minus")
                elif part == "=":
                    guest.key("equal")
                else:
                    guest.type(part)
            terminal_command(guest, "/bin/sunlight-files /root/Desktop",
                             r"Sunlight Files phase=window_visible_on_screen")
        else:
            owner, _ = launch(guest, "sunlight-files /root/Desktop")
        offset = len(guest.read())
        qemu_cpu_start = cpu_ticks(guest)
        wall_start = time.monotonic_ns()
        guest.key("ctrl", "v")
    if args.baseline:
        deadline = time.monotonic() + 240
        while time.monotonic() < deadline:
            copied = guest.capture("baseline-copy")
            if re.search(r"copied|LARGE[.]BIN", copied, re.I):
                break
            time.sleep(.75)
        else:
            raise RuntimeError("Baseline copy never became visible")
    else:
        if args.visual or args.shutdown_active or args.cancel or args.close_active:
            guest.wait_match(r"Sunlight File Operations phase=window_visible_on_screen", offset, timeout=15)
        if args.close_active:
            assert not vertex and not args.light and args.resolution == (1280, 720)
            guest.capture("in-progress")
            guest.click(390, 110)
            guest.key("alt", "f4")
            confirmation = guest.capture("confirmation")
            assert "Close again" in confirmation, confirmation
            assert "[FILE-OPS]" not in guest.read()[offset:]
            guest.key("alt", "f4")
            checks["cancel"] = result(guest, offset, "Cancelled")
            guest.wait_app_closed(owner)
            checks["closed_owner"] = owner
            if args.symbols:
                time.sleep(3)
                checks["after_close"] = Memory(guest, args.symbols, args.ram).sample()
                checks["after_tasks"] = Telemetry(guest, args.symbols).sample()
            launch(guest, "terminal", "Sunlight Terminal")
            terminal_command(guest, "cmp /mnt/LARGE.BIN /root/Desktop/LARGE.BIN",
                             r"process_mark_finished pid=\d+ name='cmp' reason=exit code=2")
            guest.capture("after-close")
            return
        if args.visual:
            compact = guest.capture("compact")
            assert "Pause" in compact and "Cancel" in compact, compact
            memory_at("compact", 0 if vertex else owner)
            guest.key("ret")  # default focus: More Details
            chart = guest.capture("graph-1")
            assert re.search(r"Transfer speed|Transferred", chart, re.I), chart
            guest.capture("graph-2")
            memory_at("detailed", 0 if vertex else owner)
            guest.key("tab")
            guest.key("ret")
            paused = guest.capture("paused")
            assert "Paused" in paused or "Resume" in paused, paused
            memory_at("paused", 0 if vertex else owner)
            guest.key("ret")
            guest.capture("resumed")
        if args.shutdown_active:
            checks["shutdown"] = shutdown(guest)
            checks["during_shutdown"] = result(guest, offset, "Cancelled", timeout=1)
            return
        if args.cancel:
            if not args.visual:
                guest.key("tab")
            guest.key("tab")
            guest.key("ret")
            checks["cancel"] = result(guest, offset, "Cancelled")
            guest.capture("cancelled")
            memory_at("settled", 0 if vertex else owner)
            guest.key("alt", "f4")
            launch(guest, "terminal", "Sunlight Terminal")
            terminal_command(guest, "cmp /mnt/LARGE.BIN /root/Desktop/LARGE.BIN",
                             r"process_mark_finished pid=\d+ name='cmp' reason=exit code=2")
            checks["incomplete_destination_absent"] = True
            return
        checks["copy"] = result(guest, offset)
        expected_bytes = args.mib * 1024 * 1024
        if args.multiple:
            expected_bytes += (guest.out / "seed.txt").stat().st_size * 2
            if args.unicode_names:
                expected_bytes += (guest.out / "seed.txt").stat().st_size + (guest.out / "verify.sh").stat().st_size
            assert checks["copy"]["items"] == (9 if args.unicode_names else 7), checks["copy"]
        assert checks["copy"]["bytes"] == expected_bytes, checks["copy"]
    checks["copy_host_window"] = {
        "wall_ns": time.monotonic_ns() - wall_start,
        "cpu_seconds": (cpu_ticks(guest) - qemu_cpu_start) / os.sysconf("SC_CLK_TCK"),
        "includes_qmp_and_observation": True,
    }
    guest.capture("after-copy")
    memory_at("settled", 0 if vertex else owner)
    if args.conflict:
        offset = len(guest.read())
        guest.key("ctrl", "v")
        guest.wait_match(r"Sunlight File Operations phase=window_visible_on_screen", offset)
        time.sleep(1.5)
        conflict = guest.capture("conflict")
        assert "Keep Both" in conflict or "existing destination" in conflict, conflict
        guest.key("ret")  # default focus: Skip
        checks["conflict"] = result(guest, offset, "CompletedWithErrors")
        assert checks["conflict"]["skipped"] == 1
        guest.key("alt", "f4")
    launch(guest, "terminal", "Sunlight Terminal")
    cmp(guest, "/mnt/LARGE.BIN", destination + "/LARGE.BIN")
    checks["compared_bytes"] = args.mib * 1024 * 1024
    if args.multiple:
        cmp(guest, "/mnt/SEED.TXT", destination + "/SEED.TXT")
        cmp(guest, "/mnt/EMPTY.TXT", destination + "/EMPTY.TXT")
        cmp(guest, "/mnt/TREE/SUB/NOTE.TXT", destination + "/TREE/SUB/NOTE.TXT")
        terminal_command(guest, "ls " + destination + "/TREE/EMPTY",
                         r"process_mark_finished pid=\d+ name='ls' reason=exit code=0")
        checks["verified_recursive_and_empty"] = True
        if args.unicode_names:
            terminal_command(guest, "/bin/sh /mnt/TREE/VERIFY.SH",
                             r"process_mark_finished pid=\d+ name='cmp' reason=exit code=0")
            checks["unicode_compared"] = True
    if args.move or args.failure:
        guest.key("ctrl", "q")
        source_pid, _ = launch(guest, "sunlight-files /root/Desktop")
        click_word(guest, "cut-source", r"LARGE[.]BIN")
        guest.key("ctrl", "x" if args.move else "c")
        guest.key("ctrl", "q")
        guest.wait_app_closed(source_pid)
    if args.failure:
        launch(guest, "sunlight-files /mnt/TREE")
        offset = len(guest.read())
        guest.key("ctrl", "v")
        checks["unsupported_destination"] = result(guest, offset, "Failed")
        assert checks["unsupported_destination"]["bytes"] == 0
        assert "Transfer failed" in guest.capture("failed-transfer")
        guest.key("alt", "f4")
        launch(guest, "terminal", "Sunlight Terminal")
        cmp(guest, "/mnt/LARGE.BIN", "/root/Desktop/LARGE.BIN")
    if args.move:
        launch(guest, "sunlight-files /root")
        offset = len(guest.read())
        guest.key("ctrl", "v")
        checks["move"] = result(guest, offset)
        assert checks["move"]["bytes"] == 0 and checks["move"]["items"] == 1
        launch(guest, "terminal", "Sunlight Terminal")
        cmp(guest, "/mnt/LARGE.BIN", "/root/LARGE.BIN")
        terminal_command(guest, "cmp /mnt/LARGE.BIN /root/Desktop/LARGE.BIN",
                         r"process_mark_finished pid=\d+ name='cmp' reason=exit code=2")
        checks["move_source_absent"] = True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--symbols", type=Path)
    parser.add_argument("--ram", type=int, default=2048)
    parser.add_argument("--cpus", type=int, default=2)
    parser.add_argument("--accel", choices=("kvm", "tcg"), default="kvm")
    parser.add_argument("--uefi", action="store_true")
    parser.add_argument("--resolution", type=lambda value: tuple(map(int, value.split("x"))), default=(1280, 720))
    parser.add_argument("--mib", type=int, default=64)
    parser.add_argument("--vertex", action="store_true")
    parser.add_argument("--visual", action="store_true")
    parser.add_argument("--baseline", action="store_true")
    parser.add_argument("--shutdown-active", action="store_true")
    parser.add_argument("--close-active", action="store_true")
    parser.add_argument("--cancel", action="store_true")
    parser.add_argument("--conflict", action="store_true")
    parser.add_argument("--move", action="store_true")
    parser.add_argument("--light", action="store_true")
    parser.add_argument("--failure", action="store_true")
    parser.add_argument("--multiple", action="store_true")
    parser.add_argument("--unicode-names", action="store_true")
    args = parser.parse_args()
    if args.unicode_names and not args.multiple:
        parser.error("--unicode-names requires --multiple")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    checks = {
        "status": "PARTIAL", "cpus": args.cpus, "ram_mib": args.ram,
        "accelerator": args.accel, "firmware": "OVMF" if args.uefi else "SeaBIOS",
        "resolution": args.resolution, "mib": args.mib, "vertex": args.vertex,
        "baseline": args.baseline, "iso": str(args.iso.resolve()),
    }
    guest = None
    try:
        fixture(out, args.mib, args.unicode_names)
        guest = Guest(args.iso, out, accel=args.accel, offline=True, ram=args.ram,
                      cpus=args.cpus, optical_firmware=None if args.uefi else "",
                      resolution=args.resolution, q35_dvd=True, extra_qemu_args=storage_args(out),
                      exit_on_shutdown=True)
        boot(guest)
        if args.symbols:
            checks["desktop_memory"] = Memory(guest, args.symbols, args.ram).sample()
            checks["desktop_tasks"] = len(Telemetry(guest, args.symbols).sample()["tasks"])
        transfer(guest, args.vertex, args, checks)
        if not args.shutdown_active:
            checks["shutdown"] = shutdown(guest)
        checks["status"] = "PASS"
    except Exception as error:
        checks["failure"] = str(error)
        if guest and guest.process.poll() is None:
            try:
                guest.capture("failure-state")
            except Exception:
                pass
        raise
    finally:
        save(out / "checks.json", checks)
        if guest:
            guest.close()


if __name__ == "__main__":
    main()
