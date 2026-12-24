"""Exercise sshl through an OpenSSH client and a temporary loopback mapping."""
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
import threading
import time
import uuid
from contextlib import ExitStack

from auth_vm import boot, provision, put, require, wait_for


def clean(data):
    data = re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]|\x1b\][^\x07]*\x07", b"", data)
    return data.replace(b"\r\n", b"\n")


def trace_client(pipe, log, marks):
    with pipe:
        for line in pipe:
            now = time.monotonic()
            for field, marker in (("tcp", b"Connection established."),
                                  ("auth_start", b"SSH2_MSG_SERVICE_ACCEPT received"),
                                  ("authenticated", b"Authenticated to ")):
                if marker in line:
                    marks.setdefault(field, now)
            log.write(line)


def refused(cmd, login, output, name):
    peer_name = f"{login}@127.0.0.1"
    expected = {
        "root": "Permission denied",
        "password": "Permission denied",
        "exec": "exec request failed",
        "subsystem": "subsystem request failed",
        "forward": "remote port forwarding failed",
        "no-pty": "shell request failed",
    }[name]
    if name == "root":
        mode = ["root@127.0.0.1"]
    elif name == "password":
        cmd[cmd.index("PreferredAuthentications=publickey")] = "PreferredAuthentications=password"
        mode = [peer_name]
    elif name == "exec":
        mode = [peer_name, "pwd"]
    elif name == "subsystem":
        mode = ["-s", peer_name, "sftp"]
    elif name == "forward":
        position = cmd.index("ClearAllForwardings=yes")
        del cmd[position - 1:position + 1]
        mode = ["-N", "-o", "ExitOnForwardFailure=yes", "-R", "0:127.0.0.1:9", peer_name]
    else:
        mode = [peer_name]
    peer = subprocess.run(cmd + mode, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=15)
    (output / f"{name}.openssh.log").write_text(peer.stderr)
    auth = "Authenticated to " in peer.stderr
    require(peer.returncode == 255 and expected in peer.stderr and not peer.stdout,
            f"{name}: expected a signed-in request or authentication refusal")
    require(auth == (name not in {"root", "password"}), f"{name}: unexpected authentication decision")
    return dict(name=name, authenticated=auth, shell_open=False, explicitly_refused=True)


def channel_eof(cmd, login, output, name):
    raw = bytearray()
    with ExitStack() as stack:
        master, slave = os.openpty()
        host_input = stack.enter_context(os.fdopen(master, "wb", buffering=0))
        host_terminal = stack.enter_context(os.fdopen(slave, "rb", buffering=0))
        termios.tcsetwinsize(slave, (24, 80))
        log = stack.enter_context((output / (name + ".openssh.log")).open("w+b"))
        peer = subprocess.Popen(cmd, stdin=host_terminal, stdout=subprocess.PIPE, stderr=log,
                                env=dict(os.environ, TERM="xterm"))
        try:
            def receive(marker):
                deadline = time.monotonic() + 10
                while marker not in clean(raw):
                    remaining = deadline - time.monotonic()
                    require(remaining > 0 and select.select([peer.stdout], [], [], remaining)[0],
                            f"{name}: timeout before {marker!r}")
                    data = os.read(peer.stdout.fileno(), 4096)
                    require(data, f"{name}: peer closed before {marker!r}")
                    raw.extend(data)

            receive(f"{login}@sunlight:".encode())
            host_input.write(b"pwd\r")
            receive(f"\n/home/{login}\n".encode())
            host_input.close()
            require(peer.wait(timeout=12) == 0, f"{name}: channel EOF did not settle")
            raw.extend(peer.stdout.read())
            log.seek(0)
            require(re.search(rb"send eof[\s\S]*rcvd eof", log.read()),
                    f"{name}: OpenSSH send or receive EOF missing")
        finally:
            if peer.poll() is None:
                peer.kill()
                peer.wait()
            peer.stdout.close()
            (output / (name + ".terminal.bin")).write_bytes(raw)
    return dict(name=name, authenticated=True, termination="channel-eof",
                expected_uid=2101 if login == "iris" else 2103)


def terminal(cmd, login, output, name, serial, index, idle_seconds, keepalive,
             foreground=False, eof_probe=False):
    if not name.startswith("cycle-"):
        return refused(cmd, login, output, name)
    cmd[cmd.index("-T")] = "-tt"
    if keepalive and idle_seconds and index == 0:
        cmd += ["-o", f"ServerAliveInterval={keepalive}", "-o", "ServerAliveCountMax=3"]
    cmd += [f"{login}@127.0.0.1"]
    if eof_probe and index == 0:
        return channel_eof(cmd, login, output, name)
    master, slave = os.openpty()
    rows, columns = (24, 80) if login == "iris" else (27, 97)
    termios.tcsetwinsize(slave, (rows, columns))
    raw = bytearray()
    marks = {}
    begin = time.monotonic()
    elapsed = lambda start: round((time.monotonic() - start) * 1000, 2)
    expected_uid = 2101 if login == "iris" else 2103
    prompt = re.compile(rb"[^\n]*[$>] +$")

    def receive(expected, phase):
        deadline = time.monotonic() + 12
        block = bytearray()
        while not expected(clean(block)):
            remaining = max(0, deadline - time.monotonic())
            require(select.select([peer.stdout], [], [], remaining)[0], f"{name}: {phase} timed out")
            chunk = os.read(peer.stdout.fileno(), 16384)
            require(chunk, f"{name}: premature EOF in {phase}")
            raw.extend(chunk)
            block.extend(chunk)
        return clean(block)

    def command(data, expected):
        start = time.monotonic()
        os.write(master, data + b"\r")
        result = receive(lambda block: prompt.search(block) and expected in block, repr(data))
        return elapsed(start), result

    try:
        with (output / (name + ".openssh.log")).open("wb") as log:
            peer = subprocess.Popen(cmd, stdin=slave, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                    env=dict(os.environ, TERM="xterm"))
            trace = threading.Thread(target=trace_client, args=(peer.stderr, log, marks))
            trace.start()
            try:
                receive(lambda block: b"Welcome to SunlightOS" in block
                        and f"{login}@sunlight:".encode() in block and prompt.search(block), "prompt")
                first_prompt_ms = elapsed(begin)
                idle_start = time.monotonic()
                if idle_seconds and index == 0:
                    require(not select.select([peer.stdout], [], [], idle_seconds)[0],
                            f"{name}: peer sent output or disconnected during idle")
                idle_elapsed = elapsed(idle_start) if idle_seconds and index == 0 else 0
                resize = f"[SSH2D] resize cols={columns + 11} rows={rows + 10}"
                occurrence = serial.read_text(errors="replace").count(resize) + 1
                termios.tcsetwinsize(slave, (rows + 10, columns + 11))
                peer.send_signal(signal.SIGWINCH)
                deadline = time.monotonic() + 5
                while time.monotonic() < deadline and serial.read_text(errors="replace").count(resize) < occurrence:
                    time.sleep(0.025)
                require(serial.read_text(errors="replace").count(resize) == occurrence, f"{name}: no resize receipt")
                response_ms, _ = command(b"pwdx\x7f", f"\n/home/{login}\n".encode())
                command(b"help", b"\nBuiltins:")
                command(b"sysfetch --plain", b"SunlightOS")
                command("export SSH2D_GREETING=café".encode(), b"\n")
                _, environment = command(b"env", f"\nUSER={login}\n".encode())
                require(f"\nHOME=/home/{login}\n".encode() in environment
                        and "\nSSH2D_GREETING=café\n".encode() in environment,
                        f"{name}: account environment or UTF-8")
                if foreground and index == 0:
                    os.write(master, b"/bin/cat\r")
                    launched = receive(lambda block: b"/bin/cat\n" in block, "foreground command echo")
                    require(not prompt.search(launched), f"{name}: cat returned before interrupt: {launched!r}")
                    child = wait_for(peer, serial, r"\[EXEC\] /bin/cat fg pid=(\d+)", 0)
                    os.write(master, b"foreground-check\n")
                    receive(lambda block: b"foreground-check\n" in block, "foreground output")
                    os.write(master, b"\x03")
                    wait_for(peer, serial, fr"process_mark_finished pid={child} name='cat'.*code=130", 0)
                    receive(lambda block: prompt.search(block), "prompt after interrupt")
                mode = ("exit", "kill", "eof", "kill")[index % 4]
                if mode == "kill":
                    peer.kill()
                else:
                    os.write(master, b"exit\r" if mode == "exit" else b"\x04")
                require(peer.wait(timeout=12) == (-9 if mode == "kill" else 0), f"{name}: OpenSSH exit")
            finally:
                if peer.poll() is None:
                    peer.kill()
                    peer.wait()
                trace.join()
                peer.stdout.close()
                (output / (name + ".terminal.bin")).write_bytes(raw)
    finally:
        os.close(master)
        os.close(slave)
    require(set(marks) == {"tcp", "auth_start", "authenticated"}, f"{name}: missing OpenSSH timing markers")
    return dict(name=name, authenticated=True, termination=mode, expected_uid=expected_uid,
                prompt_ms=first_prompt_ms, edited_pwd_ms=response_ms, idle_ms=idle_elapsed,
                tcp_connect_ms=round((marks["tcp"] - begin) * 1000, 2),
                ssh_handshake_ms=round((marks["auth_start"] - marks["tcp"]) * 1000, 2),
                ssh_authentication_ms=round((marks["authenticated"] - marks["auth_start"]) * 1000, 2),
                ssh_handshake_and_auth_ms=round((marks["authenticated"] - marks["tcp"]) * 1000, 2))


def concurrent(peers, output, serial):
    raw = {login: bytearray() for login, _ in peers}
    with ExitStack() as stack:
        def start(login, command, dimensions):
            master, slave = os.openpty()
            stack.callback(os.close, master)
            stack.callback(os.close, slave)
            termios.tcsetwinsize(slave, dimensions)
            command[command.index("-T")] = "-tt"
            log = stack.enter_context((output / f"pair-{login}.openssh.log").open("wb"))
            peer = subprocess.Popen(command + [f"{login}@127.0.0.1"], stdin=slave,
                                    stdout=subprocess.PIPE, stderr=log, env=dict(os.environ, TERM="xterm"))
            def finish():
                if peer.poll() is None:
                    peer.kill()
                    peer.wait()
                peer.stdout.close()
                (output / f"pair-{login}.terminal.bin").write_bytes(raw[login])
            stack.callback(finish)
            return peer, master, slave

        def read(login, peer, expected):
            prompt = re.compile(fr"{login}@sunlight:[^\n]*[$>] +$".encode())
            deadline = time.monotonic() + 12
            data = bytearray()
            while not (prompt.search(clean(data)) and expected in clean(data)):
                require(select.select([peer.stdout], [], [], max(0, deadline - time.monotonic()))[0],
                        f"{login}: pair output missing {expected!r}")
                block = os.read(peer.stdout.fileno(), 16384)
                require(block, f"{login}: unexpected EOF")
                raw[login].extend(block)
                data.extend(block)
            return clean(data)

        first, second = (entry[0] for entry in peers)
        clients = {login: start(login, command, size)
                   for (login, command), size in zip(peers, ((24, 80), (27, 97)))}
        for login, (peer, master, slave) in clients.items():
            read(login, peer, b"Welcome to SunlightOS")
        for login, (peer, master, slave) in clients.items():
            rows, columns = (32, 91) if login == first else (39, 108)
            termios.tcsetwinsize(slave, (rows, columns))
            peer.send_signal(signal.SIGWINCH)
            wait_for(peer, serial, fr"\[SSH2D\] resize cols={columns} rows={rows}", 0)
            os.write(master, f"export SSH2D_ONLY={login}\r".encode())
        for login, (peer, master, slave) in clients.items():
            read(login, peer, b"export SSH2D_ONLY")
            os.write(master, b"env\r")
        for login, (peer, master, slave) in clients.items():
            data = read(login, peer, f"\nUSER={login}\n".encode())
            require(re.findall(rb"\nSSH2D_ONLY=([^\n]+)", data) == [login.encode()],
                    f"{login}: pair environment is not isolated")
        peer, master, _ = clients[first]
        os.write(master, b"exit\r")
        require(peer.wait(timeout=12) == 0, f"{first}: pair orderly exit")
        peer, master, _ = clients[second]
        wait_for(peer, serial, r"\[SSH2D\] retired pid=\d+ status=0 sessions=1", 0)
        os.write(master, b"env\r")
        read(second, peer, f"\nSSH2D_ONLY={second}\n".encode())
        peer.kill()
        require(peer.wait(timeout=12) == -9, f"{second}: pair disconnect")
    return [first, second]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--idle-seconds", type=int, default=0)
    parser.add_argument("--keepalive", type=int, default=0, help="OpenSSH server-alive interval during the idle run")
    parser.add_argument("--installed", action="store_true")
    parser.add_argument("--pair", action="store_true")
    parser.add_argument("--policy", action="store_true", help="run explicit SSH denial checks before four shell cycles")
    parser.add_argument("--foreground", action="store_true", help="interrupt cat in a fixture built with --ssh-shell-foreground-probe")
    parser.add_argument("--channel-eof", action="store_true", help="send real SSH EOF after a complete command")
    parser.add_argument("--row", choices=["kvm-1-512", "kvm-1-2048", "kvm-4-512", "kvm-4-2048", "tcg-4-2048"])
    opts = parser.parse_args()
    if opts.idle_seconds < 0 or opts.keepalive < 0 or (opts.keepalive and not opts.idle_seconds):
        parser.error("--keepalive requires a positive --idle-seconds")
    if opts.pair and (opts.installed or opts.row or opts.idle_seconds or opts.policy
                      or opts.foreground or opts.channel_eof):
        parser.error("--pair uses its own ISO, guest row and interactive sequence")
    if opts.channel_eof and (opts.foreground or opts.idle_seconds or opts.policy):
        parser.error("--channel-eof uses the first connection for its own sequence")
    os.umask(0o077)
    opts.output.mkdir()
    with tempfile.TemporaryDirectory(prefix="ssh2d-") as directory:
        work = Path(directory)
        iris, plain = work / "iris", work / "plain"
        for identity in (iris, plain):
            subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", identity], check=True)
        disk = work / "state.raw"
        provision(disk)
        put(disk, [("iris", 2101, 2101, iris.with_suffix(".pub")),
                   ("plain", 2103, 2103, plain.with_suffix(".pub"))])
        binding = uuid.uuid4().hex + uuid.uuid4().hex
        drive = lambda *args: terminal(*args, opts.idle_seconds, opts.keepalive, opts.foreground, opts.channel_eof)
        pair = concurrent if opts.pair else None
        pin = boot(opts.build, opts.output / "enroll", disk, binding, "initialize",
                   [], 1, 2048, "kvm", drive, shell=True, installed=opts.installed, pair=pair)
        if pair:
            boot(opts.build, opts.output / "pair", disk, binding, pin, [iris, plain],
                 1, 512, "kvm", drive, shell=True, pair=pair)
            return
        rows = []
        matrix = [("kvm", 1, 512)]
        if opts.row:
            accelerator, cpus, memory = opts.row.split("-")
            matrix = [(accelerator, int(cpus), int(memory))]
        elif not opts.smoke and not opts.policy:
            matrix += [("kvm", 1, 2048), ("kvm", 4, 512), ("kvm", 4, 2048), ("tcg", 4, 2048)]
        for accelerator, cpus, memory in matrix:
            output = opts.output / f"{accelerator}-{cpus}-{memory}"
            print(output, flush=True)
            rounds = [(f"cycle-{index}", identity.name, identity, True)
                      for index, identity in enumerate([iris, plain] * 5)]
            if opts.policy:
                denied = ["root", "password", "exec", "subsystem", "forward", "no-pty"]
                rounds[:len(denied)] = [(name, iris.name, iris, name not in {"root", "password"}) for name in denied]
            rows.append(boot(opts.build, output, disk, binding, pin, rounds, cpus, memory,
                             accelerator, drive, shell=True, installed=opts.installed))
            (opts.output / "results.json").write_text(json.dumps(rows, indent=2) + "\n")
            drive = lambda *args: terminal(*args, 0, 0)


if __name__ == "__main__":
    main()
