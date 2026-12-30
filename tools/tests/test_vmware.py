"""No Workstation or guest required. All lifecycle operations are simulated."""
import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import vmware as vm


class Runner(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix="vmware tests ")
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.directory = self.root / vm.DEFAULT
        self.iso = self.root / "test iso.iso"
        self.iso.write_bytes(b"test")
        self.commands = []
        self.active = set()
        for context in (patch.dict(os.environ, SUNLIGHT_VMWARE_DIR=str(self.root)),
                        patch.object(vm, "ISO", self.iso),
                        patch.object(vm, "call", self.fake),
                        patch.object(vm, "disk_uuid", return_value="mock"),
                        patch.object(vm.shutil, "which", return_value="/mock"),
                        patch.object(vm.shutil, "disk_usage", return_value=type("Usage", (), {"free": 1 << 40}))):
            context.start()
            self.addCleanup(context.stop)

    def fake(self, *args, **kwargs):
        self.commands.append(args)
        if args[0] == "vmware-vdiskmanager":
            with args[-1].open("xb") as f:
                f.write(b"preserve")
            return ""
        self.assertEqual(args[:3], ("vmrun", "-T", "ws"))
        if args[3] == "list":
            return f"Total running VMs: {len(self.active)}\n" + "".join(f"{p}\n" for p in self.active)
        if args[3] == "start":
            self.active.add(Path(args[4]))
        if args[3] == "stop":
            self.active.remove(Path(args[4]))
        return ""

    def invoke(self, *args):
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            vm.main(["--vmware", *args])

    def record(self):
        return json.loads((self.directory / "vm-identity.json").read_text())

    def test_bad_arguments(self):
        for args in ("--disk --live", "--install --vmware-vm x", "--disk foo",
                     "--create --name ../dev", "--stop --headless", "--disk --build",
                     "--create --ram 0", "--add-disk --disk-name system", "--live --vbox"):
            with self.subTest(args=args), self.assertRaises(SystemExit):
                self.invoke(*args.split())
        self.assertFalse(self.commands)

    def test_existing_disk_and_identity(self):
        self.invoke("--create")
        original = self.record()
        for args in (["--create"], ["--disk"], ["--force", "--stop"]):
            self.assertRaises(ValueError, self.invoke, *args)
        self.assertEqual(self.record(), original)
        path = self.directory / "system.vmdk"
        self.assertEqual(path.read_bytes(), b"preserve")
        path.rename(path.with_suffix(".old"))
        path.write_bytes(b"other disk")
        self.assertRaises(ValueError, self.invoke, "--stop")

    def test_live_and_soft_stop(self):
        self.invoke("--create")
        self.invoke("--live", "--headless")
        path = self.root / vm.LIVE / (vm.LIVE + ".vmx")
        self.assertIn(("vmrun", "-T", "ws", "start", path, "nogui"), self.commands)
        self.assertNotIn(".vmdk", path.read_text())
        self.assertEqual(vm.read_vmx(path)["sata0:1.filename"], str(self.iso))
        self.assertRaises(ValueError, self.invoke, "--live")
        self.assertRaises(ValueError, self.invoke, "--live", "--name", vm.DEFAULT)
        self.invoke("--stop", "--name", vm.LIVE)
        self.assertIn(("vmrun", "-T", "ws", "stop", str(path), "soft"), self.commands)
        self.assertFalse(self.active)

    def test_test_disks_and_user_edits(self):
        self.invoke("--create")
        path = Path(self.record()["vmx"])
        with path.open("a") as f:
            f.write('annotation = "keep me"\n')
        args = ["--disk-name", "probe"]
        self.invoke("--add-disk", *args)
        self.assertIn('sata0:2.filename = "probe.vmdk"', path.read_text())
        self.invoke("--detach-disk", *args)
        self.assertNotIn("probe.vmdk", path.read_text())
        self.assertTrue((self.directory / "probe.vmdk").exists())
        self.invoke("--attach-disk", *args)
        self.assertIn('annotation = "keep me"', path.read_text())
        path.write_text(path.read_text().replace("system.vmdk", "../wrong.vmdk"))
        self.assertRaises(ValueError, self.invoke, "--install")

    def test_shutdown_is_not_installation(self):
        self.invoke("--create")
        self.invoke("--install")
        self.assertRaises(ValueError, self.invoke, "--finalize")
        self.invoke("--stop")
        self.assertEqual(self.record()["state"], "pending")
        self.assertRaises(ValueError, self.invoke, "--disk")

    def test_missing_tools_and_iso(self):
        self.iso.unlink()
        self.assertRaises(ValueError, self.invoke, "--live")
        with patch.object(vm.shutil, "which", return_value=None):
            self.assertRaises(ValueError, self.invoke, "--create")
        self.assertFalse(self.directory.exists())

    def test_completed_boot_requires_fresh_serial_marker(self):
        self.invoke("--create")
        m = self.record()
        m.update(state="completed", generation=0, installation={"installation_uuid": "test-uuid"})
        vm.save(self.directory, m)
        self.invoke("--disk", "--headless")
        current = self.record()
        self.assertEqual(current["uuid"], m["uuid"])
        self.assertEqual(current["disks"], m["disks"])
        self.assertNotIn(".iso", Path(current["vmx"]).read_text())
        log = self.directory / current["serial"]
        log.write_text("[BOOT-SOURCE] media=1 installation=none")
        self.assertRaises(ValueError, self.invoke, "--verify")
        log.write_text("[BOOT-SOURCE] media=0 installation=test-uuid")
        self.invoke("--verify")
        self.assertEqual(self.record()["state"], "verified")
        self.invoke("--stop")
        self.invoke("--disk")
        self.assertEqual(self.record()["state"], "completed")
        self.assertNotEqual(self.record()["serial"], current["serial"])
        self.assertRaises(ValueError, self.invoke, "--install")

    def test_suspended_and_unmanaged_storage(self):
        self.invoke("--create")
        suspended = self.directory / "state.vmss"
        suspended.touch()
        self.assertRaises(ValueError, self.invoke, "--install")
        suspended.unlink()
        with Path(self.record()["vmx"]).open("a") as f:
            f.write('scsi0:0.fileName = "/outside/disk.vmdk"\n')
        self.assertRaises(ValueError, self.invoke, "--install")

    def test_no_hard_fallback(self):
        self.invoke("--create")
        self.invoke("--install")
        with patch.object(vm, "call", side_effect=lambda *cmd, **kw:
                          self.fake(*cmd) if cmd[3] == "list" else
                          self.fail_stop(*cmd)):
            self.assertRaisesRegex(ValueError, "stop unconfirmed", self.invoke, "--stop")
        self.assertTrue(self.active)
        self.assertFalse(any("hard" in cmd for cmd in self.commands))

    def fail_stop(self, *cmd):
        self.commands.append(cmd)
        raise ValueError("no Tools")

    def test_runner_dispatch(self):
        runner = vm.ROOT / "tools/run.sh"
        help_text = subprocess.check_output([runner, "--disk", "a path.qcow2", "--help"], text=True)
        self.assertIn("--disk PATH", help_text)
        self.assertIn("--vmware --create", help_text)
        self.assertIn("--disk-name", subprocess.check_output([runner, "--vmware", "--live", "--help"], text=True))


if __name__ == "__main__":
    unittest.main()
