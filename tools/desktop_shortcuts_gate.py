#!/usr/bin/env python3
"""Verify lifecycle shortcuts through PS/2 on a native release desktop."""

import argparse
import csv
import io
import json
from pathlib import Path
import re
import subprocess

from desktop_tty_ux_gate import Guest


def run(guest):
    checks = []

    def passed(label):
        checks.append(label)
        (guest.out / "checks.json").write_text(json.dumps(checks, indent=2) + "\n")
        print(f"PASS: {label}", flush=True)

    def launch(command, title):
        start = len(guest.read())
        guest.key("meta_l", "r")
        guest.visible_pid("Run", start)
        guest.type(command)
        guest.key("ret")
        return guest.visible_pid(title, start)

    def remains_open(pid):
        serial = guest.read()
        assert not re.search(rf"app_window_detached pid={pid} |process_mark_finished pid={pid} ", serial)

    def close(pid, *chord):
        guest.key(*chord)
        guest.wait_app_closed(pid)

    def screen(name, word):
        text = guest.capture(name).lower()
        assert word in text, text

    def next_visible(title, *chord):
        start = len(guest.read())
        guest.key(*chord)
        return guest.visible_pid(title, start)

    def tab_edge(tab, phase, *chord):
        marker = f"[TERM][TAB] tab={tab} phase={phase} "
        count = guest.read().count(marker)
        guest.key(*chord)
        guest.wait(marker, count + 1)

    guest.wait("[TTY]  Login screen ready", timeout=180)
    guest.wait("[SESSION-FOUNDATION] SERVICE_READY PASS")
    guest.key("ret")
    guest.type("root")
    guest.key("ret")
    guest.wait("[SESSION-FOUNDATION] SHELL_READY PASS")
    guest.wait("[SESSION] switched to F2 GraphicalDesktop")
    welcome = guest.wait_match(
        r"Welcome to SunlightOS phase=window_visible_on_screen[^\r\n]* pid=(\d+)"
        r"|\[SESSION-CONFIG\] welcome not in catalog")
    if welcome[1]:
        close(int(welcome[1]), "alt", "f4")

    calculator = launch("calculator", "Calculator")
    guest.key("ctrl", "w")
    guest.key("2")
    screen("01-calculator-after-ctrl-w", "calculator")
    remains_open(calculator)
    close(calculator, "ctrl", "q")
    passed("Calculator survives Ctrl+W and quits cleanly on Ctrl+Q")

    edit = launch("sunlight-edit", "Sunlight Edit")
    guest.type("shortcut draft")
    guest.key("alt", "f4")
    screen("02-edit-alt-f4-confirmation", "discard")
    guest.key("esc")
    screen("03-edit-cancel-preserves-text", "shortcut draft")
    remains_open(edit)
    guest.key("ctrl", "q")
    screen("04-edit-ctrl-q-confirmation", "discard")
    data = subprocess.check_output(
        ["tesseract", str(guest.out / "04-edit-ctrl-q-confirmation.png"), "stdout",
         "--psm", "11", "tsv"], stderr=subprocess.DEVNULL, text=True)
    discard = next(row for row in csv.DictReader(io.StringIO(data), delimiter="\t")
                   if row["text"].strip().lower() == "discard")
    guest.click(int(discard["left"]) + int(discard["width"]) // 2,
                int(discard["top"]) + int(discard["height"]) // 2)
    guest.wait_app_closed(edit)
    passed("Edit uses confirmation for both close routes; cancel preserves draft")

    files = launch("sunlight-files", "Sunlight Files")
    guest.key("ctrl", "w")
    second_files = next_visible("Sunlight Files", "ctrl", "n")
    assert second_files != files
    close(second_files, "alt", "f4")
    remains_open(files)
    close(files, "ctrl", "q")
    passed("Files opens an independent second window and settles both instances")

    melody = launch("melody-mina", "Melody Mina")
    guest.key("ctrl", "w")
    screen("05-melody-after-ctrl-w", "melody")
    remains_open(melody)
    close(melody, "alt", "f4")
    tasks = launch("sunlight-tasks", "Sunlight System Monitor")
    guest.key("ctrl", "w")
    screen("06-tasks-after-ctrl-w", "system monitor")
    remains_open(tasks)
    close(tasks, "ctrl", "q")
    passed("Melody Mina and Sunlight System Monitor survive Ctrl+W and settle on close")

    terminal = launch("sunlight-terminal", "Sunlight Terminal")
    guest.wait("[TERM][TAB] tab=1 phase=tab_attached_to_pty ")
    destroy = "[PTY] destroy"
    initial_destroys = guest.read().count(destroy)
    tab_edge(2, "tab_attached_to_pty", "ctrl", "t")
    tab_edge(1, "tab_focused", "ctrl", "tab")
    tab_edge(2, "tab_focused", "ctrl", "shift", "tab")
    guest.key("ctrl", "shift", "t")
    guest.key("ctrl", "w")
    guest.wait(destroy, initial_destroys + 1)
    remains_open(terminal)
    assert "[TERM][TAB] tab=3 phase=tab_state_allocated " not in guest.read()
    guest.type("echo tabonealive\n")
    screen("07-terminal-survives-tab-close", "tabonealive")

    start = len(guest.read())
    guest.type("top\n")
    guest.wait_match(r"CREATED process[^\r\n]* 'top'", start)
    screen("08-terminal-foreground", "cpu")
    for key in ("w", "t", "n", "q"):
        guest.key("ctrl", key)
    remains_open(terminal)
    assert "[TERM][TAB] tab=3 phase=tab_state_allocated " not in guest.read()
    guest.key("ctrl", "c")
    guest.wait_match(r"process_reaped pid=\d+ name='top'", start)
    guest.type("echo shellback\n")
    screen("09-terminal-foreground-settled", "shellback")

    second_terminal = next_visible("Sunlight Terminal", "ctrl", "n")
    assert second_terminal != terminal
    close(second_terminal, "ctrl", "q")
    remains_open(terminal)
    tab_edge(3, "tab_attached_to_pty", "ctrl", "t")
    close(terminal, "alt", "f4")
    guest.wait(destroy, initial_destroys + 4)
    shell_reaps = r"process_reaped pid=(\d+) name='sshl\d+'"
    guest.wait_match(rf"(?:{shell_reaps}[\s\S]*?){{4}}")
    shells = set(re.findall(shell_reaps, guest.read()))
    for pid in shells:
        guest.wait_reaped(pid)
    passed("Terminal tab and window shortcuts, foreground PTY, and session teardown")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--accel", choices=("kvm", "tcg"), default="kvm")
    parser.add_argument("--firmware", choices=("bios", "uefi"), default="bios")
    args = parser.parse_args()
    guest = Guest(args.iso, args.out, accel=args.accel, offline=True,
                  optical_firmware="" if args.firmware == "bios" else None)
    try:
        run(guest)
    finally:
        guest.close()


if __name__ == "__main__":
    main()
