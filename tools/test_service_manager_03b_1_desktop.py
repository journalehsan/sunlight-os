#!/usr/bin/env python3
"""Measure a matched desktop workload in two fresh authorized SSH development guests."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import os
from pathlib import Path
import re
import subprocess
import time

import pexpect
from PIL import Image

from test_service_manager_03a_desktop import capture_until, show
from test_service_manager_03a_regression import ssh
from test_service_manager_03b import measurements, stage_summary
from test_storage_dma_01a import boot_ready, command, image_digest, login, wait, write_json
from test_storage_dma_01a_wiseowl import open_console, rendered_reply


def since(guest, machine, start, pattern, timeout=20):
    return wait(guest, machine, pattern, start, timeout=timeout)


def focus(guest, x, y):
    for attempt in range(3):
        try:
            guest.click(x, y, (1280, 800))
            return
        except RuntimeError as error:
            if str(error) == "The native pointer sprite was not found":
                for button in (1, 0):
                    guest.qmp("human-monitor-command", **{"command-line": f"mouse_button {button}"})
                    time.sleep(0.18)
                return
            if attempt == 2 or not str(error).startswith("Pointer did not reach"):
                raise


def drag(guest, x, y, horizontal, vertical):
    focus(guest, x, y)
    def monitor(line):
        guest.qmp("human-monitor-command", **{"command-line": line})
    monitor("mouse_button 1")
    for _ in range(4):
        monitor(f"mouse_move {horizontal} {vertical}")
        time.sleep(0.09)
    monitor("mouse_button 0")
    time.sleep(0.22)


@contextmanager
def authorized_session(connect, prompt, result):
    for _ in range(3):
        client = connect()
        try:
            client.expect(r'Authenticated to .* using "publickey"', timeout=12)
            prompt(client)
        except (pexpect.TIMEOUT, pexpect.EOF) as error:
            result.setdefault("ssh_setup_failures", []).append(type(error).__name__)
            client.close(force=True)
            continue
        try:
            yield client
        finally:
            client.close()
        return
    raise RuntimeError("Authorized SSH session could not be established before the workload")


def qemu_resources(pid):
    process = Path(f"/proc/{pid}")
    tick = os.sysconf("SC_CLK_TCK")
    stat = (process / "stat").read_text().rsplit(")", 1)[1].split()
    cpu_ns = (int(stat[11]) + int(stat[12])) * 1_000_000_000 // tick
    rss_bytes = int(stat[21]) * os.sysconf("SC_PAGE_SIZE")
    return time.monotonic_ns(), cpu_ns, rss_bytes


def visible(guest, tag, pattern, entered_ns, timeout=8, region=None):
    deadline = time.monotonic() + timeout
    for index in range(40):
        if time.monotonic() >= deadline:
            break
        png = guest.directory / f"{tag}-{index:02}.png"
        guest.qmp("screendump", filename=str(png), format="png")
        captured = time.monotonic_ns()
        source = png
        if region is not None:
            source = guest.directory / f"{tag}-crop.png"
            with Image.open(png) as frame:
                panel = frame.crop(region).convert("L")
                panel.point(lambda pixel: 0 if pixel >= 115 else 255).resize(
                    (panel.width * 2, panel.height * 2)).save(source)
        text = subprocess.check_output(["tesseract", source, "stdout", "--psm", "11"],
                                       stderr=subprocess.DEVNULL, text=True)
        if re.search(pattern, text, re.I):
            png.with_suffix(".txt").write_text(text)
            return captured - entered_ns
    raise RuntimeError(f"{tag}: visible marker {pattern!r} missing")


def exercise(guest, machine, connect, prompt, result):
    boot_ready(guest, machine, result["cpus"], autostart=False)
    login(guest, machine, console=False)
    pids = result["pids"] = {}
    metrics = result["metrics_ns"] = {}
    pids["clock"] = show(guest, machine, "sunlight-clock", "Sunlight Clock")
    capture_until(guest, "clock-before", (r"\d{4}-\d{2}-\d{2}\s+utc\+00:00",))
    pids["files"] = show(guest, machine, "sunlight-files", "Sunlight Files")
    capture_until(guest, "files-home", (r"downloads", r"/root"))
    pids["calendar"] = show(guest, machine, "sunlight-calendar", "Sunlight Calendar")
    capture_until(guest, "calendar-before", (r"selected:", r"utc\s*\|\s*en_us"))
    pids["owl"] = open_console(guest, machine)
    pids["terminal"] = show(guest, machine, "terminal", "Sunlight Terminal")
    since(guest, machine, 0, rf"\[PTY-SLOT\].*creator={pids['terminal']}:")
    guest.key("ctrl-t")
    with authorized_session(connect, prompt, result) as client:
        remote = since(guest, machine, 0, r"\[SSH2D\] launched pid=(\d+) generation=(\d+) uid=1000")
        pids["ssh"] = int(remote[1])
        result["ssh_generation"] = int(remote[2])

        def remote_echo(tag):
            started = time.monotonic_ns()
            client.sendline(f"echo {tag}")
            client.expect(rf"\x07{tag}\r*\n")
            elapsed = time.monotonic_ns() - started
            prompt(client)
            return elapsed

        result["ssh_before_ns"] = remote_echo("sm31sshbefore")
        result["pty_before_audio"] = guest.log().rsplit("[PTY-INV]", 1)[-1].splitlines()[0].strip()
        mark = len(guest.log())
        pids["audio"] = show(guest, machine, "/bin/melody-mina /mnt/SAMPLE.WAV", "Melody Mina")
        since(guest, machine, mark, r"\[AUDIOD\] dma-progress frames=[1-9]", timeout=12)
        guest.key("alt-tab")
        guest.shot("probe-terminal")
        with Image.open(guest.directory / "probe-terminal.png") as frame:
            red, _, blue = frame.convert("RGB").getpixel((190, 120))
            assert red > 150 and red > blue + 40, "Terminal probe tab is not active"
        scenario = "d" if result["recovery"] else "c"
        mark = len(guest.log())
        command(guest, f"/mnt/SM03B.ELF {scenario}")
        guest.shot("probe-command-submitted")
        since(guest, machine, mark, r"\[SM03B1\] (?:trigger|control) ")
        resource_start = qemu_resources(machine.pid)
        result["audio_eof_before_workload"] = "[MEDIA][eof]" in guest.log()[mark:]
        result["observation_errors"] = {}

        def observe(name, action):
            try:
                return action()
            except (AssertionError, RuntimeError) as error:
                result["observation_errors"][name] = str(error)
                return None

        with ThreadPoolExecutor(max_workers=1) as pool:
            def sample_remote():
                samples = []
                offset = mark
                for index in range(5):
                    event = since(guest, machine, offset,
                                  r"\[SM03B1\] (?:trigger|control) \d+ \d+ \d+", timeout=25)
                    offset += event.end()
                    samples.append(remote_echo(f"sm31ssh{index}"))
                return samples

            remote_samples = pool.submit(sample_remote)
            guest.key("ctrl-shift-tab")
            for index, marker in enumerate(("smone", "smtwo", "smthree")):
                guest.type(f"echo {marker[:-1]}")
                typed = time.monotonic_ns()
                guest.key(marker[-1], settle=False)
                input_display = observe(f"input-{index}", lambda: visible(
                    guest, f"input-{index}", rf"echo\s+{marker}\b", typed, timeout=3,
                    region=(35, 638, 640, 667)))
                if input_display is not None:
                    metrics.setdefault("input_to_display_ns", []).append(input_display)
                sent = time.monotonic_ns()
                guest.key("ret", settle=False)
                visual = observe(f"terminal-{index}", lambda: visible(
                    guest, f"terminal-{index}", rf"(?m)^\s*{marker}[.,]?\s*$", sent, timeout=3,
                    region=(30, 120, 520, 635)))
                if visual is not None:
                    metrics.setdefault("terminal_command_to_display_ns", []).append(visual)
            pty_before = guest.log().rsplit("[PTY-INV]", 1)[-1].splitlines()[0]
            result["pty_during"] = pty_before.strip()
            guest.shot("terminal-before-move")
            observe("move", lambda: drag(guest, 325, 73, 5, 5))
            guest.shot("terminal-after-move")
            result["window_move_images"] = ["terminal-before-move.png", "terminal-after-move.png"]
            guest.shot("terminal-before-resize")
            observe("resize", lambda: drag(guest, 945, 688, -5, -5))
            guest.shot("terminal-after-resize")
            result["window_resize_images"] = ["terminal-before-resize.png", "terminal-after-resize.png"]
            observe("owl-focus", lambda: focus(guest, 216, 63))
            observe("owl-input", lambda: focus(guest, 985, 748))
            for turn, word in enumerate(("apple", "pear"), 1):
                owl_started = time.monotonic_ns()
                reply = observe(f"owl-turn-{turn}", lambda: rendered_reply(
                    guest, turn, f"hello turn {word}", r"hello[,.]? wise owl local conversation"))
                if reply:
                    metrics.setdefault("wise_owl_interaction_ns", []).append(time.monotonic_ns() - owl_started)
                    reply["during_probe"] = "SM03B PASS" not in guest.log()[mark:]
                    result.setdefault("owl", []).append(reply)
            metrics["ssh_echo_ns"] = remote_samples.result()
        guest.shot("active-desktop")
        outcome = since(guest, machine, mark, r"SM03B (?:PASS|FAIL).*", timeout=120)
        assert outcome[0].startswith("SM03B PASS"), outcome[0]
        resource_end = qemu_resources(machine.pid)
        result["qemu_host_resource_sample"] = {
            "duration_ns": resource_end[0] - resource_start[0],
            "cpu_time_ns": resource_end[1] - resource_start[1],
            "start_rss_bytes": resource_start[2],
            "end_rss_bytes": resource_end[2],
        }
        window_log = guest.log()[mark:]
        result["timezone_cycles"], _ = measurements(window_log)
        assert len(result["timezone_cycles"]) == (5 if result["recovery"] else 0)
        assert not any(re.search(rf"(?:app_window_detached|process_reaped) pid={pid}\b", window_log)
                       for pid in pids.values())
        result["managed_spawns"] = re.findall(r"\[SUNLIGHTD\] spawned (\S+) pid=", window_log)
        assert set(result["managed_spawns"]) <= ({"timezone_service"} if result["recovery"] else set())
        result["unintended_session_termination"] = False
        result["ssh_after_ns"] = remote_echo("sm31sshafter")
        result["audio_dma_during"] = re.findall(r"\[AUDIOD\] dma-progress frames=(\d+)", window_log)
        result["audio_buffer_progress_during"] = [tuple(map(int, item)) for item in re.findall(
            r"\[MEDIA\]\[playback\] submitted_frames=(\d+) consumed_frames=(\d+) "
            r"buffered_frames=(\d+).*?underruns=(\d+)", window_log)]
        result["audio_eof_during"] = re.findall(r"\[MEDIA\]\[eof\]([^\n]*)", window_log)
        result["audio_starvation_during"] = re.findall(r"\[AUDIOD\]\[starvation\]([^\n]*)", window_log)
        result["audio_audible_output"] = None
        client.sendline("exit")
        client.expect(pexpect.EOF)
        client.close()
        assert client.exitstatus == 0
        since(guest, machine, mark, rf"retired pid={pids['ssh']} status=0 sessions=0")
        result["tcp_after_ssh"] = since(
            guest, machine, mark, r"\[TCP-INV\].*free=127 listen=1 established=0 closing=0 other=0 queued=0.*")[0]
        result["pty_after_ssh"] = guest.log().rsplit("[PTY-INV]", 1)[-1].splitlines()[0].strip()
    observe("calendar-focus", lambda: focus(guest, 1203, 128))
    result["calendar_after"] = observe("calendar-after", lambda: capture_until(
        guest, "calendar-after", (r"selected:", r"utc\s*\|\s*en_us")))
    observe("files-focus", lambda: focus(guest, 250, 70))
    observe("files-downloads", lambda: focus(guest, 310, 412))
    result["files_after"] = observe("files-after", lambda: capture_until(
        guest, "files-after", (r"/root/Downloads",)))
    result["clock_after"] = observe("clock-after", lambda: capture_until(
        guest, "clock-after", (r"\d{4}-\d{2}-\d{2}\s+utc\+00:00",)))
    result["timing_ns"] = {name: stage_summary([{name: value} for value in values])[name]
                           for name, values in metrics.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("iso", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--probe", type=Path, required=True)
    parser.add_argument("--recovery", action="store_true")
    options = parser.parse_args()
    work = options.work.resolve()
    os.umask(0o077)
    work.mkdir()
    result = dict(status="PARTIAL", cpus=4, memory=2048, accelerator="kvm",
                  recovery=options.recovery, iso_sha256=image_digest(options.iso),
                  probe_sha256=image_digest(options.probe))
    try:
        ssh(options.iso.resolve(), work, result, cpus=4, memory=2048, exercise=exercise,
            probe=options.probe, probe_name="SM03B.ELF",
            audio_asset=Path("assets/sounds/the-living-sunlight-48k.wav"))
        result["status"] = "PASS LIMITED"
    except Exception as error:
        result["error"] = repr(error)
        raise
    finally:
        write_json(work / "result.json", result)


if __name__ == "__main__":
    main()
