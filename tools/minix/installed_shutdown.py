"""Exercise installed Desktop power actions in a private BOOT-STORAGE overlay.

Run from the repository root. Uses the networkless archived launch profiles
and existing guest workflows. On refusal leave the guest available for inspection.
"""
import argparse
import fcntl
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import time

LAB = Path("docs/architecture/boot-storage-01-evidence")
sys.path[:0] = [str(Path("tools").resolve()), str(LAB.resolve())]
from extended import STAGES
from workloads import readback, endurance
from test_run_dialog import Guest
from test_service_manager_03a_desktop import show, close, capture_until
from test_storage_dma_01a import command, login, write_json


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
    argv = shlex.split((LAB / ("warm-launch" if warm else "launch")).read_text())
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
                offset = len(g.log())
                command(g, "exit")
                time.sleep(.5)  # Existing TTY input pacing across logout.
            desktop(g, machine, offset)
            action = "button" if warm and i == args.count else args.action
            if action in ("terminal", "restart"):
                pid = show(g, machine, "terminal", "Sunlight Terminal")
                g.wait(rf"\[PTY-SLOT\].*creator={pid}:", offset)
                if action == "terminal":
                    mark = len(g.log())
                    g.key("ctrl-t")
                    g.wait(rf"\[PTY-SLOT\].*creator={pid}:", mark)
            elif action in ("loaded", "endurance"):
                show(g, machine, "sunlight-files", "Sunlight Files")
                show(g, machine, "sunlight-calendar", "Sunlight Calendar")
            elif action == "editor":
                pid = show(g, machine, "sunlight-edit", "Sunlight Edit")
                g.type("sample")
                mark = len(g.log())
                g.qmp("system_powerdown")
                g.wait("application_drain_timed_out", mark, 20)
                assert "session_logout_requested" not in g.log()[mark:]
                capture_until(g, "editor-refused", ["Save changes before closing"])
                g.key("esc")
                capture_until(g, "editor-resumed", ["sample"])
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
    finally:
        if g.serial.exists():
            (folder / "serial").write_bytes(g.serial.read_bytes())
        lock.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("generation", type=int)
    parser.add_argument("action", choices=["button", "loaded", "exit", "menu", "terminal",
                                           "restart", "endurance", "editor"])
    parser.add_argument("count", type=int)
    args = parser.parse_args()
    args.dev = Path(os.environ["SUNLIGHT_VM_DIR"]).resolve() / "dev"
    args.installation = os.environ["SUNLIGHT_MINIX_INSTALLATION"]
    assert args.dev.parent.name.startswith(".vfs-lifecycle-01.bootstorage.")
    config = json.loads((args.dev / "vm.json").read_text())
    args.uuid = config["uuid"]
    installed = json.loads((args.dev / "installation.json").read_text())
    assert installed["installation_uuid"] == args.installation and installed["generation"] == args.generation
    assert config["network"] == "none" and not (args.dev / "disk.qcow2").is_symlink()
    args.output.mkdir()
    for n in range(1, 2 if args.action == "restart" else args.count + 1):
        run(args, args.output / str(n))
