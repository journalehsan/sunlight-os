"""Exercise installed Desktop power actions in a private BOOT-STORAGE overlay.

Run from the repository root. Uses the networkless archived launch profiles
and existing guest workflows. On refusal leave the guest available for inspection.
"""
import argparse
import fcntl
import json
import os
import re
import shlex
import subprocess
import sys
import time
from pathlib import Path

LAB = Path("docs/architecture/boot-storage-01-evidence")
sys.path[:0] = [str(Path("tools").resolve()), str(LAB.resolve())]
from extended import STAGES
from workloads import readback, endurance, execute
from test_run_dialog import Guest
from test_service_manager_03a_desktop import close, capture_until
from test_storage_dma_01a import command, login, wait, write_json


def show(g, machine, name, title):
    # Display may abbreviate a multiword title. Bind the visibility signal
    # to the client PID from this launch, even if the server logged it first.
    mark = len(g.log())
    g.key("meta_l-r")
    wait(g, machine, "Run phase=window_visible_on_screen", mark)
    command(g, name)
    pid = int(wait(g, machine, rf"{re.escape(title)} phase=window_registered[^\n]*pid=(\d+)\b", mark)[1])
    wait(g, machine, rf"phase=window_visible_on_screen[^\n]*pid={pid}\b", mark)
    return pid


def desktop(g, machine, offset):
    login(g, machine, console=False)
    for marker in (r"\[DISPLAY\] \[SESSION\] activated", "Vortex Shell phase=window_visible_on_screen",
                   "Vortex Shell phase=on_ready_done"):
        g.wait(marker, offset)


def run(args, folder):
    folder.mkdir()
    g = Guest(args.dev)
    lock = (args.dev / "running.lock").open("a")
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    if g.serial.exists():
        g.serial.rename(folder / "previous")
    warm = args.action == "restart"
    profile = "warm-launch" if warm else "long-launch" if args.action == "endurance" else "launch"
    argv = shlex.split((LAB / profile).read_text())
    if args.action in ("media", "endurance"):
        aux = args.dev.parent / "media/fat.raw"
        assert aux.is_file() and aux.resolve() == aux and aux.stat().st_nlink == 1
        argv += ["-drive", "file=../media/fat.raw,if=none,id=audio,format=raw,cache=directsync",
                 "-device", "virtio-blk-pci,drive=audio,disable-modern=on",
                 "-audiodev", "none,id=snd0", "-device", "intel-hda",
                 "-device", "hda-micro,audiodev=snd0"]
    assert argv[:4] == ["flock", "-n", "running.lock", "qemu-system-x86_64"]
    assert argv[argv.index("-uuid")+1] == args.uuid and argv[argv.index("-nic")+1] == "none"
    with (folder / "qemu.log").open("xb") as out:
        machine = subprocess.Popen(argv[3:], cwd=args.dev, stdout=out, stderr=out,
                                   pass_fds=(lock.fileno(),))
    offset = 0
    try:
        for i in range(args.count + 1 if warm else 1):
            g.wait(re.escape(STAGES["session"]), offset, 120)
            log = g.log()[offset:]
            assert all(marker in log for k, marker in STAGES.items() if k != "failed")
            assert STAGES["failed"] not in log and "first OPEN expired" not in log
            assert log.index(STAGES["fixture"]) < log.index(STAGES["scheduler"])
            assert "root stat reply validated=true errno=0" in log
            assert f"media=0 installation={args.installation}" in log
            version = json.loads(subprocess.check_output(["./tools/vm/dev.sh", "version"]))
            write_json(folder / f"version-{i}.json", version)
            assert version["generation"] == args.generation
            assert version["expected"] == version["installed"] == version["running"]
            assert not version["running"]["dirty"]
            write_json(folder / f"blocks-{i}.json", g.qmp("query-block"))
            if not i or not warm:
                login(g, machine)
                g.wait("shell cap lookup succeeded", offset)
                if args.action == "endurance":
                    endurance(g, folder)
                else:
                    readback(g)
                if args.action in ("media", "endurance"):
                    execute(g, "storagectl mount 6 /mnt/fat")
                if args.action in ("save", "reopen"):
                    execute(g, "storagectl mount 4 /mnt/minix-test")
                    if args.action == "save":
                        execute(g, "cp /mnt/minix-test/keep.txt /mnt/minix-test/proof")
                    assert "Sunlight MINIX 02" in execute(g, "cat /mnt/minix-test/proof")
                if args.action == "tty":
                    mark = len(g.log())
                    command(g, "shutdown")
                    assert machine.wait(timeout=45) == 0
                    tail = g.log()[mark:]
                    for marker in ("guest_requested", "guest_received", "pre-S5 descriptions=0 refs=0",
                                   "settlement confirmed before ACPI S5", "[ACPI] Writing S5"):
                        assert marker in tail
                    (folder / "pass").touch()
                    return
                offset = len(g.log())
                command(g, "exit")
                time.sleep(.5)  # Existing TTY input pacing across logout.
            desktop(g, machine, offset)
            action = "button" if warm and i == args.count else args.action
            if action in ("terminal", "restart", "protect"):
                show(g, machine, "terminal", "Sunlight Terminal")
                g.wait(r"\[PTY-SHELL\] welcome\+prompt written to PTY master_out", offset)
                if action in ("terminal", "protect"):
                    mark = len(g.log())
                    g.key("ctrl-t")
                    g.wait(r"\[PTY-SHELL\] welcome\+prompt written to PTY master_out", mark)
                if action == "protect":
                    mark = len(g.log())
                    command(g, "shutdown")
                    g.wait("application_drain_timed_out", mark, 20)
                    assert "session_logout_requested" not in g.log()[mark:]
                    capture_until(g, "protected-terminal", ["End all sessions"])
                    g.key("n")
                    g.key("ctrl-t")
                    g.wait(r"\[PTY-SHELL\] welcome\+prompt written to PTY master_out", mark)
                    action = "terminal"
            elif action == "clients":
                for name, title in [("control-panel", "Sunlight System Settings"),
                                    ("rappid-rabbit", "Rappid Rabbit"),
                                    ("/bin/wiseowl", "Wise Owl"),
                                    ("sunlight-scene", "Sunlight Scene")]:
                    close(g, machine, show(g, machine, name, title))
            elif action in ("media", "endurance"):
                if action == "endurance":
                    close(g, machine, show(g, machine, "sunlight-files", "Sunlight Files"))
                    pid = show(g, machine, "terminal", "Sunlight Terminal")
                    prompt = r"\[PTY-SHELL\] welcome\+prompt written to PTY master_out"
                    g.wait(prompt, offset)
                    mark = len(g.log())
                    g.key("ctrl-t")
                    g.wait(prompt, mark)
                    g.key("alt-f4")
                    capture_until(g, "terminal-confirm", ["End all sessions"])
                    g.key("y")
                    g.wait(rf"process_reaped pid={pid}\b", mark)
                mark = len(g.log())
                show(g, machine, "/bin/melody-mina /mnt/fat/sample.wav",
                     "Melody Mina")
                g.wait(r"\[AUDIOD\] dma-progress frames=[1-9]", mark)
            elif action == "loaded":
                show(g, machine, "sunlight-files", "Sunlight Files")
                show(g, machine, "sunlight-calendar", "Sunlight Calendar")
            elif action in ("save", "reopen"):
                mark = len(g.log())
                show(g, machine, "/bin/sunlight-edit /mnt/minix-test/proof", "Sunlight Edit")
                g.wait("Sunlight Edit phase=on_ready_done", mark)
                capture_until(g, "document", ["MINIX"])
                if action == "save":
                    g.key("ctrl-s")
                    capture_until(g, "document-saved", ["Saved"])
            elif action == "editor":
                pid = show(g, machine, "sunlight-edit", "Sunlight Edit")
                g.key("a")
                capture_until(g, "editor-dirty", ["Modified"])
                mark = len(g.log())
                g.qmp("system_powerdown")
                g.wait("application_drain_timed_out", mark, 20)
                assert "session_logout_requested" not in g.log()[mark:]
                capture_until(g, "editor-refused", ["Save changes before closing"])
                g.key("esc")
                capture_until(g, "editor-resumed", ["Modified", "Untitled"])
                g.key("alt-f4")
                capture_until(g, "editor-confirm", ["Save changes before closing"])
                g.key("right")  # Explicitly discard only this disposable scratch tab.
                g.key("ret")
                g.wait(rf"process_reaped pid={pid}\b", mark)
            elif action == "exit":
                close(g, machine, show(g, machine, "sunlight-files", "Sunlight Files"))
            elif action == "menu":
                g.click(30, 770, (1280, 800))
                g.click(688, 698, (1280, 800))
            offset = len(g.log())

            def stamp():
                (folder / f"request-{i}").write_text(str(time.monotonic_ns()))

            if action in ("terminal", "restart"):
                command(g, "reboot" if warm else "shutdown", before_enter=stamp)
                g.wait("guest_requested", offset, 15)
                g.wait("application_close", offset, 10)
                # Only acknowledge the positive confirmation on these disposable PTYs.
                capture_until(g, "terminal-confirm", ["End all sessions"])
                g.key("y")
            elif action == "menu":
                stamp()
                g.click(688, 698, (1280, 800))
                g.wait("start menu: shutdown requested", offset, 15)
            else:
                stamp()
                g.qmp("system_powerdown")
            if action == "restart":
                g.wait("Attempting system reboot", offset, 30)
            else:
                assert machine.wait(timeout=45) == 0
                (folder / "exit_ns").write_text(str(time.monotonic_ns()))
            tail = g.log()[offset:]
            boundary = "pre-reset" if action == "restart" else "pre-S5"
            for marker in ("applications_settled", "session_settled", "service settlement complete",
                           f"{boundary} descriptions=0 refs=0", f"{boundary} parent=3 status=Vacant",
                           "pending_blocks=0 transport_pending=false mapping_users=Some(0) "
                           "flush_pending=false retained_data=0 unresolved=false",
                           "settlement confirmed before", "Attempting system reboot" if action == "restart"
                           else "[ACPI] Writing S5"):
                assert marker in tail, marker
            assert "application_drain_refused" not in tail and "application_drain_timed_out" not in tail
            print(folder, i, action, flush=True)
        (folder / "pass").touch()
    except Exception:
        if machine.poll() is None:
            (folder / "inspect").touch()
            print("Inspection required", folder, flush=True)
            machine.wait()  # Keep the guest alive for orderly operator recovery.
        raise
    finally:
        if g.serial.exists():
            (folder / "serial").write_bytes(g.serial.read_bytes())
        lock.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("generation", type=int)
    parser.add_argument("action", choices=["button", "loaded", "exit", "menu", "terminal",
                                           "restart", "endurance", "editor", "media", "clients", "save", "reopen", "tty", "protect"])
    parser.add_argument("count", type=int)
    args = parser.parse_args()
    if not __debug__ or args.count < 1:
        parser.error("requires enabled assertions and at least one cycle")
    args.dev = Path(os.environ["SUNLIGHT_VM_DIR"]).resolve() / "dev"
    args.installation = os.environ["SUNLIGHT_MINIX_INSTALLATION"]
    assert args.dev.parent.name.startswith(".vfs-lifecycle-01.bootstorage.")
    config = json.loads((args.dev / "vm.json").read_text())
    args.uuid = config["uuid"]
    installed = json.loads((args.dev / "installation.json").read_text())
    assert installed["installation_uuid"] == args.installation and installed["generation"] == args.generation
    assert config["network"] == "none"
    for disk in ("disk.qcow2", "../media/guard.raw", "../media/test.raw"):
        path = args.dev / disk
        assert path.is_file() and not path.is_symlink()
        assert path.resolve().is_relative_to(args.dev.parent) and path.stat().st_nlink == 1
    args.output.mkdir()
    for n in range(1, 2 if args.action == "restart" else args.count + 1):
        run(args, args.output / str(n))
