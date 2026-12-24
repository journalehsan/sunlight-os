#!/usr/bin/env python3
"""Run an independent recovery scenario on a disposable release guest."""

import argparse
import math
from pathlib import Path
import re
from statistics import median
import subprocess
import time

from test_service_manager_03a import LifecycleCensus
from test_storage_dma_01a import (
    boot_ready, command, image_digest, launch, login, prepare_image,
    shutdown, verify_shutdown, wait, write_json,
)
from test_uac_gui import disposable_disk


def exercise_desktop(guest, machine, offset, results):
    from test_service_manager_03a_desktop import capture_until, close, show
    from test_storage_dma_01a_wiseowl import close_console, open_console, rendered_reply

    def click(x, y, text_cursor=False):
        for attempt in range(4):
            try:
                guest.click(x, y, (1280, 800))
                return
            except RuntimeError as error:
                if text_cursor and str(error) == "The native pointer sprite was not found":
                    for button in (1, 0):
                        guest.qmp("human-monitor-command", **{"command-line": f"mouse_button {button}"})
                        time.sleep(0.18)
                    return
                if attempt == 3 or not str(error).startswith("Pointer did not reach"):
                    raise

    terminal = show(guest, machine, "terminal", "Sunlight Terminal")
    command(guest, "audioctl status")
    before = capture_until(guest, "audio-before", (r"frames\D+\d+",))
    command(guest, "audioctl preview notification")
    command(guest, "audioctl status")
    try:
        after = capture_until(guest, "audio-after", (r"frames\W+[1-9]\d*",))
        results["audio_frames"] = int(re.findall(r"frames\W+([1-9]\d*)", after, re.I)[-1])
    except AssertionError as error:
        after = str(error)
    results["audio_before_ocr"], results["audio_after_ocr"] = before, after
    owl = open_console(guest, machine)
    click(190, 72)
    command(guest, "/mnt/SM03B.ELF d")
    wait(guest, machine, r"\[SM03B\] scheduled", offset)
    click(1040, 125)
    click(1020, 750, text_cursor=True)
    assert "SM03B PASS" not in guest.log()[offset:]
    results["wiseowl"] = rendered_reply(guest, 1, "hello turn apple",
                                        r"hello[,.]? wise owl local conversation")
    results["wiseowl_closed"] = close_console(guest, machine, owl)
    files = show(guest, machine, "sunlight-files", "Sunlight Files")
    capture_until(guest, "sunlight-files", (r"downloads", r"/root"))
    results["sunlight-files"] = {"pid": files, "probe_active": "SM03B PASS" not in guest.log()[offset:]}
    wait(guest, machine, r"SM03B PASS\b", offset)
    click(1035, 162)
    close(guest, machine, files)
    results["sunlight-files"]["closed"] = True
    close(guest, machine, terminal)
    for app, title, hints in (
        ("sunlight-calendar", "Sunlight Calendar", (r"selected:", r"utc\s*\|\s*en_us")),
        ("sunlight-clock", "Sunlight Clock", (r"\d{4}-\d{2}-\d{2}\s+utc\+00:00",)),
    ):
        pid = show(guest, machine, app, title)
        capture_until(guest, app, hints)
        results[app] = {"pid": pid}
        close(guest, machine, pid)
        results[app]["closed"] = True
    terminal = show(guest, machine, "terminal", "Sunlight Terminal")
    command(guest, "date")
    results["date"] = capture_until(guest, "date-after", (r"\b\d{1,2}:\d{2}:\d{2}\b", r"\b20\d{2}\b"))
    close(guest, machine, terminal)


def measurements(log):
    def indexed(marker):
        return {int(gen): (int(pid), int(ms)) for pid, gen, ms in re.findall(
            rf"{marker} pid=(\d+) generation=(\d+) at=(\d+)", log)}

    reaped, detected = indexed("exact reap"), indexed("detected")
    launched, ready = indexed("launched"), indexed("functional ready")
    launch_attempts = [tuple(map(int, match)) for match in re.findall(r"launch at=(\d+) scheduled=(\d+)", log)]
    scheduling = {int(at): int(now) for at, now in re.findall(r"scheduled at=(\d+) now=(\d+)", log)}
    triggers = {int(gen): int(ms) for _, gen, ms in re.findall(r"SM03B trigger (\d+) (\d+) (\d+)", log)}
    cycles = [tuple(map(int, match)) for match in re.findall(r"SM03B cycle (\d+) (\d+) (\d+)", log)]
    samples = []
    for new_pid, current, first_reply in cycles:
        prior = max(gen for gen in reaped if gen < current)
        old_pid, reap = reaped[prior]
        det_pid, detect = detected[prior]
        launch_pid, launch_time = launched[current]
        ready_pid, ready_time = ready[current]
        start, scheduled = max(item for item in launch_attempts if item[0] <= launch_time)
        trigger = triggers[prior]
        assert old_pid != new_pid and old_pid == det_pid and new_pid == launch_pid == ready_pid
        assert trigger <= reap <= detect <= scheduled <= start <= launch_time <= ready_time <= first_reply
        samples.append({
            "previous_pid": old_pid, "previous_generation": prior,
            "pid": new_pid, "generation": current,
            "trigger_to_detection_ms": detect - trigger,
            "trigger_to_reap_ms": reap - trigger, "reap_to_detection_ms": detect - reap,
            "backoff_ms": start - scheduling[scheduled], "launch_ms": launch_time - start,
            "launch_to_ready_ms": ready_time - launch_time, "recovery_ms": first_reply - trigger,
        })
    summaries = {}
    if samples:
        for key in (name for name in samples[0] if name.endswith("_ms")):
            values = sorted(row[key] for row in samples)
            summaries[key] = {"median": median(values), "p95": values[math.ceil(len(values) * .95) - 1]}
    return samples, summaries


def stage_measurements(log, cycles):
    def rows(label, size):
        pattern = rf"(?m)^\[SM03B1\] {label}" + r" (\d+)" * size + r"\r?$"
        return [tuple(map(int, match)) for match in re.findall(pattern, log)]

    def instances(label, values=1):
        result = {}
        for pid, generation, *timestamps in rows(label, 2 + values):
            assert (pid, generation) not in result, (label, pid, generation)
            result[pid, generation] = timestamps
        return result

    trigger = instances("trigger")
    retire = instances("reap", 4)
    receive = instances("received")
    detect = instances("detected")
    create = instances("created")
    verify = instances("verified")
    client = instances("client")
    executable = rows("executable", 4)
    schedules = rows("schedule", 2)
    attempts = [int(match) for match in re.findall(r"(?m)^\[SM03B1\] attempt (\d+)\r?$", log)]
    clocks = [dict(version=word >> 40, mode=(word >> 32) & 255,
                   resolution_ns=word & 0xFFFFFFFF) for word, _, _ in rows("clock", 3)]
    samples = []
    for cycle in cycles:
        prior = cycle["previous_pid"], cycle["previous_generation"]
        current = cycle["pid"], cycle["generation"]
        failure, = trigger[prior]
        cleanup, settled, reaped, queued = retire[prior]
        received, = receive[prior]
        detected, = detect[prior]
        created, = create[current]
        verified, = verify[current]
        replied, = client[current]
        [(entered, initialized, registered)] = [
            (entered, initialized, registered) for pid, entered, initialized, registered in executable
            if pid == current[0] and created <= entered <= verified
        ]
        [(intentional_ms, scheduled)] = [
            (delay, start) for delay, start in schedules if detected <= start < created
        ]
        [attempt] = [start for start in attempts if scheduled <= start <= created]
        points = (failure, cleanup, settled, reaped, queued, received, detected, scheduled,
                  attempt, created, entered, initialized, registered, verified, replied)
        assert points == tuple(sorted(points)) and replied < (1 << 63), points
        intentional_ns = intentional_ms * 1_000_000
        samples.append(dict(
            previous_pid=prior[0], previous_generation=prior[1], pid=current[0],
            generation=current[1], order="first" if not samples else "subsequent",
            failure_to_cleanup_ns=cleanup - failure, resource_settlement_ns=settled - cleanup,
            authoritative_reaping_ns=reaped - settled, notification_post_ns=queued - reaped,
            notification_delivery_ns=received - queued, failure_detection_ns=detected - failure,
            receipt_verification_ns=detected - received, configured_backoff_ns=intentional_ns,
            elapsed_backoff_ns=attempt - scheduled, backoff_delta_ns=attempt - scheduled - intentional_ns,
            process_creation_ns=created - attempt, dispatch_to_entry_ns=entered - created,
            executable_initialization_ns=initialized - entered, ipc_registration_ns=registered - initialized,
            functional_readiness_ns=verified - registered, client_after_ready_ns=replied - verified,
            actual_processing_ns=(scheduled - failure) + (verified - attempt),
            failure_to_ready_ns=verified - failure, failure_to_client_ns=replied - failure,
        ))
    assert not cycles or clocks, "missing native monotonic clock info"
    return {"clock": clocks, "samples": samples,
            "timing_ns": {order: stage_summary([sample for sample in samples if sample["order"] == order])
                          for order in ("first", "subsequent")}}


def stage_summary(samples):
    if not samples:
        return {}
    result = {}
    for name in samples[0]:
        if name.endswith("_ns"):
            values = sorted(sample[name] for sample in samples)
            result[name] = dict(n=len(values), median=median(values),
                                p95=values[math.ceil(len(values) * .95) - 1], maximum=values[-1])
    return result


def run(args):
    work = args.work.absolute()
    work.mkdir()
    state, aux, ram = (work / name for name in ("state.raw", "aux.raw", "memory"))
    result = {
        "status": "PARTIAL", "scenario": args.scenario, "boot": args.source,
        "accelerator": args.accelerator, "vcpus": args.cpus, "memory_mib": args.memory,
        "iso_sha256": image_digest(args.iso),
    }
    try:
        disk, install = disposable_disk(args.iso, work) if args.source == "disk" else (None, "none")
        prepare_image(state, "SUNSTATE")
        prepare_image(aux, "SUNAUX")
        subprocess.run(["mcopy", "-i", aux, args.probe, "::/SM03B.ELF"], check=True)
        with (work / "qemu.log").open("wb") as trace:
            guest, machine = launch(work, args.iso, disk, state, aux, args.cpus, args.memory,
                                    args.accelerator, trace, fixture_ram=ram if args.symbols else None,
                                    audio=args.desktop, cpu_model=args.cpu_model)
            with machine:
                try:
                    boot_ready(guest, machine, args.cpus, autostart=args.scenario != "g")
                    assert f"[BOOT-SOURCE] media={int(disk is None)} installation={install}" in guest.log()
                    login(guest, machine, console=not args.desktop)
                    if args.symbols:
                        census = LifecycleCensus(guest, args.symbols, args.layout)
                        time.sleep(3)
                        result["idle_start"] = census.snapshot(ram)
                        time.sleep(10)
                        result["idle_end"] = census.snapshot(ram)
                    if args.scenario == "control":
                        offset = len(guest.log())
                        command(guest, "/mnt/SM03B.ELF o")
                        marker = wait(guest, machine, r"SM03B (?:PASS|FAIL).*", offset)
                        assert marker[0].startswith("SM03B PASS"), marker[0]
                        result["shutdown"] = shutdown(guest, machine, True, 2)
                        assert "[SM03B]" not in guest.log()
                        result["samples"] = []
                        result["status"] = "PASS"
                        return
                    offset = len(guest.log())
                    if args.desktop:
                        result["desktop"] = {}
                        exercise_desktop(guest, machine, offset, result["desktop"])
                    else:
                        command(guest, f"/mnt/SM03B.ELF {args.scenario}")
                    if args.scenario in ("p", "h"):
                        marker = wait(guest, machine, r"SM03B (?:power pending|FAIL).*", offset)
                        assert "power pending" in marker[0], marker[0]
                        if args.scenario == "h":
                            guest.qmp("system_powerdown")
                        result["shutdown"] = verify_shutdown(guest, machine, offset, 2)
                        since_power = guest.log()[offset + marker.end():]
                        assert "[SM03B] launch at=" not in since_power, since_power
                        assert re.search(r"\[SM03B\] shutdown admission closed", since_power), since_power
                    else:
                        result["post_cohorts"] = []
                        cohort_offset = offset
                        for cohort in range(args.cohorts):
                            marker = wait(guest, machine, r"SM03B (?:PASS|FAIL).*", cohort_offset, timeout=120)
                            assert marker[0].startswith("SM03B PASS"), marker[0]
                            wait(guest, machine, r"process_reaped pid=\d+ name='SM03B.ELF'", cohort_offset)
                            if args.symbols:
                                result["post_cohorts"].append(census.snapshot(ram))
                            if args.scenario == "g":
                                log = guest.log()[cohort_offset:]
                                result["dependency_markers"] = re.findall(r"(?m)^\[SM03B1 DEP\] (.+)$", log)
                                assert len(re.findall(r"spawned d2-fixture pid=", log)) == 6
                                assert len(re.findall(r"spawned d2-dependent pid=", log)) == 2
                                assert log.count("stale capability rejected after replacement") == 4
                                assert log.count("provider reply resumed") == 4
                                assert "stale capability wrongly accepted" not in log
                            if cohort + 1 < args.cohorts:
                                mark = len(guest.log())
                                command(guest, "sunlightctl restart timezone_service")
                                wait(guest, machine, r"\[SM03B\] functional ready", mark)
                                cohort_offset = len(guest.log())
                                command(guest, f"/mnt/SM03B.ELF {args.scenario}")
                        result["shutdown"] = shutdown(guest, machine, True, 2)
                    log = guest.log()[offset:]
                    result["samples"], result["timing_ms"] = measurements(log)
                    if args.stages:
                        result["stages"] = stage_measurements(log, result["samples"])
                    expected = int(args.scenario) if args.scenario.isdigit() else {
                        "b": 5, "s": 2, "p": 4, "h": 4,
                    }.get(args.scenario, 0)
                    assert len(result["samples"]) == expected * args.cohorts
                    if args.scenario == "s":
                        assert all(250 <= row["backoff_ms"] < 500 for row in result["samples"])
                    result["status"] = "PASS"
                finally:
                    if machine.poll() is None:
                        machine.terminate()
                        try:
                            machine.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            machine.kill()
    except Exception as error:
        result["error"] = repr(error)
        raise
    finally:
        ram.unlink(missing_ok=True)
        write_json(work / "result.json", result)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--probe", type=Path, required=True)
    parser.add_argument("--scenario", choices=(*"12345beafmtnsphg", "control"), default="5")
    parser.add_argument("--source", choices=("live", "disk"), default="live")
    parser.add_argument("--accelerator", choices=("kvm", "tcg"), default="kvm")
    parser.add_argument("--cpu-model")
    parser.add_argument("--cpus", type=int, choices=(1, 4), default=1)
    parser.add_argument("--memory", type=int, choices=(512, 2048), default=2048)
    parser.add_argument("--symbols", type=Path)
    parser.add_argument("--layout", type=Path)
    parser.add_argument("--cohorts", type=int, choices=(1, 2, 3), default=1)
    parser.add_argument("--desktop", action="store_true")
    parser.add_argument("--stages", action="store_true")
    args = parser.parse_args()
    if bool(args.symbols) != bool(args.layout):
        parser.error("--symbols and --layout must be supplied together")
    if args.cohorts > 1 and not (args.symbols and args.scenario.isdigit()):
        parser.error("repeated cohorts require a numeric scenario and a resource census")
    if args.desktop and (args.scenario != "5" or args.cohorts != 1):
        parser.error("desktop exercise requires a single scenario 5")
    run(args)
