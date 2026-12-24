#!/usr/bin/env python3
"""Run a matched shutdown case on a fresh, disposable guest."""

import argparse
from contextlib import ExitStack
import os
from pathlib import Path
import re
import subprocess
import time

from storage_dma_01a_census import Census
from test_service_manager_03a_desktop import close, show
from test_service_manager_03a_regression import ssh
from test_service_manager_03b_1_desktop import authorized_session
from test_storage_dma_01a import (boot_ready, closed_media, command, image_digest, launch, login,
                                 shutdown, verify_shutdown, wait, write_json)
from test_storage_dma_01a_wiseowl import open_console
from test_uac_gui import disposable_disk


def observe_audio(guest, machine, census, result, launch_audio, first_audio_mark):
    options = result["options"]
    pid = result["pids"]["audio"]
    samples = result["audio_samples"] = {}
    def sample(stage):
        samples[stage] = census.sample(tasks=True, telemetry=True, resources=True, audio_memory=True)

    def action(chord, command_number, state):
        mark = len(guest.log())
        guest.key(chord)
        event = wait(guest, machine, rf"\[MEDIA\]\[action\] command={command_number} state={state}[^\n]*", mark)
        result.setdefault("audio_actions", []).append(event[0])

    sample("start")
    time.sleep(2)
    sample("steady")
    if options["audio_controls"]:
        action("spc", 3, "Paused")
        sample("paused")
        time.sleep(3)
        action("spc", 2, "Playing")
        mark = len(guest.log())
        wait(guest, machine, r"\[MEDIA\]\[playback\].*consumed_frames=[1-9]", mark)
    close(guest, machine, pid)
    sample("closed")
    assert str(pid) not in samples["closed"]["tasks"] and pid not in samples["closed"]["tasks"]
    assert samples["closed"]["resources"]["service_description_refs"] == result["settled_desktop"]["resources"]["service_description_refs"]
    result["audio_progress"] = re.findall(r"\[MEDIA\]\[(?:playback|flush)\][^\n]*", guest.log()[first_audio_mark:])
    del result["pids"]["audio"]
    if options["audio_controls"]:
        time.sleep(10)
        audio_mark, result["pids"]["audio"] = launch_audio()
        assert result["pids"]["audio"] != pid
        action("spc", 3, "Paused")
        return audio_mark
    return first_audio_mark


def exercise(guest, machine, connect, prompt, result):
    options = result["options"]
    case = options["case"]
    audio = case in "FHIJ"
    boot_ready(guest, machine, options["cpus"], autostart=False)
    if case != "A":
        login(guest, machine, console=False)
    result["identity"] = re.search(r"identity status Ready fingerprint=(\S+)", guest.log())[1]
    if options["source"] == "disk":
        wait(guest, machine, r"\[BOOT-SOURCE\] media=0 installation=")
    census = Census(guest, Path(options["symbols"]), Path(options["layout"])) if options["symbols"] else None
    if census:
        result["settled_desktop"] = census.sample(tasks=True, resources=True,
                                                  telemetry=options["audio_observe"],
                                                  audio_memory=options["audio_observe"])
    pids = result["pids"] = {}
    with ExitStack() as stack:
        if case in "GHI":
            pids["files"] = show(guest, machine, "sunlight-files", "Sunlight Files")
        if case in "GH":
            pids["calendar"] = show(guest, machine, "sunlight-calendar", "Sunlight Calendar")
        if case in "EH":
            pids["owl"] = open_console(guest, machine)
        if case in "CHJ" or options["request"] == "guest" or options["recovery"] or options["persistence_probe"] or options["pending"]:
            pids["terminal"] = show(guest, machine, "terminal", "Sunlight Terminal")
            wait(guest, machine, rf"\[PTY-SLOT\].*creator={pids['terminal']}:")
        if case in "DHJ":
            mark = len(guest.log())
            client = stack.enter_context(authorized_session(connect, prompt, result))
            pids["ssh"] = int(wait(guest, machine, r"\[SSH2D\] launched pid=(\d+).*uid=1000", mark)[1])
            client.sendline("echo shutdown01ssh")
            client.expect(r"\x07shutdown01ssh\r*\n")
            prompt(client)
        if options["persistence_probe"]:
            mark = len(guest.log())
            command(guest, "/mnt/DMA01A.ELF w 2")
            wait(guest, machine, "DMA01A all clients hold persistent descriptions", mark)
            pids["persistence_terminal"] = show(guest, machine, "terminal", "Sunlight Terminal")
            wait(guest, machine, rf"\[PTY-SLOT\].*creator={pids['persistence_terminal']}:")
            command(guest, "touch /tmp/dmahostgo")
            wait(guest, machine, "DMA01A WRITE PASS", mark)
        recovery_mark = None
        if options["recovery"]:
            recovery_mark = len(guest.log())
            command(guest, "/mnt/SM03B.ELF d")
            if audio:
                offset = recovery_mark
                for _ in range(4):
                    event = wait(guest, machine, r"\[SM03B1\] trigger \d+ \d+ \d+",
                                 offset, timeout=25)
                    offset += event.end()
        if audio:
            def launch_audio():
                mark = len(guest.log())
                pid = show(guest, machine, f"/bin/melody-mina /mnt/{options['audio_name']}", "Melody Mina")
                wait(guest, machine, r"\[AUDIOD\] dma-progress frames=[1-9]", mark)
                return mark, pid
            audio_mark, pids["audio"] = launch_audio()
            if options["eof"]:
                wait(guest, machine, r"\[MEDIA\]\[eof\]", audio_mark, timeout=120)
            if options["audio_observe"]:
                audio_mark = observe_audio(guest, machine, census, result, launch_audio, audio_mark)
        if options["request"] == "guest" and audio:
            guest.key("alt-tab")
        if recovery_mark is not None:
            log_match = wait(guest, machine, r"SM03B PASS", recovery_mark, timeout=120)
            result["recovery_triggers"] = len(re.findall(
                r"\[SM03B1\] trigger ", guest.log()[recovery_mark:recovery_mark + log_match.end()]))
            assert result["recovery_triggers"] == 5
        if census:
            result["active_workload"] = census.sample(tasks=True, resources=True)
        if options["pending"]:
            mark = len(guest.log())
            command(guest, "/mnt/SM03B.ELF h")
            event = wait(guest, machine, r"SM03B power pending[^\n]*", mark)
            result["pending_backoff_marker"] = event[0]
        if case in "DHJ":
            client.sendline("echo shutdown01live")
            client.expect(r"\x07shutdown01live\r*\n")
            prompt(client)
            result["ssh_live_at_request"] = True
        offset = len(guest.log())
        result["shutdown_serial_offset"] = offset
        started = time.monotonic_ns()
        if options["request"] == "guest":
            command(guest, "shutdown", before_enter=lambda: result.update(
                host_request_ns=time.monotonic_ns()))
        else:
            result["host_request_ns"] = started
            guest.qmp("system_powerdown")
            result["host_qmp_reply_ns"] = time.monotonic_ns()
        try:
            result["shutdown"] = verify_shutdown(guest, machine, offset, 2)
        except subprocess.TimeoutExpired:
            result["qemu_alive_at_timeout"] = machine.poll() is None
            try:
                result["qmp_at_timeout"] = guest.qmp("query-status")
            except (OSError, RuntimeError) as error:
                result["observation_error"] = repr(error)
            raise
        finally:
            result["shutdown_tail"] = guest.log()[offset:].splitlines()
            timestamps = result["guest_shutdown_ms"] = {}
            for key, value in re.findall(r"\[SHUTDOWN\] (\w+) at_ms=(\d+)",
                                         "\n".join(result["shutdown_tail"])):
                timestamps.setdefault(key, int(value))
        result["host_qemu_exit_observed_ns"] = time.monotonic_ns()
        if options["pending"]:
            assert "[SM03B] shutdown admission closed" in guest.log()[offset:]
            assert "[SM03B] launch at=" not in guest.log()[mark + event.end():]
        if audio:
            before_request = guest.log()[audio_mark:offset]
            result["audio_eof_at_request"] = "[MEDIA][eof]" in before_request
        if options["require_drain"]:
            shutdown_log = "\n".join(result["shutdown_tail"])
            ts = result["guest_shutdown_ms"]
            if case != "A":
                assert ts["application_close"] <= ts["applications_settled"] <= ts["session_settled"]
            assert ts["kernel_entry"] <= ts["storage_dispatch"] <= ts["storage_reply"] <= ts["acpi_s5"]
            for name, pid in pids.items():
                if name != "ssh":
                    assert re.search(rf"process_reaped pid={pid}\b", shutdown_log), (name, pid)
            if audio and not options["eof"] and not options["audio_observe"]:
                assert not result["audio_eof_at_request"]


def reopen(options, work, disk, result):
    state, aux = work / "state.raw", work / "aux.raw"
    settled = result["closed_media"] = closed_media(state, work, 2)
    folder = work / "reopen"
    folder.mkdir()
    with (folder / "device.trace").open("wb") as trace:
        guest, machine = launch(folder, options.iso.resolve(), disk, state, aux, options.cpus,
                                options.memory, options.accel, trace)
        try:
            boot_ready(guest, machine, options.cpus, autostart=False)
            login(guest, machine)
            identity = re.search(r"identity status Ready fingerprint=(\S+)", guest.log())[1]
            assert identity == result["identity"]
            mark = len(guest.log())
            command(guest, "/mnt/DMA01A.ELF v 2")
            wait(guest, machine, "DMA01A REOPEN PASS", mark)
            lines = shutdown(guest, machine, True, 2)
        finally:
            if machine.poll() is None:
                machine.terminate()
            machine.wait(timeout=5)
    readback = closed_media(state, folder, 2)
    assert readback["kv_sha256"] == settled["kv_sha256"]
    assert all(readback["identity_sha256"][name] == settled["identity_sha256"][name]
               for name in ("root", "head", "lineage"))
    result["cold_reopen"] = {"identity": identity, "closed_media": readback, "shutdown": lines}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--probe", required=True, type=Path)
    parser.add_argument("--audio-asset", required=True, type=Path)
    parser.add_argument("--audio-name", choices=("SAMPLE.WAV", "SAMPLE.MP3", "SAMPLE.OGG"), default="SAMPLE.WAV")
    parser.add_argument("--audio-observe", action="store_true")
    parser.add_argument("--audio-controls", action="store_true")
    parser.add_argument("--audio-capture", action="store_true")
    parser.add_argument("--case", choices="ABCDEFGHIJ", required=True,
                        help="I: Files and audio; J: Terminal, SSH and audio")
    parser.add_argument("--accel", choices=("kvm", "tcg"), default="kvm")
    parser.add_argument("--cpus", type=int, choices=(1, 4), default=4)
    parser.add_argument("--memory", type=int, choices=(512, 768, 1024, 2048), default=2048)
    parser.add_argument("--request", choices=("host", "guest"), default="host")
    parser.add_argument("--recovery", action="store_true")
    parser.add_argument("--pending", action="store_true")
    parser.add_argument("--eof", action="store_true")
    parser.add_argument("--source", choices=("live", "disk"), default="live")
    parser.add_argument("--persistence-probe", type=Path)
    parser.add_argument("--symbols", type=Path)
    parser.add_argument("--layout", type=Path)
    parser.add_argument("--require-drain", action="store_true")
    options = parser.parse_args()
    if bool(options.symbols) != bool(options.layout):
        parser.error("census requires both --symbols and --layout")
    if options.audio_controls and not options.audio_observe:
        parser.error("audio controls require --audio-observe")
    if options.audio_observe and (not options.symbols or options.case != "F" or options.eof):
        parser.error("audio observation uses the audio-only case and matching census symbols/layout")
    if options.pending and (options.case != "C" or options.recovery or options.persistence_probe):
        parser.error("pending backoff uses the independent Terminal case")
    if options.case == "A" and (options.recovery or options.request == "guest" or options.persistence_probe):
        parser.error("case A is a login-screen control")
    work = options.work.resolve()
    os.umask(0o077)
    work.mkdir(parents=True)
    result = {
        "status": "PARTIAL",
        "iso_sha256": image_digest(options.iso),
        "options": {key: str(value) if isinstance(value, Path) else value
                    for key, value in vars(options).items()},
    }
    try:
        disk = None
        if options.source == "disk":
            disk, result["installation_id"] = disposable_disk(options.iso.resolve(), work)
        ssh(options.iso.resolve(), work, result, cpus=options.cpus, memory=options.memory,
            accel=options.accel, exercise=exercise, probe=options.probe, probe_name="SM03B.ELF",
            audio_asset=options.audio_asset, audio_name=options.audio_name,
            audio_capture=options.audio_capture, shutdown_guest=False, disk=disk,
            persistence_probe=options.persistence_probe)
        if options.persistence_probe:
            reopen(options, work, disk, result)
        result["status"] = "PASS"
    except Exception as error:
        result["error"] = repr(error)
        raise
    finally:
        write_json(work / "result.json", result)


if __name__ == "__main__":
    main()
