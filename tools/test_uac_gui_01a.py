#!/usr/bin/env python3
"""Exercise protected presentation and independent requesters on disposable guests."""

import re
import time

from PIL import Image
from test_uac_gui import main, type_command


class Qualification:
    batches = 0
    transition = None
    desktop_smoke = False

    def fixture_script(self):
        if self.transition:
            action = {
                "exit": "killall -9 runas || killall -9 runas || killall -9 runas",
                "logout": "sunlight-sessionctl logout 1",
                "uac-restart": "sunlightctl restart uac_service",
            }[self.transition]
            return (
                "runas --vfs-work replace a retire gui > /tmp/gui-ready | "
                "sh -c 'while ! grep -q pending /tmp/gui-ready; do :; done; "
                + action + "'\n"
            ).encode()
        if not self.batches:
            return None
        pipeline = " | ".join(["runas --vfs-work replace a bank gui"] * 9)
        batches = " ".join(str(index) for index in range(self.batches))
        return f"for batch in {batches}; do\n{pipeline}\ndone\n".encode()

    def scanout(self, guest, evidence, marker):
        path = guest.directory / "scanout-probe.ppm"
        deadline = time.monotonic() + 20
        registered = previous = None
        try:
            while time.monotonic() < deadline:
                observed = time.monotonic_ns()
                match = re.search(r"pending id=(\d+:\d+) uid=1001 gid=1001", guest.log()[marker:])
                if match and registered is None:
                    registered = observed
                guest.qmp("screendump", filename=str(path), format="ppm")
                captured = time.monotonic_ns()
                with Image.open(path) as frame:
                    width, height = frame.size
                    card_x, card_y = (width - 540) // 2, (height - 474) // 2
                    background = all(frame.getpixel(point) == (16, 16, 20)
                                     for point in [(0, 0), (width - 1, 0), (0, height - 1)])
                    card = frame.getpixel((card_x + 265, card_y + 12)) != (16, 16, 20)
                if match and background and card:
                    evidence.setdefault("registration_observed_to_scanout_ms", []).append({
                        "request": match[1],
                        "first_positive_capture_complete": (captured - registered) / 1e6,
                        "last_negative_capture_started": None if previous is None else
                        (previous - registered) / 1e6,
                    })
                    return
                previous = observed
                time.sleep(0.02)
            raise RuntimeError("protected pixels did not reach QEMU scanout")
        finally:
            path.unlink(missing_ok=True)

    def shortcuts(self, guest, marker, evidence):
        for chord in ("meta_l-r", "ctrl-t", "ctrl-e", "ctrl-f1", "alt-tab", "meta_l-v"):
            guest.key(chord)
        guest.shot("protected-shortcuts")
        with Image.open(guest.directory / "protected-shortcuts.png") as frame:
            assert frame.getpixel((0, 0))[:3] == (16, 16, 20)
        log = guest.log()[marker:]
        for event in ("Run phase=window_visible_on_screen", "switching to F1", "switched to F1",
                      "launching eyes", "launching tasks"):
            assert event not in log, event
        evidence["protected_shortcuts"] = "Run, Terminal tasks, Eyes, VT, window switcher and clipboard chord exercised"

    def concurrent(self, guest, evidence, admin_secret):
        marker = len(guest.log())
        type_command(guest, "sh /etc/motd")
        completed = evidence.setdefault("concurrent_batches", [])
        for batch in range(self.batches):
            guest.wait(r"queue outstanding=8 approved=0", marker)
            busy = guest.wait(r"queue full pid=(\d+)", marker)
            owners = re.findall(r"requester id=(\d+:\d+) pid=(\d+) action=Replace leaf=a",
                                guest.log()[marker:])[:8]
            assert len(owners) == len(set(owners)) == 8
            assert len({pid for _, pid in owners}) == 8
            assert busy[1] not in {pid for _, pid in owners}
            cursor = marker
            outcomes = []
            for index, (request, pid) in enumerate(owners):
                visible = guest.wait(r"\[UAC-GUI-01\] visible id=(\d+:\d+)", cursor)
                assert visible[1] == request, (visible[1], request)
                cursor += visible.end()
                if index == 0 and batch % 3 == 0:
                    guest.key("ctrl-alt-a")
                    guest.type(admin_secret)
                    guest.key("tab")
                    guest.key("ret")
                    guest.wait(rf"Approved id={request}", cursor)
                    guest.wait(rf"committed Replace slot=a pid={pid} uid=1001 gid=1001", cursor)
                    guest.wait(rf"consumed id={request} result=3", cursor)
                    guest.wait(rf"process_mark_finished pid={pid} name='runas' reason=exit code=0", cursor)
                    guest.key("esc")
                    outcomes.append("approved")
                elif index == 0 and batch % 3 == 1:
                    guest.key("ctrl-alt-a")
                    guest.type("wrong")
                    guest.key("tab")
                    guest.key("ret")
                    guest.wait(rf"Cancelled id={request}", cursor)
                    guest.key("esc")
                    outcomes.append("wrong_password")
                else:
                    guest.key("esc")
                    guest.wait(rf"Cancelled id={request}", cursor)
                    outcomes.append("cancelled")
                guest.wait(rf"process_reaped pid={pid} name='runas'[^\n]* ipc_cleared=0", cursor)
                assert f"Approved id={request}" not in guest.log()[cursor:] or outcomes[-1] == "approved"
            zero = guest.wait(r"queue outstanding=0 approved=0", cursor)
            marker = cursor + zero.end()
            completed.append({"outcomes": outcomes, "busy": 1, "queue_peak": 8})

    def retirement(self, guest, evidence):
        marker = len(guest.log())
        type_command(guest, "sh /etc/motd")
        owner = guest.wait(r"requester id=(\d+:\d+) pid=(\d+) action=Replace leaf=a", marker)
        if self.transition == "uac-restart":
            guest.wait(r"\[UAC\] Registered as 'uac'", marker, 15)
        elif self.transition == "logout":
            guest.wait(r"\[SESSION-FOUNDATION\] LOGOUT PASS", marker, 15)
        else:
            guest.wait(rf"retired id={owner[1]}", marker, 15)
        guest.wait(rf"process_reaped pid={owner[2]} name='runas'[^\n]* ipc_cleared=0", marker, 15)
        assert f"Approved id={owner[1]}" not in guest.log()[marker:]
        evidence["transition"] = self.transition

    def desktop(self, guest, evidence):
        marker = len(guest.log())
        guest.wait(r"\[TERM\] focus gained", marker - min(marker, 6000))
        type_command(guest, "echo desktop-restored")
        guest.shot("terminal-after-dismissal")
        guest.key("meta_l-r")
        guest.wait(r"Run phase=window_visible_on_screen", marker)
        type_command(guest, "files")
        files = guest.wait(r"Sunlight Files phase=window_visible_on_screen.*pid=(\d+)", marker)
        screen = guest.shot("files-after-dismissal")
        if screen == [1024, 768]:
            guest.click(1010, 127, screen)
        else:
            guest.key("alt-f4")
        guest.wait(rf"process_reaped pid={files[1]} .*ipc_cleared=0", marker)
        evidence["desktop_after_dismissal"] = ["Terminal", "Run", "Files"]


if __name__ == "__main__":
    main(Qualification())
