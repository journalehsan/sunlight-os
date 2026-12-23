#!/usr/bin/env python3
"""Exercise persistent native clients and cold reopen on disposable QEMU media."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shlex
import subprocess
import time

from test_uac_gui import Guest, disposable_disk


def write_json(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n")


def image_digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def prepare_image(path, label):
    assert not path.exists()
    subprocess.run(["mkfs.fat", "-F", "32", "-n", label, "-C", path, "65536"], check=True)


def wait(guest, machine, pattern, offset=0, timeout=60):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        log = guest.log()
        if "KERNEL PANIC" in log or "DMA01A failure" in log:
            raise RuntimeError("Guest failure; see serial.log")
        if match := re.search(pattern, log[offset:]):
            return match
        if machine.poll() is not None:
            break
        time.sleep(0.05)
    raise RuntimeError(f"Missing {pattern!r}; QEMU status {machine.poll()}")


def command(guest, line):
    for char in line:
        if char.isupper():
            guest.key("shift-" + char.lower())
        else:
            guest.type(char)
    guest.key("ret")


def closed_media(image, work, clients):
    with (work / "fat.log").open("wb") as output:
        subprocess.run(["fsck.fat", "-n", image], stdout=output, stderr=subprocess.STDOUT,
                       check=True)

    def read(path):
        return subprocess.check_output(["mtype", "-i", image, "::/" + path])

    files = {}
    for client in range(clients):
        path = f"users/0/r{client}.txt"
        actual = read(path)
        assert actual == f"client{client}".encode(), (path, actual)
        files[path] = actual.decode()
    db = {name: hashlib.sha256(read(f"wiseowl-memorydb/identity/{name}")).hexdigest()
          for name in ("root", "head", "lineage", "local")}
    kv = read("sunlight-kv/kv.store")
    for client in range(clients):
        assert f"dma{client}".encode() in kv and f"client{client}".encode() in kv
    return {"files": files, "kv_sha256": hashlib.sha256(kv).hexdigest(), "identity_sha256": db}


def launch(folder, iso, disk, state, aux, cpus, memory, accelerator, stderr):
    guest = Guest(folder)
    args = [
        "qemu-system-x86_64", "-machine", f"q35,accel={accelerator}", "-cpu",
        "host" if accelerator == "kvm" else "max", "-smp", str(cpus), "-m", str(memory),
        "-display", "none", "-nic", "none", "-vga", "none", "-device",
        "virtio-vga,xres=1280,yres=800", "-no-reboot", "-serial", f"file:{guest.serial}",
        "-qmp", f"unix:{folder / 'qmp.sock'},server=on,wait=off", "-trace", "virtio_blk_*",
    ]
    if disk:
        args += ["-drive", f"if=none,id=os,file={disk},format=qcow2,snapshot=on",
                 "-device", "ide-hd,bus=ide.0,drive=os,bootindex=1"]
    else:
        args += ["-cdrom", str(iso), "-boot", "d"]
    for slot, (name, image) in enumerate((("state", state), ("aux", aux)), 10):
        if image:
            args += ["-drive", f"if=none,id={name},file={image},format=raw,cache=writeback",
                     "-device", f"virtio-blk-pci,drive={name},disable-modern=on,addr={slot:#x}"]
    (folder / "launch.txt").write_text(shlex.join(args) + "\n")
    return guest, subprocess.Popen(args, stderr=stderr)


def boot_ready(guest, machine, cpus):
    for pattern in (
        rf"Per-core work-stealing scheduler: {cpus} online core\(s\)",
        r"\[WISEOWL-DB\] identity status Ready",
        r"\[WISEOWL-DB\] registered wiseowl.memorydb.v1",
        r"\[WISEOWL\] registered wiseowl-memoryd",
        r"\[WISEOWL-INDEX\] registered wiseowl.index.v1",
        r"Autostart queue drained",
        r"Login screen ready",
    ):
        wait(guest, machine, pattern, timeout=120)


def login(guest, machine, console=True):
    guest.key("ret")
    guest.type("root")
    if console:
        guest.key("tab")
        guest.key("spc")
    guest.key("ret")
    wait(guest, machine, r"Built-in shell ready" if console else r"\[VORTEX\].*session component ready")


def shutdown(guest, machine, host, parents):
    offset = len(guest.log())
    if host:
        guest.qmp("system_powerdown")
    else:
        command(guest, "shutdown")
    assert machine.wait(timeout=45) == 0
    log = guest.log()[offset:]
    assert "[KERNEL PANIC]" not in log
    assert "[ACPI] Writing S5" in log
    assert "[VFS-SHUTDOWN] final descriptions=0 refs=0" in log
    for parent in range(1, parents + 1):
        assert re.search(
            rf"\[VFS-SHUTDOWN\] final parent={parent} status=Vacant committed=None "
            r"active_lease=false pending_blocks=0 transport_pending=false mapping_users=Some\(0\) "
            r"flush_pending=false retained_data=0 unresolved=false retained_dma=20480 reclaimed_dma=0",
            log,
        ), log
    return [line for line in log.splitlines() if "[VFS-SHUTDOWN]" in line or "[ACPI]" in line]


def run(args):
    work = args.work
    work.mkdir()
    result = {"status": "FAILED", "source": args.source, "cpus": args.cpus,
              "memory_mib": args.memory, "accelerator": args.accelerator,
              "clients": args.clients, "boots": [], "iso_sha256": image_digest(args.iso)}
    state, aux = work / "state.raw", work / "aux.raw"
    try:
        disk = disposable_disk(args.iso, work)[0] if args.source == "disk" else None
        prepare_image(state, "SUNSTATE")
        prepare_image(aux, "SUNAUX")
        subprocess.run(["mcopy", "-i", aux, args.probe, "::/DMA01A.ELF"], check=True)
        for phase in ("write", "reopen"):
            folder = work / phase
            folder.mkdir()
            with (folder / "device.trace").open("wb") as trace:
                guest, machine = launch(folder, args.iso, disk, state, aux, args.cpus,
                                        args.memory, args.accelerator, trace)
                with machine:
                    try:
                        boot_ready(guest, machine, args.cpus)
                        login(guest, machine)
                        offset = len(guest.log())
                        command(guest, f"/mnt/DMA01A.ELF {phase[0] if phase == 'write' else 'v'} {args.clients}")
                        if phase == "write":
                            wait(guest, machine, "DMA01A all clients hold persistent descriptions", offset)
                            guest.shot("active")
                            guest.key("ctrl-t")
                            wait(guest, machine, r"New authenticated shell tab OK", offset)
                            command(guest, "touch /tmp/dmahostgo")
                        wait(guest, machine, f"DMA01A {phase.upper()} PASS", offset)
                        guest.shot("readback")
                        lines = shutdown(guest, machine, phase == "reopen", 2)
                        result["boots"].append({"phase": phase, "initiator": "guest" if phase == "write" else "host",
                                                "shutdown_inventory": lines,
                                                "closed_media": closed_media(state, folder, args.clients)})
                    finally:
                        if machine.poll() is None:
                            machine.terminate()
        before, after = (entry["closed_media"] for entry in result["boots"])
        assert before["kv_sha256"] == after["kv_sha256"]
        assert all(before["identity_sha256"][name] == after["identity_sha256"][name]
                   for name in ("root", "head", "lineage"))
        result["status"] = "PASS"
    except Exception as error:
        result["failure"] = str(error)
        result["retired"] = True
        raise
    finally:
        write_json(work / "result.json", result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("probe", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--source", choices=("live", "disk"), default="live")
    parser.add_argument("--cpus", type=int, choices=(1, 4), default=1)
    parser.add_argument("--memory", type=int, choices=(512, 2048), default=2048)
    parser.add_argument("--accelerator", choices=("kvm", "tcg"), default="kvm")
    parser.add_argument("--clients", type=int, choices=(2, 4, 8), default=2)
    options = parser.parse_args()
    options.iso = options.iso.resolve()
    options.probe = options.probe.resolve()
    run(options)
