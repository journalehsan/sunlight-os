#!/usr/bin/env python3
"""Assemble 03A's ownership inventory and measurements from native evidence."""

import hashlib
import json
from pathlib import Path
import statistics


ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs/architecture"
WORK = ROOT / "target/sm03a"
KEYS = ("name", "spawn_owner", "lifecycle_owner", "restart_authority",
        "readiness_authority", "proposed_owner", "dependencies", "ipc_endpoints",
        "persistent_state", "device_ownership", "recovery")


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def load(path):
    return json.loads(path.read_text())


def inventory():
    previous = load(DOCS / "sunlight-service-manager-02-results.json")["inventory"]
    rows = {}
    for line in (DOCS / "sunlight-service-manager-03a.md").read_text().splitlines():
        fields = [field.strip() for field in line.removeprefix("|").removesuffix("|").split("|")]
        if line.startswith("|") and fields[0] in previous:
            name = fields[0]
            assert len(fields) == len(KEYS) and name not in rows, name
            rows[name] = row = dict(zip(KEYS[1:], fields[1:]))
            row["declared_dependencies"] = {key: previous[name][key] for key in ("after", "requires", "wants")}
            row["sunlightd_unit"] = previous[name]["owner"] == "sunlightd"
    assert set(rows) == set(previous) and sum(row["sunlightd_unit"] for row in rows.values()) == 22
    normalization = {"K": "kernel", "I": "init", "D": "sunlightd", "S": "sunlight-sessiond"}
    for row in rows.values():
        for key in ("spawn_owner", "lifecycle_owner", "proposed_owner"):
            owner, _, condition = row[key].partition(" ")
            row[key] = (normalization[owner] + " " + condition).strip()
    return rows


def samples(evidence):
    begin, end = evidence["idle_start"], evidence["idle_end"]
    seconds = (end["host_monotonic_ns"] - begin["host_monotonic_ns"]) / 1_000_000_000
    units = {}
    for pid, task in end["tasks"].items():
        before = begin["tasks"][pid]
        counters = {key: task[key] - before[key] for key in (
            "cpu_runtime_ns", "ipc_calls_generation", "ipc_receive_generation")}
        units[task["name"]] = {
            "pid": int(pid), "private_physical_kib": task["private_physical_kib"],
            "cross_space_shared_kib": task["cross_space_shared_kib"],
            "mapped_kib": task["mapped_kib"],
            "percent_of_one_core": counters["cpu_runtime_ns"] / (seconds * 10_000_000),
            **counters,
        }
    totals = {key: sum(core[key] - old[key] for core, old in zip(end["cores"], begin["cores"]))
              for key in ("timer_irqs", "idle_exits", "ipc_wakeups", "busy_ns")}
    return {"window_seconds": seconds, "units": units, "whole_guest_deltas": totals,
            "per_service_timer_caused_wakeups": None}


def evidence(directory):
    path = WORK / directory / "result.json"
    if not path.exists():
        return {"status": "NOT_RUN", "directory": str(path.parent.relative_to(ROOT))}
    data = load(path)
    row = {key: data[key] for key in ("status", "boot", "memory_mib", "vcpus",
                                      "accelerator", "iso_sha256", "boot_markers_host_ms",
                                      "error", "shutdown") if key in data}
    row["result"] = str(path.relative_to(ROOT))
    row["result_sha256"] = digest(path)
    row["serial_sha256"] = digest(path.parent / "serial.log") if (path.parent / "serial.log").exists() else None
    if "idle_end" in data:
        row["resources"] = samples(data)
    if "pilot" in data:
        pilot = data["pilot"]
        row["pilot"] = pilot
        metrics = [sample[2] for sample in pilot["ready"][1:]]
        pilot["replacement_registration_ms"] = {"min": min(metrics), "median": statistics.median(metrics), "max": max(metrics)}
    if "settled" in data:
        row["settlement"] = {
            "before": data["idle_end"]["resources"],
            "after": data["settled"]["resources"],
            "live_timezone_after": [task for task in data["settled"]["tasks"].values()
                                    if task["name"] == "timezone_service"],
        }
    return row


def main():
    matrix = {}
    for boot in ("live", "disk"):
        for topology in ("1-512", "1-2048", "4-512", "4-2048", "tcg"):
            name = f"{boot}-{topology}"
            matrix[name] = {build: evidence(f"{build}-{name}") for build in ("baseline", "final")}
    artifacts = {}
    for variant in ("baseline", "candidate", "final", "ssh-release"):
        artifacts[variant] = {extension: digest(WORK / f"{variant}.{extension}")
                              for extension in ("iso", "elf", "resources", "sym")
                              if (WORK / f"{variant}.{extension}").exists()}
    pilot = matrix["live-1-2048"]["final"]
    qualification = {
        "pilot": "PASS" if pilot["status"] == "PASS" and pilot.get("pilot", {}).get("cycles", 0) >= 50 else "PARTIAL",
        "native_matrix": "PASS" if all(run["status"] == "PASS" for pair in matrix.values() for run in pair.values()) else "PARTIAL",
        "manager_loss_reconciliation": "BLOCKED",
        "storage_owner_restart": "BLOCKED",
        "per_service_timer_caused_wakeups": "NOT_MEASURED",
        "ssh_live_authentication": "NOT_RUN",
    }
    supplemental = {}
    for directory in ("desktop-reviewer", "desktop-reviewer-r1", "wiseowl-final", "wiseowl-smoke",
                      "durability-final", "manager-loss", "ssh-smoke", "ssh-smoke-r1", "ssh-quiet",
                      "ssh-historical-control", "ssh-historical-r1"):
        path = WORK / directory / "result.json"
        if path.exists():
            details = load(path)
            supplemental[directory] = {
                **{key: details[key] for key in ("status", "checks", "error", "failure",
                                                 "accepted_keys", "authenticated_sessions",
                                                 "manager_loss", "iso_sha256") if key in details},
                "result": str(path.relative_to(ROOT)), "sha256": digest(path),
            }
    ssh = supplemental.get("ssh-quiet", supplemental.get("ssh-smoke-r1", {}))
    qualification["ssh_live_authentication"] = "PASS" if ssh.get("accepted_keys") else ssh.get("status", "NOT_RUN")
    qualification["ssh_interactive_session"] = ssh.get("status", "NOT_RUN")
    result = {
        "milestone": "SUNLIGHT-SERVICE-MANAGER-03A",
        "implementation": "IMPLEMENTED",
        "qualification": qualification,
        "inventory": inventory(),
        "build": "SUNLIGHT_TRUST_LEGACY_STATE=1 ./tools/build.sh --release <stem>",
        "artifacts_sha256": artifacts,
        "pilot_elf_sha256": digest(WORK / "SM03A.ELF") if (WORK / "SM03A.ELF").exists() else None,
        "hosted_tests": {"sunlight-ipc": 197, "sunlightd": 30,
                         "log": "target/sm03a/host-verified.log"},
        "native_matrix": matrix,
        "late_idle_pair": {build: evidence(f"idle-repeat-{build}") for build in ("baseline", "final")},
        "supplemental": supplemental,
        "independent_pilot_attempts": {name: evidence(name) for name in (
            "candidate-live-1-2048", "pilot-r1", "stale-smoke")},
        "separate_historical_ledgers": ["sunlight-service-manager-01-results.json",
                                        "sunlight-service-manager-02-results.json",
                                        "sunlight-storage-dma-01-results.json",
                                        "sunlight-storage-dma-01a-results.json"],
    }
    (DOCS / "sunlight-service-manager-03a-results.json").write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
