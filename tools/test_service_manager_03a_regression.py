#!/usr/bin/env python3
"""Focused Wise Owl and development SSH checks against disposable guests."""

import argparse
import os
from pathlib import Path
import re
import runpy
import shlex
import shutil
import socket
import subprocess

from test_storage_dma_01a import (Guest, boot_ready, command, image_digest, launch,
                                 login, prepare_image, shutdown, wait, write_json)
from test_storage_dma_01a_wiseowl import close_console, focus_input, open_console, rendered_reply


def redact_ssh(text):
    return re.sub(r"SHA256:[A-Za-z0-9+/=]+|(?<=ssh-ed25519 )[A-Za-z0-9+/=]{40,}",
                  "[redacted]", text)


class SshTranscript:
    def __init__(self, stream):
        self.stream = stream
        self.pending = ""

    def write(self, text):
        lines = (self.pending + text).split("\n")
        self.pending = lines.pop()
        for line in lines:
            self.stream.write(redact_ssh(line) + "\n")

    def flush(self):
        self.stream.flush()

    def finish(self):
        self.stream.write(redact_ssh(self.pending))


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


def ssh(iso, work, result, seed=None, verbose=False, gdb_socket=None, lifecycle=False,
        probe=None, *, cpus=2, memory=2048, accel="kvm", exercise=None, probe_name="SM03A.ELF",
        audio_asset=None, audio_name="SAMPLE.WAV", audio_capture=False,
        shutdown_guest=True, disk=None, persistence_probe=None):
    import pexpect

    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    config = work / "ssh_config"
    provision = Path(__file__).resolve().parent / "ssh-dev/provision.py"
    if seed:
        for name in ("state.raw", "id_ed25519", "id_ed25519.pub"):
            shutil.copyfile(seed / name, work / name)
        result["state_seed_sha256"] = image_digest(seed / "state.raw")
        helpers = runpy.run_path(str(provision))
        public = helpers["ensure_host_key"](work / "state.raw")
        helpers["write_client_files"](work, config, port, public)
    else:
        subprocess.run(["python3", str(provision), "--dir", str(work),
                        "--port", str(port), "--quiet"], check=True)
    guest = Guest(work)
    args = ["qemu-system-x86_64", "-machine", f"q35,accel={accel}", "-cpu",
            "host" if accel == "kvm" else "max", "-smp", str(cpus),
            "-m", str(memory), "-display", "none", "-vga", "virtio", "-no-reboot",
            "-serial", f"file:{guest.serial}", "-qmp", f"unix:{work / 'qmp.sock'},server=on,wait=off",
            "-drive", f"if=none,id=state,file={work / 'state.raw'},format=raw",
            "-device", "virtio-blk-pci,disable-modern=on,drive=state",
            "-netdev", f"user,id=app,hostfwd=tcp:127.0.0.1:{port}-10.0.2.15:22022",
            "-device", "virtio-net-pci,netdev=app,disable-modern=on"]
    if disk is None:
        args += ["-cdrom", str(iso), "-boot", "d"]
    else:
        args += ["-drive", f"if=none,id=os,file={disk},format=qcow2,snapshot=on",
                 "-device", "ide-hd,bus=ide.0,drive=os,bootindex=1"]
    if gdb_socket:
        args += ["-gdb", f"unix:{gdb_socket},server=on,wait=off"]
    if probe:
        aux = work / "aux.raw"
        prepare_image(aux, "SUNAUX")
        subprocess.run(["mcopy", "-i", aux, probe, f"::/{probe_name}"], check=True)
        if persistence_probe:
            subprocess.run(["mcopy", "-i", aux, persistence_probe, "::/DMA01A.ELF"], check=True)
        if audio_asset:
            subprocess.run(["mcopy", "-i", aux, audio_asset, f"::/{audio_name}"], check=True)
            args[args.index("virtio")] = "none"
            args += ["-device", "virtio-vga,xres=1280,yres=800"]
            backend = (f"wav,id=snd0,path={work / 'output.wav'},out.frequency=48000"
                       if audio_capture else "none,id=snd0")
            args += ["-audiodev", backend, "-device", "intel-hda",
                     "-device", "hda-micro,audiodev=snd0"]
        args += ["-drive", f"if=none,id=aux,file={aux},format=raw",
                 "-device", "virtio-blk-pci,disable-modern=on,drive=aux"]
    result["state_boot_sha256"] = image_digest(work / "state.raw")
    if seed and result["state_boot_sha256"] != result["state_seed_sha256"]:
        raise ValueError("SSH seed changed before boot")
    (work / "launch.txt").write_text(shlex.join(args) + "\n")
    with (work / "qemu.log").open("wb") as trace, subprocess.Popen(args, stdout=trace, stderr=trace) as machine:
        try:
            wait(guest, machine, r"\[SSH2D-DEV\] listening", timeout=120)
            wait(guest, machine, r"\[SESSION-CONFIG\] ELIGIBLE_BUNDLES PASS", timeout=120)
            with (work / "ssh-client.log").open("w") as log:
                transcript = SshTranscript(log)

                def connect():
                    client = pexpect.spawn("ssh", ["-vvv" if verbose else "-v", "-tt", "-F",
                                                   str(config), "sunlight-dev"], timeout=20,
                                          encoding="utf-8", dimensions=(30, 100),
                                          env={**os.environ, "TERM": "xterm"})
                    client.logfile_read = transcript
                    return client

                def prompt(client):
                    client.expect(r"(?:^|\r?\n)user@sunlight:[^\r\n]*\$ ")

                if exercise:
                    exercise(guest, machine, connect, prompt, result)
                elif lifecycle:
                    qualify_ssh(guest, machine, connect, prompt, result, probe)
                for count in range(0 if lifecycle or exercise else 2):
                    with connect() as client:
                        client.expect(r'Authenticated to .* using "publickey"')
                        result["accepted_keys"] = count + 1
                        prompt(client)
                        marker = f"sm03a-ssh-{count}"
                        client.sendline(f"echo {marker}")
                        client.expect(rf"\x07{marker}\r*\n")
                        client.sendline("exit")
                        client.expect(pexpect.EOF)
                        client.close()
                        assert client.exitstatus == 0
                    result["authenticated_sessions"] = count + 1
                transcript.finish()
            if shutdown_guest:
                result["shutdown"] = shutdown(guest, machine, True, 2 if probe else 1)
        finally:
            if machine.poll() is None:
                machine.terminate()


def qualify_ssh(guest, machine, connect, prompt, result, probe):
    import pexpect
    import signal

    auth = r'Authenticated to .* using "publickey"'
    result["cycles"] = cycles = []

    def open_shell(client, mark):
        client.expect(auth)
        prompt(client)
        launch = wait(guest, machine, r"\[SSH2D\] launched pid=(\d+) generation=(\d+) "
                      r"uid=1000 gid=1000 session=(\d+) epoch=(\d+)", mark)
        return dict(zip(("pid", "generation", "session", "epoch"), map(int, launch.groups())))

    def interact(client, marker):
        client.sendline("pwd")
        client.expect(r"(?:\x07|\r?\n)/home/user\r*\n")
        prompt(client)
        client.sendline("sysfetch --plain")
        client.expect(r"SunlightOS")
        prompt(client)
        client.sendline(f"echo {marker}")
        client.expect(rf"\x07{marker}\r*\n")
        prompt(client)

    def retire(receipt, mark, abrupt=False):
        pid = receipt["pid"]
        status = r"\d+" if abrupt else "0"
        wait(guest, machine, r"\[PTY\] destroy", mark)
        wait(guest, machine, rf"\[SSH2D\] retired pid={pid} status=({status}) sessions=0", mark)
        wait(guest, machine, rf"process_reaped pid={pid} name='sshl'", mark)
        socket = wait(guest, machine, r"\[NET-TCP\] terminal socket=(0x[0-9a-f]+) .* state=[^\n]*->Closed", mark)
        receipt["closed_socket"] = socket[1]
        receipt["abrupt"] = abrupt

    for index in range(11):
        mark = len(guest.log())
        with connect() as client:
            receipt = open_shell(client, mark)
            interact(client, f"sm03a1-cycle-{index}")
            abrupt = index == 10
            if index == 0:
                resize = len(guest.log())
                client.setwinsize(43, 117)
                wait(guest, machine, r"\[SSH2D\] resize cols=117 rows=43", resize)
                receipt["resize"] = [117, 43]
                with connect() as second:
                    second.expect(auth)
                    outcome = second.expect([r"user@sunlight:[^\r\n]*\$ ", pexpect.EOF])
                    if outcome == 0:
                        interact(second, "sm03a1-second-live")
                        second.sendline("exit")
                        second.expect(pexpect.EOF)
                        second.close()
                        assert second.exitstatus == 0
                    result["concurrent_shell"] = "passed" if outcome == 0 else "refused"
                interact(client, "sm03a1-first-still-live")
            mark = len(guest.log())
            if abrupt:
                client.kill(signal.SIGKILL)
            else:
                client.sendline("exit")
            client.expect(pexpect.EOF)
            client.close()
            assert client.signalstatus == signal.SIGKILL if abrupt else client.exitstatus == 0
        retire(receipt, mark, abrupt)
        cycles.append(receipt)

    if probe:
        from test_service_manager_03a import pilot

        boot_ready(guest, machine, 2)
        login(guest, machine)
        mark = len(guest.log())
        with connect() as client:
            receipt = open_shell(client, mark)
            interact(client, "sm03a1-before-timezone")
            result["timezone"] = pilot(guest, machine, 50)
            interact(client, "sm03a1-after-timezone")
            mark = len(guest.log())
            client.sendline("exit")
            client.expect(pexpect.EOF)
            client.close()
            assert client.exitstatus == 0
        retire(receipt, mark)
        mark = len(guest.log())
        with connect() as client:
            receipt = open_shell(client, mark)
            interact(client, "sm03a1-reconnect")
            mark = len(guest.log())
            client.sendline("exit")
            client.expect(pexpect.EOF)
            client.close()
            assert client.exitstatus == 0
        retire(receipt, mark)
        result["timezone_reconnect"] = receipt


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("wiseowl", "ssh"))
    parser.add_argument("iso", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--ssh-seed", type=Path)
    parser.add_argument("--ssh-verbose", action="store_true")
    parser.add_argument("--gdb-socket", type=Path)
    parser.add_argument("--ssh-lifecycle", action="store_true")
    parser.add_argument("--timezone-probe", type=Path)
    args = parser.parse_args()
    iso, work = args.iso.resolve(), args.work.resolve()
    os.umask(0o077)
    work.mkdir()
    result = {"status": "FAIL", "iso_sha256": image_digest(iso)}
    try:
        if args.mode == "ssh":
            ssh(iso, work, result, args.ssh_seed, args.ssh_verbose, args.gdb_socket,
                args.ssh_lifecycle, args.timezone_probe)
        else:
            wiseowl(iso, work, result)
        result["status"] = "PARTIAL" if result.get("concurrent_shell") == "refused" else "PASS"
    except Exception as error:
        result["error"] = redact_ssh(repr(error))
        raise
    finally:
        write_json(work / "result.json", result)
    if result["status"] != "PASS":
        raise SystemExit(1)
