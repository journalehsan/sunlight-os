#!/usr/bin/env python3
"""Run a matched shutdown case on a fresh, disposable guest."""

import argparse
from contextlib import ExitStack
import os
from pathlib import Path
import subprocess
import time

from test_service_manager_03a_desktop import show
from test_service_manager_03a_regression import ssh
from test_service_manager_03b_1_desktop import authorized_session
from test_storage_dma_01a import boot_ready, command, login, verify_shutdown, wait, write_json
from test_storage_dma_01a_wiseowl import open_console


def exercise(guest, machine, connect, prompt, result):
    options = result["options"]
    case = options["case"]
    boot_ready(guest, machine, options["cpus"], autostart=False)
    if case != "A":
        login(guest, machine, console=False)
    pids = result["pids"] = {}
    with ExitStack() as stack:
        if case in "GH":
            pids["files"] = show(guest, machine, "sunlight-files", "Sunlight Files")
            pids["calendar"] = show(guest, machine, "sunlight-calendar", "Sunlight Calendar")
        if case in "EH":
            pids["owl"] = open_console(guest, machine)
        if case in "CH" or options["request"] == "guest" or options["recovery"]:
            pids["terminal"] = show(guest, machine, "terminal", "Sunlight Terminal")
            wait(guest, machine, rf"\[PTY-SLOT\].*creator={pids['terminal']}:")
        if case in "DH":
            mark = len(guest.log())
            client = stack.enter_context(authorized_session(connect, prompt, result))
            pids["ssh"] = int(wait(guest, machine, r"\[SSH2D\] launched pid=(\d+).*uid=1000", mark)[1])
            client.sendline("echo shutdown01ssh")
            client.expect(r"\x07shutdown01ssh\r*\n")
            prompt(client)
        if options["recovery"]:
            mark = len(guest.log())
            command(guest, "/mnt/SM03B.ELF d")
            wait(guest, machine, r"SM03B PASS", mark, timeout=120)
        if case in "FH":
            mark = len(guest.log())
            pids["audio"] = show(guest, machine, "/bin/melody-mina /mnt/SAMPLE.WAV", "Melody Mina")
            wait(guest, machine, r"\[AUDIOD\] dma-progress frames=[1-9]", mark)
            if options["eof"]:
                wait(guest, machine, r"\[MEDIA\]\[eof\]", mark, timeout=120)
        if options["request"] == "guest" and case in "FH":
            guest.key("alt-tab")
        offset = len(guest.log())
        result["shutdown_serial_offset"] = offset
        started = time.monotonic_ns()
        if options["request"] == "guest":
            command(guest, "shutdown", before_enter=lambda: result.update(
                host_request_ns=time.monotonic_ns()))
        else:
            result["host_request_ns"] = started
            guest.qmp("system_powerdown")
            result["host_qmp_reply_ns"] = time.monotonic_ns()
        try:
            result["shutdown"] = verify_shutdown(guest, machine, offset, 2)
        except subprocess.TimeoutExpired:
            result["qemu_alive_at_timeout"] = machine.poll() is None
            try:
                result["qmp_at_timeout"] = guest.qmp("query-status")
            except (OSError, RuntimeError) as error:
                result["observation_error"] = repr(error)
            raise
        finally:
            result["shutdown_tail"] = guest.log()[offset:].splitlines()
        result["host_qemu_exit_observed_ns"] = time.monotonic_ns()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--probe", required=True, type=Path)
    parser.add_argument("--audio-asset", required=True, type=Path)
    parser.add_argument("--case", choices="ABCDEFGH", required=True)
    parser.add_argument("--accel", choices=("kvm", "tcg"), default="kvm")
    parser.add_argument("--cpus", type=int, choices=(1, 4), default=4)
    parser.add_argument("--memory", type=int, choices=(512, 2048), default=2048)
    parser.add_argument("--request", choices=("host", "guest"), default="host")
    parser.add_argument("--recovery", action="store_true")
    parser.add_argument("--eof", action="store_true")
    options = parser.parse_args()
    if options.case == "A" and (options.recovery or options.request == "guest"):
        parser.error("case A is a login-screen control")
    work = options.work.resolve()
    os.umask(0o077)
    work.mkdir(parents=True)
    result = {
        "status": "PARTIAL",
        "options": {key: str(value) if isinstance(value, Path) else value
                    for key, value in vars(options).items()},
    }
    try:
        ssh(options.iso.resolve(), work, result, cpus=options.cpus, memory=options.memory,
            accel=options.accel, exercise=exercise, probe=options.probe, probe_name="SM03B.ELF",
            audio_asset=options.audio_asset)
        result["status"] = "PASS"
    except Exception as error:
        result["error"] = repr(error)
        raise
    finally:
        write_json(work / "result.json", result)


if __name__ == "__main__":
    main()
