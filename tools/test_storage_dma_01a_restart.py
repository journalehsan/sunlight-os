#!/usr/bin/env python3
"""Verify one explicit restart of a non-storage-owning native service."""

import argparse
from pathlib import Path
import re

from test_storage_dma_01a import boot_ready, command, image_digest, launch, login
from test_storage_dma_01a import prepare_image, shutdown, wait, write_json


def run(iso, root):
    root.mkdir()
    state, aux = root / "state.raw", root / "aux.raw"
    prepare_image(state, "SUNSTATE")
    prepare_image(aux, "SUNAUX")
    result = {"status": "FAIL", "iso_sha256": image_digest(iso)}
    with (root / "device.trace").open("wb") as trace:
        guest, machine = launch(root, iso, None, state, aux, 1, 512, "kvm", trace)
        with machine:
            try:
                boot_ready(guest, machine, 1)
                login(guest, machine)
                spawned = r"\[SUNLIGHTD\] spawned timezone_service pid=(\d+)"
                old_pid = int(re.search(spawned, guest.log())[1])
                offset = len(guest.log())
                command(guest, "sunlightctl restart timezone_service")
                new_pid = int(wait(guest, machine, spawned, offset)[1])
                log = guest.log()[offset:]
                assert new_pid != old_pid
                assert log.index(f"process_reaped pid={old_pid} name='timezone_service'") < log.index(
                    f"[SUNLIGHTD] spawned timezone_service pid={new_pid}")
                result.update(old_pid=old_pid, new_pid=new_pid)
                reply = wait(guest, machine, r"Restarted timezone_service\.service \(pid=(\d+)\)", offset)
                result["reply_pid"] = int(reply[1])
                wait(guest, machine, r"\[TZ\] Registered as 'tz'", offset)
                command(guest, "date")
                result["functional_reply"] = wait(
                    guest, machine, r"\[TTY\]  cmd: date -> [^\n]+", offset)[0]
                result["shutdown"] = shutdown(guest, machine, True, 2)
                assert result["reply_pid"] == new_pid, result["reply_pid"]
                result["status"] = "PASS"
            except Exception as error:
                result["failure"] = str(error)
                raise
            finally:
                if machine.poll() is None:
                    machine.terminate()
                write_json(root / "result.json", result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    run(args.iso.resolve(), args.work)
