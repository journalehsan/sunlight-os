#!/usr/bin/env python3
"""Focused Wise Owl and development SSH checks against disposable guests."""

import argparse
import os
from pathlib import Path
import re
import socket
import subprocess

from test_storage_dma_01a import (Guest, boot_ready, image_digest, launch,
                                 login, prepare_image, shutdown, wait, write_json)
from test_storage_dma_01a_wiseowl import close_console, focus_input, open_console, rendered_reply


def wiseowl(iso, work, result):
    state = work / "state.raw"
    prepare_image(state, "SUNSTATE")
    result["boots"] = boots = []
    for index, prompts in enumerate((("hello turn apple", "hello turn river"), ("hello turn moon",))):
        folder = work / f"boot-{index}"
        folder.mkdir()
        entry = {"turns": []}
        boots.append(entry)
        with (folder / "qemu.log").open("wb") as trace:
            guest, machine = launch(folder, iso, None, state, None, 1, 2048, "kvm", trace)
            with machine:
                try:
                    boot_ready(guest, machine, 1)
                    login(guest, machine, False)
                    entry["identity"] = re.search(r"identity status Ready fingerprint=(\w+)", guest.log())[1]
                    pid = open_console(guest, machine)
                    focus_input(guest, "native")
                    for turn, text in enumerate(prompts, 1):
                        entry["turns"].append(rendered_reply(
                            guest, turn, text, r"hello[,.]? wise owl local conversation"))
                    entry["closed"] = close_console(guest, machine, pid)
                    entry["shutdown"] = shutdown(guest, machine, True, 1)
                finally:
                    if machine.poll() is None:
                        machine.terminate()
        subprocess.run(["fsck.fat", "-n", state], check=True, stdout=subprocess.DEVNULL)
    assert boots[0]["identity"] == boots[1]["identity"]


def ssh(iso, work, result):
    import pexpect

    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    config = work / "ssh_config"
    subprocess.run(["python3", str(Path(__file__).resolve().parent / "ssh-dev/provision.py"),
                    "--dir", str(work), "--port", str(port), "--quiet"], check=True)
    guest = Guest(work)
    args = ["qemu-system-x86_64", "-machine", "q35,accel=kvm", "-cpu", "host", "-smp", "2",
            "-m", "2048", "-display", "none", "-vga", "virtio", "-no-reboot",
            "-serial", f"file:{guest.serial}", "-qmp", f"unix:{work / 'qmp.sock'},server=on,wait=off",
            "-cdrom", str(iso), "-boot", "d",
            "-drive", f"if=none,id=state,file={work / 'state.raw'},format=raw",
            "-device", "virtio-blk-pci,disable-modern=on,drive=state",
            "-netdev", f"user,id=app,hostfwd=tcp:127.0.0.1:{port}-10.0.2.15:22022",
            "-device", "virtio-net-pci,netdev=app,disable-modern=on"]
    with (work / "qemu.log").open("wb") as trace, subprocess.Popen(args, stdout=trace, stderr=trace) as machine:
        try:
            wait(guest, machine, r"\[SSH2D-DEV\] listening", timeout=120)
            wait(guest, machine, r"\[SESSION-CONFIG\] ELIGIBLE_BUNDLES PASS", timeout=120)
            with (work / "ssh-client.log").open("w") as log:
                for count in range(2):
                    with pexpect.spawn("ssh", ["-v", "-tt", "-F", str(config), "sunlight-dev"],
                                       timeout=20, encoding="utf-8", logfile=log,
                                       dimensions=(30, 100), env={**os.environ, "TERM": "xterm"}) as client:
                        client.expect(r'Authenticated to .* using "publickey"')
                        result["accepted_keys"] = count + 1
                        client.expect(r"[$#>]")
                        marker = f"sm03a-ssh-{count}"
                        client.sendline(f"echo {marker}")
                        client.expect(rf"\x07{marker}\r*\n")
                        client.sendline("exit")
                        client.expect(pexpect.EOF)
                        client.close()
                        assert client.exitstatus == 0
                    result["authenticated_sessions"] = count + 1
            result["shutdown"] = shutdown(guest, machine, True, 1)
        finally:
            if machine.poll() is None:
                machine.terminate()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("wiseowl", "ssh"))
    parser.add_argument("iso", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    iso, work = args.iso.resolve(), args.work.resolve()
    os.umask(0o077)
    work.mkdir()
    result = {"status": "FAIL", "iso_sha256": image_digest(iso)}
    try:
        {"wiseowl": wiseowl, "ssh": ssh}[args.mode](iso, work, result)
        result["status"] = "PASS"
    except Exception as error:
        result["error"] = repr(error)
        raise
    finally:
        write_json(work / "result.json", result)
