#!/usr/bin/env python3
"""Drive Files lifecycle and preference recovery on disposable media."""

import argparse
from pathlib import Path
import re
import subprocess
import time

from desktop_tty_ux_gate import Guest
from test_storage_dma_01a import prepare_image, verify_shutdown
from test_sunlight_files_ui_01 import Memory, partitioned_aux, screenshot_words, storage_files
from test_sunlight_files_ui_01a import Telemetry, boot, click_word, close, idle, launch, save, storage_args


def guest_for(options, directory, resolution):
    directory.mkdir()
    disks = storage_args(options.out)
    if options.mode == "overlap":
        disks[5] = disks[5].replace(str(options.out / "aux.raw"),
                                    str(options.out / "aux-partitioned.raw"))
    return Guest(options.iso, directory, accel=options.accel, offline=True, ram=options.ram,
                 cpus=options.cpus, optical_firmware=None if options.uefi else "",
                 resolution=resolution, q35_dvd=True, exit_on_shutdown=True,
                 extra_qemu_args=disks)


def shutdown(guest):
    class Adapter:
        log = guest.read
    offset = len(guest.read())
    guest.request("system_powerdown")
    return verify_shutdown(Adapter(), guest.process, offset, 2)


def command(guest, value):
    offset = len(guest.read())
    for char in value:
        if char == ":":
            guest.key("shift", "semicolon")
        else:
            guest.type(char)
    guest.key("ret")
    return offset


def lifecycle(options, results):
    guest = guest_for(options, options.out / "cycles", options.resolution)
    try:
        boot(guest)
        telemetry = Telemetry(guest, options.iso.with_suffix(".sym"))
        memory = Memory(guest, options.iso.with_suffix(".sym"), options.ram)
        time.sleep(8)
        results["settled_before"] = {"telemetry": telemetry.sample(), "memory": memory.sample()}
        results["cycles"] = []
        for number in range(1, options.cycles + 1):
            before = {"telemetry": telemetry.sample(), "memory": memory.sample()}
            pid, phases = launch(guest)
            cycle = {"pid": pid, "phases_ms": phases, "before": before}
            if options.exercise:
                places = match_word(screenshot_words(guest, f"home-{number}"), "Places")
                left, top = int(places["left"]) - 14, int(places["top"]) - 45
                for path in ("/usr/share", "/mnt"):
                    offset = len(guest.read())
                    guest.key("ctrl", "l")
                    guest.type(path)
                    guest.key("ret")
                    guest.wait_match(r'\[FILES\] navigate_done path="\s*' + path + r'\s*"', offset)
                guest.key("f6")
                guest.key("ctrl", "f")
                guest.type("keep")
                filtered = guest.capture(f"filtered-{number}")
                assert re.search(r"1 item / [0O] folders, 1 file", filtered), filtered
                guest.key("esc")
                guest.key("f6")
                guest.capture(f"grid-{number}")
                guest.click(left + 895, top)
                guest.click(left + 895, top)
                guest.click(left + 932, top)
                guest.capture(f"menu-{number}")
                guest.key("esc")
                click_word(guest, f"directory-{number}", r"IMAGE\.PNG[.]?")
                assert "PNG" in guest.capture(f"preview-{number}")
            elif number in (1, 10, 20, 30):
                guest.key("tab")
                guest.key("down")
                offset = len(guest.read())
                guest.key("ret")
                guest.wait_match(r'\[FILES\] navigate_done path="\s*[^"]*/Desktop\s*"', offset)
                guest.key("home")
                guest.key("down")
                guest.key("ret")
                click_word(guest, f"cycle-{number:02d}-mount", "UIFIXTURE")
                click_word(guest, f"cycle-{number:02d}-directory", r"IMAGE\.PNG[.]?")
                assert "PNG" in guest.capture(f"cycle-{number:02d}-preview")
                cycle["navigated_and_previewed"] = True
            cycle["open"] = {"telemetry": telemetry.sample(), "memory": memory.sample(pid)}
            close(guest, pid)
            results["cycles"].append(cycle)
            time.sleep(3)
            cycle["settled"] = {"telemetry": telemetry.sample(), "memory": memory.sample()}
            save(options.out / "checks.json", results)
        time.sleep(8)
        results["settled_after"] = {"telemetry": telemetry.sample(), "memory": memory.sample()}
        results["closed_idle"] = idle(guest, 60)
        results["shutdown"] = shutdown(guest)
    finally:
        guest.close()


def match_word(words, label):
    return min((word for word in words if word["text"] == label),
               key=lambda word: int(word["left"]))


def preference_boot(options, results, index, resolution, action):
    guest = guest_for(options, options.out / f"boot-{index}", resolution)
    receipt = {"resolution": resolution}
    results.setdefault("boots", []).append(receipt)
    try:
        boot(guest)
        guest.wait("[SUNLIGHT-KV] State storage ready")
        action(guest, receipt)
        receipt["shutdown"] = shutdown(guest)
        subprocess.run(["fsck.fat", "-n", options.out / "state.raw"], check=True,
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    finally:
        guest.close()
        save(options.out / "checks.json", results)


def preferences(options, results):
    def seed(guest, receipt):
        pid, _ = launch(guest)
        words = screenshot_words(guest, "initial")
        place = match_word(words, "Places")
        divider = int(place["left"]) - 13 + 224
        original_column = int(match_word(words, "Folders")["left"])
        y = int(place["top"]) + 80
        guest.move(divider, y)
        guest.request("human-monitor-command", {"command-line": "mouse_button 1"})
        time.sleep(.4)
        guest.move(divider + 54, y)
        guest.request("human-monitor-command", {"command-line": "mouse_button 0"})
        words = screenshot_words(guest, "width-saved")
        assert abs(int(match_word(words, "Folders")["left"]) - original_column - 54) < 10
        guest.key("tab")
        guest.key("home")
        guest.key("ret")
        guest.key("home")
        guest.key("down")
        guest.key("ret")
        guest.capture("groups-collapsed")
        guest.key("ctrl", "b")
        assert "Drives" not in guest.capture("sidebar-hidden")
        close(guest, pid)
        offset = len(guest.read())
        pid, _ = launch(guest)
        guest.wait_match(r"\[FILES\] sidebar preferences restored", offset)
        assert "Drives" not in guest.capture("same-session-reopen")
        close(guest, pid)
        receipt["same_session_restored"] = True

    def read_back(guest, receipt, corrupt):
        offset = len(guest.read())
        pid, _ = launch(guest)
        guest.wait_match(r"\[FILES\] sidebar preferences restored", offset)
        assert "Drives" not in guest.capture("cold-hidden")
        guest.key("ctrl", "b")
        words = screenshot_words(guest, "cold-groups-and-width")
        places = match_word(words, "Places")
        drives = match_word(words, "Drives")
        assert int(drives["top"]) - int(places["top"]) < 45
        assert int(match_word(words, "Folders")["left"]) - int(places["left"]) in range(275, 310)
        if not corrupt:
            guest.key("ctrl", "b")
        close(guest, pid)
        receipt["cold_restored"] = True
        if corrupt:
            terminal, _ = launch(guest, "terminal", "Sunlight Terminal")
            offset = command(guest, "sunlight-kvctl put account:0:F junk")
            guest.wait_match(r"process_mark_finished pid=\d+ name='sunlight-kvctl' reason=exit code=0",
                             offset)
            capture = guest.capture("malformed-kv-put")
            assert re.search(r"\bOK\b", capture, re.I), capture
            close(guest, terminal)
            pid, _ = launch(guest)
            words = screenshot_words(guest, "invalid-record-defaults")
            places = match_word(words, "Places")
            assert int(match_word(words, "Folders")["left"]) - int(places["left"]) in range(220, 260)
            close(guest, pid)
            receipt["invalid_record_defaults"] = True

    preference_boot(options, results, 1, options.resolution, seed)
    preference_boot(options, results, 2, options.resolution,
                    lambda guest, receipt: read_back(guest, receipt, False))
    preference_boot(options, results, 3, (800, 600),
                    lambda guest, receipt: read_back(guest, receipt, True))


def overlap(options, results):
    partitioned_aux(options.out)
    guest = guest_for(options, options.out / "overlap", options.resolution)
    try:
        boot(guest)
        pid, _ = launch(guest)
        words = screenshot_words(guest, "mounted")
        place = match_word(words, "Places")
        label = match_word(words, "UIFIXTURE")
        offset = len(guest.read())
        guest.click(int(place["left"]) - 13 + 190,
                    int(label["top"]) + int(label["height"]) // 2)
        guest.wait_match(r"process_mark_finished pid=\d+ name='storagectl'.*code=0", offset)
        assert "Unmounted" in guest.capture("unmounted")
        guest.key("ctrl", "b")
        guest.key("ctrl", "b")
        guest.key("tab")
        guest.key("end")
        guest.capture("mount-row")
        query = guest.request("query-block")
        device = next(row["device"] for row in query if row["device"] == "aux")
        limits = {"device": device, "bps": 0, "bps_rd": 0, "bps_wr": 0, "iops": 0,
                  "iops_rd": 1, "iops_wr": 0}
        guest.request("block_set_io_throttle", limits)
        offset = len(guest.read())
        original = r"\[SCHED\] CREATED process #\d+ 'storagectl'"
        finished = r"process_mark_finished pid=(\d+) name='storagectl' reason=exit code=(\d+)"
        guest.key("ret")
        guest.wait_match(original, offset)
        guest.key("ret")
        guest.key("ctrl", "q")
        before_navigation = guest.read()[offset:]
        assert not re.search(finished, before_navigation), "mount retired before overlap was observed"
        results["overlap_before_child_exit"] = True
        assert len(re.findall(original, before_navigation)) == 1
        results["repeated_activation_one_child_while_pending"] = True
        guest.key("home")
        guest.key("down")
        guest.key("down")
        guest.key("ret")
        guest.wait_match(r'\[FILES\] navigate_done path="\s*[^"]*/Desktop\s*"', offset)
        guest.key("home")
        guest.key("down")
        guest.key("ret")
        assert not re.search(finished, guest.read()[offset:]), "mount retired before Home round trip"
        results["round_trip_before_child_exit"] = True
        guest.request("block_set_io_throttle", limits | {"iops_rd": 0})
        result = guest.wait_match(finished, offset)
        results["mount_child_pid"] = int(result[1])
        results["mount_exit"] = int(result[2])
        assert result[2] == "0"
        settled = guest.capture("after-completion")
        assert "Mounted" in settled and "Folders" in settled and "UIFIXTURE" in settled, settled
        trace = guest.read()[offset:]
        assert len(re.findall(original, trace)) == 1
        assert not re.search(r'\[FILES\] navigate_done path="\s*/mnt\s*"', trace)
        assert len(re.findall(r"\[VFS-C2J1A-NATIVE\] committed parent=2", trace)) == 1
        close(guest, pid)
        results["shutdown"] = shutdown(guest)
    finally:
        guest.close()


def toolbar(guest, results):
    pid, results["phases_ms"] = launch(guest)
    words = screenshot_words(guest, "home")
    places = match_word(words, "Places")
    left, top = int(places["left"]) - 14, int(places["top"]) - 45

    def navigate(path):
        offset = len(guest.read())
        guest.key("ctrl", "l")
        guest.type(path)
        guest.capture("location")
        guest.key("ret")
        guest.wait_match(r'\[FILES\] navigate_done path="\s*' + re.escape(path) + r'\s*"', offset)

    navigate("/mnt")
    click_word(guest, "grid", r"IMAGE\.PNG[.]?")
    assert "PNG" in guest.capture("preview")
    guest.key("ctrl", "f")
    guest.type("keep")
    filtered = guest.capture("filter")
    assert re.search(r"KEE[PR]\.TXT", filtered) and "IMAGE.PNG" not in filtered, filtered
    guest.key("esc")
    guest.key("f6")
    guest.capture("details")
    guest.click(left + 895, top)
    guest.capture("hidden-preview")
    guest.click(left + 932, top)
    guest.capture("menu")
    guest.key("esc")
    guest.key("ctrl", "b")
    guest.capture("hidden-sidebar")
    guest.key("ctrl", "b")
    guest.click(left + 132, top)
    guest.capture("up")
    guest.click(left + 60, top)
    guest.capture("back")
    guest.click(left + 98, top)
    guest.capture("forward")
    navigate("/usr/share")
    guest.capture("breadcrumbs")
    guest.click(left + 270, top)
    guest.capture("parent")
    close(guest, pid)
    results["shutdown"] = shutdown(guest)


def profile(guest, options, results):
    from PIL import Image, ImageChops
    meter = Telemetry(guest, options.iso.with_suffix(".sym"))
    memory = Memory(guest, options.iso.with_suffix(".sym"), options.ram)

    def checkpoint(label):
        time.sleep(3)
        start = meter.sample()
        time.sleep(10)
        end = meter.sample()
        results[label] = dict(pid=pid, phases=phases, frames=memory.sample(pid),
                              snapshot=end, cpu=meter.delta(start, end))
        save(options.out / "checks.json", results)

    if options.mode == "viewer":
        pid, _ = launch(guest, "sunlight-tasks icons", "Sunlight Icon Viewer")
        guest.capture("viewer")
        guest.key("f3")
        guest.capture("compare")
        close(guest, pid)
        return

    pid, phases = launch(guest)
    checkpoint("home")
    close(guest, pid)
    pid, phases = launch(guest, "sunlight-tasks", "Sunlight System Monitor")
    checkpoint("monitor")
    guest.key("ctrl", "5")
    guest.capture("services")
    close(guest, pid)
    pid, phases = launch(guest, "sunlight-files /usr/bin")
    guest.move(800, 330)

    def region():
        dump = guest.out / "sample.ppm"
        guest.request("screendump", {"filename": str(dump)})
        with Image.open(dump) as frame:
            return frame.crop((460, 180, 1080, 470))

    for layout in ("grid", "details"):
        if layout == "details":
            guest.key("f6")
        guest.capture(layout)
        samples = results[layout] = []
        for direction in ["down", "up"] * 5:
            time.sleep(.3)
            prior = region()
            start = time.monotonic_ns()
            button = dict(type="btn", data=dict(button="wheel-" + direction, down=True))
            guest.request("input-send-event", {"events": [button]})
            button["data"]["down"] = False
            guest.request("input-send-event", {"events": [button]})
            while time.monotonic_ns() - start < 2_000_000_000:
                diff = ImageChops.difference(prior, region()).convert("L")
                if sum(diff.histogram()[30:]) > 1000:
                    samples.append(round((time.monotonic_ns() - start) / 1e6))
                    break
            else:
                samples.append(None)
                break
        results[layout + "_frames"] = memory.sample(pid)
        save(options.out / "checks.json", results)
    close(guest, pid)
    if any(None in results[key] for key in ("grid", "details")):
        raise RuntimeError("Missing scanout transition")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("mode", choices=("toolbar", "cycles", "preferences", "scanout", "overlap",
                                         "profile", "viewer"))
    parser.add_argument("--cycles", type=int, default=30)
    parser.add_argument("--exercise", action="store_true")
    parser.add_argument("--ram", type=int, default=2048)
    parser.add_argument("--cpus", type=int, default=2)
    parser.add_argument("--label", default="UIFIXTURE")
    parser.add_argument("--resolution", type=lambda value: tuple(map(int, value.split("x"))),
                        default=(1280, 720))
    parser.add_argument("--uefi", action="store_true")
    parser.add_argument("--accel", choices=("kvm", "tcg"), default="kvm")
    options = parser.parse_args()
    options.out = options.out.resolve()
    options.iso = options.iso.resolve()
    options.out.mkdir(parents=True)
    results = {"mode": options.mode, "iso": str(options.iso)}
    try:
        prepare_image(options.out / "state.raw", "SUNSTATE")
        prepare_image(options.out / "aux.raw", options.label)
        storage_files(options.out)
        if options.mode in ("toolbar", "profile", "viewer"):
            guest = guest_for(options, options.out / options.mode, options.resolution)
            try:
                boot(guest)
                if options.mode == "toolbar":
                    toolbar(guest, results)
                else:
                    profile(guest, options, results)
                    results["shutdown"] = shutdown(guest)
            finally:
                guest.close()
        elif options.mode == "cycles":
            lifecycle(options, results)
        elif options.mode == "preferences":
            preferences(options, results)
        elif options.mode == "overlap":
            overlap(options, results)
        else:
            guest = guest_for(options, options.out / "scanout", options.resolution)
            try:
                boot(guest)
                pid, results["phases_ms"] = launch(guest)
                capture = guest.capture("files-native")
                assert "Places" in capture
                if options.label not in ("", "UIFIXTURE"):
                    assert options.label.casefold() in capture.casefold(), capture
                from PIL import Image
                actual = Image.open(guest.out / "files-native.png").size
                results["requested_scanout"] = options.resolution
                results["actual_scanout"] = actual
                close(guest, pid)
                results["shutdown"] = shutdown(guest)
            finally:
                guest.close()
        results["status"] = "PASS"
    except Exception as error:
        results["status"] = "FAIL"
        results["error"] = str(error) or type(error).__name__
        raise
    finally:
        save(options.out / "checks.json", results)


if __name__ == "__main__":
    main()
