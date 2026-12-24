#!/usr/bin/env python3
"""Exercise persistent native clients and cold reopen on disposable QEMU media."""

import argparse
import hashlib
import json
import mmap
from pathlib import Path
import re
import shlex
import struct
import subprocess
import time

from storage_dma_01a_census import Census
from test_uac_gui import Guest, disposable_disk
from test_vfs_persistent_kv import verify_records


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


def command(guest, line, *, before_enter=None):
    for char in line:
        if char.isupper():
            guest.key("shift-" + char.lower())
        else:
            guest.type(char)
    if before_enter:
        before_enter()
    guest.key("ret", settle=before_enter is None)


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
    verify_records(image, "kv.store",
                   [(f"dma{client}".encode(), f"client{client}".encode()) for client in range(clients)],
                   key_prefix=b"dma", unordered=True)
    return {"files": files, "kv_sha256": hashlib.sha256(kv).hexdigest(), "identity_sha256": db}


def launch(folder, iso, disk, state, aux, cpus, memory, accelerator, stderr, *,
           debug_block=False, fixture_ram=None, audio=False, cpu_model=None):
    guest = Guest(folder)
    args = [
        "qemu-system-x86_64", "-machine", f"q35,accel={accelerator}", "-cpu",
        cpu_model or ("host" if accelerator == "kvm" else "max"), "-smp", str(cpus), "-m", str(memory),
        "-display", "none", "-nic", "none", "-vga", "none", "-device",
        "virtio-vga,xres=1280,yres=800", "-no-reboot", "-serial", f"file:{guest.serial}",
        "-qmp", f"unix:{folder / 'qmp.sock'},server=on,wait=off", "-trace", "virtio_blk_*",
    ]
    if fixture_ram:
        args[2] += ",memory-backend=fixture"
        args += ["-object", f"memory-backend-file,id=fixture,mem-path={fixture_ram},"
                 f"size={memory}M,share=on"]
    if audio:
        args += ["-audiodev", "none,id=snd0", "-device", "intel-hda",
                 "-device", "hda-micro,audiodev=snd0"]
    if disk:
        args += ["-drive", f"if=none,id=os,file={disk},format=qcow2,snapshot=on",
                 "-device", "ide-hd,bus=ide.0,drive=os,bootindex=1"]
    else:
        args += ["-cdrom", str(iso), "-boot", "d"]
    for slot, (name, image) in enumerate((("state", state), ("aux", aux)), 10):
        if image:
            backend = f"blkdebug::{image}" if debug_block and name == "state" else str(image)
            args += ["-drive", f"if=none,id={name},file={backend},format=raw,cache=writeback",
                     "-device", f"virtio-blk-pci,drive={name},disable-modern=on,addr={slot:#x}"]
    (folder / "launch.txt").write_text(shlex.join(args) + "\n")
    return guest, subprocess.Popen(args, stdout=stderr, stderr=subprocess.STDOUT)


def release_native_gate(ram, task, address, value=1):
    assert task["name"] == "DMA01A.ELF" and address % 8 == 0 and address % 4096 <= 4080
    assert 0x400000 <= address < 0x500000
    page = task["address_space_root"]
    for level in range(3, -1, -1):
        slot = address >> (12 + 9 * level) & 511
        entry = struct.unpack_from("<Q", ram, page + slot * 8)[0]
        assert entry & 7 == 7 and (level == 0 or not entry & 128)
        page = entry & 0xffffffffff000
    flag = page + address % 4096
    assert struct.unpack_from("<QQ", ram, flag) == (0x444d413031414741, 0)
    assert value in (1, 2)
    struct.pack_into("<Q", ram, flag + 8, value)


def hold_device(guest, census, event, output, history, during_hold=None):
    def debug(command_string):
        return guest.qmp("human-monitor-command",
                         **{"command-line": f'qemu-io state "{command_string}"'})

    def arm():
        message = debug(f"break {event} dma01a")
        assert not message, message

    command(guest, "touch /tmp/dmahostgo", before_enter=arm)
    kind = {"write_aio": 1, "flush_to_disk": 4}[event]
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        trace = (guest.directory / "device.trace").read_bytes()
        if b"blkdebug: Suspended request 'dma01a'" in trace:
            break
        time.sleep(0.01)
    else:
        raise RuntimeError(f"No outstanding device operation at {event}")
    try:
        pending = census.resources()
        active = [row for row in pending["parents_by_queue_address"].values()
                  if row["outstanding"] and row["last_request_type"] == kind
                  and row["device_used_index"] == row["driver_used_index"]]
        assert len(active) == 1 and active[0]["mapping_users"] == 1, pending
        history["device_pending"] = pending
        write_json(output, history)
        if during_hold:
            during_hold()
            still_active = census.resources()
            assert still_active["parents_by_queue_address"] == pending["parents_by_queue_address"]
            history["after_interrupt_before_release"] = still_active
            write_json(output, history)
    finally:
        message = debug("remove_break dma01a")
        assert not message, message


def boot_ready(guest, machine, cpus, *, autostart=True):
    for pattern in (
        rf"Per-core work-stealing scheduler: {cpus} online core\(s\)",
        r"\[WISEOWL-DB\] identity status Ready",
        r"\[WISEOWL-DB\] registered wiseowl.memorydb.v1",
        r"\[WISEOWL\] registered wiseowl-memoryd",
        r"\[WISEOWL-INDEX\] registered wiseowl.index.v1",
        *(("Autostart queue drained",) if autostart else ()),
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
    return verify_shutdown(guest, machine, offset, parents)


def verify_shutdown(guest, machine, offset, parents):
    assert machine.wait(timeout=45) == 0
    log = guest.log()[offset:]
    assert "[KERNEL PANIC]" not in log
    assert "[ACPI] Writing S5" in log
    assert "[VFS-SHUTDOWN] pre-S5 descriptions=0 refs=0" in log
    for parent in range(1, parents + 1):
        assert re.search(
            rf"\[VFS-SHUTDOWN\] pre-S5 parent={parent} status=Vacant committed=None "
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
                                        args.memory, args.accelerator, trace,
                                        debug_block=bool(args.hold and phase == "write"))
                with machine:
                    try:
                        boot_ready(guest, machine, args.cpus)
                        login(guest, machine)
                        census = Census(guest, args.symbols, args.layout) if args.symbols else None
                        history = {}
                        if census:
                            history["initial"] = census.sample(resources=True)["resources"]
                        offset = len(guest.log())
                        command(guest, f"/mnt/DMA01A.ELF {phase[0] if phase == 'write' else 'v'} {args.clients}")
                        if phase == "write":
                            wait(guest, machine, "DMA01A all clients hold persistent descriptions", offset)
                            if census:
                                history["active"] = census.sample(resources=True)["resources"]
                                initial = history["initial"]["service_description_refs"]
                                assert history["active"]["service_description_refs"] == initial + args.clients
                            guest.shot("active")
                            guest.key("ctrl-t")
                            wait(guest, machine, r"New authenticated shell tab OK", offset)
                            if args.hold:
                                hold_device(guest, census, args.hold, folder / "pending.json", history)
                            else:
                                command(guest, "touch /tmp/dmahostgo")
                        wait(guest, machine, f"DMA01A {phase.upper()} PASS", offset)
                        if census:
                            history["settled"] = census.sample(resources=True)["resources"]
                            assert history["settled"]["service_description_refs"] == history["initial"]["service_description_refs"]
                        guest.shot("readback")
                        lines = shutdown(guest, machine, phase == "reopen", 2)
                        result["boots"].append({"phase": phase, "initiator": "guest" if phase == "write" else "host",
                                                "shutdown_inventory": lines, "resource_samples": history,
                                                "closed_media": closed_media(state, folder, args.clients)})
                    finally:
                        if machine.poll() is None:
                            machine.terminate()
                            try:
                                machine.wait(timeout=5)
                            except subprocess.TimeoutExpired:
                                machine.kill()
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


def run_interruption(args):
    work = args.work
    work.mkdir()
    state, aux = work / "state.raw", work / "aux.raw"
    result = {"status": "FAILED", "source": args.source, "cpus": args.cpus,
              "memory_mib": args.memory, "accelerator": args.accelerator,
              "iso_sha256": image_digest(args.iso)}
    try:
        disk = disposable_disk(args.iso, work)[0] if args.source == "disk" else None
        prepare_image(state, "SUNSTATE")
        prepare_image(aux, "SUNAUX")
        subprocess.run(["mcopy", "-i", aux, args.probe, "::/DMA01A.ELF"], check=True)
        ram_path = work / "fixture-ram" if args.interrupt_pending else None
        with (work / "device.trace").open("wb") as trace:
            guest, machine = launch(work, args.iso, disk, state, aux, args.cpus,
                                    args.memory, args.accelerator, trace,
                                    debug_block=bool(args.interrupt_pending), fixture_ram=ram_path)
            with machine:
                try:
                    boot_ready(guest, machine, args.cpus)
                    login(guest, machine)
                    census = Census(guest, args.symbols, args.layout)
                    history = result["resource_samples"] = {}
                    history["initial"] = census.sample(resources=True)["resources"]
                    offset = len(guest.log())
                    phase = {None: "i", "write": "p", "flush": "f",
                             "directory": "d"}[args.interrupt_pending]
                    command(guest, f"/mnt/DMA01A.ELF {phase} 2")
                    if args.interrupt_pending:
                        gate = wait(guest, machine, r"DMA01A pending target (\d+) gate ([0-9a-f]+)", offset)
                        pid, gate_address = int(gate[1]), int(gate[2], 16)
                        controllers = {identity: task for identity, task
                                       in census.sample(tasks=True)["tasks"].items()
                                       if task["name"] == "DMA01A.ELF" and identity != pid}
                        assert len(controllers) == 1, controllers
                        controller = next(iter(controllers.values()))
                    else:
                        wait(guest, machine, "DMA01A interruption gate", offset)
                    history["active"] = census.sample(resources=True)["resources"]
                    assert history["active"]["service_description_refs"] == {"i": 2, "p": 1,
                                                                               "f": 1, "d": 0}[phase]
                    assert not any(row["outstanding"] for row in
                                   history["active"]["parents_by_queue_address"].values())
                    guest.key("ctrl-t")
                    wait(guest, machine, r"New authenticated shell tab OK", offset)
                    if args.interrupt_pending:
                        def interrupt_client():
                            before = len(guest.log())
                            with ram_path.open("r+b") as fd, mmap.mmap(fd.fileno(), 0) as ram:
                                release_native_gate(ram, controller, gate_address,
                                                    2 if args.power_during_hold else 1)
                            if args.power_during_hold:
                                guest.qmp("system_powerdown")
                                result["qmp_powerdown_with_live_dma"] = True
                                deadline = time.monotonic() + 0.45
                                while time.monotonic() < deadline:
                                    observed = guest.log()[before:]
                                    if "[VFS-SHUTDOWN] before descriptions=" in observed:
                                        result["guest_shutdown_entry_with_live_dma"] = True
                                        break
                                    time.sleep(0.01)
                            else:
                                result["pending_kill_marker"] = wait(
                                    guest, machine,
                                    rf"process_exit_begin external pid={pid} reason=signal\(SIGKILL\)",
                                    before, timeout=0.4,
                                )[0]

                        hold_device(guest, census, "flush_to_disk" if phase == "f" else "write_aio",
                                    work / "pending.json",
                                    history, during_hold=interrupt_client)
                        if not args.power_during_hold:
                            wait(guest, machine, "DMA01A PENDING CLIENT REAPED", offset)
                    else:
                        command(guest, "touch /tmp/dmahostgo")
                        wait(guest, machine, "DMA01A INTERRUPT PASS", offset)
                    if args.power_during_hold:
                        result["shutdown_inventory"] = verify_shutdown(guest, machine, offset, 2)
                    else:
                        history["settled"] = census.sample(resources=True)["resources"]
                        assert history["settled"]["service_description_refs"] == 0
                        result["shutdown_inventory"] = shutdown(guest, machine, False, 2)
                finally:
                    if machine.poll() is None:
                        machine.terminate()
                        try:
                            machine.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            machine.kill()
        with (work / "fat.log").open("wb") as output:
            subprocess.run(["fsck.fat", "-n", state], stdout=output, stderr=subprocess.STDOUT,
                           check=True)
        content = subprocess.check_output(["mtype", "-i", state, "::/users/0/prior.txt"])
        assert content in ((b"prior", b"after") if phase in ("p", "f") else (b"prior",))
        reopen_mode = "a" if content == b"after" else "p"
        if phase == "d":
            directory_listing = subprocess.run(["mdir", "-i", state, "::/users/0/pending"],
                                               stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            assert directory_listing.returncode == 0, directory_listing.stderr
            (work / "directory.log").write_bytes(directory_listing.stdout)
            reopen_mode = "d"
        if args.interrupt_pending:
            folder = work / "cold-reopen"
            folder.mkdir()
            with (folder / "device.trace").open("wb") as trace:
                guest, machine = launch(folder, args.iso, disk, state, aux, args.cpus,
                                        args.memory, args.accelerator, trace)
                with machine:
                    try:
                        boot_ready(guest, machine, args.cpus)
                        login(guest, machine)
                        command(guest, f"/mnt/DMA01A.ELF q {reopen_mode}")
                        wait(guest, machine, "DMA01A INTERRUPT REOPEN PASS")
                        result["cold_reopen_shutdown_inventory"] = shutdown(guest, machine, True, 2)
                    finally:
                        if machine.poll() is None:
                            machine.terminate()
        result.update(status="PASS", persisted_content=content.decode())
    except Exception as error:
        result["failure"] = str(error)
        result["retired"] = True
        raise
    finally:
        if args.interrupt_pending:
            (work / "fixture-ram").unlink(missing_ok=True)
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
    parser.add_argument("--symbols", type=Path, help="symbol file for the exact ISO")
    parser.add_argument("--layout", type=Path, help="rustc type sizes for the exact ISO")
    parser.add_argument("--hold", choices=("write_aio", "flush_to_disk"))
    parser.add_argument("--interrupt", action="store_true")
    parser.add_argument("--interrupt-pending", nargs="?", const="write",
                        choices=("write", "flush", "directory"))
    parser.add_argument("--power-during-hold", action="store_true")
    options = parser.parse_args()
    options.iso = options.iso.resolve()
    options.probe = options.probe.resolve()
    if (bool(options.symbols) != bool(options.layout)
            or ((options.hold or options.interrupt or options.interrupt_pending) and not options.symbols)):
        parser.error("resource observation requires both --symbols and --layout")
    if sum(bool(mode) for mode in (options.interrupt, options.interrupt_pending, options.hold)) > 1:
        parser.error("select only one interruption mode")
    if options.power_during_hold and options.interrupt_pending != "flush":
        parser.error("--power-during-hold requires --interrupt-pending flush")
    if options.interrupt or options.interrupt_pending:
        run_interruption(options)
    else:
        run(options)
