#!/usr/bin/env python3
"""Run the exact guest inputs under Linux and emit cases for native-c/guest.py."""
import hashlib
import json
from pathlib import Path
import subprocess

out = Path(__file__).resolve().parents[2] / "target/helios-process"
cases, records = [], {}
for name in ("child", "launcher", "batch", "failure", "thread", "threads"):
    binary = out / name
    worker = out / "worker"
    args = [worker] if name == "launcher" else []
    result = subprocess.run([binary, *args], env={"TMPDIR": "/tmp"}, timeout=30,
                            capture_output=True, text=True)
    records[name] = dict(sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),
                         exit=result.returncode, stdout=result.stdout, stderr=result.stderr)
    if name != "threads":
        case = dict(name=name, elf=str(binary), abi="linux", expected_exit=0,
                    stdout=result.stdout, stderr=result.stderr)
        if args:
            case.update(worker=str(worker), args=["/tmp/native-c-work"])
        cases.append(case)
records["worker"] = dict(sha256=hashlib.sha256(worker.read_bytes()).hexdigest(),
                         launched_by="launcher", expected_exit=42)
(out / "reference.json").write_text(json.dumps(records, indent=2) + "\n")
print(json.dumps(records, indent=2))
if any(r.get("exit", 0) for r in records.values()):
    raise SystemExit("Linux reference failed")
cases += [dict(case, name=case["name"] + "-warm") for case in cases]
(out / "cases.json").write_text(json.dumps(cases, indent=2) + "\n")
