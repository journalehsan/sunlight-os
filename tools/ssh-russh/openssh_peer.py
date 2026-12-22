#!/usr/bin/env python3
"""Run OpenSSH against a one-shot native fixture in a diskless, restricted VM."""

import argparse
import hashlib
import json
import re
import shlex
import socket
import subprocess
import tempfile
import time
from pathlib import Path


def guest_network(port):
    return ["-netdev", f"user,id=net0,restrict=on,hostfwd=tcp:127.0.0.1:{port}-10.0.2.15:22022",
            "-device", "virtio-net-pci,netdev=net0,disable-modern=on"]


def client_arguments(port, trust, identity=None):
    return [
        "ssh", "-vv", "-F", "/dev/null", "-T", "-p", str(port),
        "-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=yes",
        "-o", f"UserKnownHostsFile={trust}", "-o", "GlobalKnownHostsFile=/dev/null",
        "-o", "UpdateHostKeys=no", "-o", "IdentityAgent=none",
        "-o", "ClearAllForwardings=yes", "-o", "ConnectTimeout=10",
        "-o", "IdentitiesOnly=yes",
        "-o", f"IdentityFile={identity or 'none'}",
        "-o", f"PreferredAuthentications={'publickey' if identity else 'none'}",
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    iso = (args.build / "guest.iso").resolve()
    with iso.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    if digest != (args.build / "iso-sha256.log").read_text().strip():
        parser.error("ISO digest differs from build evidence")
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    serial = output / "serial.log"
    with socket.socket() as reservation:
        reservation.bind(("127.0.0.1", 0))
        port = reservation.getsockname()[1]
    argv = [
        "qemu-system-x86_64", "-accel", "kvm", "-cpu", "host",
        "-m", "2048M", "-smp", "4", "-cdrom", str(iso), "-boot", "d",
        "-display", "none", "-monitor", "none", "-serial", f"file:{serial}",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-no-reboot",
        "-device", "virtio-rng-pci,disable-modern=on",
        *guest_network(port),
    ]
    with (output / "qemu.log").open("w") as log:
        log.write(f"$ {shlex.join(argv)}\niso_sha256={digest}\n")
        log.flush()
        guest = subprocess.Popen(argv, stdout=log, stderr=log)
        try:
            deadline = time.monotonic() + 90
            while guest.poll() is None and time.monotonic() < deadline:
                contents = serial.read_text(errors="replace") if serial.exists() else ""
                key = re.search(r"\[SSH1G-OPENSSH-TRUST\] (ssh-ed25519 [A-Za-z0-9+/=]+)", contents)
                if key:
                    break
                time.sleep(0.1)
            else:
                raise RuntimeError("guest did not publish its disposable public key")

            with tempfile.TemporaryDirectory(prefix="ssh1g-") as directory:
                trust = Path(directory) / "known_hosts"
                trust.write_text(f"[127.0.0.1]:{port} {key.group(1)}\n")
                ssh = subprocess.run(
                    client_arguments(port, trust) + ["-N", "ssh1g-disposable@127.0.0.1"],
                    capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=20,
                )
            (output / "openssh.log").write_text(ssh.stderr)
            exit_code = guest.wait(timeout=45)
        finally:
            if guest.poll() is None:
                guest.terminate()
                try:
                    guest.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    guest.kill()
                    guest.wait()

    contents = serial.read_text(errors="replace")
    stdout = b"".join(bytes.fromhex(chunk) for chunk in re.findall(
        r"\[NATIVE-C-STREAM\] case=0 fd=1 hex=([a-f0-9]+)", contents,
    ))
    received_disconnect = re.search(r"Received disconnect .*:11: ssh-1g transport complete", ssh.stderr) is not None
    denied = "Permission denied" in ssh.stderr and "No more authentication methods to try." in ssh.stderr
    passed = (
        ssh.returncode == 255
        and "known and matches the ED25519 host key" in ssh.stderr
        and "SSH2_MSG_NEWKEYS received" in ssh.stderr
        and (received_disconnect or denied)
        and "Authenticated to" not in ssh.stderr
        and b"[SSH1G] OpenSSH encrypted service request and disconnect PASS" in stdout
        and exit_code == 33
        and re.search(r"\[NATIVE-C-RESULT\] case=0 exit=0.*clean=1", contents) is not None
        and "[NATIVE-C-DONE] cases=1" in contents
        and not re.search(r"KERNEL[ _]PANIC|\[EXCEPTION\]|\[FAULT\]", contents, re.I)
    )
    result = dict(
        passed=passed,
        client_exit=ssh.returncode,
        qemu_exit=exit_code,
        client_auth_denied=denied,
        client_observed_disconnect_packet=received_disconnect,
        sha256=digest,
    )
    (output / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result))
    return 0 if passed else 1


if __name__ == "__main__":
    raise SystemExit(main())
