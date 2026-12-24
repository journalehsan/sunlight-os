#!/usr/bin/env python3
"""Capture and check Files on an isolated native QEMU desktop."""

import argparse
import csv
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time

from desktop_tty_ux_gate import Guest
from test_storage_dma_01a import prepare_image, verify_shutdown

ROOT = Path(__file__).resolve().parents[1]


def storage_files(out):
    source = out / "keep.txt"
    source.write_bytes(b"Sunlight Files native copy fixture.\n")
    executable = out / "hold.elf"
    subprocess.run(["cc", "-nostdlib", "-static", "-no-pie", str(ROOT / "tools/files_ui_01_hold.S"),
                    "-o", str(executable)], check=True)
    for source, name in [(source, "KEEP.TXT"), (executable, "HOLD.ELF"),
                         (ROOT / "assets/rappid-rabbit/start/aslan.png", "IMAGE.PNG")]:
        subprocess.run(["mcopy", "-i", out / "aux.raw", source, f"::/{name}"], check=True)


def partitioned_aux(out, invalid_fat=False):
    volume = out / "aux.raw"
    image = out / "aux-partitioned.raw"
    start = 2048
    sectors = volume.stat().st_size // 512
    with image.open("xb") as disk:
        disk.truncate((start + sectors) * 512)
    subprocess.run(["sfdisk", "--wipe", "never", image], check=True, text=True,
                   input=f"label: dos\nstart={start}, size={sectors}, type=c\n")
    with image.open("r+b") as disk, volume.open("rb") as filesystem:
        disk.seek(start * 512)
        shutil.copyfileobj(filesystem, disk)
        if invalid_fat:
            disk.seek(start * 512 + 11)
            disk.write(b"\x00\x00")
    return image


def screenshot_words(guest, name):
    guest.capture(name)
    raw = subprocess.check_output(
        ["tesseract", guest.out / f"{name}.png", "stdout", "--psm", "11", "tsv"],
        stderr=subprocess.DEVNULL, text=True)
    return [word for word in csv.DictReader(io.StringIO(raw), delimiter="\t", quoting=csv.QUOTE_NONE)
            if word["level"] == "5"]


def word_x(words, label):
    return min(int(word["left"]) for word in words if word["text"] == label)


class Memory:
    def __init__(self, guest, symbols, ram):
        self.guest = guest
        self.size = ram * 1024
        self.symbols = {}
        keys = ("FRAME_OWNER", "TOTAL_FRAMES.0", "FREE_FRAMES.0")
        for line in subprocess.check_output(["nm", str(symbols)], text=True).splitlines():
            fields = line.split()
            if len(fields) == 3:
                for key in keys:
                    if fields[2].endswith(key):
                        self.symbols[key] = int(fields[0], 16)
        assert self.symbols.keys() == set(keys), self.symbols

    def read(self, key, count):
        path = self.guest.out / "pmm.scratch"
        self.guest.request("memsave", {"val": self.symbols[key], "size": count, "filename": str(path)})
        data = path.read_bytes()
        path.unlink()
        return data

    def sample(self, pid=0):
        import struct
        self.guest.request("stop")
        try:
            total = int.from_bytes(self.read("TOTAL_FRAMES.0", 8), "little")
            free = int.from_bytes(self.read("FREE_FRAMES.0", 8), "little")
            owners = [owner for owner, in struct.iter_unpack("<I", self.read("FRAME_OWNER", self.size))]
            assert sum(owner != 0xffffffff for owner in owners) == total - free
            boot_resource = re.search(r"module_phys=(0x\w+) .*module_pages=(\d+)", self.guest.read())
            assert boot_resource
            start = int(boot_resource[1], 16) // 4096
            pinned = int(boot_resource[2])
            assert start + pinned <= len(owners) and all(
                owner == 0xffffffff for owner in owners[start:start + pinned])
            owned = owners.count((7 << 24) | pid) if pid else None
            return {"managed_frames": total, "free_frames": free, "pinned_frames": pinned,
                    "tracked_mib": (total - free + pinned) / 256,
                    "files_private_mib": owned / 256 if owned is not None else None}
        finally:
            self.guest.request("cont")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--candidate", action="store_true")
    parser.add_argument("--ram", type=int, default=2048)
    parser.add_argument("--cpus", type=int, default=2)
    parser.add_argument("--accel", choices=("kvm", "tcg"), default="kvm")
    parser.add_argument("--uefi", action="store_true")
    parser.add_argument("--resolution", type=lambda value: tuple(map(int, value.split("x"))),
                        default=(1280, 720))
    parser.add_argument("--symbols", type=Path)
    parser.add_argument("--storage", action="store_true")
    parser.add_argument("--exercise-storage", action="store_true")
    parser.add_argument("--exercise-light", action="store_true")
    parser.add_argument("--exercise-resize", action="store_true")
    parser.add_argument("--exercise-files", action="store_true")
    parser.add_argument("--exercise-vertex", action="store_true")
    parser.add_argument("--partitioned-storage", action="store_true")
    parser.add_argument("--exercise-mount-failure", action="store_true")
    parser.add_argument("--smoke", action="store_true")
    args = parser.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(parents=True, exist_ok=False)
    drives = []
    if args.storage:
        for slot, name, label in [(10, "state", "SUNSTATE"), (11, "aux", "UIFIXTURE")]:
            image = args.out / f"{name}.raw"
            prepare_image(image, label)
            drives.extend(["-drive", f"file={image},format=raw,if=none,id={name}",
                           "-device", f"virtio-blk-pci,drive={name},disable-modern=on,addr={slot:#x}"])
    if args.exercise_storage or args.exercise_files:
        assert args.candidate and args.storage and args.resolution == (1280, 720)
        storage_files(args.out)
    if args.partitioned_storage:
        assert args.storage
        replacement = partitioned_aux(args.out, args.exercise_mount_failure)
        drives[5] = drives[5].replace(str(args.out / "aux.raw"), str(replacement))
    guest = Guest(args.iso, args.out, accel=args.accel, offline=True, ram=args.ram,
                  cpus=args.cpus, optical_firmware=None if args.uefi else "",
                  resolution=args.resolution, q35_dvd=True, extra_qemu_args=drives,
                  exit_on_shutdown=True)
    memory = Memory(guest, args.symbols, args.ram) if args.symbols else None
    results = {"resolution_requested": args.resolution, "ram_mib": args.ram,
               "cpus": args.cpus, "accelerator": args.accel,
               "firmware": "OVMF" if args.uefi else "SeaBIOS", "storage_fixture": args.storage}

    def save():
        (guest.out / "checks.json").write_text(json.dumps(results, indent=2) + "\n")

    def idle_cpu():
        def ticks():
            stat = Path(f"/proc/{guest.process.pid}/stat").read_text().rsplit(") ", 1)[1].split()
            return int(stat[11]) + int(stat[12])
        start = time.monotonic()
        before = ticks()
        time.sleep(4)
        return (ticks() - before) / os.sysconf("SC_CLK_TCK") / (time.monotonic() - start) * 100

    def launch(command, title):
        offset = len(guest.read())
        guest.key("meta_l", "r")
        guest.visible_pid("Run", offset)
        time.sleep(.45)
        guest.type(command)
        guest.key("ret")
        match = guest.wait_match(
            rf"{re.escape(title)} phase=window_visible_on_screen[^\r\n]*?(?: delta=(\d+)ms)? pid=(\d+)",
            offset, timeout=50)
        return int(match[1]) if match[1] else None, int(match[2])

    def open_files():
        elapsed, pid = launch("sunlight-files", "Sunlight Files")
        results.setdefault("open_ms", []).append(elapsed)
        return pid

    def exercise_resize():
        words = screenshot_words(guest, "files-width-before")
        place = min((word for word in words if word["text"] == "Places"),
                    key=lambda word: int(word["left"]))
        divider = int(place["left"]) - 13 + 224
        anchor = word_x(words, "Folders")
        y = int(place["top"]) + 80
        for delta, capture in [(54, "files-wide-sidebar"), (-105, "files-narrow-sidebar")]:
            guest.move(divider, y)
            guest.request("human-monitor-command", {"command-line": "mouse_button 1"})
            time.sleep(.4)
            guest.move(divider + delta, y)
            guest.request("human-monitor-command", {"command-line": "mouse_button 0"})
            time.sleep(.4)
            divider += delta
            column = word_x(screenshot_words(guest, capture), "Folders")
            assert abs(column - (anchor + delta)) < 10, (anchor, delta, column)
            anchor = column
        results["sidebar_divider_resize"] = True

    def exercise_light():
        _, terminal = launch("terminal", "Sunlight Terminal")
        guest.wait_match(r"source=.*Sunlight Terminal phase=on_ready_done[^\r\n]* pid=" + str(terminal))
        time.sleep(1)
        for char in "export SUNLIGHT_THEME=light\n":
            if char == "_":
                guest.key("shift", "minus")
            elif char == "=":
                guest.key("equal")
            else:
                guest.type(char)
        offset = len(guest.read())
        guest.type("/bin/sunlight-files\n")
        pid = guest.wait_match(r"Sunlight Files phase=window_visible_on_screen[^\r\n]* pid=(\d+)", offset)
        guest.capture("files-light")
        from PIL import Image
        image = Image.open(guest.out / "files-light.png").convert("RGB")
        colors = image.crop((image.width // 6, image.height // 3,
                             image.width * 4 // 5, image.height * 4 // 5)).histogram()
        assert sum(colors[224:256]) > sum(colors[:40]), "Files did not render a light content region"
        results["light_theme"] = True
        guest.key("ctrl", "q")
        guest.wait_app_closed(int(pid[1]))
        guest.key("ctrl", "q")
        guest.wait_app_closed(terminal)

    def exercise_vertex():
        guest.move(150, 420)
        for buttons in [2, 0]:
            guest.request("human-monitor-command", {"command-line": f"mouse_button {buttons}"})
            time.sleep(.6)
        words = screenshot_words(guest, "vertex-file-menu")
        box = next(word for word in words if word["text"] == "Paste")
        guest.click(int(box["left"]) + int(box["width"]) // 2,
                    int(box["top"]) + int(box["height"]) // 2)
        guest.capture("vertex-after-paste")
        _, terminal = launch("terminal", "Sunlight Terminal")
        time.sleep(2)
        offset = len(guest.read())
        guest.type("cmp /mnt/KEEP.TXT /root/Desktop/KEEP.TXT\n")
        guest.wait_match(r"process_mark_finished pid=\d+ name='cmp' reason=exit code=0", offset)
        results["vertex_paste_bytes_verified"] = True
        guest.key("ctrl", "q")
        guest.wait_app_closed(terminal)

    def exercise_files():
        def click_label(capture, pattern):
            words = screenshot_words(guest, capture)
            box = next(word for word in words if re.fullmatch(pattern, word["text"], re.I))
            guest.click(int(box["left"]) + int(box["width"]) // 2,
                        int(box["top"]) + int(box["height"]) // 2)

        click_label("files-fixture-home", r"UIFIXTURE")
        guest.wait_match(r'\[FILES\] navigate_done path="\s*/mnt\s*"')
        click_label("files-fixture-dir", r"IMAGE\.PNG[.]?")
        for attempt in range(10):
            capture = "files-image-preview" if attempt == 0 else f"files-image-preview-{attempt}"
            preview = guest.capture(capture)
            if "PNG" in preview and re.search(r"Dimensi[oa]ns", preview):
                results["image_preview_capture"] = capture + ".png"
                break
        assert "PNG" in preview and re.search(r"Dimensi[oa]ns", preview), preview
        results["image_preview_dimensions"] = True
        click_label("files-fixture-copy-source", r"KEE[PR].?TXT[.]?")
        guest.key("ctrl", "c")
        if args.exercise_vertex:
            return
        click_label("files-fixture-clipboard", r"Desktop,?")
        guest.wait_match(r'\[FILES\] navigate_done path="\s*[^"]*/Desktop\s*"')
        guest.key("ctrl", "v")
        copied = guest.capture("files-copy-result")
        assert "copied" in copied, copied
        _, terminal = launch("terminal", "Sunlight Terminal")
        time.sleep(2)
        offset = len(guest.read())
        guest.type("cmp /mnt/KEEP.TXT /root/Desktop/KEEP.TXT\n")
        guest.wait_match(r"process_mark_finished pid=\d+ name='cmp' reason=exit code=0", offset)
        guest.type("cat /root/Desktop/KEEP.TXT\n")
        guest.capture("files-copied-bytes")
        results["files_copy_bytes_verified"] = True
        guest.key("ctrl", "q")
        guest.wait_app_closed(terminal)

    def exercise_mount_failure():
        guest.key("tab")
        guest.key("end")
        offset = len(guest.read())
        guest.key("ret")
        guest.capture("files-mount-failure")
        guest.wait_match(r"process_mark_finished pid=\d+ name='storagectl' reason=exit code=1", offset)
        failed = guest.capture("files-mount-failure")
        assert re.search(r"Unsupported or invalid|Check the device and try again|Storage operation could not be confirmed|Volume changed",
                         failed), failed
        guest.key("home")
        guest.key("down")
        guest.key("down")
        guest.key("ret")
        guest.wait_match(r'\[FILES\] navigate_done path="\s*[^"]*/Desktop\s*"')
        results["mount_failure_and_recovery"] = True

    def exercise_storage():
        rows = screenshot_words(guest, "files-multiple-mounted")
        label = min((row for row in rows if row["text"] == "UIFIXTURE"), key=lambda row: int(row["left"]))
        places = next(row for row in rows if row["text"] == "Places")
        origin = int(places["left"]) - 13
        drive_y = int(label["top"]) + int(label["height"]) // 2
        drive_x = int(label["left"]) + 12
        unmount_x = origin + 190
        results["filesystem_label"] = "UIFIXTURE"
        guest.click(drive_x, drive_y)
        guest.wait_match(r'\[FILES\] navigate_done path="\s*/mnt\s*"')
        guest.capture("files-selected-drive")
        with Image.open(guest.out / "files-selected-drive.png") as screen:
            gold = [y for y in range(300, 530)
                    if screen.getpixel((unmount_x - 28, y))[:3] == (255, 165, 0)]
        assert gold and max(gold) - min(gold) < 50, gold
        drive_y = (min(gold) + max(gold)) // 2
        _, terminal = launch("terminal", "Sunlight Terminal")
        guest.type("/mnt/HOLD.ELF\n")
        guest.wait("[FILES-UI-01] held KEEP.TXT")
        guest.key("alt", "tab")
        guest.click(unmount_x, drive_y)
        busy = guest.capture("files-busy-unmount")
        assert "Volume is busy" in busy and "UIFIXTURE" in busy, busy
        results["busy_unmount_rejected"] = True
        guest.wait("[FILES-UI-01] closed KEEP.TXT", timeout=40)
        guest.move(unmount_x - 40, drive_y - 40)
        offset = len(guest.read())
        guest.click(unmount_x, drive_y)
        guest.wait_match(r"process_mark_finished pid=\d+ name='storagectl'.*code=0", offset)
        unmounted = guest.capture("files-mixed-inventory")
        assert "Unmounted" in unmounted and "Home" in unmounted, unmounted
        results["unmount_and_home_fallback"] = True
        guest.key("end")
        guest.capture("files-unmounted-volume")
        offset = len(guest.read())
        guest.key("ret")
        guest.capture("files-mount-activation")
        guest.wait_match(r'\[FILES\] navigate_done path="\s*/mnt\s*"', offset)
        results["mount_and_navigation"] = True
        guest.capture("files-mounted-again")
        guest.key("alt", "tab")
        guest.key("ctrl", "q")
        guest.wait_app_closed(terminal)

    try:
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
        results["desktop_idle_host_cpu_pct"] = idle_cpu()
        if memory:
            results["desktop"] = memory.sample()
        pid = open_files()
        shot = guest.capture("files-original" if not args.candidate else "files-home")
        assert "Places" in shot and "Desktop" in shot, shot
        from PIL import Image
        results["scanout"] = Image.open(guest.out / ("files-home.png" if args.candidate else "files-original.png")).size
        results["files_idle_host_cpu_pct"] = idle_cpu()
        if memory:
            results["files"] = memory.sample(pid)
        if args.candidate and not args.smoke:
            if args.exercise_files:
                exercise_files()
                guest.key("ctrl", "q")
                guest.wait_app_closed(pid)
                results["files_fixture_owner_closed"] = pid
                if args.exercise_vertex:
                    exercise_vertex()
                pid = open_files()
            if args.exercise_resize:
                exercise_resize()
            if args.exercise_storage:
                exercise_storage()
                guest.key("ctrl", "q")
                guest.wait_app_closed(pid)
                pid = open_files()
            if args.exercise_mount_failure:
                exercise_mount_failure()
                guest.key("ctrl", "q")
                guest.wait_app_closed(pid)
                pid = open_files()
            guest.key("tab")
            guest.key("down")
            guest.key("ret")
            guest.wait_match(r'\[FILES\] navigate_done path="\s*[^"]*/Desktop\s*"')
            guest.capture("files-desktop-selection")
            guest.key("end")
            drives_view = guest.capture("files-drive-scroll")
            assert "Drives" in drives_view, drives_view
            guest.key("home")
            guest.key("ret")
            collapsed = guest.capture("files-collapsed")
            assert "Drives" in collapsed, collapsed
            guest.key("ctrl", "b")
            hidden = guest.capture("files-hidden")
            assert "Places" not in hidden, hidden
            results["sidebar_keyboard_scroll_collapse_hide"] = True
        guest.key("ctrl", "q")
        guest.wait_app_closed(pid)
        for _ in range(2):
            pid = open_files()
            if args.candidate and not args.smoke and _ == 0:
                assert "Drives" not in guest.capture("files-reopen-hidden")
                assert "[FILES] sidebar preferences restored" in guest.read()
                guest.key("ctrl", "b")
                restored = guest.capture("files-reopen-collapsed")
                assert "Drives" in restored, restored
                results["preference_reopen"] = True
            guest.key("ctrl", "q")
            guest.wait_app_closed(pid)
        results["normal_close_cycles"] = 3
        if memory:
            results["after_close"] = memory.sample()
        if args.exercise_light:
            exercise_light()
        offset = len(guest.read())
        guest.request("system_powerdown")
        if args.storage:
            class Adapter:
                log = guest.read
            results["shutdown_log"] = verify_shutdown(Adapter(), guest.process, offset, 2)
        else:
            assert guest.process.wait(timeout=45) == 0
            results["shutdown_log"] = [line for line in guest.read()[offset:].splitlines()
                                       if "[VFS-SHUTDOWN]" in line or "[ACPI]" in line]
            assert any("[ACPI] Writing S5" in line for line in results["shutdown_log"]), results["shutdown_log"]
            results["vfs_storage_reconciliation"] = "NOT_RUN"
        results["ordinary_s5"] = True
    except Exception as error:
        results["error"] = str(error) or type(error).__name__
        raise
    finally:
        save()
        guest.close()


if __name__ == "__main__":
    main()
