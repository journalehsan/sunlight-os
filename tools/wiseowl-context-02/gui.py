"""Exercise the actual Console on a private nested Hyprland Wayland session."""
import json
import os
from pathlib import Path
import re
import subprocess
import time


def exercise(stack, fixtures, read_process):
    # The runner is outside the service cgroup. Only the Console receives input.
    def command(*args, **kwargs):
        return subprocess.check_output(args, env=stack.env, timeout=5, **kwargs)

    runtime = Path(stack.env["XDG_RUNTIME_DIR"])
    if runtime.parent != Path("/tmp") or not runtime.name.startswith("owlc02."):
        raise RuntimeError("GUI exercise requires the private /tmp/owlc02.* Wayland runtime")
    if len(instances := json.loads(command("hyprctl", "-j", "instances"))) != 1:
        raise RuntimeError("expected one private compositor")
    compositor = instances[0]
    if compositor["wl_socket"] != stack.env["WAYLAND_DISPLAY"]:
        raise RuntimeError("the supplied Wayland socket differs from the private compositor")

    hypr = ("hyprctl", "-i", compositor["instance"])
    console_pid = stack.pids["console"]
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        clients = json.loads(command(*hypr, "-j", "clients"))
        window = next((client for client in clients if client["pid"] == console_pid), None)
        if window:
            break
        time.sleep(0.05)
    else:
        raise RuntimeError("Console did not map its Wayland window")
    address = window["address"]
    if not re.fullmatch("0x[0-9a-fA-F]+", address):
        raise RuntimeError("unexpected compositor window address")

    def key(key_name, modifiers=""):
        lua = (f"hl.dispatch(hl.dsp.send_shortcut({{ key = '{key_name}', "
               f"mods = '{modifiers}', window = 'address:{address}' }}))")
        if command(*hypr, "eval", lua).strip() != b"ok":
            raise RuntimeError(f"compositor did not send {key_name}")

    def copy(text):
        command("wl-copy", "--type", "text/plain;charset=utf-8", input=text.encode("utf-8"))

    def paste(text):
        copy(text)
        key("V", "CTRL")
        time.sleep(0.025)

    def services():
        pid = compositor["pid"]
        children = Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
        processes = {}
        for member in [pid, *map(int, children)]:
            try:
                processes[str(member)] = read_process(member)
            except (FileNotFoundError, ProcessLookupError, KeyError):
                continue
        return {"processes": processes,
                "pss_kib": sum(p["rollup_kib"]["Pss"] for p in processes.values())}

    report = {"compositor": compositor, "compositor_before": services(), "checkpoints": {}}
    stack.phase = "gui_conversation"
    proof = fixtures["turns"]["thinking_three"][0]
    try:
        # Prove clipboard round-trip with the native Console's host input path.
        paste(proof)
        copy("different clipboard value")
        key("A", "CTRL")
        key("C", "CTRL")
        time.sleep(0.1)
        report["composer_copy_paste_utf8_equal"] = command("wl-paste", "-n").decode() == proof
        key("End")
        with stack.logpath.open() as trace:
            trace.seek(0, os.SEEK_END)

            def wait_turn():
                until = time.monotonic() + 5
                while time.monotonic() < until:
                    position = trace.tell()
                    line = trace.readline()
                    if not line.endswith("\n"):
                        trace.seek(position)
                        time.sleep(0.008)
                    elif line.startswith("guidance_turn "):
                        return json.loads(line[len("guidance_turn "):])
                raise RuntimeError("GUI Brain request was not observed")

            turns = [fixtures["turns"][name][0] for name in fixtures["graphical_cycle"]]
            checkpoints = fixtures["conversation_checkpoints"]
            total_bytes = len(proof.encode("utf-8"))
            count_by_mode = {}
            time.sleep(0.1)
            key("Return")
            first = wait_turn()
            if first.get("mode") != "IndependentThinking" or first.get("outcome") != "Success":
                raise RuntimeError(f"GUI Thinking request failed: {first}")
            time.sleep(0.3)
            command("grim", stack.profile / "console.png")
            key("E", "CTRL SHIFT")
            time.sleep(0.3)
            command("grim", stack.profile / "diagnostics.png")
            key("E", "CTRL SHIFT")
            count_by_mode["IndependentThinking"] = 1

            for index in range(1, checkpoints[-1] // 2):
                stack.phase = "gui_conversation"
                turn = turns[index % len(turns)]
                paste(turn)
                key("Return")
                observed = wait_turn()
                mode = observed.get("mode") or observed["outcome"]
                count_by_mode[mode] = count_by_mode.get(mode, 0) + 1
                total_bytes += len(turn.encode("utf-8"))
                time.sleep(0.055)
                messages = (index + 1) * 2
                if messages in checkpoints:
                    report["checkpoints"][str(messages)] = {
                        "requests_observed": index + 1, "submitted_utf8_bytes": total_bytes,
                        "routes": count_by_mode.copy(), "settled": stack.settle(f"gui_{messages}_settle")}
            report["compositor_after"] = services()
    finally:
        command("wl-copy", "--clear")
        key("Q", "CTRL")
        report["orderly_launcher_exit"] = stack.launcher.wait(timeout=10)
        clients = json.loads(command(*hypr, "-j", "clients"))
        report["surface_detached"] = all(client["pid"] != console_pid for client in clients)
    return report
