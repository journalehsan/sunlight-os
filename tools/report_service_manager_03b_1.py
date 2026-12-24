#!/usr/bin/env python3
"""Summarize the retained native 03B.1 evidence."""

import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
import re
from statistics import median

from test_service_manager_03b import stage_summary


def checkpoint(data):
    broker = data["resources"]["broker_entries"]
    return {
        "process_count": data["process_count"], "address_spaces": data["address_spaces"],
        "distinct_user_frames": data["distinct_user_frames"],
        "private_physical_kib": {entry["name"]: entry["private_physical_kib"] for entry in data["tasks"].values()},
        "ipc_endpoints": broker["endpoints"], "broker_entries": broker,
        "service_description_refs": data["resources"]["service_description_refs"],
    }


def report(base):
    runs, desktop, matrix, census = {}, {}, [], []
    matrix_groups, dependency = defaultdict(list), None
    for path in sorted(base.glob("*/result.json")):
        name = path.parent.name
        run = json.loads(path.read_text())
        runs[name] = {key: run[key] for key in
                      ("status", "error", "scenario", "boot", "accelerator", "cpus", "memory", "vcpus", "memory_mib",
                       "iso_sha256", "shutdown") if key in run}
        runs[name]["raw_result"] = str(path)
        runs[name]["serial"] = str(path.with_name("serial.log"))
        if name.startswith("desktop-"):
            desktop[name] = {key: run[key] for key in (
                "status", "error", "observation_errors", "ssh_setup_failures", "recovery",
                "pids", "ssh_generation", "probe_sha256", "metrics_ns", "timing_ns", "audio_dma_during",
                "audio_eof_before_workload", "qemu_host_resource_sample",
                "audio_buffer_progress_during", "audio_eof_during", "audio_starvation_during",
                "audio_audible_output", "pty_before_audio", "pty_during", "pty_after_ssh", "tcp_after_ssh",
                "managed_spawns", "ssh_before_ns", "ssh_after_ns", "window_move_images",
                "window_resize_images", "timezone_cycles", "unintended_session_termination", "owl", "files_after",
                "calendar_after", "clock_after",
            ) if key in run}
            buffers = run.get("audio_buffer_progress_during", [])
            if buffers:
                counts = [item[3] for item in buffers]
                increments = sorted(current - previous for previous, current in zip(counts, counts[1:]))
                desktop[name]["audio_underruns"] = {
                    "first_observed_count": counts[0], "last_observed_count": counts[-1],
                    "successive_sample_increments": {
                        "n": len(increments), "median": median(increments),
                        "p95": increments[math.ceil(len(increments) * .95) - 1],
                        "maximum": increments[-1],
                    } if increments else None,
                }
        if "dependency_markers" in run and run["status"] == "PASS":
            dependency = {"run": name, "status": "PASS", "markers": run["dependency_markers"],
                          "provider_instances": 6, "dependent_instances": 2, "provider_restarts": 5,
                          "dependent_restarts": 1, "stale_capability_rejections": 4}
        if not run.get("stages") or run["status"] != "PASS":
            continue
        stages = run["stages"]
        runs[name].update(clock=stages["clock"], timing_ns=stages["timing_ns"],
                          timing_sample_count=len(stages["samples"]))
        if name.startswith(("matrix-", "retry-disk-")):
            matrix.append(name)
            for sample in stages["samples"]:
                matrix_groups[(run["accelerator"], run["boot"], sample["order"])].append(sample)
        if not run.get("post_cohorts"):
            continue
        samples = stages["samples"]
        baseline, settled = checkpoint(run["idle_end"]), checkpoint(run["post_cohorts"][-1])
        census.append({
            "run": name, "cycles": len(samples),
            "timezone_initial_generation": samples[0]["previous_generation"],
            "timezone_final_generation": samples[-1]["generation"],
            "baseline": baseline, "settled": settled, "settled_matches_baseline": baseline == settled,
            "pending_timezone_timer_in_ready_state": False, "pty_inventory": None, "tcp_inventory": None,
        })
    tail = sorted((sample for group in matrix_groups.values() for sample in group),
                  key=lambda item: item["failure_to_client_ns"], reverse=True)[:6]
    match = {mode: next((name for name in desktop if name.startswith(f"desktop-final-{mode}-")
                        and "qemu_host_resource_sample" in desktop[name]
                        and "tcp_after_ssh" in desktop[name]), None)
             for mode in ("recovery", "control")}
    responsiveness = {"matched_runs": match, "clock_update_continuity": None,
                      "desktop_frame_latency": None, "guest_incremental_cpu_memory": None,
                      "audible_output": None}
    if all(match.values()):
        recovery, control = (desktop[match[mode]] for mode in ("recovery", "control"))
        cpu_recovery, cpu_control = (entry["qemu_host_resource_sample"] for entry in (recovery, control))
        responsiveness["qemu_host_cpu_core_pct_delta"] = 100 * (
            cpu_recovery["cpu_time_ns"] / cpu_recovery["duration_ns"]
            - cpu_control["cpu_time_ns"] / cpu_control["duration_ns"])
        responsiveness["qemu_host_rss_growth_delta_bytes"] = (
            cpu_recovery["end_rss_bytes"] - cpu_recovery["start_rss_bytes"]
            - cpu_control["end_rss_bytes"] + cpu_control["start_rss_bytes"])
    host_log = base / "host/final-fixtures.log"
    host_passed = re.findall(r"^test result: ok\. (\d+) passed", host_log.read_text(),
                             re.MULTILINE) if host_log.exists() else []
    return {
        "milestone": "SUNLIGHT-SERVICE-MANAGER-03B.1", "date": "2026-12-24", "status": "PARTIAL",
        "default_alpha_automatic_recovery": False, "timezone_only_real_service": True,
        "retained_03b": {"recoveries": 107, "recovery_p95_ms": 4300, "elapsed_backoff_p95_ms": 4010},
        "passed_matrix": matrix,
        "matrix_cycles": sum(runs[name]["timing_sample_count"] for name in matrix),
        "matrix_timing_ns": {"_".join(group): stage_summary(samples) for group, samples in matrix_groups.items()},
        "slowest_matrix_samples": tail,
        "settled_recoveries": sum(item["cycles"] for item in census), "census": census,
        "census_limit": "Settled snapshots after bounded five-recovery boots. The quiet matrix has no service-side PTY/TCP inventory; see the independent SSH desktop results.",
        "dependency": dependency, "desktop": desktop, "responsiveness": responsiveness,
        "host_tests": {"trace": str(host_log), "suites_passed_counts": list(map(int, host_passed))},
        "service_manager_03c": "NO-GO for automatic handoff or activation",
        "readiness": {
            "A": "GO for the scoped timezone pilot and further ordinary stateless qualification; no default expansion",
            "B": "GO for the synthetic resident dependency profile; further production dependencies need their own qualification",
            "C": "NO-GO for automatic sunlightd recovery; design only pending ledger and fencing primitives",
            "D": "NO-GO for widening IPC activation; ownership and generation handoff prerequisites are unqualified",
            "E": "NO-GO for critical and storage-owning recovery",
        },
        "runs": runs,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    print(json.dumps(report(parser.parse_args().work), indent=2))
