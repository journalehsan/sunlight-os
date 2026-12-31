"""Offline regression tests for the installed killone receipt join."""
import unittest
from pathlib import Path

from settlement import mount_ids, storage_control, storage_error, copy_resources, lifecycle, resources, storage, storage_endurance, summarize


TRACE = """[VFS-N1J] authenticated Registration { owner: EndpointOwner { endpoint: 1, pid: 3, incarnation: 50, address_space_generation: 25 }, epoch: 1 }
[VFS-ACCT] ready=0 files=0/0 mounts=2 budget=384
[VFS-C2J1A-NATIVE] acquired parent=3 source=4 start=2048 blocks=16384 lease=1 epoch=1
[MINIX-SYNC] retire pid=60 incarnation=109 id=243 dispatched=true replied=false
[NATIVE-GROUP] terminal pid=60 incarnation=109 vm=136 code=137 reason=signal(SIGKILL)
[SCHED] process_reaped pid=60 name='storagectl'
[MINIX-SYNC] settled pid=60 incarnation=109 id=243 errno=0
[MINIX] interrupted child=60 status=137 data_verified
[MINIX-CENSUS] rows=0 descriptions=0
[MINIX-CENSUS] pre-release id=3 shutdown=false usage=Ok((0, 14, 14)) global_handles=4 heap=2015
[MINIX-CENSUS] opens id=3 Ok(MinixOpenCensus { mount_handles: 0, inode_references: 0, distinct_inodes: 0, path_capacity_bytes: 0 })
[VFS-N1O] settled lease=1 pending=0 mapping_users=0 retained_bytes=20480
[VFS-N1O] released lease=1
[MINIX-CENSUS] post-release id=3 shutdown=false global_handles=4 heap=1000
[MINIX-CENSUS] after barrier id=3 Some(Diagnostics { fenced: false, orphans: 0, staged: 0, staged_payload_bytes: 0 })
[VFS-ACCT] storage=0 heap=2015->1000 files=0/0 mounts=2 budget=383
[MINIX-CENSUS] inventory=false owner_fds=114 worker_fds=0 service_rows=0 refs=0 stat_slots=0 file_slots=0 detached=0 closes=0
[VFS-SHUTDOWN] pre-S5 descriptions=0 refs=0
[VFS-SHUTDOWN] pre-S5 parent=3 status=Vacant committed=None active_lease=false pending_blocks=0 transport_pending=false mapping_users=Some(0) flush_pending=false retained_data=0 unresolved=false retained_dma=20480 reclaimed_dma=0
[VFS-SHUTDOWN] settlement confirmed before ACPI S5"""


class LifecycleTests(unittest.TestCase):
    def test_mount_workload_requires_all_checkpoints(self):
        lines = TRACE.replace("budget=384", "budget=3221225471").splitlines()
        with self.assertRaisesRegex(ValueError, "missing workload progress"):
            mount_ids(lines)
        lines.append("[TTY]  exit: storagectl minix 4 mountids -> 0")
        for i in range(25, 501, 25):
            token = (1 << 63) + (1 << 32) + 3 + 8 * i
            lines.append(f"[MINIX] mountids={i} mount={token} ms={i}")
        with self.assertRaisesRegex(ValueError, "missing child completion"):
            mount_ids(lines)
        lines[-1] = "[MINIX] mountids=500 mount=3 ms=500"
        with self.assertRaisesRegex(ValueError, "wrong checkpoint"):
            mount_ids(lines)

    def test_extended_mount_budget(self):
        trace = TRACE.replace("budget=384", "budget=3221225471")
        with self.assertRaises(ValueError):
            resources(trace.splitlines())
        trace = trace.replace("budget=383", "budget=3221225470")
        self.assertEqual(resources(trace.splitlines())["remaining"], 3221225470)

    def test_detached(self):
        result = lifecycle(TRACE.splitlines())
        self.assertEqual(result["phases"], {"detached_then_completed": 1})
        self.assertTrue(result["reaps"][0]["reply_after_reap"])
        self.assertEqual(result["resources"]["remaining"], 383)

    def test_error(self):
        result = lifecycle(TRACE.replace("errno=0", "errno=5").splitlines())
        self.assertEqual(result["phases"], {"detached_error": 1})

    def test_retirement_classification(self):
        for bits, phase in [("false replied=false", "cancelled_before_dispatch"),
                            ("true replied=true", "already_terminal")]:
            lines = TRACE.replace("true replied=false", bits).splitlines()
            del lines[6]
            self.assertEqual(lifecycle(lines)["phases"], {phase: 1})

    def test_generation_and_identity(self):
        for change in ("pid=60 incarnation=109 id=244", "pid=60 incarnation=110 id=243", "pid=61 incarnation=109 id=243"):
            with self.subTest(change=change), self.assertRaises(ValueError):
                lifecycle(TRACE.replace("settled pid=60 incarnation=109 id=243",
                                        "settled " + change).splitlines())
        with self.assertRaises(ValueError):
            lifecycle(TRACE.replace("lease=1 epoch=1", "lease=1 epoch=2").splitlines())

    def test_duplicate_or_missing(self):
        lines = TRACE.splitlines()
        for index in (0, 3, 4, 5, 6, 7, 11, 12, 16, 19):
            with self.subTest(index=index), self.assertRaises(ValueError):
                lifecycle(lines + [lines[index]])
            with self.subTest(index=index), self.assertRaises(ValueError):
                lifecycle(lines[:index] + lines[index + 1:])

    def test_unsettled(self):
        for field in ("refs", "closes", "detached", "file_slots", "pending"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                lifecycle(TRACE.replace(field + "=0", field + "=1").splitlines())

    def test_disabled(self):
        self.assertFalse(summarize([])["rows"])
        with self.assertRaises(ValueError):
            lifecycle([])

    def test_series_limit(self):
        events = "\n".join(TRACE.splitlines()[3:8])
        series = "\n".join(events.replace("pid=60", f"pid={pid}")
                           .replace("child=60", f"child={pid}").replace("id=243", f"id={pid+200}")
                           for pid in range(60, 73))
        with self.assertRaisesRegex(ValueError, "oversized"):
            lifecycle(TRACE.replace(events, series).splitlines())

    def test_interleaved_replies_match_exact_request(self):
        a = TRACE.splitlines()[3:8]
        b = [line.replace("pid=60", "pid=61").replace("child=60", "child=61")
             .replace("id=243", "id=244").replace("errno=0", "errno=5") for line in a]
        lines = a[:3] + b[:3] + [b[3], a[3], a[4], b[4]]
        self.assertEqual([row[4] for row in summarize(lines)["rows"]], [0, 5])
        with self.assertRaises(ValueError):
            summarize([line.replace("id=244", "id=243") for line in lines])

    def test_receipt_order(self):
        for left, right in ((5, 7), (11, 12), (12, 16)):
            lines = TRACE.splitlines()
            lines[left], lines[right] = lines[right], lines[left]
            with self.subTest(left=left), self.assertRaises(ValueError):
                lifecycle(lines)


class StorageTests(unittest.TestCase):
    PREFIX = """[SC] admit 1 11 2 7 19
[SC] device 1 1 3 1 258 2 44
[SC] return 1 1 258
[SC] device 2 1 3 1 259 2 45
[SC] return 2 1 259
[SC] fs 1 11 2 0 2 0 4
[SC] publish 1 11 2 0
[SC] take 1 11 2
[SC] admit 1 12 26 7 19
[SC] device 3 1 3 1 259 2 61
[SC] return 3 1 259
[SC] fs 1 12 26 2 3 0 0
[SC] publish 1 12 26 0
[SC] take 1 12 26"""

    def check(self, prefix):
        lines = TRACE.splitlines()
        return storage(lines[:3] + prefix.splitlines() + lines[8:])

    def test_write_and_explicit_flush(self):
        result = self.check(self.PREFIX)
        self.assertEqual(result["device"][-1]["through"], 60)
        self.assertEqual(result["operations"], {2: 1, 26: 1})
        self.assertEqual(result["joined"][0]["final"], 2)

    def test_missing_or_duplicate(self):
        for line in self.PREFIX.splitlines():
            for replacement in ("", line + "\n" + line):
                with self.subTest(line=line), self.assertRaises(ValueError):
                    self.check(self.PREFIX.replace(line, replacement))

    def test_unrelated_or_ambiguous(self):
        for old, new in (("2 61", "3 61"), ("2 61", "2 45"), ("return 3 1", "return 3 2"),
                         ("26 2 3", "26 1 3"), ("publish 1 12", "publish 1 13"),
                         ("take 1 12", "take 2 12"), ("26 2 3 0", "26 2 3 5"),
                         ("259 2 61", "258 2 61"), ("device 3", "device 129")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                self.check(self.PREFIX.replace(old, new))


class EnduranceTests(unittest.TestCase):
    def setUp(self):
        self.lines = [
            "[TTY]  exit: storagectl minix 4 contract -> 0",
            "[MINIX] paired child=50 ms=9000",
            "[MINIX] writer=0 writes=500 verified=500 sync=500 chmod=100 dirsync=102",
            "[MINIX] writer=1 writes=500 verified=500 sync=500 chmod=100 dirsync=102",
            "[MINIX-CENSUS] after barrier id=3 barriers: [1000, 1208, 8, 4, 0, 4, 1, 1204, 0, 1]",
        ]
        self.samples = [
            dict(batch=i, time=600 * i, reads=100 + i, writes=1 + 2224 * i, flushes=1 + 3428 * i,
                 cache={"direct": True, "writeback": True, "no-flush": False}, failed=0)
            for i in range(2)
        ]

    def test_writeback_with_direct_io_and_flush(self):
        self.assertEqual(storage_endurance(self.lines, self.samples)["file_sync"], 1000)

    def test_changed_cache_is_not_equivalent(self):
        for key in self.samples[1]["cache"]:
            cache = self.samples[1]["cache"].copy()
            cache[key] = not cache[key]
            with self.subTest(key=key), self.assertRaises(ValueError):
                storage_endurance(self.lines, [self.samples[0], dict(self.samples[1], cache=cache)])

    def test_missing_barrier_or_short_interval(self):
        for key, value in (("flushes", 3428), ("failed", 1), ("time", 599)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                storage_endurance(self.lines, [self.samples[0], dict(self.samples[1], **{key: value})])
        with self.assertRaises(ValueError):
            storage_endurance(self.lines[:-1], self.samples)


class CopyTests(unittest.TestCase):
    def test_persistent_copy_requires_distinct_census_and_readback(self):
        lines = TRACE.replace("0, 14, 14", "0, 15, 15").splitlines()
        with self.assertRaises(ValueError):
            copy_resources(lines)
        lines.insert(8, "[TTY]  exit: cat /mnt/minix-test/proof -> 0")
        with self.assertRaises(ValueError):
            resources(lines)
        self.assertEqual(copy_resources(lines)["remaining"], 383)


class StorageErrorTests(unittest.TestCase):
    def setUp(self):
        device = "DeviceIdentity { backend: VirtioLegacy, incarnation: 2 }"
        ticket = ("Some(RequestId { device: " + device
                  + ", queue_incarnation: 1, generation: 386, head: 0 })")
        self.lines = TRACE.splitlines()[:3] + [
            "[SC] admit 1 101 2 50 99",
            "[SE] begin 1 101 2 1",
            "[VFS-BLOCK] failure op=Write lba=2186 retired=true receipt=IoOutcome { device: "
            + device + ", request: " + ticket + ", operation: Write, lba: 2186, requested_blocks: 1, "
            "requested_bytes: 512, completed: Unknown, completion: Failed, source: DeviceStatus(1), "
            "durability: Uncertain }",
            "[SE] settled " + ticket + " Fenced(AmbiguousIo) outstanding=0 retained=0 flush=false",
            "[SE] fs 1 101 2 1 1 5 0",
            "[SC] publish 1 101 2 5",
            "[SC] take 1 101 2",
            "[SE] raw=-9 unchanged=true",
            "[SE] followup and close passed",
            "[TTY]  exit: storagectl minix 4 errwrite -> 0",
        ]

    def test_terminal_failure(self):
        result = storage_error(self.lines)
        self.assertEqual((result["errno"], result["raw"]), (5, -9))

    def test_missing_and_duplicate(self):
        for i in [0, *range(2, len(self.lines))]:
            with self.subTest(i=i), self.assertRaises(ValueError):
                storage_error(self.lines[:i] + self.lines[i+1:])
            with self.subTest(i=i), self.assertRaises(ValueError):
                storage_error(self.lines[:i] + [self.lines[i]] + self.lines[i:])

    def test_mismatched_custody_and_reply(self):
        for old, new in (("retired=true", "retired=false"), ("outstanding=0", "outstanding=1"),
                         ("flush=false", "flush=true"), ("raw=-9", "raw=0"),
                         ("publish 1 101", "publish 1 102"), ("publish 1 101 2 5", "publish 1 101 2 0"),
                         ("generation: 386", "generation: 387")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                storage_error("\n".join(self.lines).replace(old, new, 1).splitlines())

    def test_mount_error_requires_one_terminal_reply_and_retained_exclusion(self):
        fault = (self.lines[5].replace("Write", "Flush").replace("2186", "0")
                 .replace("blocks: 1", "blocks: 0").replace("bytes: 512", "bytes: 0"))
        lines = self.lines[:2] + [
            "[SE] admit 1 83 12 44 93",
            self.lines[2], fault, self.lines[6].replace("AmbiguousIo", "AmbiguousFlush"),
            "[KV-PERSIST] preparation failed: Filesystem(Io)",
            "[SE] publish 1 83 12 5",
            "[SE] take 1 83 12",
            r"[TTY]  cmd: storagectl mount 4 /mnt/minix-test -> storagectl: error -5\n",
            "[TTY]  cmd: storagectl mounts -> <empty>",
            "[VFS-SHUTDOWN] pre-S5 parent=3 status=Fenced(AmbiguousFlush) committed=None "
            "active_lease=true pending_blocks=0 transport_pending=false mapping_users=Some(0) "
            "flush_pending=false retained_data=0 unresolved=true retained_dma=20480",
        ]
        self.assertEqual(storage_error(lines)["raw"], -5)
        with self.assertRaises(ValueError):
            storage_error(lines[:7] + ["[KV-PERSIST] lease acquisition rejected"] + lines[7:])
        for old, new in (("committed=None", "committed=Some(1)"), ("take 1 83", "take 1 84"),
                         ("publish 1 83 12 5", "publish 1 83 12 0")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                storage_error("\n".join(lines).replace(old, new).splitlines())

    def test_partial_needs_two_complete_pairs_before_second_sector_failure(self):
        rows = [self.lines[5].replace("2186", "2187"), self.lines[6],
                "[SC] fs 1 101 2 1 5 0 512", "[SC] publish 1 101 2 0",
                "[SC] take 1 101 2", "[SE] raw=512 unchanged=true", self.lines[-2],
                "[TTY]  exit: storagectl minix 4 errpartial -> 0"]
        prefix = []
        for n, op in enumerate([258, 259, 258, 259], 2):
            prefix.extend([f"[SC] device {n} 1 3 1 {op} 1 {380+n}", f"[SC] return {n} 1 {op}"])
        lines = self.lines[:5] + prefix + rows
        self.assertEqual(storage_error(lines)["raw"], 512)
        for old, new in (("raw=512", "raw=513"), ("return 5 1", "return 5 2"),
                         ("1 385", "1 387"), ("device 4", "device 3"),
                         ("1 5 0 512", "1 5 0 513")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                storage_error("\n".join(lines).replace(old, new).splitlines())


class StorageControlTests(unittest.TestCase):
    @staticmethod
    def control():
        evidence = Path(__file__).resolve().parents[2] / "docs/architecture/storage-error-01-evidence"
        rows = (evidence / "cold5-serial.txt").read_text().splitlines()
        return [row.split(":", 1)[1] for row in rows if row.partition(":")[0].isdigit()]

    def test_clean_explicit_pair(self):
        lines = self.control()
        result = storage_control(lines)
        self.assertEqual([(c["op"], c["raw"]) for c in result["joined"]], [(26, 0), (38, 0)])
        self.assertEqual(result["resources"]["remaining"], 383)
        with self.assertRaises(ValueError):
            storage(lines)

    def test_no_credit_for_missing_or_failed_completion(self):
        lines = self.control()
        for prefix in ("[SE] begin 1 92 ", "[SC] device 2 ", "[SC] return 3 ", "[SC] device 4 ",
                       "[VFS-N1O] released", "[SE] raw=", "[TTY]  exit: storagectl unmount"):
            i = next(i for i, line in enumerate(lines) if line.startswith(prefix))
            with self.subTest(prefix=prefix), self.assertRaises(ValueError):
                storage_control(lines[:i] + lines[i + 1:])
        with self.assertRaises(ValueError):
            storage_control(lines + ["[VFS-BLOCK] failure op=Flush"])
