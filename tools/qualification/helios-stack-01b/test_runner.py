import contextlib
import gzip
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import evidence as e
import run

OLD = e.ROOT / "docs/architecture/helios-stack-01a-evidence"


class Qualification(unittest.TestCase):
    def test_isolation(self):
        state = json.loads((OLD / "cold.stopped").read_text())
        self.assertEqual(e.identity(state), 4096)
        for key in ["uuid", "ssh_port", "network"]:
            bad = dict(state, config=dict(state["config"], **{key: "protected"}))
            self.assertRaises(ValueError, e.identity, bad)
        self.assertRaises(ValueError, e.identity, dict(state, state="running"))
        with patch.dict("os.environ", {"SUNLIGHT_VM_DIR": str(e.ROOT / "vm")}):
            self.assertRaises(ValueError, run.target_check)

    def test_payload(self):
        triple = json.loads((OLD / "four.version").read_text())
        rev = triple["expected"]["revision"]
        e.payload(triple, rev, "running")
        self.assertRaises(ValueError, e.payload, triple, "other", "running")
        triple["running"] = None
        self.assertRaises(ValueError, e.payload, triple, rev, "running")

    def test_dry(self):
        with patch("sys.argv", ["run", "all", "--dry-run"]), patch.object(
            run, "Campaign"
        ) as campaign, contextlib.redirect_stdout(io.StringIO()):
            run.main()
            campaign.assert_not_called()
        with contextlib.redirect_stderr(io.StringIO()):
            for args in [
                ["all", "--vm", "vm"],
                ["cold", "--from-boot", "one"],
                ["512"],
            ]:
                self.assertRaises(SystemExit, run.arguments, args)

    def test_receipt(self):
        line = "workers=8 error=0 create_ns=1 work_ns=0 join_ns=2\r\n"
        text = line * 10 + "lifecycle OK\r\n0\r\n"
        expected = {"lifecycle OK": 1, "0": 1}
        e.receipt(text, expected, 10)
        for bad in [
            text[len(line) :],
            text + "3\n",
            text + text,
            text.replace("error=0", "error=1"),
        ]:
            self.assertRaises(ValueError, e.receipt, bad, expected, 10)

    def test_original_pid_observations(self):
        with gzip.open(OLD / "four.lifecycle.json.gz") as stream:
            rows = json.load(stream)["four.serial"]["launches"][:5]
        plan = [
            ("threads", 4),
            ("threads", 1),
            ("threads", 8),
            ("native", 8),
            ("overlap", 8),
        ]
        e.workers(rows, plan)
        self.assertRaises(ValueError, e.workers, rows[:-1], plan)
        rows[-1]["tls"] -= 1
        self.assertRaises(ValueError, e.workers, rows, plan)

    def test_storage(self):
        log = (OLD / "tight.settlement").read_text()
        e.storage(log)
        for bad in [
            log.replace("errno=0", "errno=5"),
            log.split("acpi_s5")[0],
            log.replace("mapping_users=Some(0)", "mapping_users=Some(1)"),
        ]:
            self.assertRaises(ValueError, e.storage, bad)

    def test_accounting(self):
        log = (
            "[DEV-BALANCE] ticks=1 seq=2 alloc=1 free=1 fail=0 blocks=0 invalid=false\n"
        )
        self.assertFalse(e.snapshots(log))
        self.assertRaises(ValueError, e.snapshots, log.replace("false", "true"))
        self.assertRaises(ValueError, e.snapshots, log.replace("seq=2", "seq=3"))

        def sample(t, extra):
            row = {k: {"bytes": 0} for k in e.FAMILIES}
            row["BALANCE"].update(seq=t, requested=extra)
            row["REGIONS"]["bytes"] = extra
            return row

        a, b, c = sample(1, 0), sample(2, 512), sample(3, 0)
        self.assertEqual(e.settlement(a, b)["status"], "PARTIAL")
        self.assertEqual(e.settlement(a, c)["status"], "PASS")
        self.assertRaises(ValueError, e.settlement, a, a)
        windows = e.correlate(
            "[DEV-MEM] ticks=4000\n[timed] scheduled NTP attempt",
            {100: a, 3100: b, 4000: c, 7000: sample(4, 512)},
        )
        self.assertEqual(windows[0]["event"]["changes"]["REGIONS.bytes"], 512)
        self.assertEqual(windows[0]["control_end"], 3100)

    def test_complete_boot_replay(self):
        # The old trace lacks the new families. Add only synthetic inventories.
        with gzip.open(OLD / "tight.serial.gz", "rt") as stream:
            log = stream.read() + "\n" + (OLD / "tight.settlement").read_text()
        with gzip.open(OLD / "tight.lifecycle.json.gz") as stream:
            rows = json.load(stream)["tight.serial"]["launches"]
        plan = [(r["name"], r["workers"]) for r in rows]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "trace"
            path.write_text(log)
            with self.assertRaisesRegex(ValueError, "missing diagnostic series"):
                e.serial(path, plan, True)
            for tick in (758, 858, 958):
                for family, fields in {
                    "STAGING": "buffer=0 window=0",
                    "BALANCE": f"seq={tick} alloc={tick} free=0 blocks={tick} requested=1 occupied=16 fail=0 invalid=false",
                    "REGIONS": "mappings=1 bytes=256",
                    "CAPACITY": "tasks=1 call=0 recv=0 ipc=0 deferred=0 owned=0 mapped=0 caps=0 args=0",
                    "POOL": "ordinary=0 service=0",
                    "BROKER": "endpoints=0 caps=0 shared=0 vfs=0 account=0 rows=0 requests=0 history=0",
                    "READY": "bytes=4096",
                    "SIZES": "b16=0 b32=0 b64=0 b128=0 b256=0 b512=0 larger=0",
                }.items():
                    log += f"\n[DEV-{family}] ticks={tick} {fields}"
            path.write_text(log)
            self.assertEqual(
                e.serial(path, plan, True)["workers"], sum(n for _, n in plan)
            )
            path.write_text(log.replace("unmapped size=91643512", "missing"))
            self.assertRaises(ValueError, e.serial, path, plan, True)

    def test_failed_attempt_persists(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            runbook = run.Campaign(out)
            with self.assertRaises(ValueError):
                with runbook.step("synthetic"):
                    raise ValueError("truncated")
            event = json.loads((out / "events.jsonl").read_text().splitlines()[-1])
            self.assertEqual(event["status"], "FAIL")
            self.assertGreaterEqual(event["seconds"], 0)


if __name__ == "__main__":
    unittest.main()
