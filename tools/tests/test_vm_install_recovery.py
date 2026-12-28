import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import vm_install


class RecoverySnapshotTests(unittest.TestCase):
    def test_existing_generation_tags_are_retained(self):
        record = {"generation": 60, "build": {"home": "home-id", "id": "build-60"}}
        existing = [{"name": "dev-home-previous"},
                    {"name": "dev-home-previous-g60"}]
        self.assertEqual(vm_install.retained_tag(record, existing),
                         "dev-home-previous-g60-1")
        self.assertEqual(vm_install.retained_tag(record, [], "dev-pre-home"),
                         "dev-pre-home")

    def test_recover_requires_matching_generation_and_build(self):
        record = {"generation": 60, "build": {"home": "home-id", "id": "build-60"}}
        with tempfile.TemporaryDirectory() as directory:
            previous = os.getcwd()
            try:
                os.chdir(directory)
                Path("previous-snapshot.json").write_text(json.dumps({
                    "tag": "dev-home-previous-g60",
                    "generation": 60,
                    "build_id": "build-60",
                }))
                self.assertEqual(vm_install.recovery_tag(record),
                                 "dev-home-previous-g60")
                self.assertRaises(ValueError, vm_install.recovery_tag,
                                  {"generation": 59, "build": record["build"]})
                self.assertRaises(ValueError, vm_install.recovery_tag,
                                  {"generation": 60,
                                   "build": {"home": "home-id", "id": "other"}})
            finally:
                os.chdir(previous)


if __name__ == "__main__":
    unittest.main()
