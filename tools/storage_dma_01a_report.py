#!/usr/bin/env python3
"""Summarize the retained STORAGE-DMA-01A runs without changing their evidence."""

import collections
import hashlib
import json
from pathlib import Path
import sys
from test_vfs_persistent_kv import verify_records


ROOT = Path("target/dma01a")
DOCS = Path("docs/architecture")


def load(path):
    return json.loads(path.read_text())


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def file_record(path):
    return {"path": str(path), "sha256": digest(path)}


def history():
    index_path = DOCS / "sunlight-storage-dma-01-results.json"
    source = load(index_path)
    rows = {
        "shutdowns": [file_record(Path("target/dma01") / row["guest"] / "serial.log")
                      for row in source["matrix"]],
        "panics": [file_record(Path(row["path"])) for row in source["original_panics"]],
    }
    assert len(rows["shutdowns"]) == 19
    assert len(rows["panics"]) == 4
    for kind, entries in (("shutdowns", source["matrix"]), ("panics", source["original_panics"])):
        assert [item["sha256"] for item in rows[kind]] == [item["sha256"] for item in entries]
    for artifact in ("ordered.log", "before.log", "before.trace"):
        assert digest(Path("target/dma01") / artifact) == source["artifacts"][artifact]
    return {"source": file_record(index_path), **rows,
            "latency_reproduction": file_record(Path("target/dma01/ordered.log"))}


def report_run(path, include_data=False):
    result = load(path)
    logs = [file_record(log) for log in sorted(path.parent.glob("**/serial.log"))]
    return {
        **(result if include_data else
           {field: value for field, value in result.items() if field not in ("boots", "iso_sha256")}),
        "boots_completed": len(result.get("boots", [])),
        "result": file_record(path),
        "serial": logs,
    }


def check_kv(row):
    run = Path(row["result"]["path"]).parent
    expected = [(f"dma{client}".encode(), f"client{client}".encode())
                for client in range(row["clients"])]
    disk = run / "state.raw"
    verify_records(disk, "kv.store", expected, key_prefix=b"dma", unordered=True)
    row["closed_image_kv_records_crc_and_exact_contents"] = len(expected)


def desktop(prefix):
    results = []
    for path in sorted(ROOT.glob(f"{prefix}-*/*/data.json")):
        source, cpu, memory = path.parent.parent.name.rsplit("-", 2)
        raw = load(path)
        samples = {}
        prior = raw["0"]
        for endpoint in (30, 60, 180, 900):
            sample = raw[str(endpoint)]
            seconds = sample["elapsed"] - prior["elapsed"]
            services = collections.defaultdict(lambda: [0, 0, 0])
            unchanged = 0
            for pid, task in sample["rows"].items():
                old = prior["rows"].get(pid)
                if old is None or (task["name"], task["start_s"]) != (old["name"], old["start_s"]):
                    continue
                unchanged += 1
                for slot, field in enumerate(("cpu", "calls", "receives")):
                    services[task["name"]][slot] += task[field] - old[field]
            service_pct = {name: round(deltas[0] / seconds / 1e7, 5)
                           for name, deltas in sorted(services.items())}
            pmm = sample["classes"]
            before = prior.get("telemetry", {})
            after = sample.get("telemetry", {})
            cores_before, cores_after = before.get("cores", []), after.get("cores", [])
            core_deltas = None
            telemetry_seconds = None
            if cores_before and cores_after:
                assert len(cores_before) == len(cores_after) == int(cpu)
                core_deltas = [
                    {key: end[key] - start[key] for key in start}
                    for start, end in zip(cores_before, cores_after)
                ]
                assert all(delta >= 0 for core in core_deltas for delta in core.values())
                telemetry_seconds = (after["telemetry_sample_ns"] - before["telemetry_sample_ns"]) / 1e9
            samples[str(endpoint)] = {
                "elapsed_seconds": sample["elapsed"], "window_seconds": seconds,
                "managed_physical_bytes": sample["managed_frames"] * 4096,
                "distinct_user_frames": sample["unique"],
                "shared_cross_address_space_frames": sample["shared"],
                "exclusive_mapped_frames": sample["unique"] - sample["shared"],
                "kernel_image_frames": pmm.get("2", 0), "kernel_heap_frames": pmm.get("4", 0),
                "page_table_frames": pmm.get("6", 0), "pmm_class_frames": pmm,
                "storage_dma_retained_bytes": 20480,
                "closed_user_cpu_percent_one_core": round(sum(service_pct.values()), 5),
                "matched_processes": unchanged,
                "audiod_cpu_percent_one_core": service_pct.get("audiod"),
                "wiseowl_braind_cpu_percent_one_core": service_pct.get("wiseowl-braind"),
                "per_service_cpu_percent_one_core": service_pct,
                "per_service_ipc_call_receive_generation_deltas": {
                    name: deltas[1:] for name, deltas in sorted(services.items())
                },
                "timer_induced_task_wakeups": None,
                "timer_irqs": (sum(core["timer_irqs"] for core in core_deltas)
                               if core_deltas else None),
                "idle_exits_all_sources": (sum(core["idle_exits"] for core in core_deltas)
                                          if core_deltas else None),
                "whole_guest_busy_percent_one_core": (
                    round(sum(core["busy_ns"] for core in core_deltas) / seconds / 1e7, 5)
                    if core_deltas else None),
                "telemetry_window_seconds": telemetry_seconds,
                "per_core_telemetry_deltas": core_deltas,
                "telemetry_unavailable": after.get("unavailable"),
            }
            prior = sample
        assert (path.parent / "shutdown.ok").exists()
        shutdown_log = (path.parent / "serial.log").read_text(errors="replace")
        assert "[POWERD] desktop settled; requesting guest shutdown" in shutdown_log
        assert "[VFS-SHUTDOWN] settlement confirmed before ACPI S5" in shutdown_log
        results.append({"source": source.removeprefix(prefix + "-"), "cpus": int(cpu),
                        "memory_mib": int(memory), "samples": samples,
                        "result": file_record(path), "serial": file_record(path.parent / "serial.log")})
    assert len(results) == 8
    return results


def build():
    matrix = [report_run(path) for path in sorted(ROOT.glob("work-*/result.json"))]
    assert len(matrix) == 10 and all(row["status"] == "PASS" for row in matrix)
    observations = {
        name: report_run(ROOT / name / "result.json", include_data=True)
        for name in ("concurrency-third", "memorydb2-512", "memorydb2-2048", "interrupt-second",
                     "hold4-write_aio", "hold4-flush_to_disk", "pending-kill-2", "pending3-write",
                     "pending3-directory", "pending4-flush", "pending4-power", "owl-20c", "owl-idle")
    }
    assert all(row["status"] == "PASS" for row in observations.values())
    for row in matrix + [observations[name] for name in
                         ("concurrency-third", "memorydb2-512", "memorydb2-2048")]:
        check_kv(row)
    for name in ("pending3-write", "pending3-directory", "pending4-flush", "pending4-power"):
        run = ROOT / name
        row = observations[name]
        row["device_trace"] = file_record(run / "device.trace")
        row["pending_witness"] = file_record(run / "pending.json")
        row["cold_fat_check"] = file_record(run / "fat.log")
        if name == "pending3-directory":
            row["directory_listing"] = file_record(run / "directory.log")
    superseded = sorted(
        path for path in ROOT.glob("*/result.json")
        if path.parent.name not in observations
        and not path.parent.name.startswith(("work-", "manual-restart", "fixed-work-"))
    )
    restart_before = report_run(ROOT / "manual-restart/result.json", include_data=True)
    restart_after = report_run(ROOT / "manual-restart-fixed/result.json", include_data=True)
    assert restart_before["old_pid"] != restart_before["new_pid"]
    assert f'(pid={restart_before["old_pid"]})' in restart_before["reply"]
    assert restart_before["before"]["resources"]["broker_entries"] == (
        restart_before["after"]["resources"]["broker_entries"])
    assert restart_after["status"] == "PASS" and restart_after["reply_pid"] == restart_after["new_pid"]
    assert restart_after["old_pid"] != restart_after["new_pid"]
    telemetry = desktop("telemetry")
    assert all(sample["whole_guest_busy_percent_one_core"] is not None
               for row in telemetry for sample in row["samples"].values())
    patched_work = ROOT / "fixed-work-8/result.json"
    patched_workload = report_run(patched_work, include_data=True)
    assert patched_workload["status"] == "PASS"
    check_kv(patched_workload)
    return {
        "milestone": "SUNLIGHT-STORAGE-DMA-01A", "date": "2026-12-24", "status": "PARTIAL",
        "release": file_record(Path("target/dma01/repaired.iso")),
        "symbols": file_record(Path("target/dma01/repaired.sym")),
        "layout_reference": file_record(Path("target/sm01-types.log")),
        "history": history(),
        "concurrent_client_matrix": matrix,
        "additional_observations": observations,
        "superseded_attempts": [report_run(path) for path in superseded],
        "failed_service_loss_fixture": file_record(ROOT / "service-loss/serial.log"),
        "desktop_matrix": desktop("base"),
        "desktop_telemetry_repeat": telemetry,
        "desktop_sampler": file_record(ROOT / "sample-telemetry.py"),
        "unavailable_measurements": {
            "all_system_pinned_frame_classes": "Only storage queue and bounce pages reconciled",
            "generic_vfs_reference_multiplicity": "Only service-backed open descriptions and refs observed",
            "queued_ipc_and_capability_reference_multiplicity": "Global broker table occupancy observed",
            "software_completion_slots": "Device used-ring entry occupancy observed",
            "timer_induced_task_wakeups": "Timer interrupts and all-source idle exits observed",
            "kernel_heap_live_allocations": "PMM backing frames observed",
        },
        "explicit_restart": {
            "before_fix": restart_before,
            "patch_release": file_record(ROOT / "restart-fix.iso"),
            "after_fix": restart_after,
            "patched_release_cold_storage_regression": patched_workload,
        },
        "interruption_coverage": {
            "client_close_before_write_submission": "PASS",
            "client_exit_with_persistent_description": "PASS",
            "device_write_held_and_completed": "PASS",
            "device_flush_held_and_completed": "PASS",
            "termination_while_device_request_pending": "PASS",
            "cancellation_during_used_ring_completion": "NOT_RUN",
            "host_graceful_power_request_with_unretired_device_request": "PASS",
            "guest_shutdown_entry_with_unretired_device_request": "NOT_OBSERVED",
            "interrupted_directory_creation": "PASS",
            "interrupted_persistent_directory_removal": "UNSUPPORTED",
            "interrupted_flush": "PASS",
            "timeout_outcome_recovery": "NOT_RUN",
        },
        "readiness": {
            "ordinary_service_manager_independent_development": "GO",
            "ordinary_explicit_timezone_restart_qualification": "PASS",
            "ordinary_unsolicited_death_recovery": "NOT_RUN",
            "storage_client_cleanup": "PARTIAL",
            "storage_owner_restart": "BLOCKED",
            "dependency_recovery": "BLOCKED",
            "automatic_restart_enabled": False,
        },
    }


if __name__ == "__main__":
    output = json.dumps(build(), indent=2) + "\n"
    if len(sys.argv) == 2:
        Path(sys.argv[1]).write_text(output)
    else:
        sys.stdout.write(output)
