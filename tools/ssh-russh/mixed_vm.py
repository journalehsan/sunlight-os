"""Run four overlapping SSH-2D pairs per disposable release guest."""
import argparse
from contextlib import ExitStack
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import tempfile
import time
import uuid

import pexpect

from auth_vm import boot, provision, put, require


def mixed(peers, output, serial, cycle):
    def log():
        return serial.read_text(errors="replace").split("[SSH2D-MIO] pair before=0 after=0")[cycle]

    def observe(pattern):
        deadline = time.monotonic() + 12
        while time.monotonic() < deadline:
            match = re.search(pattern, log())
            if match:
                return match
            time.sleep(0.05)
        raise RuntimeError(f"missing {pattern} in cycle {cycle}")

    with ExitStack() as stack:
        clients = []
        for index, (login, command) in enumerate(peers):
            command[command.index("-T")] = "-tt"
            client = stack.enter_context(pexpect.spawn(
                command[0], command[1:] + [f"{login}@127.0.0.1"], encoding="utf-8",
                timeout=15, dimensions=(24 + index, 80 + index),
                env=dict(os.environ, TERM="xterm")))
            clients.append(client)
        prompts = [rf"{login}@sunlight:[^\r\n]*\$ " for login, _ in peers]
        for index, client in enumerate(clients):
            client.expect("Welcome to SunlightOS")
            client.expect(prompts[index])
            client.setwinsize(32 + 7 * index, 91 + 17 * index)
            observe(rf"\[SSH2D\] resize cols={91 + 17 * index} rows={32 + 7 * index}")
            client.sendline(f"export SM032_VALUE=peer{index}cycle{cycle}")
            client.expect(prompts[index])

        def check(index):
            client = clients[index]
            client.sendline("env")
            client.expect(prompts[index])
            values = client.before.replace("\r", "").splitlines()
            require([item for item in values if item.startswith("SM032_VALUE=")]
                    == [f"SM032_VALUE=peer{index}cycle{cycle}"], "crossed shell state")
            require(f"USER={peers[index][0]}" in values, "wrong account")

        check(0)
        check(1)
        text = log()
        launches = re.findall(r"launched pid=(\d+) generation=(\d+) uid=(\d+) gid=(\d+) session=(\d+) epoch=(\d+)", text)
        require(len(launches) == len({entry[0] for entry in launches}) ==
                len({entry[4:] for entry in launches}) == 2, "distinct process and Account sessions")
        slots = re.findall(r"\[PTY-SLOT\] id=(\d+) gen=(\d+) uid=(\d+) creator=\S+ master=(\S+) fg=(\d+) cols=(\d+) rows=(\d+)", text.split("[PTY-INV]")[-1])
        slots.sort(key=lambda row: int(row[5]))
        require([slot[5:] for slot in slots] == [("91", "32"), ("108", "39")]
                and len({slot[3] for slot in slots}) == 2, "master and dimensions")
        for slot, (login, _) in zip(slots, peers):
            uid = {"iris": "2101", "plain": "2103"}[login]
            require(slot[2] == uid and any(entry[0] == slot[4] and entry[2:4] == (uid, uid)
                                         for entry in launches), "PTY/account mismatch")
        require("free=126 listen=0 established=2" in text, "TCP overlap")
        abrupt_first = cycle >= 2
        for index, client in enumerate(clients):
            abrupt = abrupt_first != bool(index)
            if abrupt:
                client.kill(signal.SIGKILL)
            else:
                client.sendline("exit")
            client.expect(pexpect.EOF)
            client.close()
            require(client.signalstatus == 9 if abrupt else client.exitstatus == 0, "OpenSSH exit")
            pid = slots[index][4]
            observe(rf"retired pid={pid} status={129 if abrupt else 0} sessions={1-index}")
            observe(rf"process_reaped pid={pid} name='sshl'")
            if index == 0:
                check(1)
        require("used=0 free=16 pending=0 closing=0" in log().split("[PTY-INV]")[-1], "PTY settlement")
        return dict(cycle=cycle, abrupt_first=abrupt_first, launches=launches, slots=slots,
                    survivor_env=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("rows", nargs="+")
    opts = parser.parse_args()
    os.umask(0o077)
    opts.output.mkdir()
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        keys = [work / login for login in ("iris", "plain")]
        for identity in keys:
            subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", identity], check=True)
        disk = work / "state.raw"
        provision(disk)
        put(disk, [(identity.name, uid, uid, identity.with_suffix(".pub"))
                   for identity, uid in zip(keys, (2101, 2103))])
        binding = uuid.uuid4().hex + uuid.uuid4().hex

        def run(row, pin, accel, cpus, memory):
            return boot(opts.build, opts.output / row, disk, binding, pin, keys, cpus, memory,
                        accel, shell=True, installed=row == "installed", pair=mixed, pair_rounds=4)

        pin = run("enroll", "initialize", "kvm", 1, 2048)
        for row in opts.rows:
            accel, cpus, memory = ("kvm-1-2048" if row == "installed" else row).split("-")
            results = run(row, pin, accel, int(cpus), int(memory))
            folder = opts.output / row
            serial = (folder / "serial.log").read_text(errors="replace")
            last = {}
            for result in results:
                for slot in result["slots"]:
                    require(int(slot[1]) > last.get(slot[0], 0), "generation reuse")
                    last[slot[0]] = int(slot[1])
            segments = serial.split("[SSH1G] ssh2d_pair_after")
            for segment in segments[:-1]:
                final = segment.split("[TCP-INV]")[-1].splitlines()[0]
                require("free=128 listen=0 established=0 closing=0 other=0 queued=0 waiters=0 registrations=0 tickets=0" in final,
                        "TCP settlement")
            (folder / "mixed.json").write_text(json.dumps(results, indent=2) + "\n")
            print(row, "PASS", flush=True)


if __name__ == "__main__":
    main()
