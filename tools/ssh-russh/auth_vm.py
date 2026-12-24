#!/usr/bin/env python3
"""Qualify SSH-2B with host-only client keys and disposable protected FAT."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import tempfile
import time
import uuid

from authorized_keys import encode, key
from identity_vm import provision
from openssh_peer import client_arguments, guest_network

TRUST = r"\[SSH2B-OPENSSH-TRUST\] (ssh-ed25519 [A-Za-z0-9+/]{68})\r?\n"
PIN = r"SHA256:[A-Za-z0-9+/]{43}"
FATAL = r"KERNEL[ _]PANIC|\[EXCEPTION\]|\[FAULT\]"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def put(disk, entries):
    subprocess.run(["mcopy", "-o", "-i", disk, "-", "::SSHAUTH.BIN"],
                   input=encode(entries), check=True)
    with disk.open("rb") as image:
        os.fsync(image.fileno())


def wait_for(guest, serial, pattern, index):
    deadline = time.monotonic() + 50
    while time.monotonic() < deadline:
        matches = re.findall(pattern, serial.read_text(errors="replace")) if serial.exists() else []
        if len(matches) > index:
            return matches[index]
        if guest.poll() is not None:
            break
        time.sleep(0.05)
    raise RuntimeError(f"{serial}: waiting for marker {pattern} occurrence {index + 1}")


def boot(build, output, disk, binding, pin, tests, cpus, memory, accel, terminal=None, *, shell=False,
         installed=False, pair=None, pair_rounds=1):
    rounds = pair_rounds if pair else 10 if terminal else 6
    output.mkdir()
    (output / "limine.conf").write_text(
        Path("limine.conf").read_text() + f"    cmdline: ssh_owner={binding}:{pin}\n")
    iso = output / "guest.iso"
    if installed:
        import sys
        sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
        from vm_install import assemble, LIMINE
        identity = str(uuid.uuid4())
        with tempfile.TemporaryDirectory(prefix="ssh2d-install-") as temporary:
            stage = Path(temporary)
            tree = stage / "tree"
            paths = {
                "boot/sunlight-kernel.elf": build / "kernel.elf",
                "boot/limine/limine.conf": output / "limine.conf",
                "boot/limine/limine-bios.sys": LIMINE.parent / "limine-bios.sys",
                "EFI/BOOT/BOOTX64.EFI": LIMINE.parent / "BOOTX64.EFI",
            }
            for name, source in paths.items():
                destination = tree / name
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, destination)
            image = assemble(stage, 768 * 1024**2, identity, tree)
            boot_image = output / "installed.qcow2"
            shutil.move(image, boot_image)
        boot_args = ["-drive", f"file={boot_image},format=qcow2,if=ide,snapshot=on", "-boot", "c"]
    else:
        with (output / "iso.log").open("wb") as log:
            subprocess.run(["bash", "tools/make_hybrid_iso.sh", build / "kernel.elf", iso,
                            "target/limine", output], check=True, stdout=log, stderr=log)
        boot_args = ["-cdrom", iso, "-boot", "d"]
    serial = output / "serial.log"
    with socket.socket() as reservation:
        reservation.bind(("127.0.0.1", 0))
        port = reservation.getsockname()[1]
        with socket.socket() as second:
            second.bind(("127.0.0.1", 0))
            second_port = second.getsockname()[1]
    network = guest_network(port)
    if pair:
        network[1] += f",hostfwd=tcp:127.0.0.1:{second_port}-10.0.2.15:22023"
    args = ["qemu-system-x86_64", "-accel", accel, "-cpu", "host" if accel == "kvm" else "max",
            "-m", f"{memory}M", "-smp", str(cpus), *boot_args,
            "-display", "none", "-monitor", "none", "-serial", f"file:{serial}",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-no-reboot",
            "-device", "virtio-rng-pci,disable-modern=on",
            "-drive", f"file={disk},format=raw,if=none,id=state,cache=writeback",
            "-device", "virtio-blk-pci,drive=state,disable-modern=on,addr=0xa",
            *network]
    results = []
    with (output / "qemu.log").open("wb") as log:
        guest = subprocess.Popen(args, stdout=log, stderr=log)
        try:
            if pair and pin != "initialize":
                for cycle in range(rounds):
                    peers = []
                    identities = tests if cycle % 2 == 0 else [tests[0], tests[0]]
                    for guest_port, host_port, identity in zip((22022, 22023), (port, second_port), identities):
                        public = wait_for(guest, serial, TRUST.replace("SSH2B-OPENSSH-TRUST", f"SSH2D-PAIR-{guest_port}"), cycle)
                        trust = output / f"known_hosts.{guest_port}"
                        trust.write_text(public + "\n")
                        require(key(trust)[1] == pin, "guest host key differs from external pin")
                        trust.write_text(f"[127.0.0.1]:{host_port} {public}\n")
                        peers.append((identity.name, client_arguments(host_port, trust, identity)))
                    if rounds == 1:
                        results = pair(peers, output, serial)
                    else:
                        results.append(pair(peers, output, serial, cycle))
            for index, (name, login, identity, authorized) in enumerate([] if pair else tests):
                public = wait_for(guest, serial, TRUST, index)
                trust = output / "known_hosts"
                trust.write_text(public + "\n")
                require(key(trust)[1] == pin, "guest host key differs from external pin")
                trust.write_text(f"[127.0.0.1]:{port} {public}\n")
                cmd = client_arguments(port, trust, identity)
                if terminal:
                    results.append(terminal(cmd, login, output, name, serial, index))
                    continue
                mode = ["-s", f"{login}@127.0.0.1", "ssh2b-fixture-denied"] if authorized else [
                    "-N", f"{login}@127.0.0.1"]
                start = time.monotonic()
                peer = subprocess.run(cmd + mode, capture_output=True, text=True,
                                      stdin=subprocess.DEVNULL, timeout=18)
                elapsed = round((time.monotonic() - start) * 1000)
                (output / (name + ".openssh.log")).write_text(peer.stderr)
                auth = "Authenticated to" in peer.stderr
                refused = "open failed:" in peer.stderr or "channel 0: open failed" in peer.stderr
                require(peer.returncode == 255 and "known and matches the ED25519 host key" in peer.stderr,
                        f"{name}: host verification or unexpected completion")
                require(auth == authorized and (refused if authorized else "Permission denied" in peer.stderr),
                        f"{name}: unexpected authentication/channel outcome")
                results.append(dict(name=name, authenticated=auth, channel_refused=refused,
                                    client_wall_ms=elapsed))
            status = guest.wait(timeout=120 if terminal else 60)
        finally:
            if guest.poll() is None:
                guest.terminate()
                try:
                    guest.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    guest.kill()
                    guest.wait()

    content = serial.read_text(errors="replace")
    require(status == 33 and f"[NATIVE-C-DONE] cases={rounds + 1}" in content
            and not re.search(FATAL, content, re.I), f"guest failed: {serial}")
    require("[SSH2B] unrelated caller raw records and lookup denied" in content, "negative caller")
    exits = re.findall(r"NATIVE-C-RESULT\] case=\d+ exit=(\d+) .*?clean=1", content)
    require(len(re.findall(r"NATIVE-C-INET\] before=0 after=0", content)) == rounds + 1, "socket references")
    pins = re.findall(r"\[SSH2A\] verified (" + PIN + ")", content)
    if pin == "initialize":
        require(len(pins) == 1 and exits == ["0", "0"] + ["23"] * (rounds - 1), "identity enrollment")
        return pins[0]
    require(pins == [pin] * rounds and exits == ["0"] * (rounds + 1), "stable pin and runner cleanup")
    require(len(re.findall(r"NATIVE-C-REAP-END\].*owned_frames=0 fds=0 stack=0", content)) == rounds + 1,
            "process reap")
    require(content.count("[SSH2B] joined_tasks=0") == (2 * rounds if pair else rounds), "Tokio task settlement")
    if pair and rounds > 1:
        require(content.count("[SSH2D-MIO] pair before=0 after=0") == rounds, "Mio settlement")
        require(content.count("[PTY] destroy") == 2 * rounds, "PTY retirement")
        require(content.count("ssh2d_pair_after") == rounds, "network retirement")
        return results
    if pair:
        launches = re.findall(r"\[SSH2D\] launched pid=(\d+) generation=(\d+) uid=(\d+) gid=(\d+) session=(\d+) epoch=(\d+)", content)
        reaps = re.findall(r"\[SSH2D\] retired pid=(\d+) status=(\d+) sessions=(\d+)", content)
        require(len(launches) == len(reaps) == content.count("[PTY] destroy") == 2, "pair lifecycle census")
        identities = {int(uid): (pid, generation, ref, epoch) for pid, generation, uid, gid, ref, epoch
                      in launches if uid == gid}
        require(set(identities) == {2101, 2103} and identities[2101][2:] != identities[2103][2:],
                "pair process and account identity")
        require(reaps == [(identities[2101][0], "0", "1"), (identities[2103][0], "129", "0")],
                "pair retirement order or exit status")
        require(set(re.findall(r"process_reaped pid=(\d+) name='sshl'", content))
                == {identities[2101][0], identities[2103][0]}, "pair kernel reaps")
        result = dict(authenticated_shells=results, process_records=identities, reaps=reaps)
        (output / "result.json").write_text(json.dumps(result, indent=2) + "\n")
        return result
    release = re.findall(r"\[SSH2B\] released bound=(true|false) offers=(\d+) verified=(\d+)", content)
    lookup = iter(re.findall(r"\[SSH2B\] account_lookup_ms=(\d+) allowed=(true|false) retained_refs=0",
                             content))
    require(len(release) == len(tests), "connection state release")
    for row, (bound, offered, verified) in zip(results, release):
        require((bound == "true") == row["authenticated"], "connection identity association")
        if row["name"] == "offer-only":
            require(int(offered) > 0 and int(verified) == 0, "offer without proof")
        row.update(offered=int(offered), verified=int(verified))
        if int(verified) == 1:
            latency, allowed = next(lookup)
            require((allowed == "true") == row["authenticated"], "Account decision")
            row["account_lookup_ms"] = int(latency)
    require(next(lookup, None) is None, "extra Account decisions")
    if shell:
        launches = re.findall(r"\[SSH2D\] launched pid=(\d+) generation=(\d+) uid=(\d+) gid=(\d+) session=(\d+) epoch=(\d+)", content)
        reaps = re.findall(r"\[SSH2D\] retired pid=(\d+) status=(\d+) sessions=(\d+)", content)
        interactive = [row for row in results if row.get("shell_open", row["authenticated"])]
        require(len(launches) == len(reaps) == len(interactive), "shell lifecycle census")
        require([(row[0], row[2]) for row in reaps] == [(row[0], "0") for row in launches],
                "shell process retirement or session growth")
        require(content.count("[PTY] destroy") == len(interactive), "PTY teardown census")
        require(re.findall(r"process_reaped pid=(\d+) name='sshl'", content) == [row[0] for row in launches],
                "kernel shell process reaps")
        require(len({row[4:6] for row in launches}) == len(interactive), "Account session identity reuse")
        for row, (pid, generation, uid, gid, ref, epoch), (_, exit_code, _) in zip(interactive, launches, reaps):
            require((int(uid), int(gid)) == (row["expected_uid"], row["expected_uid"]),
                    "shell process credentials differ from provisioned account")
            require(int(exit_code) == (129 if row["termination"] == "kill" else 0),
                    "shell exit status differs from terminal termination")
            row.update(pid=int(pid), process_generation=int(generation), uid=int(uid), gid=int(gid),
                       account_session=int(ref), account_epoch=int(epoch), shell_exit=int(exit_code))
    mapped = re.findall(r"\[SSH1G\] (ssh2b_\w+) mapped_bytes=Some\((\d+)\) sockets=(\d+) waiters=(\d+) alloc=(\d+) free=(\d+) reserved_rx=(\d+) reserved_tx=(\d+)", content)
    require(len(mapped) == 3 * rounds, "missing telemetry")
    for phase, _, sockets, waiters, allocated, freed, rx, tx in mapped:
        if phase.endswith(("_after", "_before")):
            require((sockets, waiters, rx, tx) == ("0", "0", "0", "0") and allocated == freed,
                    "socket or waiter settlement")
    quotas = sum(b"protected_mapping_quota fully_reusable_bytes=1048576" in b"".join(
        bytes.fromhex(chunk) for chunk in re.findall(
            rf"\[NATIVE-C-STREAM\] case={index} fd=1 hex=([a-f0-9]+)", content))
        for index in range(1, rounds + 1))
    require(quotas == rounds, "protected quota recovery")
    result = dict(accel=accel, cpus=cpus, memory_mib=memory, host_fingerprint=pin,
                  rounds=results, samples=mapped, protected_bytes_reusable=1048576,
                  account_references_retained=None if shell else 0,
                  connection_grants=None if shell else 0)
    (output / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    (boot_image if installed else iso).unlink()
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--smoke", action="store_true")
    opts = parser.parse_args()
    os.umask(0o077)
    opts.output.mkdir()
    with tempfile.TemporaryDirectory(prefix="ssh2b-") as temp:
        work = Path(temp)
        first, second, unrelated = (work / item for item in ("first", "second", "unrelated"))
        pub = lambda path: path.with_suffix(".pub")
        for path in (first, second, unrelated):
            subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", path], check=True)
        public_only = work / "offer-only.pub"
        shutil.copyfile(pub(first), public_only)
        disk = work / "fixture.raw"
        provision(disk)
        put(disk, [("iris", 2101, 2101, pub(first)), ("iris", 2101, 2101, pub(second)),
                   ("lock", 2102, 2102, pub(first)), ("gone", 2104, 2104, pub(first))])
        binding = uuid.uuid4().hex + uuid.uuid4().hex
        pin = boot(opts.build, opts.output / "enroll", disk, binding, "initialize", [], 1, 2048, "kvm")
        with disk.open("rb") as volume:
            os.fsync(volume.fileno())
        initial = [("eligible", "iris", first, True), ("unrelated-key", "iris", unrelated, False),
                   ("unknown-account", "gone", first, False), ("disabled-account", "lock", first, False),
                   ("ineligible-account", "plain", first, False), ("offer-only", "iris", public_only, False)]
        repeated = [("eligible-first", "iris", first, True), ("eligible-second", "iris", second, True),
                    ("root", "root", first, False), *initial[1:4]]
        def run(accel, cpus, memory, cases):
            name = f"{accel}-{cpus}-{memory}"
            print(name, flush=True)
            return boot(opts.build, opts.output / name, disk, binding, pin, cases, cpus, memory, accel)
        verdicts = [run("kvm", 1, 512, initial)]
        if not opts.smoke:
            verdicts.append(run("kvm", 1, 2048, repeated))
            previous = disk
            disk = work / "rotated.raw"
            shutil.copyfile(previous, disk)
            put(disk, [("iris", 2101, 2101, pub(unrelated))])
            replaced = [("revoked-first", "iris", first, False), ("replacement", "iris", unrelated, True),
                        ("revoked-second", "iris", second, False), *initial[2:5]]
            verdicts += [run("kvm", 4, 512, replaced), run("kvm", 4, 2048, replaced),
                         run("tcg", 4, 2048, replaced)]
        with (opts.build / "kernel.elf").open("rb") as source:
            kernel = hashlib.file_digest(source, "sha256").hexdigest()
        (opts.output / "results.json").write_text(json.dumps(dict(
            kernel_sha256=kernel, rows=verdicts), indent=2) + "\n")


if __name__ == "__main__":
    main()
