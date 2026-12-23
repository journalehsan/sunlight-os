"""One-use OpenSSH PTY probes against isolated development images."""
import argparse
import json
import os
from pathlib import Path
import re
import select
import signal
import subprocess
import tempfile
import termios
import uuid

from auth_vm import boot, put, provision, require, wait_for


def receive(stream, expected):
    result = b""
    while len(result) < len(expected):
        require(select.select([stream], [], [], 12)[0], "OpenSSH receive deadline")
        chunk = os.read(stream.fileno(), len(expected) - len(result))
        require(chunk, "premature close")
        result += chunk
    require(result == expected, "unexpected PTY output")


def terminal(cmd, login, output, name, serial, index):
    cmd[cmd.index("-T")] = "-tt"
    cmd += ["-s", f"{login}@127.0.0.1", "sunlight-pty-test"]
    abrupt = index % 2 == 1
    master, slave = os.openpty()
    termios.tcsetwinsize(slave, (24, 80))
    try:
        with (output / (name + ".log")).open("wb") as log:
            peer = subprocess.Popen(cmd, stdin=slave, stdout=subprocess.PIPE, stderr=log,
                                    env=dict(os.environ, TERM="xterm"))
            try:
                receive(peer.stdout, b"READY\n")
                termios.tcsetwinsize(slave, (43, 117))
                peer.send_signal(signal.SIGWINCH)
                wait_for(peer, serial, r"\[SSH2C\] resize=true cols=117 rows=43", index)
                payload = f"fixture:{index}:roundtrip".encode()
                os.write(master, payload)
                receive(peer.stdout, payload)
                if abrupt:
                    peer.kill()
                else:
                    os.close(master)
                    master = None
                require(peer.wait(timeout=12) == (-9 if abrupt else 0), "OpenSSH exit")
            finally:
                if peer.poll() is None:
                    peer.kill()
                    peer.wait()
    finally:
        if master is not None:
            os.close(master)
        os.close(slave)
    return dict(name=name, authenticated=True, abrupt=abrupt, bytes=len(payload))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    os.umask(0o077)
    args.output.mkdir()
    with tempfile.TemporaryDirectory(prefix="ssh2c-") as directory:
        identity = Path(directory) / "client"
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", identity], check=True)
        disk = Path(directory) / "state.raw"
        provision(disk)
        put(disk, [("iris", 2101, 2101, identity.with_suffix(".pub"))])
        binding = uuid.uuid4().hex + uuid.uuid4().hex
        pin = boot(args.build, args.output / "enroll", disk, binding, "initialize", [], 1, 2048, "kvm", terminal)
        tests = [(f"cycle-{index}", "iris", identity, True) for index in range(10)]
        rows = []
        for accel, cpus, memory in [("kvm", 1, 512), ("kvm", 1, 2048), ("kvm", 4, 512),
                                    ("kvm", 4, 2048), ("tcg", 4, 2048)]:
            output = args.output / f"{accel}-{cpus}-{memory}"
            print(output, flush=True)
            row = boot(args.build, output, disk, binding, pin, tests, cpus, memory, accel, terminal)
            content = (output / "serial.log").read_text(errors="replace")
            for marker in ("session opened", "resize=false cols=80 rows=24", "resize=true cols=117 rows=43"):
                require(content.count("[SSH2C] " + marker) == 10, marker)
            require(re.findall(r"\[SSH2C\] eof=(true|false) sessions=0 ptys=0", content)
                    == ["true", "false"] * 5, "session teardown")
            rows.append(row)
            (args.output / "results.json").write_text(json.dumps(rows, indent=2) + "\n")


if __name__ == "__main__":
    main()
