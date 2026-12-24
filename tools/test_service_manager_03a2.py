"""Exercise two shells on one development worker alongside graphical Terminal."""
import argparse
import os
from pathlib import Path
import re
import signal

import pexpect

from test_service_manager_03a import pilot
from test_service_manager_03a_desktop import capture_until, close, show
from test_service_manager_03a_regression import ssh
from test_storage_dma_01a import boot_ready, command, image_digest, login, wait, write_json


def desktop(guest, machine, connect, prompt, result):
    boot_ready(guest, machine, result["cpus"])
    login(guest, machine, console=False)
    terminal = show(guest, machine, "terminal", "Sunlight Terminal")
    wait(guest, machine, r"\[PTY-SLOT\] .*uid=0 .*fg=[1-9]")
    baseline = guest.log().split("[PTY-INV]")[-1]
    local_slots = re.findall(rf"PTY-SLOT\] id=(\d+) gen=(\d+) uid=0 creator={terminal}:", baseline)
    assert local_slots and f"used={len(local_slots)} " in baseline
    result["terminal_baseline"] = local_slots
    auth = r'Authenticated to .* using "publickey"'

    def settled(mark):
        wait(guest, machine, r"free=127 listen=1 established=0 closing=0 other=0 queued=0", mark, timeout=15)

    def remote(client, marker):
        client.sendline("echo " + marker)
        client.expect(rf"\x07{marker}\r*\n")
        prompt(client)

    def local(arguments, tag, patterns):
        mark = len(guest.log())
        command(guest, "sunlightctl " + arguments)
        completed = wait(guest, machine, r"process_mark_finished pid=(\d+) name='sunlightctl' reason=exit code=0", mark)
        wait(guest, machine, rf"process_reaped pid={completed[1]} name='sunlightctl'", mark)
        capture_until(guest, tag, patterns)

    for index in range(2):
        mark = len(guest.log())
        with connect() as client:
            client.expect(auth)
            prompt(client)
            pid = wait(guest, machine, r"launched pid=(\d+) generation=\d+ uid=1000 gid=1000", mark)[1]
            slot = wait(guest, machine, rf"PTY-SLOT\] id=(\d+) gen=(\d+) uid=1000 .*master=(\d+:\d+) fg={pid} ", mark)
            result.setdefault("shells", []).append([pid, *slot.groups()])
            remote(client, "sm032-live")
            if index == 0:
                concurrent = len(guest.log())
                with connect() as second:
                    second.expect(auth)
                    prompt(second)
                    other = wait(guest, machine, r"launched pid=(\d+) generation=\d+ uid=1000 gid=1000", concurrent)[1]
                    other_slot = wait(guest, machine, rf"PTY-SLOT\] id=(\d+) gen=(\d+) uid=1000 .*master={slot[3]} fg={other} ", concurrent)
                    assert other != pid and other_slot[1] != slot[1]
                    result["concurrent_shell"] = [other, *other_slot.groups()]
                    remote(second, "sm032-second")
                    remote(client, "sm032-first")
                    second.sendline("exit")
                    second.expect(pexpect.EOF)
                wait(guest, machine, rf"retired pid={other} status=0 sessions=1", concurrent)
                remote(client, "sm032-survivor")
                local("status timezone_service", "local", (r"generation\W+\d+", r"state\W+ready"))
                if result.get("automatic_recovery"):
                    from test_service_manager_03b import measurements
                    client.sendline("sunlightctl status timezone_service")
                    client.expect(r"Restart policy: on-failure \(supervised\)")
                    client.expect(r"Restart budget: 5/5")
                    prompt(client)
                    offset = len(guest.log())
                    command(guest, "/mnt/SM03B.ELF 5")
                    wait(guest, machine, r"\[SM03B\] scheduled", offset)
                    remote(client, "sm03b-during")
                    outcome = wait(guest, machine, r"SM03B (?:PASS|FAIL).*", offset)
                    assert outcome[0].startswith("SM03B PASS"), outcome[0]
                    result["timezone_samples"], result["timing_ms"] = measurements(guest.log()[offset:])
                    assert len(result["timezone_samples"]) == 5
                    remote(client, "sm03b-after")
                    local("status timezone_service", "local-recovery", (r"generation\W+\d+", r"state\W+ready"))
                elif result["pilot"]:
                    result["timezone"] = pilot(guest, machine, 50)
                    remote(client, "sm032-after")
            mark = len(guest.log())
            if index:
                client.kill(signal.SIGKILL)
            else:
                client.sendline("exit")
            client.expect(pexpect.EOF)
            client.close()
            assert client.signalstatus == 9 if index else client.exitstatus == 0
        wait(guest, machine, rf"retired pid={pid} status=\d+ sessions=0", mark)
        wait(guest, machine, rf"process_reaped pid={pid} name='sshl'", mark)
        wait(guest, machine, rf"used={len(local_slots)} free={16-len(local_slots)} pending=0 closing=0", mark)
        current = guest.log().split("[PTY-INV]")[-1]
        assert re.findall(rf"PTY-SLOT\] id=(\d+) gen=(\d+) uid=0 creator={terminal}:", current) == local_slots
        settled(mark)
    first, second = result["shells"]
    assert first[1] == second[1] and int(first[2]) < int(second[2])
    local("dependencies timezone_service", "survivor", (r"none declared",))
    mark = len(guest.log())
    close(guest, machine, terminal)
    wait(guest, machine, r"used=0 free=16 pending=0 closing=0", mark)
    result["terminal"] = terminal


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("row")
    parser.add_argument("--probe", type=Path)
    parser.add_argument("--automatic-recovery", action="store_true")
    args = parser.parse_args()
    if args.automatic_recovery and not args.probe:
        parser.error("--automatic-recovery requires --probe")
    accel, cpus, memory = args.row.split("-")
    os.umask(0o077)
    folder = args.output.resolve()
    folder.mkdir()
    result = dict(status="FAIL", cpus=int(cpus), memory=int(memory), accelerator=accel,
                  iso_sha256=image_digest(args.iso), pilot=bool(args.probe),
                  automatic_recovery=args.automatic_recovery)
    try:
        ssh(args.iso.resolve(), folder, result, probe=args.probe, cpus=int(cpus),
            memory=int(memory), accel=accel, exercise=desktop,
            probe_name="SM03B.ELF" if args.automatic_recovery else "SM03A.ELF")
        result["status"] = "PASS"
    finally:
        write_json(folder / "result.json", result)
