#!/usr/bin/env python3
"""Disposable native protected desktop lifecycle gate."""
import argparse
import json
import os
from pathlib import Path
import re
import select
import socket
import secrets
import subprocess
import termios
import time

from desktop_tty_ux_gate import Guest as PointerGuest, normal_close_patterns
from test_uac_gui import Guest, disposable_iso, digest, type_command
from test_uac_gui_01a import Qualification


class Desktop(Guest):
    locate_pointer = staticmethod(PointerGuest.locate_pointer)
    move = PointerGuest.move
    pointer = PointerGuest.pointer

    def request_qmp(self, command, arguments):
        return self.qmp(command, **arguments)

    def launch(self, command, title):
        start = len(self.log())
        self.key("meta_l-r")
        runner = self.visible("Run", start)
        type_command(self, command)
        pid = self.visible(title, start)
        self.closed(runner)
        return pid

    def visible(self, title, start):
        return self.wait(rf"{title} phase=window_visible_on_screen.*? pid=(\d+)", start, 15)[1]

    def closed(self, pid):
        for pattern in normal_close_patterns(pid):
            self.wait(pattern, timeout=10)

    def login(self, user, secret):
        start = len(self.log())
        self.key("tab")
        self.key("tab")
        type_command(self, user)
        type_command(self, secret)
        self.wait(r"\[DISPLAY\] \[SESSION\] activated", start, 35)
        self.wait(r"\[VORTEX\].*session component ready", start, 35)
        time.sleep(1)

    def terminal(self):
        start = len(self.log())
        pid = self.launch("terminal", "Sunlight Terminal")
        self.wait(r"\[TERM\].*tab_attached_to_pty", start, 10)
        time.sleep(.6)
        return pid

    def inventory(self):
        row = self.wait(r"\[GUI-01B\] inventory .*uac_maps=\d+", len(self.log()), 5)
        return {key: int(value) for key, value in re.findall(r"(\w+)=(\d+)", row[0])}

    request = request_qmp

    def start_request(self, command, leaf):
        start = len(self.log())
        type_command(self, command)
        owner = self.wait(rf"requester id=(\d+:\d+) pid=(\d+) action=Create leaf={leaf}", start, 10)
        self.wait(rf"visible id={owner[1]} ", start, 5)
        return start, owner[1], owner[2]

    def arm(self, start):
        self.key("ctrl-alt-a")
        self.wait("attention armed", start, 2)

    def decide(self, secret):
        self.type(secret)
        self.key("tab")
        self.key("ret")

    def fresh(self, secret, leaf="a"):
        start, request, pid = self.start_request(f"runas --vfs-work create {leaf} fresh gui", leaf)
        self.arm(start)
        self.decide(secret)
        self.wait(rf"Approved id={request}\b", start, 6)
        self.wait(rf"committed Create slot={leaf} pid={pid} ", start, 6)
        self.wait(rf"consumed id={request} result=3", start, 6)
        self.wait(rf"process_reaped pid={pid} .*ipc_cleared=0", start, 6)
        self.dismiss(start)
        return request

    def dismiss(self, start):
        self.key("esc")
        self.wait("display visible=false", start, 5)
        self.wait(r"\[TERM\] focus gained", start, 5)

    def apps(self, label, evidence):
        receipts = evidence[label] = {}
        files = self.launch("sunlight-files", "Sunlight Files")
        start = len(self.log())
        self.key("ctrl-n")
        second = self.visible("Sunlight Files", start)
        assert files != second
        self.key("alt-f4")
        self.closed(second)
        assert f"app_window_detached pid={files} " not in self.log()
        self.key("ctrl-q")
        self.closed(files)
        receipts["Files"] = [files, second]
        calc = self.launch("calculator", "Calculator")
        self.type("123")
        self.shot(label + "-calculator")
        self.key("ctrl-q")
        self.closed(calc)
        receipts["Calculator"] = calc
        edit = self.launch("sunlight-edit", "Sunlight Edit")
        self.type("draft")
        self.key("alt-f4")
        time.sleep(.4)
        self.shot(label + "-confirmation")
        self.key("esc")
        self.shot(label + "-retained")
        self.key("ctrl-q")
        time.sleep(.5)
        assert f"app_window_detached pid={edit} " not in self.log()
        self.shot(label + "-discard")
        from PIL import Image
        with Image.open(self.directory / (label + "-discard.png")) as image:
            frame = image.convert("RGB")
            bounds = [column for column in range(frame.width)
                      if frame.getpixel((column, 400)) == (28, 28, 31)]
            assert 510 <= len(bounds) <= 520
            PointerGuest.click(self, (bounds[0] + bounds[-1]) // 2, 438)
        self.closed(edit)
        receipts["Edit"] = edit
        terminal = self.terminal()
        start = len(self.log())
        type_command(self, "pwd")
        self.key("ctrl-t")
        self.wait("tab=2 phase=tab_attached_to_pty", start, 8)
        self.key("alt-f4")
        self.closed(terminal)
        self.wait(r"\[PTY\] destroy[\s\S]*\[PTY\] destroy", start, 8)
        receipts["Terminal"] = terminal
        start = len(self.log())
        self.key("meta_l-r")
        runner = self.visible("Run", start)
        self.type("files")
        self.key("alt-f4")
        self.closed(runner)
        receipts["Run"] = runner

    def coexist(self, admin, evidence):
        self.wait(r"\[SSH2D-DEV\] listening", timeout=20)
        master, slave = os.openpty()
        termios.tcsetwinsize(slave, (24, 80))
        remote = subprocess.Popen(["ssh", "-tt", "-F", str(self.directory / "dev/ssh_config"),
                                   "-o", "BatchMode=yes", "sunlight-dev"],
                                  stdin=slave, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                  env=dict(os.environ, TERM="xterm"))
        stream = bytearray()

        def shell(command, result):
            if command:
                os.write(master, command + b"\r")
            start = len(stream)
            limit = time.monotonic() + 10
            while time.monotonic() < limit:
                if select.select([remote.stdout], [], [], .2)[0]:
                    chunk = os.read(remote.stdout.fileno(), 4096)
                    if not chunk:
                        break
                    stream.extend(chunk)
                    clean = re.sub(rb"\x1b\[[0-9;?]*[a-zA-Z]", b"", stream[start:]).replace(b"\r", b"")
                    if result in clean and b"user@sunlight:" in clean:
                        return
            raise RuntimeError(f"remote shell receipt missing: exit={remote.poll()} bytes={len(stream)}")

        try:
            shell(None, b"Welcome to SunlightOS")
            owner = self.wait(r"\[SSH2D\] launched pid=(\d+) generation=\d+ uid=1000 gid=1000 session=(\d+) epoch=(\d+)")
            assert owner[2] != "1"
            evidence["remote"] = list(owner.groups())
            evidence["both"] = self.inventory()
            start, request, pid = self.start_request("runas --vfs-work create a desk gui", "a")
            self.wait(rf"pending id={request} uid=0 gid=0 session=1:1 ", start)
            self.arm(start)
            self.type("fictional")
            shell(b"help", b"Builtins:")
            shell(b"sysfetch", b"SunlightOS")
            assert "display visible=false" not in self.log()[start:]
            self.shot("local-consent")
            self.dismiss(start)
            self.wait(rf"Cancelled id={request}", start, 5)
            self.wait(rf"process_reaped pid={pid} ", start, 5)
            self.interrupt("revoke", admin, evidence)
            evidence["remote_only"] = self.inventory()
            assert evidence["remote_only"]["sessions"] == 1
            shell(b"help", b"Builtins:")
            assert not re.search(rb"fictional|password|authorize|consent", stream, re.I)
            assert "Approved id=" not in self.log()[start:]
            os.write(master, b"exit\r")
            self.wait(rf"\[SSH2D\] retired pid={owner[1]} status=0 sessions=0", start, 15)
            evidence["shell"] = ["help during consent", "sysfetch during consent", "help after revocation", "exit"]
        finally:
            remote.terminate()
            remote.wait(timeout=5)
            os.close(master)
            os.close(slave)

    def interrupt(self, phase, secret, evidence):
        start = len(self.log())
        type_command(self, "sh /etc/motd" if phase == "queued" else f"runas --vfs-work fixture {phase}")
        owner = self.wait(r"requester id=(\d+:\d+) pid=(\d+) action=Create leaf=[bz]", start, 10)
        request, pid = owner.groups()
        if phase == "queued":
            head = self.wait(r"requester id=(\d+:\d+) pid=(\d+) action=Create leaf=c", start, 5)
            self.wait(rf"visible id={head[1]} ", start, 4)
            self.wait("outstanding=2 approved=0", start, 4)
        else:
            self.wait(rf"visible id={request} ", start, 4)
        if phase not in ("visible", "queued"):
            self.arm(start)
            if phase == "apply":
                self.decide(secret)
                self.wait(rf"apply waiting pid={pid}\b", start, 6)
            else:
                self.type("demo")
        self.wait(rf"control={phase} pid={pid} ok=true", start, 9)
        if phase == "gpu":
            self.wait(r"\[GPU-COMP\] registered ready", start, 10)
            self.dismiss(start)
        if phase == "restart":
            self.wait(r"\[UAC\] Registered as 'uac'", start, 10)
        if phase == "revoke":
            self.wait(r"revoked session=1:\d+", start, 5)
        self.wait(rf"process_reaped pid={pid} name='runas'.*ipc_cleared=0", start, 6)
        self.wait(rf"process_resource_cleanup_summary pid={pid} ", start, 4)
        if phase in ("queued", "visible", "armed", "apply"):
            self.wait(rf"process_mark_finished pid={pid} .*code=137\b", start, 3)
        if phase == "apply":
            self.wait(rf"apply resumed pid={pid} live=false", start, 4)
            self.wait(rf"consumed id={request} result=(?!3)\d+", start, 4)
        elif phase not in ("restart", "gpu"):
            self.wait(rf"retired id={request}\b", start, 4)
        if phase != "gpu":
            self.dismiss(start)
        if phase != "restart":
            self.wait("queue outstanding=0 approved=0", start, 5)
        log = self.log()[start:]
        if phase == "queued":
            assert f"visible id={request} " not in log
            assert log.index(head[0]) < log.index(owner[0])
            self.wait(rf"process_reaped pid={head[2]} .*ipc_cleared=0", start, 4)
        assert "committed Create" not in log
        assert ("Approved id=" in log) == (phase == "apply")
        assert "LOGOUT PASS" not in log
        evidence[phase] = dict(pid=pid, request=request)
        if phase in ("restart", "revoke"):
            return
        evidence["fresh"] = self.fresh(secret, "z" if phase == "apply" else "b")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stem", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("phase", choices="visible armed queued apply restart revoke gpu desktop mixed ssh".split())
    args = parser.parse_args()
    os.umask(0o077)
    out = args.output.resolve()
    out.mkdir(parents=True)
    guest = Desktop(out)
    guest.out = out
    phase = args.phase
    root = phase in ("restart", "revoke", "gpu", "ssh")
    login, admin = secrets.token_hex(6), secrets.token_hex(6)
    script = None
    qualification = Qualification()
    if phase == "queued":
        script = b"runas --vfs-work create c head gui | runas --vfs-work fixture queued\n"
    if phase == "mixed":
        qualification.batches = 3
        script = qualification.fixture_script()
    image = disposable_iso(args.stem.resolve(), out, login, admin, script)
    evidence = dict(phase=phase, image=digest(image), status="PARTIAL")
    network = ["-nic", "none"]
    if phase == "ssh":
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            port = listener.getsockname()[1]
        subprocess.run(["python3", "tools/ssh-dev/provision.py", "--dir", str(out / "dev"),
                        "--port", str(port), "--quiet"], check=True)
        network = ["-drive", f"id=state,file={out / 'dev/state.raw'},if=none,format=raw,snapshot=on",
                   "-device", "virtio-blk-pci,disable-modern=on,drive=state",
                   "-netdev", f"user,id=test,hostfwd=tcp:127.0.0.1:{port}-10.0.2.15:22022",
                   "-device", "virtio-net-pci,disable-modern=on,netdev=test"]
    command = ["qemu-system-x86_64", "-machine", "q35,accel=kvm", "-cpu", "host", "-smp", "2",
               "-m", "4096", "-display", "none", "-vga", "none", "-device", "virtio-vga,xres=1280,yres=720",
               "-serial", f"file:{guest.serial}", "-qmp", f"unix:{out / 'qmp.sock'},server=on,wait=off",
               "-cdrom", str(image), "-boot", "d", *network]
    with (out / "qemu.log").open("wb") as log:
        machine = subprocess.Popen(command, stdout=log, stderr=log)
        try:
            guest.wait(r"\[SESSION-CONFIG\] ELIGIBLE_BUNDLES PASS", timeout=60)
            guest.wait(r"\[DISPLAY\] metrics published", timeout=30)
            time.sleep(1)
            guest.login("root" if root else "reviewer", admin if root else login)
            if phase == "desktop":
                guest.apps("pre", evidence)
            terminal = guest.terminal()
            evidence["terminal"] = terminal
            evidence["before"] = guest.inventory()
            if phase == "desktop":
                start, request, pid = guest.start_request("runas --vfs-work create a desk gui", "a")
                guest.arm(start)
                guest.type("demo")
                guest.dismiss(start)
                guest.wait(rf"Cancelled id={request}", start, 5)
                guest.wait(rf"process_reaped pid={pid} ", start, 5)
                guest.key("alt-f4")
                guest.closed(terminal)
                guest.apps("post", evidence)
            elif phase == "ssh":
                guest.coexist(admin, evidence)
            elif phase == "mixed":
                guest.fresh(admin)
                qualification.concurrent(guest, evidence, admin)
            else:
                guest.interrupt(phase, admin, evidence)
            evidence["after"] = guest.inventory()
            if phase == "restart":
                guest.wait(r"process_reaped pid=\d+ name='uac_service'", start=0, timeout=4)
                assert evidence["after"]["sessions"] == 0
                start = len(guest.log())
                guest.key("alt-f4")
                guest.closed(terminal)
                PointerGuest.click(guest, 1254, 24)
                guest.shot("logout-confirmation")
                PointerGuest.click(guest, 702, 381)
                guest.wait("LOGOUT PASS", start, 10)
                guest.wait(r"\[SESSION\] deactivated", start, 10)
                time.sleep(1)
                type_command(guest, admin)
                guest.wait(r"\[DISPLAY\] \[SESSION\] activated", start, 15)
                guest.wait(r"\[VORTEX\].*session component ready", start, 15)
                time.sleep(1)
                guest.terminal()
                evidence["fresh"] = guest.fresh(admin, "b")
                evidence["recovered"] = guest.inventory()
            assert "neutral=false" not in guest.log()
            guest.wait(rf"protected poll pid={terminal} neutral=true", timeout=3)
            evidence["status"] = "PASS"
        finally:
            machine.terminate()
            machine.wait(timeout=10)
            (out / "results.json").write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    main()
