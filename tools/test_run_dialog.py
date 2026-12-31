#!/usr/bin/env python3
"""Exercise Desktop Run through native QEMU input and capture screenshots."""

import argparse
import json
import re
import socket
import subprocess
import time
from pathlib import Path


class Guest:
    def __init__(self, directory):
        self.directory = directory
        self.serial = directory / "serial.log"

    def qmp(self, command, **arguments):
        with socket.socket(socket.AF_UNIX) as sock:
            sock.settimeout(15)
            sock.connect(str(self.directory / "qmp.sock"))
            with sock.makefile("rwb") as stream:
                stream.readline()
                for operation, params in (("qmp_capabilities", {}), (command, arguments)):
                    stream.write(json.dumps({"execute": operation, "arguments": params}).encode() + b"\n")
                    stream.flush()
                    while True:
                        reply = json.loads(stream.readline())
                        if "event" not in reply:
                            break
                    if "error" in reply:
                        raise RuntimeError(reply["error"])
                return reply["return"]

    def key(self, chord, settle=True):
        self.qmp("send-key", keys=[{"type": "qcode", "data": key} for key in chord.split("-")],
                 **{"hold-time": 55})
        if settle:
            time.sleep(0.095)

    def type(self, text):
        special = {"/": "slash", "~": "shift-grave-accent", " ": "spc", "-": "minus",
                   ".": "dot", '"': "shift-apostrophe", "=": "equal", "_": "shift-minus"}
        for letter in text:
            self.key(special.get(letter, letter))

    def click(self, x, y, screen):
        def monitor(command):
            self.qmp("human-monitor-command", **{"command-line": command})

        from PIL import Image

        sprite = Image.open(Path(__file__).resolve().parent.parent / "assets/cursors/pointer.tga").convert("RGBA")
        opaque = [(dx, dy, sprite.getpixel((dx, dy))[:3])
                  for dy in range(sprite.height) for dx in range(sprite.width)
                  if sprite.getpixel((dx, dy))[3] == 255]
        anchor_x, anchor_y, color = next(pixel for pixel in opaque if pixel[2] != (0, 0, 0))

        def pointer():
            # Raw QMP frames avoid PNG compression on each steering step.
            sample = self.directory / "pointer-sample.ppm"
            self.qmp("screendump", filename=str(sample))
            with Image.open(sample) as image:
                frame = image.convert("RGB")
            pixels = frame.tobytes()
            position = pixels.find(bytes(color))
            while position != -1:
                index = position // 3
                left = index % screen[0] - anchor_x
                top = index // screen[0] - anchor_y
                if (position % 3 == 0 and 0 <= left <= screen[0] - sprite.width
                        and 0 <= top <= screen[1] - sprite.height
                        and all(frame.getpixel((left + dx, top + dy)) == rgb for dx, dy, rgb in opaque)):
                    return left + 3, top + 2
                position = pixels.find(bytes(color), position + 1)
            raise RuntimeError("The native pointer sprite was not found")

        for _ in range(80):
            old_x, old_y = pointer()
            delta_x, delta_y = x - old_x, y - old_y
            if max(abs(delta_x), abs(delta_y)) <= 4:
                break
            dx = max(-12, min(12, round(delta_x / 3)))
            dy = max(-12, min(12, round(delta_y / 3)))
            steps = min(12, max(1, max(abs(delta_x), abs(delta_y)) // 32))
            # Avoid overshooting the short axis on long diagonal moves.
            if steps > 1:
                if abs(delta_x) < 24 * steps:
                    dx = 0
                if abs(delta_y) < 24 * steps:
                    dy = 0
            for _ in range(steps):
                monitor(f"mouse_move {dx} {dy}")
                time.sleep(0.035)
            time.sleep(0.08)
        else:
            raise RuntimeError(f"Pointer did not reach ({x}, {y})")
        monitor("mouse_button 1")
        time.sleep(0.18)
        monitor("mouse_button 0")
        time.sleep(0.22)

    def wait(self, pattern, start=0, timeout=45):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if match := re.search(pattern, self.log()[start:]):
                return match
            time.sleep(0.025)
        raise RuntimeError(f"Missing guest marker: {pattern}")

    def log(self):
        return self.serial.read_text(errors="replace") if self.serial.exists() else ""

    def shot(self, name):
        time.sleep(0.15)
        path = self.directory / f"{name}.png"
        self.qmp("screendump", filename=str(path), format="png")
        with path.open("rb") as stream:
            header = stream.read(24)
        return [int.from_bytes(header[start:start + 4], "big") for start in (16, 20)]


def exercise(guest, evidence, full):
    opened = r"launch\[(\d+)\][^\n]* Run phase=window_visible_on_screen timestamp_ms=(\d+) delta=(\d+)ms pid=(\d+)"
    settled = r"process_reaped pid=(\d+) name='sunlight-runner' user_frames=(\d+)"

    def launch(chord="meta_l-r"):
        start = len(guest.log())
        requested = time.monotonic_ns()
        guest.key(chord, settle=False)
        visible = guest.wait(opened, start)
        connected = guest.wait(
            rf"launch\[{visible[1]}\][^\n]* Run phase=display_connect_start timestamp_ms=(\d+) [^\n]*pid={visible[4]}", start)
        evidence.setdefault("launch", []).append({
            "pid": int(visible[4]),
            "shell_launch_to_visible_ms": int(visible[3]),
            "connect_to_visible_ms": int(visible[2]) - int(connected[1]),
            "host_shortcut_to_observation_ms": (time.monotonic_ns() - requested) // 1_000_000,
        })
        return start

    def close(start):
        guest.key("esc")
        pid = evidence["launch"][-1]["pid"]
        close_record = guest.wait(settled.replace("(\\d+)", f"({pid})", 1), start)
        evidence.setdefault("reaped", []).append({
            "pid": int(close_record[1]), "user_frames": int(close_record[2]),
        })

    guest.wait(r"\[DISPLAY\] metrics published")
    guest.wait(r"\[SESSION-CONFIG\] ELIGIBLE_BUNDLES PASS")
    time.sleep(0.5)
    guest.key("ret")
    guest.type("root")
    guest.key("ret")
    guest.wait(r"\[DISPLAY\] \[SESSION\] activated")
    guest.wait(r"\[VORTEX\].*session component ready")
    time.sleep(1.5)
    start = launch()
    screen = guest.shot("initial-dark")
    evidence["resolution"] = screen
    if not full:
        close(start)
        return

    origin_x = (screen[0] - 522) // 2 + 1
    origin_y = (screen[1] - 357) // 2 + 24

    def click(x, y):
        guest.click(origin_x + x, origin_y + y, screen)

    guest.key("meta_l-r")
    guest.key("ctrl-spc")
    assert len(re.findall(opened, guest.log()[start:])) == 1, "Duplicate Run window"
    evidence["repeat_shortcut"] = "PASS"

    edit = len(guest.log())
    guest.type("cal")
    guest.wait(r"\[RUNNER\] suggestions_ready", edit)
    guest.key("down")
    guest.shot("executable-autocomplete")
    guest.key("tab")
    guest.key("ret")
    guest.wait(r"Calculator phase=window_visible_on_screen", edit)
    guest.wait(settled, start)
    guest.key("alt-f4")
    evidence["graphical_launch"] = "PASS"

    start = launch("ctrl-spc")
    guest.key("up")
    guest.wait(r"\[RUNNER\] suggestions_ready", start)
    guest.shot("recent")
    guest.key("esc")
    assert not re.search(settled, guest.log()[start:]), "First Escape closed Run"
    evidence["history_reopen"] = "PASS"
    click(170, 308)
    guest.shot("initial-light")
    guest.type('"/bi')
    guest.wait(r"\[RUNNER\] suggestions_ready", start)
    guest.shot("directory-autocomplete")
    guest.key("ctrl-a")
    guest.type("calculator")
    click(132, 253)
    guest.shot("admin-selected")
    guest.key("ret")
    guest.wait(r"\[RUNNER\] administrative_launch_unavailable", start)
    guest.shot("authorization-unavailable")
    assert not re.search(r"Calculator phase=window_visible_on_screen", guest.log()[start:])
    evidence["admin_denial"] = "PASS"
    click(132, 253)
    guest.key("ctrl-a")
    guest.type("nosuchapplication")
    guest.key("ret")
    guest.shot("invalid-command")
    click(372, 308)
    guest.wait(settled, start)
    evidence["pointer_cancel"] = "PASS"

    start = launch()
    guest.type('"/bin/calculator"')
    guest.key("ctrl-shift-ret")
    guest.wait(r"\[RUNNER\] administrative_launch_unavailable", start)
    assert "Calculator phase=window_visible_on_screen" not in guest.log()[start:]
    evidence["admin_chord"] = "PASS"
    guest.key("esc")
    guest.wait(settled, start)

    start = launch()
    click(454, 94)
    guest.wait(r"Sunlight Dialog phase=window_visible_on_screen", start, timeout=12)
    guest.shot("browse")
    guest.key("esc")
    guest.key("esc")
    guest.wait(settled, start)
    evidence["browse_cancel"] = "PASS"

    start = launch()
    guest.type('"/bin/sunlight-terminal"')
    guest.key("ret")
    guest.wait(r"Sunlight Terminal phase=window_visible_on_screen", start)
    guest.wait(settled, start)
    evidence["native_terminal"] = "PASS"
    start = launch()
    click(71, 308)
    guest.shot("history-cleared")
    close(start)
    start = launch()
    guest.key("up")
    time.sleep(0.6)
    assert "suggestions_ready" not in guest.log()[start:]
    close(start)
    evidence["clear_history"] = "PASS"
    evidence["suggestion_ms"] = [int(value) for value in re.findall(
        r"\[RUNNER\] suggestions_ready elapsed_ms=(\d+)", guest.log())]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("results", type=Path)
    parser.add_argument("--full", action="store_true")
    parser.add_argument("--resolution", type=str, help="Request this VirtIO GPU mode (WxH)")
    options = parser.parse_args()
    directory = options.results.resolve()
    directory.mkdir(parents=True)
    guest = Guest(directory)
    evidence = {}
    video = ["-vga", "std"]
    if options.resolution:
        width, height = map(int, options.resolution.split("x"))
        video = ["-vga", "none", "-device", f"virtio-vga,xres={width},yres={height}"]
    command = ["qemu-system-x86_64", "-machine", "q35,accel=kvm", "-cpu", "host",
               "-m", "4096", "-smp", "2", "-display", "none", "-nic", "none",
               "-serial", f"file:{guest.serial}",
               "-qmp", f"unix:{directory / 'qmp.sock'},server=on,wait=off",
               *video,
               "-cdrom", str(options.iso.resolve()), "-boot", "d"]
    with (directory / "qemu.log").open("wb") as log:
        machine = subprocess.Popen(command, stdout=log, stderr=log)
        try:
            exercise(guest, evidence, options.full)
            evidence["status"] = "PASS"
        except Exception as error:
            evidence.update(status="PARTIAL", error=str(error))
            if (directory / "qmp.sock").exists():
                guest.shot("stopped")
            raise
        finally:
            if machine.poll() is None:
                guest.qmp("quit")
            machine.wait(timeout=15)
            (directory / "results.json").write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    main()
