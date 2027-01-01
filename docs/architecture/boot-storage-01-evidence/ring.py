"""Drain the serial ring through QMP and preserve the final S5 tail."""
import base64
import time

from test_run_dialog import Guest


class RingGuest(Guest):
    def drain(self):
        if not (self.directory / "qmp.sock").exists():
            return
        while True:
            data = self.qmp("ringbuf-read", device="log", size=65536, format="base64")
            raw = base64.b64decode(data)
            if raw:
                with self.serial.open("ab") as output:
                    output.write(raw)
            if len(raw) != 65536:
                return

    def log(self):
        self.drain()
        return super().log()

    def finish(self):
        until = time.monotonic() + 45
        while self.qmp("query-status")["status"] != "shutdown":
            if time.monotonic() >= until:
                raise TimeoutError("no ACPI stop")
            self.drain()
            time.sleep(.05)
        self.drain()
        assert "Writing S5" in super().log()
        self.qmp("quit")
