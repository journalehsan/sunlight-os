#!/usr/bin/env python3
"""Exercise the actual Console on the private nested compositor."""
import argparse
import json
import os
from pathlib import Path
import re
import signal
import socket
import struct
import subprocess
import sys
import time

sys.dont_write_bytecode = True
from qualify import finish_stack, prepare, save, stack_open, wait_stopped


class PrivatePointer:
    """Minimal Wayland virtual pointer client for this one synthetic workspace."""

    def __init__(self, path):
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.settimeout(3)
        self.socket.connect(str(path))
        self.wire = self.socket.makefile("rb")
        self.request(1, 1, 2)  # wl_display.get_registry
        events = self.sync(3)
        for obj, op, payload in events:
            if (obj, op) == (2, 0):
                name, length = struct.unpack_from("=II", payload)
                interface = payload[8:8 + length - 1]
                if interface == b"zwlr_virtual_pointer_manager_v1":
                    self.socket.sendall(struct.pack("=IIII", 2, ((24 + ((length + 3) & ~3)) << 16),
                                                    name, length)
                                        + interface.ljust((length + 3) & ~3, b"\0")
                                        + struct.pack("=II", 1, 4))
                    self.request(4, 0, 0, 5)  # Create pointer for the default seat.
                    self.callback = 6
                    self.sync(self.callback)
                    return
        raise RuntimeError("private compositor did not advertise virtual pointers")

    def request(self, obj, opcode, *words):
        length = 8 + 4 * len(words)
        self.socket.sendall(struct.pack(f"={2 + len(words)}I", obj, (length << 16) | opcode, *words))

    def sync(self, callback):
        self.request(1, 0, callback)
        events = []
        while True:
            header = self.wire.read(8)
            if len(header) != 8:
                raise RuntimeError("private Wayland connection closed")
            obj, descriptor = struct.unpack("=II", header)
            opcode, size = descriptor & 0xFFFF, descriptor >> 16
            payload = self.wire.read(size - 8)
            if (obj, opcode) == (1, 0):
                raise RuntimeError("private Wayland protocol error")
            if obj == callback:
                return events
            events.append((obj, opcode, payload))

    def click(self, x, y, width, height):
        timestamp = int(time.monotonic() * 1000) & 0xFFFFFFFF
        for opcode, words in ((1, (timestamp, x, y, width, height)),
                              (2, (timestamp, 272, 1)), (2, (timestamp, 272, 0))):
            self.request(5, opcode, *words)
            self.request(5, 4)
            self.callback += 1
            self.sync(self.callback)
            time.sleep(0.055)

    def close(self):
        self.wire.close()
        self.socket.close()


def validate_workspace():
    runtime = Path(os.environ["XDG_RUNTIME_DIR"])
    display = os.environ["WAYLAND_DISPLAY"]
    if runtime.parent != Path("/tmp") or not runtime.name.startswith("owlc02.") or display.startswith("/"):
        raise RuntimeError("use the dedicated nested compositor created by gui-run.sh")
    instances = json.loads(subprocess.check_output(["hyprctl", "-j", "instances"], timeout=5))
    if len(instances) != 1 or instances[0]["wl_socket"] != display:
        raise RuntimeError("expected exactly one private Wayland compositor")
    return instances[0], runtime / display


def exercise(stack, profile, instance, socket_path):
    hypr = ["hyprctl", "-i", instance["instance"]]
    console = stack.pids["console"]
    measurements = {"console_pid": console}

    def command(*args, **kwargs):
        return subprocess.check_output(args, timeout=5, **kwargs)

    def own_window():
        windows = json.loads(command(*hypr, "-j", "clients"))
        if any(window["pid"] != console for window in windows):
            raise RuntimeError("unrelated client in private workspace")
        return windows[0] if windows else None

    deadline = time.monotonic() + 8
    while time.monotonic() < deadline and not own_window():
        time.sleep(0.02)
    window = own_window()
    if not window or not re.fullmatch(r"0x[0-9a-fA-F]+", window["address"]):
        raise RuntimeError("Console did not present a private window")
    measurements["window"] = {key: window[key] for key in ("at", "size", "class", "pid")}
    measurements["presentation_ms_since_launch"] = (time.monotonic() - stack.start) * 1000
    measurements["idle_processes"] = stack.snapshot()
    monitor, = json.loads(command(*hypr, "-j", "monitors"))
    dimensions = monitor["width"], monitor["height"]
    address = window["address"]
    command(*hypr, "dismissnotify", "-1")
    pointer = PrivatePointer(socket_path)

    def key(key_name, modifiers=""):
        dispatch = (f"hl.dispatch(hl.dsp.send_shortcut({{ key = '{key_name}', "
                    f"mods = '{modifiers}', window = 'address:{address}' }}))")
        if command(*hypr, "eval", dispatch).strip() != b"ok":
            raise RuntimeError(f"private key dispatch failed: {key_name}")

    def click(x, y):
        view = own_window()
        pointer.click(view["at"][0] + x, view["at"][1] + y, *dimensions)

    def capture(name):
        time.sleep(0.2)
        if own_window() is None:
            raise RuntimeError("no Console surface to capture")
        command("grim", profile / f"{name}.png")

    def paste(text):
        command("wl-copy", "--type", "text/plain;charset=utf-8", input=text.encode())
        key("V", "CTRL")
        time.sleep(0.04)

    def trace():
        end = time.monotonic() + 8
        while time.monotonic() < end:
            position = log.tell()
            line = log.readline()
            if not line.endswith("\n"):
                log.seek(position)
                time.sleep(0.01)
            elif line.startswith("guidance_turn "):
                return json.loads(line[len("guidance_turn "):])
        raise RuntimeError("no reply trace from actual GUI request")

    try:
        with stack.logpath.open() as log:
            log.seek(0, os.SEEK_END)
            first = "What is Rust"
            click(36, 116)
            paste(first)
            key("Return", "SHIFT")
            paste("ownership?")
            command("wl-copy", "clipboard control")
            key("A", "CTRL")
            key("C", "CTRL")
            time.sleep(0.15)
            measurements["multiline_clipboard"] = command("wl-paste", "-n").decode() == first + "\nownership?"
            key("End")
            key("Return")
            measurements["multiline_trace"] = trace()
            capture("multiline-response")
            click(36, 116)
            paste("Compare ownership and borrowing in a table")
            key("Return")
            measurements["table_trace"] = trace()
            measurements["new_conversation"] = (measurements["multiline_trace"]["conversation_id"]
                                                  != measurements["table_trace"]["conversation_id"])
            capture("table-dark")
            click(33, 323)
            capture("settings")
            view_width = window["size"][0]
            nav_width = 198 if view_width >= 740 else 54
            click(nav_width + 17 + 82 + 35, 145)
            click(36, 157)
            capture("table-light")
            command("wl-copy", "clipboard control")
            click(own_window()["size"][0] - 100, 183)
            copied = command("wl-paste", "-n").decode()
            measurements["assistant_table_copy"] = "Rust ownership" in copied and "Rust borrowing" in copied
            click(36, 116)
            paste("Does Limine indirectly start Session Manager?")
            key("Return")
            measurements["proof_trace"] = trace()
            capture("proof-citations")
            key("E", "CTRL SHIFT")
            capture("proof-details")
            click(36, 116)
            for _ in range(9):
                paste("What is an operating system?")
                key("Return")
                trace()
                time.sleep(0.12)
            capture("long-response-latest")
            key("Page_Up")
            capture("long-response-scrolled")
            measurements["post_long_processes"] = stack.snapshot()
            click(36, 116)
            os.kill(stack.pids["indexd"], signal.SIGTERM)
            wait_stopped(stack.pids["indexd"])
            paste("Does Limine indirectly start sunlightd?")
            key("Return")
            measurements["service_failure_trace"] = trace()
            capture("service-failure")
    finally:
        command("wl-copy", "--clear")
        if own_window():
            click(own_window()["size"][0] - 17, 19)
            try:
                result = stack.launcher.wait(timeout=3)
                measurements["csd_close_exit"] = result
            except subprocess.TimeoutExpired:
                key("Q", "CTRL")
                measurements["keyboard_quit_exit"] = stack.launcher.wait(timeout=8)
        measurements["surface_detached"] = own_window() is None
        pointer.close()
    return measurements


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    args.bin = args.bin.resolve(strict=True)
    args.out = args.out.resolve()
    args.interval_ms, args.settle = 25, 0.4
    args.out.mkdir(mode=0o700)
    instance, socket_path = validate_workspace()
    profile = prepare(args.out / "workspace")
    with stack_open(args, profile, "visual", ui=True) as stack:
        details = exercise(stack, profile, instance, socket_path)
        save(args.out / "visual.json", {**finish_stack(stack), "verification": details})


if __name__ == "__main__":
    main()
