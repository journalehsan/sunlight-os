#!/usr/bin/env python3
"""Qualify native UAC graphics on a disposable ISO or installed image."""

import argparse
import ctypes
import json
import os
import secrets
import string
import struct
import subprocess
import time
import uuid
from pathlib import Path

from test_run_dialog import Guest
from vm_install import assemble, digest, run

ROOT = Path(__file__).resolve().parent.parent


class SlowGuest(Guest):
    def key(self, chord, settle=True):
        self.qmp("send-key", keys=[{"type": "qcode", "data": key} for key in chord.split("-")],
                 **{"hold-time": 180})
        if settle:
            time.sleep(0.28)


def password_hash(password):
    encoded = ctypes.create_string_buffer(256)
    salt = os.urandom(16)
    password = password.encode("ascii")
    hash_password = ctypes.CDLL("libargon2.so.1").argon2id_hash_encoded
    hash_password.argtypes = [ctypes.c_uint32] * 3 + [
        ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t,
        ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t,
    ]
    if hash_password(3, 64, 1, password, len(password), salt, len(salt),
                     32, encoded, len(encoded)) != 0:
        raise RuntimeError("fixture hash failed")
    return encoded.value


def disposable_iso(stem, directory, login_secret, admin_secret, fixture_script=None):
    source = stem.with_suffix(".resources").read_bytes()
    size, count, payload, inventory = struct.unpack_from("<4I", source, 8)
    assert source[:8] == b"SUNRES01" and size == len(source)
    records = {
        b"/etc/passwd": b"reviewer:x:1001:1001:Fictional reviewer:/home/reviewer:/bin/sh",
        b"/etc/group": b"reviewer:x:1001:",
        b"/etc/shadow": b"reviewer:" + password_hash(login_secret) + b":0:0:99999:7:::",
    }
    if fixture_script is not None:
        records[b"/etc/motd"] = fixture_script
    admin_record = b"root:" + password_hash(admin_secret) + b":0:0:99999:7:::"
    header = bytearray(source[:inventory])
    descriptors = bytearray(source[inventory:payload])
    shift = len(records) * 12
    for offset in range(0, len(descriptors), 12):
        old, = struct.unpack_from("<I", descriptors, offset)
        struct.pack_into("<I", descriptors, offset, old + shift)
    suffix = bytearray()
    cursor = 24
    for _ in range(count):
        name_len, = struct.unpack_from("<I", source, cursor)
        name = source[cursor + 24:cursor + 24 + name_len]
        if name in records:
            initial = (b"" if name == b"/etc/motd" else
                       (ROOT / "sunlight-fs" / name.decode().lstrip("/")).read_bytes())
            if name == b"/etc/shadow":
                initial = b"\n".join(admin_record if line.startswith(b"root:") else line
                                      for line in initial.splitlines())
            data = initial.rstrip(b"\n") + b"\n" + records.pop(name) + b"\n"
            assert len(data) < 4096
            checksum = 2166136261
            for byte in data:
                checksum = ((checksum ^ byte) * 16777619) & 0xffffffff
            struct.pack_into("<2I", header, cursor + 16, len(data), inventory + len(descriptors))
            descriptors.extend(struct.pack("<3I", size + shift + len(suffix), len(data), checksum))
            suffix.extend(data)
        cursor += 24 + name_len
    assert cursor == inventory and not records
    struct.pack_into("<I", header, 8, size + shift + len(suffix))
    struct.pack_into("<I", header, 16, payload + shift)
    module = directory / "fixture.resources"
    module.write_bytes(header + descriptors + source[payload:] + suffix)
    image = directory / "fixture.iso"
    with (directory / "pack.log").open("wb") as log:
        subprocess.run(["bash", "tools/make_hybrid_iso.sh", stem.with_suffix(".elf"), image],
                       cwd=ROOT, env={**os.environ, "SUNLIGHT_BOOT_RESOURCE_MODULE": str(module)},
                       stdout=log, stderr=log, check=True)
    return image


def disposable_disk(image, directory):
    stage = directory / "installation"
    stage.mkdir()
    tree = stage / "tree"
    identity = str(uuid.uuid4())
    files = ("boot/sunlight-kernel.elf", "boot/sunlight-resources.bin", "boot/limine/limine.conf",
             "boot/limine/limine-bios.sys", "EFI/BOOT/BOOTX64.EFI")
    args = ["xorriso", "-osirrox", "on", "-indev", image]
    for name in files:
        (tree / name).parent.mkdir(parents=True, exist_ok=True)
        args.extend(("-extract", "/" + name, tree / name))
    run(*args, stderr=subprocess.PIPE)
    config = tree / "boot/limine/limine.conf"
    config.chmod(0o600)
    config.write_text(config.read_text() + f"    cmdline: sunlight_install={identity}\n")
    return assemble(stage, 1024**3, identity, tree), identity


def type_command(guest, command):
    guest.type(command)
    guest.key("ret")


def cpu_sample(guest, qemu_pid, interval=2):
    threads = [item["thread-id"] for item in guest.qmp("query-cpus-fast")]

    def ticks():
        return sum(sum(map(int, (Path("/proc") / str(qemu_pid) / "task" / str(thread) / "stat")
                           .read_text().rsplit(")", 1)[1].split()[11:13])) for thread in threads)

    start = time.monotonic()
    before = ticks()
    time.sleep(interval)
    elapsed = time.monotonic() - start
    return 100 * (ticks() - before) / os.sysconf("SC_CLK_TCK") / elapsed


def exercise(guest, evidence, machine, login_secret, admin_secret, full, cycles, requested,
             expect_disabled, small_screen, qualification=None):
    guest.wait(r"\[SESSION-CONFIG\] ELIGIBLE_BUNDLES PASS", timeout=100)
    guest.wait(r"\[DISPLAY\] metrics published", timeout=100)
    time.sleep(1)
    guest.key("tab")
    guest.key("tab")
    is_root = qualification is not None and qualification.transition in ("exit", "uac-restart")
    guest.type("root" if is_root else "reviewer")
    guest.key("ret")
    guest.type(admin_secret if is_root else login_secret)
    guest.key("ret")
    guest.wait(r"\[DISPLAY\] \[SESSION\] activated", timeout=100)
    guest.wait(r"\[VORTEX\].*session component ready", timeout=100)
    time.sleep(2)
    if small_screen:
        marker = len(guest.log())
        guest.key("ctrl-alt-a")
        guest.wait(r"secure attention unavailable: display too small", marker)
        assert tuple(guest.shot("small-screen-guard")) == requested
        guest.key("esc")
        guest.wait(r"display visible=false", marker)
        evidence["small_screen_guard"] = True
        return
    mark = len(guest.log())
    guest.key("meta_l-r")
    guest.wait(r"Run phase=window_visible_on_screen", mark)
    type_command(guest, "terminal")
    guest.wait(r"Sunlight Terminal phase=window_visible_on_screen", mark)
    guest.wait(r"process_reaped .*name='sunlight-runner'", mark)
    time.sleep(1)

    if expect_disabled:
        marker = len(guest.log())
        type_command(guest, "runas --vfs-work create a denied gui")
        guest.wait(r"process_mark_finished .*name='runas' reason=exit code=1", marker)
        assert "[UAC-GUI-01]" not in guest.log()[marker:]
        guest.shot("graphical-consent-disabled")
        evidence["graphical_consent_disabled"] = True
        return

    def start_request(command):
        marker = len(guest.log())
        guest.type(command)
        if qualification and not is_root:
            guest.key("ret", settle=False)
            qualification.scanout(guest, evidence, marker)
        else:
            guest.key("ret")
        uid = 0 if is_root else 1001
        pending = guest.wait(rf"pending id=(\d+:\d+) uid={uid} gid={uid} .* ms=(\d+)", marker)
        request_id = pending[1]
        visible = guest.wait(rf"\[UAC-GUI-01\] visible id={request_id} ms=(\d+)", marker)
        evidence.setdefault("request_to_present_ms", []).append(int(visible[1]) - int(pending[2]))
        return marker, request_id

    def approve(marker, request_id, action, leaf):
        guest.key("ctrl-alt-a")
        guest.type(admin_secret)
        guest.key("tab")
        guest.key("ret")
        guest.wait(rf"\[UAC-GUI-01\] Approved id={request_id}", marker, 9)
        uid = 0 if is_root else 1001
        published = guest.wait(rf"committed {action} slot={leaf} pid=(\d+) uid={uid} gid={uid}", marker, 9)
        guest.wait(rf"consumed id={request_id} result=3", marker, 9)
        guest.wait(rf"process_mark_finished pid={published[1]} name='runas' reason=exit code=0", marker, 9)
        guest.wait(rf"process_reaped pid={published[1]} name='runas'", marker, 9)
        guest.key("esc")
        evidence.setdefault("committed", []).append(action)

    marker, request_id = start_request("runas --vfs-work create a sight gui /tmp/reviewer-copy")
    screen = guest.shot("dark-create")
    assert tuple(screen) == requested, screen
    evidence["resolution"] = screen
    if qualification and not full:
        qualification.shortcuts(guest, marker, evidence)
    if full:
        left = (screen[0] - 540) // 2
        guest.click(left + 99, (screen[1] - 474) // 2 + 398, screen)
        guest.shot("details")
        guest.click(left + 240, (screen[1] - 566) // 2 + 398, screen)
        guest.shot("light-create")
        evidence["visible_guest_vcpu_percent"] = cpu_sample(guest, machine.pid)
    approve(marker, request_id, "Create", "a")
    if qualification and qualification.batches:
        qualification.concurrent(guest, evidence, admin_secret)
    if qualification and qualification.transition:
        qualification.retirement(guest, evidence)
    if qualification and qualification.desktop_smoke:
        qualification.desktop(guest, evidence)
    if not full:
        return

    guest.shot("authorized")
    evidence["closed_guest_vcpu_percent"] = cpu_sample(guest, machine.pid)
    marker, request_id = start_request("runas --vfs-work replace a fresh gui")
    guest.shot("replace")
    approve(marker, request_id, "Replace", "a")
    marker, request_id = start_request("runas --vfs-work mkdir b - gui")
    guest.shot("mkdir")
    approve(marker, request_id, "Mkdir", "b")

    marker, request_id = start_request("runas --vfs-work replace a other gui")
    guest.click((screen[0] - 540) // 2 + 506, (screen[1] - 474) // 2 + 31, screen)
    guest.wait(rf"Cancelled id={request_id}", marker)
    guest.wait(r"process_reaped .*name='runas'", marker)
    guest.shot("cancelled")

    marker, request_id = start_request("runas --vfs-work replace a copy gui /tmp/reviewer-copy")
    guest.key("tab")
    guest.key("ret")
    guest.wait(rf"SaveOrdinary id={request_id}", marker)
    guest.wait(r"ordinary copy completed", marker)
    guest.wait(r"process_reaped .*name='runas'", marker)
    evidence["ordinary_copy"] = True

    marker, request_id = start_request("runas --vfs-work replace a wrong gui")
    guest.key("ctrl-alt-a")
    guest.type("wrong")
    guest.key("tab")
    guest.key("ret")
    guest.wait(rf"Cancelled id={request_id}", marker)
    guest.wait(r"process_reaped .*name='runas'", marker)
    guest.key("esc")
    evidence["wrong_password_refused"] = True

    marker, request_id = start_request("runas --vfs-work replace a off gui")
    guest.wait(rf"expired id={request_id}", marker, 70)
    guest.wait(r"process_reaped .*name='runas'", marker)
    time.sleep(0.6)
    guest.shot("expired")
    guest.key("esc")
    for _ in range(cycles):
        marker, request_id = start_request("runas --vfs-work replace a noop gui")
        guest.key("esc")
        guest.wait(rf"Cancelled id={request_id}", marker)
        guest.wait(r"process_reaped .*name='runas'", marker)
        evidence["extra_cancel_cycles"] = evidence.get("extra_cancel_cycles", 0) + 1

    type_command(guest, "cat /run/uac-vfs-03/a")
    type_command(guest, "ls /run/uac-vfs-03")
    type_command(guest, "cat /tmp/reviewer-copy")
    guest.shot("readback")
    marker, request_id = start_request("runas --vfs-work replace a locked gui")
    guest.key("ctrl-alt-a")
    guest.key("meta_l-l")
    guest.wait(r"\[DISPLAY\] LOCK_ENTER ok", marker)
    guest.wait(r"queue outstanding=0 approved=0", marker)
    guest.wait(r"process_reaped .*name='runas'", marker)
    assert f"Approved id={request_id}\n" not in guest.log()[marker:]
    evidence["lock_retires_armed_request"] = True


def main(qualification=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stem", type=Path, help="Stem of the graphical candidate release outputs")
    parser.add_argument("output", type=Path)
    parser.add_argument("--accel", choices=["kvm", "tcg"], default="kvm")
    parser.add_argument("--resolution", default="1280x720")
    parser.add_argument("--installed", action="store_true")
    parser.add_argument("--full", action="store_true")
    parser.add_argument("--expect-disabled", action="store_true")
    parser.add_argument("--small-screen", action="store_true")
    parser.add_argument("--cycles", type=int, default=0, help="Additional cancellation cycles in the full run")
    if qualification:
        parser.add_argument("--batches", type=int, default=0, choices=range(14))
        parser.add_argument("--transition", choices=("exit", "logout", "uac-restart"))
        parser.add_argument("--desktop-smoke", action="store_true")
    options = parser.parse_args()
    width, height = map(int, options.resolution.split("x"))
    os.umask(0o077)
    directory = options.output.resolve()
    directory.mkdir(parents=True)
    stem = options.stem.resolve()
    alphabet = string.ascii_lowercase + string.digits
    login_secret, admin_secret = ("".join(secrets.choice(alphabet) for _ in range(12)) for _ in range(2))
    if qualification:
        qualification.batches = options.batches
        qualification.transition = options.transition
        qualification.desktop_smoke = options.desktop_smoke
    image = disposable_iso(stem, directory, login_secret, admin_secret,
                           qualification.fixture_script() if qualification else None)
    machine_args = ["qemu-system-x86_64", "-machine", f"q35,accel={options.accel}", "-m", "4096",
                    "-cpu", "host" if options.accel == "kvm" else "max",
                    "-smp", "2" if options.accel == "kvm" else "1",
                    "-display", "none", "-nic", "none",
                    "-vga", "none", "-device", f"virtio-vga,xres={width},yres={height}",
                    "-serial", f"file:{directory / 'serial.log'}",
                    "-qmp", f"unix:{directory / 'qmp.sock'},server=on,wait=off"]
    evidence = {"accelerator": options.accel, "iso_sha256": digest(image)}
    if options.installed:
        disk, identity = disposable_disk(image, directory)
        evidence.update(installation_uuid=identity, disk_sha256=digest(disk))
        machine_args.extend(("-bios", "/usr/share/edk2/x64/OVMF.4m.fd",
                             "-drive", f"if=none,id=os,file={disk},format=qcow2,snapshot=on",
                             "-device", "virtio-blk-pci,drive=os,bootindex=1"))
    else:
        machine_args.extend(("-cdrom", str(image), "-boot", "d"))
    guest = (SlowGuest if options.accel == "tcg" else Guest)(directory)
    with (directory / "qemu.log").open("wb") as log:
        machine = subprocess.Popen(machine_args, stdout=log, stderr=log)
        try:
            exercise(guest, evidence, machine, login_secret, admin_secret, options.full,
                     options.cycles, (width, height), options.expect_disabled, options.small_screen,
                     qualification)
            if options.installed:
                guest.wait(rf"\[BOOT-SOURCE\] media=0 installation={identity}")
            evidence["status"] = "PASS"
        except Exception as error:
            evidence.update(status="PARTIAL", error=str(error))
            # No capture on exceptions: the guest could still be authenticating.
            raise
        finally:
            if machine.poll() is None:
                machine.terminate()
            machine.wait(timeout=15)
            (directory / "results.json").write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    main()
